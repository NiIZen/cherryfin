//! Playback through LG's media server (com.webos.media). The TV demuxes and decodes the
//! original file; the picture sits on a video plane behind our transparent window.
use crate::lang::{tf, tr};
use crate::{dl::*, gfx::{H, W}, jellyfin::{Item, Level}, log, luna::Luna};
use serde_json::{json, Value};
use std::{ffi::CString, time::{Duration, Instant}};

const BUS: &str = "luna://com.webos.media";
#[derive(Clone, Copy, PartialEq, Debug)]
enum Reply { Load = 1, Event = 2, Other = 3 }

#[derive(PartialEq, Debug)]
pub enum Note { Started, Ended, Failed(String) }

pub struct Player {
    pub item: Item,
    generation: usize,
    window: CString,
    media: Option<String>, events: Option<u32>,
    pub pos: i64, pub dur: i64, pub paused: bool, pub ready: bool, pub buffering: bool,
    pub audio: usize, pub sub: Option<usize>,
    /// Converted by the server: the stream holds only the chosen sound track.
    pub level: Option<Level>, pub session: String,
    /// Loads and seeks, but waits for the others of a group before it plays.
    pub hold: bool,
    pub ahead: Option<i64>, pub since: Instant,
    pos_at: Instant,
    seek: Option<(i64, Instant)>, settle: Option<Instant>,
    /// The player itself said where it is since the last jump: it lands on the picture before the wanted place that stands alone, often seconds early.
    pub told: bool,
    resume: i64, pub started: bool, seen: Vec<String>,
    /// Size of the picture and where it is shown.
    size: (i32, i32), dst: Rect,
}

/// Largest centred rectangle with the video's shape.
pub fn fit(w: i32, h: i32) -> Rect {
    if w <= 0 || h <= 0 { return Rect { x: 0, y: 0, w: W, h: H }; }
    let (dw, dh) = if w as i64 * H as i64 >= h as i64 * W as i64 { (W, (W as i64 * h as i64 / w as i64) as i32) } else { ((H as i64 * w as i64 / h as i64) as i32, H) };
    Rect { x: (W - dw) / 2, y: (H - dh) / 2, w: dw, h: dh }
}
/// Size of the picture after conversion.
pub fn shrink(w: i32, h: i32, l: Option<Level>) -> (i32, i32) {
    let Some(l) = l.filter(|l| l.w > 0 && w > 0 && h > 0) else { return (w, h) };
    let k = (l.w as f32 / w as f32).min(l.h as f32 / h as f32).min(1.0);
    ((w as f32 * k / 2.0).round() as i32 * 2, (h as f32 * k / 2.0).round() as i32 * 2)
}
/// Resuming in the last seconds of a film would only end it.
pub fn resume_point(resume: i64, runtime: i64) -> i64 { if resume < 10_000 || (runtime > 0 && resume > runtime - 30_000) { 0 } else { resume } }

impl Player {
    pub fn start(sdl: &Sdl, luna: &Luna, app: &str, url: &str, item: Item, level: Option<Level>, generation: usize) -> Result<Self, String> {
        let window = unsafe {
            let p = (sdl.SDL_webOSCreateExportedWindow)(0);
            if p.is_null() { return Err("Kein Videofenster".into()); }
            CString::from(std::ffi::CStr::from_ptr(p))
        };
        let dst = fit(item.width, item.height);
        let size = shrink(item.width, item.height, level);
        unsafe { (sdl.SDL_webOSSetExportedWindow)(window.as_ptr(), &Rect { x: 0, y: 0, w: size.0, h: size.1 }, &dst); }
        log!("player: window {window:?} -> {dst:?}, {url}");
        let resume = resume_point(item.resume_ms, item.runtime_ms);
        let p = Player { generation, window, media: None, events: None, pos: resume, dur: item.runtime_ms, paused: false, ready: false, buffering: true,
            audio: item.default_audio, sub: None, level, session: String::new(), hold: false, ahead: None, since: Instant::now(), pos_at: Instant::now(), seek: None, settle: None, told: false, resume, started: false, seen: vec![], size, dst, item };
        luna.call(&format!("{BUS}/load"), &json!({ "uri": url, "type": "media", "payload": { "option": { "appId": app, "windowId": p.window.to_str().unwrap_or("") } } }), p.tag(Reply::Load));
        Ok(p)
    }
    /// Moves the picture on the screen.
    pub fn place(&mut self, sdl: &Sdl, to: Rect) {
        if to == self.dst { return; } self.dst = to;
        unsafe { (sdl.SDL_webOSSetExportedWindow)(self.window.as_ptr(), &Rect { x: 0, y: 0, w: self.size.0, h: self.size.1 }, &to); }
    }
    /// Starts at an exact place; to be called before loading ends.
    pub fn begin_at(&mut self, ms: i64) { self.resume = ms; self.pos = ms; }
    /// Whether a bus reply belongs to this player.
    pub fn owns(&self, tag: usize) -> bool { tag >> 4 == self.generation && tag > 15 }
    /// A player that was loaded ahead of time starts now, at the place the title wants.
    pub fn wake(&mut self, luna: &Luna, item: Item) {
        let to = resume_point(item.resume_ms, item.runtime_ms); self.item = item; self.hold = false; self.since = Instant::now();
        if (to - self.resume).abs() > 1000 { self.seek_now(luna, to); }
        if self.ready { self.cmd(luna, "play", json!({})); }
    }
    fn tag(&self, r: Reply) -> usize { self.generation << 4 | r as usize }

