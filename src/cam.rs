//! A camera picture in the corner, over films and pages alike. Another app or the house asks for it through the launch parameters:
//! {"camera": {"snapshot": "http://…", "label": "Haustür", "seconds": 120, "alert": true}}. An alert also pauses the film.
use crate::lang::tr;
use crate::{dl::*, gfx::*, log, settings::{get, on, K}, ui::*, App, Hit, Msg};
use serde_json::Value;
use std::{io::Read, net::Ipv4Addr, sync::{atomic::{AtomicBool, Ordering}, Arc}, thread, time::{Duration, Instant}};

#[derive(Clone, PartialEq, Debug)]
pub struct Ask { url: String, label: String, secs: u64, alert: bool }
pub struct Cam { ask: Ask, until: Instant, stop: Arc<AtomicBool>, turn: usize, tex: Option<Tex>, seen: Instant, count: usize, pub going: bool,
    /// The film stands because of this picture.
    pub held: bool }

/// Pictures come from the home network only, whoever asks.
fn home(url: &str) -> bool {
    let Some(r) = url.strip_prefix("http://") else { return false };
    r.split(['/', '?', '#']).next().and_then(|h| h.split(':').next()).and_then(|h| h.parse::<Ipv4Addr>().ok()).is_some_and(|a| a.is_private())
}
pub fn parse(v: &Value) -> Option<Ask> {
    let url = v["snapshot"].as_str().filter(|u| u.len() < 600 && home(u) && !u.contains(char::is_whitespace))?;
    Some(Ask { url: url.into(), label: v["label"].as_str().unwrap_or(tr("Kamera")).chars().filter(|c| !c.is_control()).take(30).collect(), secs: v["seconds"].as_u64().unwrap_or(120).clamp(10, 1800), alert: v["alert"] == true })
}
fn sized(url: &str, w: i32) -> String { format!("{url}{}width={w}&height={}", if url.contains('?') { '&' } else { '?' }, w * 9 / 16) }

