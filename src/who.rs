//! Several people at one TV: everybody stays signed in, changing over takes one press. Each account has its own place in films,
//! its own favourites and ratings on the server; kept scenes, the last searches and the chosen languages are kept apart here.
use crate::lang::tr;
use crate::{gfx::*, jellyfin::{s, Client, Item}, log, login::{Field, Stage}, new_device, page::LEFT, dl::Color, motion::mix, settings::{accent, bg, kids}, sync, ui::*, App, Hit, How, Key, Msg};
use serde_json::{json, Value};
use std::{sync::atomic::{AtomicUsize, Ordering::SeqCst}, time::Instant};

/// Goes up with every change of account: answers asked for by the one before are thrown away.
pub static TURN: AtomicUsize = AtomicUsize::new(0);
/// What the app itself remembers for one person only.
const OWN: [&str; 5] = ["scenes", "recent", "audio", "sub", "forced"];
const PER: usize = 6;

/// Somebody who is signed in on this TV. Each has a device number of their own, so that the server keeps the sign-ins apart.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Profile { pub user: String, pub name: String, pub server: String, pub device: String, pub token: String, pub pic: bool }
impl Profile {
    fn read(v: &Value) -> Option<Self> { let p = Profile { user: s(v, "user"), name: s(v, "name"), server: s(v, "server"), device: s(v, "device"), token: s(v, "token"), pic: v["pic"] == true }; (!p.user.is_empty() && !p.token.is_empty() && !p.server.is_empty()).then_some(p) }
    fn write(&self) -> Value { json!({ "user": self.user, "name": self.name, "server": self.server, "device": self.device, "token": self.token, "pic": self.pic }) }
}
/// Everybody in the file with the sign-in. One from before there were profiles holds just one.
pub fn read(v: &Value) -> Vec<Profile> {
    let mut l: Vec<Profile> = v["profiles"].as_array().into_iter().flatten().filter_map(Profile::read).collect();
    if let Some(p) = Profile::read(v) { put(&mut l, p); } l
}
pub fn write(c: &Client, l: &[Profile]) -> Value { json!({ "server": c.server, "device": c.device, "token": c.token, "user": c.user, "profiles": l.iter().map(Profile::write).collect::<Vec<_>>() }) }
/// Adds somebody or refreshes their entry; an empty name means it is not known yet.
fn put(l: &mut Vec<Profile>, mut p: Profile) {
    match l.iter_mut().find(|o| o.user == p.user && o.server == p.server) { Some(o) => { if p.name.is_empty() { (p.name, p.pic) = (o.name.clone(), o.pic); } *o = p; } None => l.push(p) }
}
/// Puts away what the app remembers for one person and brings out what it has for another.
fn swap(prefs: &mut Value, to: &str) {
    let from = prefs["owner"].as_str().unwrap_or("").to_string(); if from == to { return; }
    prefs["owner"] = json!(to); if from.is_empty() { return; }
    let mut away = json!({}); for k in OWN { if let Some(v) = prefs.as_object_mut().and_then(|o| o.remove(k)) { away[k] = v; } }
    if !prefs["of"].is_object() { prefs["of"] = json!({}); } prefs["of"][from] = away;
    if let Some(back) = prefs["of"].as_object_mut().and_then(|o| o.remove(to)) { for (k, v) in back.as_object().into_iter().flatten() { prefs[k] = v.clone(); } }
}