    fn cmd(&self, luna: &Luna, method: &str, extra: Value) {
        let Some(id) = &self.media else { return };
        let mut v = extra; v["mediaId"] = json!(id);
        luna.call(&format!("{BUS}/{method}"), &v, self.tag(Reply::Other));
    }

    pub fn on_reply(&mut self, luna: &Luna, tag: usize, v: &Value) -> Vec<Note> {
        if tag >> 4 != self.generation {
            // A film left before it finished loading: free its decoder.
            if tag & 15 == Reply::Load as usize { release(luna, v); }
            return vec![];
        }
        if tag & 15 == Reply::Load as usize {
            log!("player: load -> {v}");
            let Some(id) = v["mediaId"].as_str() else { return vec![Note::Failed(tf("Laden abgelehnt: {}", &[&(v["errorText"].as_str().unwrap_or(tr("unbekannt")))])) ] };
            self.media = Some(id.into());
            self.events = Some(luna.call(&format!("{BUS}/subscribe"), &json!({ "mediaId": id, "subscribe": true }), self.tag(Reply::Event)));
            return vec![];
        }
        if tag & 15 == Reply::Other as usize {
            if v["returnValue"] == false { log!("player: command refused {v}"); }
            return vec![];
        }
        let mut notes = vec![];
        for (k, d) in v.as_object().into_iter().flatten() {
            if k != "currentTime" && k != "bufferRange" || !self.seen.contains(k) {
                let t = d.to_string(); log!("player: {k} {}", t.chars().take(1800).collect::<String>());
                if !self.seen.contains(k) { self.seen.push(k.clone()); }
            }
            match k.as_str() {
                "loadCompleted" => {
                    self.ready = true;
                    if self.audio != 0 && self.level.is_none() { self.apply_audio(luna); }
                    if self.resume > 0 { self.cmd(luna, "seek", json!({ "position": self.resume })); self.settle = Some(Instant::now()); }
                    if !self.hold { self.cmd(luna, "play", json!({})); }
                }
                "sourceInfo" if self.level.is_some() && self.dur > 0 => {}
                "sourceInfo" => if let Some(ms) = d["programInfo"][0]["duration"].as_i64().or(d["duration"].as_i64()) { if ms > 0 { self.dur = ms; } },
                "currentTime" => {
                    let t = d["currentTime"].as_i64().or(d.as_i64());
                    if let Some(t) = t { if self.seek.is_none() && self.settle.is_none() { self.pos = t; self.pos_at = Instant::now(); self.buffering = false; self.told = self.started && !self.paused; } }
                }
                "playing" => { self.paused = false; self.pos_at = Instant::now(); self.buffering = false; if !self.started { self.started = true; notes.push(Note::Started); } }
                "paused" => { self.pos = self.exact_pos(); self.paused = true },
                // In seconds.
                "bufferRange" => self.ahead = d["remainingTime"].as_i64(),
                "seekDone" => self.settle = None,
                "bufferingStart" => self.buffering = true,
                "bufferingEnd" => self.buffering = false,
                "endOfStream" => notes.push(Note::Ended),
                "error" => notes.push(Note::Failed(d["errorText"].as_str().unwrap_or("Wiedergabefehler").into())),
                _ => {}
            }
        }
        notes
    }