impl App {
    pub fn cam_open(&mut self, ask: Ask) {
        log!("camera {:?} for {} s, alert: {}", ask.label, ask.secs, ask.alert);
        // Asked for again: the picture on screen stays until the next one arrives.
        let old = self.cam.take(); if let Some(o) = &old { o.stop.store(true, Ordering::Relaxed); }
        let (tex, mut held) = old.map_or((None, false), |o| (o.tex, o.held));
        if ask.alert && on(K::CamPause) && self.player.as_ref().is_some_and(|p| p.ready && !p.paused) { self.pause(true); held = true; }
        self.cam_turn += 1; let (turn, stop, until, w) = (self.cam_turn, Arc::new(AtomicBool::new(false)), Instant::now() + Duration::from_secs(ask.secs), get(K::CamSize));
        let (url, off, sdl, tx) = (sized(&ask.url, w), stop.clone(), self.g.sdl, self.tx.clone());
        thread::spawn(move || {
            let Ok(img) = Img::load() else { return };
            let agent = ureq::AgentBuilder::new().timeout_connect(Duration::from_secs(4)).timeout(Duration::from_secs(8)).redirects(0).build();
            while !off.load(Ordering::Relaxed) && Instant::now() < until {
                let t = Instant::now(); let mut b = vec![];
                let got = agent.get(&url).call().ok().and_then(|r| r.into_reader().take(6 << 20).read_to_end(&mut b).ok()).and_then(|_| decode(sdl, &img, &b, 0.0)).filter(|p| p.w > 0 && p.h > 0);
                let wait = Duration::from_millis(if got.is_some() { 250 } else { 1500 });
                if let Some(p) = got { let h = (w * p.h / p.w).clamp(w * 9 / 16, w * 3 / 4); if let Some(p) = shape(p, w, h, 24.0) { if tx.send(Msg::Cam(turn, p)).is_err() { return; } } }
                thread::sleep(wait.saturating_sub(t.elapsed()));
            }
        });
        self.cam = Some(Cam { ask, until, stop, turn, tex, seen: Instant::now(), count: 0, going: false, held }); self.dirty = true;
    }
    pub fn cam_picture(&mut self, turn: usize, p: Pixels) {
        let Some(c) = self.cam.as_mut().filter(|c| c.turn == turn && !c.going) else { return };
        if c.count == 0 { log!("camera: first picture, {}x{}", p.w, p.h); }
        c.count += 1; c.seen = Instant::now(); if let Some(o) = c.tex.replace(self.g.upload(&p)) { self.g.free(o); }
    }
    /// Closed by hand: a film paused for it goes on.
    pub fn cam_close(&mut self, by_hand: bool) {
        let Some(c) = self.cam.as_mut().filter(|c| !c.going) else { return };
        log!("camera closed after {} pictures", c.count); c.stop.store(true, Ordering::Relaxed); c.going = true; self.dirty = true;
        if by_hand && std::mem::take(&mut c.held) && self.player.as_ref().is_some_and(|p| p.paused) { self.pause(false); }
    }
    pub fn cam_tick(&mut self) {
        let Some(c) = &self.cam else { return };
        if !c.going && Instant::now() > c.until { self.cam_close(false); }
        if self.cam.as_ref().is_some_and(|c| !c.going && c.seen.elapsed() > Duration::from_secs(6) && c.seen.elapsed() < Duration::from_secs(7)) { self.dirty = true; }
    }
    pub fn draw_cam(&mut self) {
        let Some(c) = &self.cam else { return };
        let (label, alert, tex, going, held, lost) = (c.ask.label.clone(), c.ask.alert, c.tex, c.going, c.held && self.player.as_ref().is_some_and(|p| p.paused), c.seen.elapsed() > Duration::from_secs(6));
        let l = self.lift((14, 0, 0), !going).clamp(0.0, 1.0);
        if going && l <= 0.01 { if let Some(c) = self.cam.take() { if let Some(t) = c.tex { self.g.free(t); } } self.dirty = true; return; }
        let w = get(K::CamSize); let h = tex.map_or(w * 9 / 16, |t| w * t.h / t.w.max(1));
        let d = box_at(W - 48 - w + ((1.0 - l) * 90.0) as i32, 48, w, h);
        self.g.shadow(d, 0.7 * l); self.g.round(d, 24, fade(Color { r: 28, g: 28, b: 32, a: 255 }, l));
        if let Some(t) = tex { self.g.tex(t, d, l); }
        let note = if lost { tr("Kamera antwortet nicht") } else if tex.is_none() { tr("Kamera wird geladen …") } else { "" };
        if !note.is_empty() { self.g.print(note, d.x + w / 2, d.y + h / 2 - 16, 26, true, fade(WHITE, l), 1); }
        let dark = Color { r: 16, g: 16, b: 20, a: 190 };
        let dot = if alert { 26 } else { 0 }; let tw = self.g.label(&label, 26, true, 0).map_or(0, |t| t.w);
        let p = box_at(d.x + 16, d.y + h - 62, tw + 40 + dot, 46); self.g.pane(p, 23, dark, l);
        if alert { self.g.round(box_at(p.x + 18, p.y + 16, 14, 14), 7, fade(Color { r: 255, g: 69, b: 58, a: 255 }, l)); }
        self.g.print(&label, p.x + 20 + dot, p.y + 7, 26, true, fade(WHITE, l), 0);
        let help = if held { tr("Film angehalten  ·  OK spielt weiter  ·  Zurück schließt") } else { tr("Zurück schließt") };
        let tw = self.g.label(help, 22, true, 0).map_or(0, |t| t.w) + 36; let q = box_at(d.x + w - tw, d.y + h + 14, tw, 42);
        self.g.pane(q, 21, dark, l); self.g.print(help, q.x + tw / 2, q.y + 7, 22, true, fade(WHITE, 0.85 * l), 1);
        if !going { self.hits.push((d, Hit::Cam)); }
    }
}
#[cfg(test)]
mod tests {
    use super::*; use serde_json::json;
    #[test] fn only_from_home() {
        let a = |u: &str| parse(&json!({ "snapshot": u })).is_some();
        assert!(a("http://192.168.1.20:8123/api/camera_proxy/camera.x?token=1") && a("http://10.0.0.2/x"));
        assert!(!a("http://8.8.8.8/x") && !a("http://192.168.1.1@evil.com/x") && !a("http://192.168.1.1.evil.com/") && !a("file:///etc/passwd") && !a("https://192.168.1.1/") && !a("http://127.0.0.1/x"));
        let p = parse(&json!({ "snapshot": "http://10.0.0.2/x?token=1", "label": "Tor\n", "seconds": 5, "alert": true })).unwrap(); assert_eq!((p.label.as_str(), p.secs, p.alert), ("Tor", 10, true));
        assert_eq!((sized("http://a/x?t=1", 640), sized("http://a/x", 480)), ("http://a/x?t=1&width=640&height=360".into(), "http://a/x?width=480&height=270".into()));
    }
}