/// A colour for somebody without a picture, always the same one.
fn tint(user: &str) -> Color {
    let (r, g, b) = [(214, 48, 92), (88, 86, 214), (0, 128, 158), (196, 92, 24), (36, 138, 72), (150, 64, 190)][user.bytes().fold(7usize, |h, b| h.wrapping_mul(31).wrapping_add(b as usize)) % 6]; Color { r, g, b, a: 255 }
}
#[derive(Clone)]
enum Face { Mine(Profile), /** On the server, not signed in here; whether a password is needed. */ Other(Item, bool), Add }
pub struct Who { at: usize, list: Vec<Face>, born: Instant }
impl Who {
    fn step(&mut self, k: Key) {
        let n = self.list.len();
        match k { Key::Left => self.at = (self.at + n - 1) % n, Key::Right => self.at = (self.at + 1) % n, Key::Up if self.at >= PER => self.at -= PER, Key::Down if self.at / PER < (n - 1) / PER => self.at = (self.at + PER).min(n - 1), _ => {} }
    }
    /// The server names its people a moment later; the focus stays where it is.
    fn add(&mut self, l: Vec<(Item, bool)>) {
        let known: Vec<String> = self.list.iter().filter_map(|f| match f { Face::Mine(p) => Some(p.user.clone()), Face::Other(i, _) => Some(i.id.clone()), Face::Add => None }).collect();
        let last = self.list.len() - 1; let on_last = self.at == last && last > 0;
        for (i, lock) in l { if !known.contains(&i.id) { let n = self.list.len() - 1; self.list.insert(n, Face::Other(i, lock)); } }
        if on_last { self.at = self.list.len() - 1; }
    }
}

impl App {
    pub fn keep_session(&self) { if !self.client.readonly { crate::save_session(&self.session, &write(&self.client, &self.profiles)); } }
    /// The one signed in now belongs to the list, and what the app remembers for them comes out.
    pub fn who_in(&mut self, name: String, pic: bool) {
        let c = &self.client; put(&mut self.profiles, Profile { user: c.user.clone(), name, server: c.server.clone(), device: c.device.clone(), token: c.token.clone(), pic });
        self.keep_session(); if self.prefs["owner"] != self.client.user.as_str() { let to = self.client.user.clone(); swap(&mut self.prefs, &to); self.picks.clear(); self.save_prefs(); }
    }
    /// Signed out, or the server no longer knows the sign-in.
    pub fn who_out(&mut self) { let (u, a) = (self.client.user.clone(), self.client.server.clone()); self.profiles.retain(|p| p.user != u || p.server != a); }
    /// Everything of the account goes from the screen.
    pub fn leave_account(&mut self) {
        TURN.fetch_add(1, SeqCst);
        if self.player.is_some() { self.mini = None; self.finish(); }
        self.reader.stop.store(true, SeqCst); self.map = None; self.cast = None; self.warm_drop(); sync::stop(); self.linked = false; self.group = None;
        self.signed_in = false; self.client.token.clear(); self.over.clear(); self.tab = 0; self.tab_at = 0; self.on_tabs = false; self.face = false;
        self.context = None; self.menu = None; self.sheet.on = false; self.surprise = None; self.review = None; self.last_played = None; self.next = None; self.me.clear(); self.admin = false; self.news = None; self.added = 0; self.search.clear();
        self.renew(); self.index = crate::find::Index::default(); self.indexed = None;
    }
    /// Between two people the other one is already chosen; when the app opens it is the last one.
    pub fn who_open(&mut self) { self.who_show(); if self.signed_in && self.profiles.len() == 2 { if let Some(w) = &mut self.who { w.at = 1 - w.at; } } }
    pub fn who_show(&mut self) {
        if kids() { return; }
        let mut list: Vec<Face> = self.profiles.iter().cloned().map(Face::Mine).collect(); let at = self.profiles.iter().position(|p| self.signed_in && p.user == self.client.user).unwrap_or(0); list.push(Face::Add);
        self.who = Some(Who { at, list, born: Instant::now() }); self.dirty = true;
        if !self.client.server.is_empty() { let (c, tx) = (self.client.clone(), self.tx.clone()); std::thread::spawn(move || if let Ok(l) = c.profiles() { let _ = tx.send(Msg::People(l)); }); }
    }
    pub fn who_people(&mut self, l: Vec<(Item, bool)>) { if let Some(w) = &mut self.who { w.add(l); } }
    pub fn who_hover(&mut self, n: usize) { if let Some(w) = &mut self.who { w.at = n.min(w.list.len() - 1); } }
    pub fn who_key(&mut self, k: Key) {
        let Some(w) = &mut self.who else { return };
        match k {
            Key::Back => { self.who = None; self.page_at = Instant::now(); if !self.signed_in { self.quit = true; } }
            Key::Ok => { let f = w.list[w.at].clone(); self.who = None; self.page_at = Instant::now(); self.who_go(f); }
            k => w.step(k),
        }
    }
    fn who_go(&mut self, f: Face) {
        match f {
            Face::Mine(p) => {
                if self.signed_in && p.user == self.client.user && p.server == self.client.server { return; }
                log!("another profile"); self.leave_account();
                (self.client.server, self.client.device) = (p.server, p.device); self.signed_in(p.token, p.user);
            }
            f => {
                log!("signing in one more"); self.leave_account(); self.client.device = new_device(); self.sign_in();
                if let Face::Other(i, lock) = f { if lock { self.login.name = i.title; self.login.password.clear(); self.edit(Field::Password); } else { self.password_login(String::new(), i.title, String::new()); } }
                else { self.login.stage = Stage::Main; }
            }
        }
    }