    /// Runs a pending jump once the user stops pressing.
    pub fn tick(&mut self, luna: &Luna) {
        if let Some((to, at)) = self.seek { if self.ready && at.elapsed() > Duration::from_millis(650) {
            self.cmd(luna, "seek", json!({ "position": to }));
            self.pos = to; self.pos_at = Instant::now(); self.seek = None; self.settle = Some(Instant::now());
        } }
        // A converting server first has to start over at the new place.
        let most = if self.level.is_some() { 60 } else { 8 };
        if self.settle.is_some_and(|t| t.elapsed() > Duration::from_secs(most)) { self.settle = None; }
    }
    /// In a group a jump is only a wish: takes it once the user stops pressing.
    pub fn take_seek(&mut self) -> Option<i64> { let (to, at) = self.seek.filter(|s| self.ready && s.1.elapsed() > Duration::from_millis(650))?; let _ = at; self.seek = None; Some(to) }
    pub fn seek_now(&mut self, luna: &Luna, to: i64) {
        if !self.ready { self.begin_at(to); return; }
        self.told = false; self.cmd(luna, "seek", json!({ "position": to })); self.pos = to; self.pos_at = Instant::now(); self.seek = None; self.settle = Some(Instant::now());
    }
    /// Loaded, and no jump under way.
    pub fn settled(&self) -> bool { self.ready && self.seek.is_none() && self.settle.is_none() }
    /// Position between the player's own updates, for subtitles.
    pub fn exact_pos(&self) -> i64 {
        if self.paused || self.buffering || self.settle.is_some() || !self.started { self.pos } else { self.pos + self.pos_at.elapsed().as_millis().min(1500) as i64 }
    }
    pub fn shown_pos(&self) -> i64 { self.seek.map_or(self.pos, |s| s.0) }
    pub fn jump(&mut self, ms: i64) {
        let end = if self.dur > 0 { (self.dur - 5_000).max(0) } else { i64::MAX };
        self.seek = Some(((self.shown_pos() + ms).clamp(0, end), Instant::now()));
    }
    /// Jumps to a place without waiting for more presses.
    pub fn go(&mut self, ms: i64) { self.jump(ms - self.shown_pos()); if let Some(s) = &mut self.seek { s.1 = Instant::now() - Duration::from_secs(1); } }
    /// Waiting for the picture.
    pub fn busy(&self) -> bool { self.buffering || !self.ready || (self.level.is_some() && self.settle.is_some_and(|t| t.elapsed() > Duration::from_millis(500))) }
    /// Never got going: the TV sometimes says nothing about a file it cannot play. Disks may take a while to wake up.
    pub fn stuck(&self) -> bool { !self.started && !(self.hold && self.ready) && self.since.elapsed() > Duration::from_secs(if self.level.is_some() { 75 } else { 35 }) }
    pub fn scrubbing(&self) -> bool { self.seek.is_some() }
    pub fn toggle(&mut self, luna: &Luna) { self.set_paused(luna, !self.paused) }
    pub fn set_paused(&mut self, luna: &Luna, p: bool) {
        if !self.ready { return; }
        if !p { self.hold = false; }
        self.paused = p; self.cmd(luna, if p { "pause" } else { "play" }, json!({}));
    }
    pub fn set_audio(&mut self, luna: &Luna, n: usize) { if self.ready && n != self.audio { self.audio = n; self.apply_audio(luna); } }
    fn apply_audio(&self, luna: &Luna) { log!("player: audio {}", self.audio); self.cmd(luna, "selectTrack", json!({ "type": "audio", "index": self.audio })); }

    /// Lets the sound fade away.
    pub fn hush(&self, luna: &Luna, ms: u32) { self.cmd(luna, "setVolume", json!({ "volume": 0, "ease": { "duration": ms, "type": "Linear" } })); }
    pub fn stop(&mut self, sdl: &Sdl, luna: &Luna) {
        if let Some(t) = self.events.take() { luna.cancel(t); }
        self.cmd(luna, "unload", json!({}));
        self.media = None;
        unsafe { (sdl.SDL_webOSDestroyExportedWindow)(self.window.as_ptr()); }
        log!("player: stopped at {} ms", self.pos);
    }
}

/// Unloads a pipeline whose load reply arrived after its player was gone.
pub fn release(luna: &Luna, v: &Value) {
    if let Some(id) = v["mediaId"].as_str() { luna.call(&format!("{BUS}/unload"), &json!({ "mediaId": id }), Reply::Other as usize); }
}
pub fn is_load(tag: usize) -> bool { tag & 15 == Reply::Load as usize }

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn letterbox() {
        assert_eq!(fit(3840, 1600), Rect { x: 0, y: 140, w: 1920, h: 800 });
        assert_eq!(fit(1440, 1080), Rect { x: 240, y: 0, w: 1440, h: 1080 });
        assert_eq!(fit(0, 0), Rect { x: 0, y: 0, w: 1920, h: 1080 });
    }
    #[test] fn converted_size() { let l = Some(Level { w: 1280, h: 720, mbit: 3 }); assert_eq!((shrink(3840, 1600, l), shrink(1440, 1080, l), shrink(640, 480, l), shrink(100, 50, None)), ((1280, 534), (960, 720), (640, 480), (100, 50))); }
    #[test] fn resume() { assert_eq!((resume_point(5_000, 100_000), resume_point(50_000, 100_000), resume_point(90_000, 100_000)), (0, 50_000, 0)); }
}
