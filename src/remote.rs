//! Being told what to do: by the phone page once it is linked, and by other Jellyfin apps ("play on this TV").
use crate::lang::tr;
use crate::{gfx::*, jellyfin::*, log, luna, page::{continue_at, LEFT}, phone::{self, Cmd}, settings::{self, on, K}, ui::*, App, Hit, Key, Msg, What};
use serde_json::{json, Value};
use std::{thread, time::Instant};

pub const VOLUME: usize = 12;
const NAMES: [&str; 13] = ["MoveUp", "MoveDown", "MoveLeft", "MoveRight", "Select", "Back", "VolumeUp", "VolumeDown", "ToggleMute", "SetAudioStreamIndex", "SetSubtitleStreamIndex", "DisplayMessage", "PlayState"];

/// The title to start: a film itself, of a series the episode it goes on with.
fn playable(c: &Client, id: &str, over: bool) -> Result<Item, String> {
    let mut i = c.details(id)?;
    if i.kind == Kind::Series { let rows = c.series(id)?; let (r, n) = continue_at(&rows).ok_or(tr("Diese Serie hat noch keine Folgen"))?; i = c.details(&rows[r].items[n].id)?; }
    if i.source.is_empty() { return Err("Keine Videodatei gefunden".into()); }
    if over { i.resume_ms = 0; } Ok(i)
}
fn short(i: &Item) -> Value {
    let y = i.badges.get(..4).filter(|y| y.bytes().all(|b| b.is_ascii_digit())).unwrap_or("");
    json!({ "id": i.id, "t": i.title, "s": i.sub, "k": match i.kind { Kind::Series => "s", Kind::Episode => "e", Kind::Collection => "c", _ => "m" }, "y": y, "m": i.runtime_ms / 60_000, "g": crate::lang::genres(&i.genres), "o": i.overview.chars().take(420).collect::<String>(),
        "p": i.poster_of, "seen": i.played, "at": if i.runtime_ms > 0 { i.resume_ms * 100 / i.runtime_ms } else { 0 } })
}
impl App {
    pub fn linked_phone(&self) -> bool { self.prefs["phone"].as_str().is_some_and(|k| k.len() >= 16) }
    /// Shows the code. The first time the page gets a key of its own that stays.
    pub fn phone_link(&mut self) {
        if !self.linked_phone() { self.prefs["phone"] = json!(crate::new_device()[4..28].to_string()); self.save_prefs(); log!("phone linked"); }
        self.phone_key(); self.pairing = Some(Instant::now()); self.phone_library();
    }
    pub fn phone_unlink(&mut self) {
        if !self.linked_phone() { return self.say(tr("Es ist kein Handy verbunden")); }
        if let Some(o) = self.prefs.as_object_mut() { o.remove("phone"); } self.save_prefs(); log!("phone unlinked");
        self.phone_key(); self.say(tr("Getrennt. Der alte Code öffnet nichts mehr"));
    }
    fn phone_key(&mut self) {
        let k = self.prefs["phone"].as_str().map_or_else(|| crate::new_device()[4..14].to_string(), String::from);
        match &mut self.phone { Some(p) => p.set_key(k), None => self.key = k }
        if let Some(t) = self.qr.take() { self.g.free(t); } self.dirty = true;
    }
    /// Titles for the phone: everything, or in the children's mode what they may see.
    pub fn phone_library(&self) {
        let Some(p) = self.phone.as_ref().filter(|_| self.linked_phone() && self.signed_in) else { return };
        let home = &self.tabs[0].rows; let real = |i: &&Item| matches!(i.kind, Kind::Movie | Kind::Series | Kind::Episode);
        let (all, rows): (Vec<Value>, Vec<Value>) = if settings::kids() {
            let mut seen = vec![]; (home.iter().flat_map(|r| &r.items).filter(real).filter(|i| { let new = !seen.contains(&i.id); if new { seen.push(i.id.clone()); } new }).map(short).collect(), vec![])
        } else { (self.index.items.iter().filter(real).map(short).collect(), home.iter().filter(|r| r.items.iter().any(|i| real(&i))).map(|r| json!({ "t": r.title, "l": r.items.iter().filter(real).map(short).collect::<Vec<_>>() })).collect()) };
        p.library(json!({ "server": self.client.server, "rows": rows, "all": all }).to_string());
    }
    /// What the linked page shows of the running film.
    pub fn phone_now(&self) -> Value {
        let Some(p) = &self.player else { return Value::Null };
        let names = |w| { let (n, l) = self.choices_of(&p.item, w); json!({ "on": n, "l": l }) }; let kids = settings::kids();
        json!({ "id": p.item.id, "t": p.item.title, "s": p.item.sub, "p": p.item.poster_of, "pos": p.shown_pos(), "dur": p.dur, "paused": p.paused, "busy": p.busy(), "next": self.next.is_some(),
            "skip": self.in_intro(), "audio": if kids { Value::Null } else { names(What::Audio) }, "subs": if kids { Value::Null } else { let (n, mut l) = self.choices_of(&p.item, What::Subs); l.truncate(p.item.subs.len() + 1); json!({ "on": n, "l": l }) } })
    }
    /// Starts a title for somebody else's finger; in the children's mode only what children may see.
    fn play_id(&mut self, id: String, over: bool, at: Option<i64>) {
        if phone::title_id(&format!("/open/{id}")).is_none() { return; }
        if !self.signed_in { return; }
        if !self.kids_may(&id) { return self.tell(tr("Im Kindermodus nicht freigegeben")); }
        self.tell(tr("Wird gestartet …")); let (c, tx) = (self.client.clone(), self.tx.clone());
        thread::spawn(move || { let _ = tx.send(match playable(&c, &id, over) { Ok(mut i) => { if let Some(a) = at { i.resume_ms = a; } Msg::Begin(Box::new(i)) } Err(e) => Msg::Say(e) }); });
    }
    pub fn begin_film(&mut self, i: Item) {
        self.note_at = None; self.notice.clear(); self.hint = None;
        if self.kids_done(&i.id) { return self.tell(tr("Für heute ist Schluss. Morgen geht es weiter!")); }
        if self.group.is_some() { return self.group_queue(&i.id, i.resume_ms); }
        if self.player.is_some() { self.finish(); } self.mini = None;
        self.who = None; self.surprise = None; self.review = None; self.map = None; self.form = None; self.pairing = None; self.context = None; self.sheet.on = false; self.pin = None;
        self.play(i, None, None);
    }
    fn volume(&mut self, by: i32) {
        match by { 0 => luna::ask("luna://com.webos.service.audio/master/getVolume", &json!({}), VOLUME, false), n => luna::ask(&format!("luna://com.webos.service.audio/master/volume{}", if n > 0 { "Up" } else { "Down" }), &json!({}), VOLUME + 1, false) }
    }
    /// Turns the sound off, or on again.
    pub fn muted(&mut self, v: &Value) { let m = v["volumeStatus"]["muteStatus"] == true; luna::ask("luna://com.webos.audio/setMuted", &json!({ "muted": !m }), VOLUME + 1, false); }
    pub fn on_phone(&mut self, c: Cmd) {
        self.dirty = true;
        match c {
            Cmd::Press(k) => { self.pointer = false; self.on_key(k); }
            Cmd::Play { id, over } => self.play_id(id, over, None),
            Cmd::Seek(to) => if let Some(p) = &mut self.player { p.go(to); self.osd = Instant::now(); },
            Cmd::Track(audio, n) => self.track(audio, n),
            Cmd::Skip => self.skip_intro(), Cmd::Next => if self.player.is_some() { self.play_next() },
            Cmd::Volume(n) => self.volume(n), Cmd::Keep => self.keep_scene(),
            Cmd::Quote(t) => if !settings::kids() { self.quote_asked(t) }, Cmd::Scene(id) => if !settings::kids() { if let Some(i) = self.found.1.iter().find(|i| i.id == id).cloned() { self.play_scene(&i); } },
            _ => {}
        }
    }
    fn track(&mut self, audio: bool, n: usize) {
        let what = if audio { What::Audio } else { What::Subs }; if settings::kids() { return; }
        let Some(p) = &self.player else { return }; if n >= if audio { p.item.audio.len() } else { p.item.subs.len() + 1 } { return; }
        // Meant for the film, also while it runs in the corner.
        let small = self.mini.take(); self.menu = Some(crate::Menu { what, at: n }); self.pick_row(n); self.mini = small;
    }
    /// Lets other apps see that this one can be controlled.
    pub fn announce(&self) {
        let ok = on(K::Remote); let c = self.client.clone();
        thread::spawn(move || if let Err(e) = c.post("/Sessions/Capabilities/Full", &json!({ "PlayableMediaTypes": if ok { vec!["Video"] } else { vec![] }, "SupportedCommands": if ok { NAMES.to_vec() } else { vec![] }, "SupportsMediaControl": ok, "SupportsPersistentIdentifier": true })) { log!("capabilities: {e}"); });
    }
    /// A message from the server on behalf of another device.
    pub fn on_remote(&mut self, v: &Value) {
        let d = &v["Data"]; let kind = v["MessageType"].as_str().unwrap_or("");
        if kind.starts_with("SyncPlay") { return self.on_group(v); }
        if !on(K::Remote) { return; }
        self.dirty = true;
        match kind {
            "Play" => { let l: Vec<&str> = d["ItemIds"].as_array().into_iter().flatten().filter_map(|x| x.as_str()).collect(); let n = d["StartIndex"].as_u64().unwrap_or(0) as usize; log!("another device starts a title");
                if d["PlayCommand"].as_str().is_none_or(|c| c == "PlayNow") { if let Some(id) = l.get(n).or(l.first()) { self.play_id(id.replace('-', ""), d["StartPositionTicks"].as_i64().is_none(), d["StartPositionTicks"].as_i64().map(|t| t / 10_000)); } } }
            "Playstate" => { if self.player.is_none() { return; } match d["Command"].as_str().unwrap_or("") {
                "Stop" => self.stop(), "Pause" => self.pause(true), "Unpause" => self.pause(false), "PlayPause" => { let p = self.player.as_ref().is_some_and(|p| p.paused); self.pause(!p); }
                "Seek" => self.on_phone(Cmd::Seek(d["SeekPositionTicks"].as_i64().unwrap_or(0) / 10_000)), "NextTrack" => self.play_next(), "Rewind" => self.on_key(Key::Rewind), "FastForward" => self.on_key(Key::Forward), c => log!("not understood: {c}") } }
            "GeneralCommand" => { let a = &d["Arguments"]; let number = |k: &str| a[k].as_i64().or(a[k].as_str().and_then(|t| t.parse().ok())); match d["Name"].as_str().unwrap_or("") {
                "MoveUp" => self.on_key(Key::Up), "MoveDown" => self.on_key(Key::Down), "MoveLeft" => self.on_key(Key::Left), "MoveRight" => self.on_key(Key::Right), "Select" => self.on_key(Key::Ok), "Back" => self.on_key(Key::Back),
                "VolumeUp" => self.volume(1), "VolumeDown" => self.volume(-1), "ToggleMute" => self.volume(0),
                "SetAudioStreamIndex" => if let Some(n) = self.player.as_ref().and_then(|p| p.item.audio.iter().position(|x| Some(x.0) == number("Index"))) { self.track(true, n); },
                "SetSubtitleStreamIndex" => { let n = self.player.as_ref().and_then(|p| p.item.subs.iter().position(|x| Some(x.index) == number("Index"))).map_or(0, |n| n + 1); self.track(false, n); }
                "DisplayMessage" => { let t: String = a["Text"].as_str().unwrap_or("").chars().filter(|c| !c.is_control()).take(90).collect(); if !t.is_empty() { self.tell(&t); } }
                c => log!("not understood: {c}") } }
            _ => {}
        }
    }
    pub fn draw_pairing(&mut self) {
        let Some(at) = self.pairing else { return };
        let t = since(at, 0.3); if t < 1.0 { self.moving = true; }
        self.hits.clear(); self.g.rect(0, 0, W, H, settings::bg()); let c = fade(WHITE, t);
        self.g.print(tr("Handy als Fernbedienung"), LEFT, 250, 60, true, c, 0);
        for (n, l) in [tr("1.  Handy ins gleiche WLAN bringen"), tr("2.  Kamera auf den Code richten und den Link öffnen"), tr("3.  Die Seite zum Startbildschirm hinzufügen")].iter().enumerate() { self.g.print(l, LEFT, 370 + n as i32 * 58, 32, false, c, 0); }
        self.g.paragraph(tr("Dort suchst du in Ruhe aus und startest am Fernseher. Wer den Code hat, kann mitsteuern. „Handy trennen“ in den Einstellungen macht ihn ungültig."), LEFT, 580, 27, 900, 200, fade(DIM, t));
        self.draw_qr(1180, 220, 560);
        self.g.print(tr("Eine Taste schließt diese Seite"), W / 2, 960, 24, false, DIM, 1); self.hits.push((box_at(0, 0, W, H), Hit::Shut));
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn brief() {
        let v = short(&Item { id: "a".into(), title: "T".into(), badges: "1999   ·   x".into(), runtime_ms: 100 * 60_000, resume_ms: 25 * 60_000, poster_of: "a".into(), kind: Kind::Series, ..Item::default() });
        assert_eq!((v["y"].as_str(), v["k"].as_str(), v["at"].as_i64(), v["m"].as_i64()), (Some("1999"), Some("s"), Some(25), Some(100)));
        assert_eq!(short(&Item { badges: "4K".into(), ..Item::default() })["y"], "");
    }
}