    // ---- drawing
    fn draw_face(&mut self, user: &str, name: &str, pic: bool, d: crate::dl::Rect, a: f32) {
        let n = d.w; let t = pic.then(|| self.picture(&format!("u{user}-{n}"), || format!("/Users/{user}/Images/Primary?maxWidth={}&format=Png", n * 2), How::Card(n, n, n as f32 / 2.0))).flatten();
        match t { Some(t) => self.g.tex(t, d, a), None => { self.g.round(d, n / 2, fade(tint(user), a)); let i = name.chars().take(1).collect::<String>().to_uppercase(); let z = n * 9 / 20; self.g.print(&i, d.x + n / 2, d.y + n / 2 - z * 3 / 5, z, true, fade(WHITE, a), 1); } }
    }
    /// Whose library this is, at the end of the bar. Opens the choice.
    pub fn draw_me(&mut self, y: i32) {
        if y < -80 { return; }
        let here = self.on_tabs && self.face && !self.mini_focus(); let l = self.lift((1, 9, 0), here); let d = box_at(W - LEFT - 60, y + 4, 60, 60);
        let (u, name) = (self.client.user.clone(), self.me.clone()); let pic = self.profiles.iter().any(|p| p.user == u && p.pic);
        self.g.zoom(d, 1.0 + 0.12 * l); if l > 0.0 { self.g.shadow(d, 0.5 * l); self.g.round(grow(d, 1.0 + 0.13 * l), 34, fade(accent(), l)); }
        self.draw_face(&u, if name.is_empty() { "·" } else { &name }, pic, d, mix(0.85, 1.0, l)); self.g.zoom(d, 1.0);
        self.hits.push((box_at(d.x - 14, d.y - 14, 88, 88), Hit::Me));
    }
    pub fn draw_who(&mut self) {
        let Some(w) = self.who.take() else { return };
        let t = since(w.born, 0.35); if t < 1.0 { self.moving = true; }
        self.hits.clear(); self.g.rect(0, 0, W, H, bg()); let up = ((1.0 - t) * 40.0) as i32; let c = fade(WHITE, t);
        let lines = w.list.len().div_ceil(PER) as i32; let (size, gap, high) = if lines > 1 { (180, 86, 300) } else { (220, 90, 340) };
        let top = (H - lines * high) / 2 + 40; self.g.print(tr("Wer schaut?"), W / 2, top - 150 + up, 60, true, c, 1);
        for (r, line) in w.list.chunks(PER).enumerate() {
            let x0 = (W - (line.len() as i32 * (size + gap) - gap)) / 2;
            for (k, f) in line.iter().enumerate() {
                let n = r * PER + k; let l = self.lift((14, 0, n), n == w.at); let d = box_at(x0 + k as i32 * (size + gap), top + r as i32 * high + up, size, size);
                self.g.zoom(d, 1.0 + 0.1 * l); if l > 0.0 { self.g.shadow(d, 0.6 * l); self.g.round(grow(d, 1.0 + 0.05 * l), size, fade(accent(), l * t)); }
                let (name, sub) = match f {
                    Face::Mine(p) => { let here = p.server == self.client.server; self.draw_face(&p.user, &p.name, p.pic && here, d, t); (p.name.clone(), if here { String::new() } else { p.server.trim_start_matches("http://").to_string() }) }
                    Face::Other(i, lock) => { self.draw_face(&i.id, &i.title, i.still, d, t * mix(0.4, 0.8, l)); if *lock { let (x, y) = (d.x + size * 17 / 20, d.y + size * 17 / 20); self.g.round(box_at(x - 24, y - 24, 48, 48), 24, Color { r: 30, g: 30, b: 35, a: (255.0 * t) as u8 }); self.g.icon(Icon::Lock, x, y, 24, c); } (i.title.clone(), tr("Noch nicht angemeldet").into()) }
                    Face::Add => { self.g.round(d, size / 2, Color { r: 46, g: 46, b: 52, a: (255.0 * t) as u8 }); self.g.icon(Icon::Plus, d.x + size / 2, d.y + size / 2, size * 2 / 5, c); (tr("Anderes Konto").into(), String::new()) }
                };
                self.g.zoom(d, 1.0);
                let name = if name.is_empty() { tr("Profil").to_string() } else { name }; let name = self.g.cut(&name, 30, true, size + gap - 16); let y = d.y + size + 28;
                self.g.print(&name, d.x + size / 2, y, 30, true, fade(WHITE, t * mix(0.7, 1.0, l)), 1); let sub = self.g.cut(&sub, 21, false, size + gap - 12); self.g.print(&sub, d.x + size / 2, y + 42, 21, false, fade(DIM, t), 1);
                self.hits.push((d, Hit::Face(n)));
            }
        }
        self.g.print(tr("Abmelden nimmt ein Profil hier heraus: Einstellungen, Server und App"), W / 2, 980, 24, false, fade(DIM, t), 1);
        self.who = Some(w);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn p(u: &str, n: &str) -> Profile { Profile { user: u.into(), name: n.into(), server: "http://h".into(), device: format!("d{u}"), token: format!("t{u}"), pic: false } }
    #[test] fn old_file_becomes_a_profile() {
        let l = read(&json!({ "server": "http://h", "device": "da", "token": "ta", "user": "a" })); assert_eq!(l, [p("a", "")]);
        let mut c = Client::new("http://h", "da"); (c.token, c.user) = ("ta".into(), "a".into());
        let v = write(&c, &[p("a", "Ann"), p("b", "Ben")]); assert_eq!((v["token"].as_str(), v["user"].as_str()), (Some("ta"), Some("a"))); assert_eq!(read(&v), [p("a", "Ann"), p("b", "Ben")]);
        // Nobody signed in at the moment: the others stay.
        c.token.clear(); assert_eq!(read(&write(&c, &[p("b", "Ben")])), [p("b", "Ben")]); assert!(read(&Value::Null).is_empty());
    }
    #[test] fn everybody_keeps_their_own() {
        let mut v = json!({ "scenes": [1], "audio": "ger", "pin": 7 });
        swap(&mut v, "a"); assert_eq!((v["scenes"].clone(), v["owner"].as_str()), (json!([1]), Some("a")));
        swap(&mut v, "b"); assert!(v["scenes"].is_null() && v["audio"].is_null() && v["pin"] == 7); v["scenes"] = json!([2]);
        swap(&mut v, "a"); assert_eq!((v["scenes"].clone(), v["audio"].as_str()), (json!([1]), Some("ger"))); swap(&mut v, "a");
        swap(&mut v, "b"); assert_eq!(v["scenes"], json!([2])); assert!(v["audio"].is_null());
    }
    #[test] fn choosing() {
        let mut w = Who { at: 1, list: vec![Face::Mine(p("a", "Ann")), Face::Add], born: Instant::now() };
        let i = |u: &str| (Item { id: u.into(), ..Item::default() }, true); w.add(vec![i("a"), i("b"), i("c")]);
        assert_eq!((w.list.len(), w.at), (4, 3)); w.step(Key::Right); assert_eq!(w.at, 0); w.step(Key::Left); assert_eq!(w.at, 3); w.step(Key::Down); assert_eq!(w.at, 3);
        for n in 0..5 { w.add(vec![i(&format!("x{n}"))]); } w.at = 1; w.step(Key::Down); assert_eq!(w.at, 7); w.step(Key::Up); assert_eq!(w.at, 1);
    }
}
