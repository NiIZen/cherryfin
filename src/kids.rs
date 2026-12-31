//! Children's mode: only titles up to an age limit, simple pages, and a PIN to get out. It survives a restart of the app.
use crate::lang::tr;
use crate::{gfx::*, jellyfin::*, log, motion::{ramp, Spring}, page::{Page, LEFT}, settings::{self, accent, get, ink, K}, ui::*, App, Hit, Key};
use serde_json::{json, Value};
use std::time::{Duration, Instant};

/// Age from a rating like "FSK-12", "DE-6", "TV-PG" or "16"; none if it says nothing clear.
pub fn age(t: &str) -> Option<i32> {
    let t = t.trim().to_uppercase();
    Some(match t.as_str() {
        "" => return None,
        "G" | "U" | "TV-Y" | "TV-G" | "ALL" | "AL" | "0+" => 0, "TV-Y7" | "TV-Y7-FV" => 6,
        // Parents should have a look at these first.
        "PG" | "TV-PG" => 10, "PG-13" | "12A" => 12, "TV-14" => 14, "R" | "NC-17" | "TV-MA" | "X" => 18,
        // Anything else needs a number at its end: FSK-12, DE-6, 16, 12+.
        t => { let d: String = t.trim_end_matches(['+', 'A']).chars().rev().take_while(|c| c.is_ascii_digit()).collect::<Vec<_>>().into_iter().rev().collect(); d.parse().ok().filter(|n| *n <= 21)? }
    })
}
/// Whether a film or series fits; titles without a rating only if the settings say so.
pub fn fits(i: &Item) -> bool { i.age.map_or(settings::on(K::KidsOpen), |a| a <= get(K::KidsAge)) }

/// A PIN as stored: keeps it from being read by accident. Four digits stay guessable for anyone with access to the file.
fn seal(pin: &str, salt: &str) -> String {
    let mut x = 0x9e37_79b9_7f4a_7c15u64;
    for n in 0..20_000u32 { for b in salt.bytes().chain(pin.bytes()) { x = (x ^ b as u64 ^ n as u64).wrapping_mul(0xbf58_476d_1ce4_e5b9); x ^= x >> 29; } }
    format!("{x:016x}")
}
#[derive(Clone, PartialEq, Debug)]
pub enum Why { Leave, New, Again(String) }
/// The number pad on screen.
pub struct Pin { pub why: Why, pub typed: String, pub at: usize, pub note: String, shake: Spring, pub born: Instant }
pub const PAD: [&str; 12] = ["1", "2", "3", "4", "5", "6", "7", "8", "9", "<", "0", "x"];
#[derive(PartialEq, Debug)]
pub enum Pressed { Nothing, Moved, Full, Close }
impl Pin {
    pub fn new(why: Why, note: &str) -> Self { Pin { why, typed: String::new(), at: 4, note: note.into(), shake: Spring::default(), born: Instant::now() } }
    pub fn digit(&mut self, c: char) -> Pressed { if self.typed.len() < 4 { self.typed.push(c); self.note.clear(); } if self.typed.len() == 4 { Pressed::Full } else { Pressed::Moved } }
    pub fn step(&mut self, k: Key) -> Pressed {
        let (row, col) = (self.at / 3, self.at % 3);
        match k {
            Key::Up if row > 0 => self.at -= 3, Key::Down if row < 3 => self.at += 3, Key::Left if col > 0 => self.at -= 1, Key::Right if col < 2 => self.at += 1,
            Key::Back => { if self.typed.pop().is_none() { return Pressed::Close; } }
            Key::Ok => return match PAD[self.at] { "x" => Pressed::Close, "<" => { self.typed.pop(); Pressed::Moved } d => { let c = d.chars().next().unwrap_or('0'); self.digit(c) } },
            _ => return Pressed::Nothing,
        }
        Pressed::Moved
    }
}

impl App {
    /// Titles watched today, for the daily limit.
    fn kids_today(&self) -> Vec<String> { if self.prefs["kidsday"]["day"] == json!(today()) { self.prefs["kidsday"]["ids"].as_array().into_iter().flatten().filter_map(|v| v.as_str().map(String::from)).collect() } else { vec![] } }
    /// Enough for today; a title already started may be watched to its end.
    pub fn kids_done(&self, id: &str) -> bool {
        let most = get(K::KidsStop) as usize; if !settings::kids() || most == 0 { return false; }
        let l = self.kids_today(); l.len() >= most && !l.iter().any(|x| x == id)
    }
    pub fn kids_count(&mut self, id: &str) {
        if !settings::kids() { return; }
        let mut l = self.kids_today(); if l.iter().any(|x| x == id) { return; }
        l.push(id.into()); self.prefs["kidsday"] = json!({ "day": today(), "ids": l }); self.save_prefs();
    }
    /// Whether a title asked for from outside may be shown.
    pub fn kids_may(&self, id: &str) -> bool { !settings::kids() || self.tabs.first().is_some_and(|p| p.rows.iter().flat_map(|r| &r.items).any(|i| i.id == id)) }
    pub fn kids_start(&mut self) { if self.prefs["pin"].is_object() { self.kids_switch(true); } else { self.pin = Some(Pin::new(Why::New, tr("Damit kommst nur du wieder heraus"))); } }
    pub fn kids_switch(&mut self, on: bool) {
        log!("children's mode: {on}");
        if on && self.mini.is_some() { self.stop(); }
        settings::set_kids(on); self.prefs["kids"] = json!(on); self.save_prefs();
        self.pin = None; self.over.clear(); self.context = None; self.sheet.on = false; self.menu = None; self.panel = Default::default(); self.on_tabs = false;
        self.drop_pictures(); self.renew(); self.tab = 0; self.tab_at = 0; self.page_at = Instant::now(); self.focus_at = Instant::now(); self.show_tab();
    }
    pub fn pin_key(&mut self, k: Key) { let Some(p) = &mut self.pin else { return }; let r = p.step(k); self.pin_did(r); }
    pub fn pin_digit(&mut self, c: char) { let Some(p) = &mut self.pin else { return }; let r = p.digit(c); self.pin_did(r); }
    fn pin_did(&mut self, r: Pressed) {
        self.dirty = true;
        match r { Pressed::Close => { self.pin = None; return; } Pressed::Full => {} _ => return }
        let Some(p) = &mut self.pin else { return };
        let typed = std::mem::take(&mut p.typed);
        if self.pin_wait.is_some_and(|t| t > Instant::now()) { p.note = tr("Zu viele Versuche, bitte kurz warten").into(); p.shake = Spring::at(1.0); return; }
        match p.why.clone() {
            Why::New => { *p = Pin::new(Why::Again(typed), tr("Zur Sicherheit noch einmal")); }
            Why::Again(first) if first == typed => {
                let salt = crate::new_device(); self.prefs["pin"] = json!({ "salt": salt, "seal": seal(&typed, &salt) }); self.save_prefs(); self.pin = None;
                if self.pin_then { self.pin_then = false; self.kids_switch(true); } else { self.say(tr("PIN gespeichert")); }
            }
            Why::Again(_) => { *p = Pin::new(Why::New, tr("Das war nicht zweimal dieselbe PIN")); p.shake = Spring::at(1.0); }
            Why::Leave => {
                let ok = |v: &Value| v["seal"].as_str().is_some_and(|s| s == seal(&typed, v["salt"].as_str().unwrap_or("")));
                if ok(&self.prefs["pin"]) { self.pin_wrong = 0; if self.pin_then { self.pin_then = false; self.pin = Some(Pin::new(Why::New, "")); } else { self.kids_switch(false); } return; }
                self.pin_wrong += 1; p.note = tr("Falsche PIN").into(); p.shake = Spring::at(1.0);
                if self.pin_wrong >= 5 { self.pin_wrong = 0; self.pin_wait = Some(Instant::now() + Duration::from_secs(60)); p.note = tr("Zu viele Versuche, bitte eine Minute warten").into(); }
            }
        }
    }
    /// The lock in the corner of the children's start page.
    pub fn draw_lock(&mut self) {
        let y = 44 - self.tabs.first().map_or(0, |p| p.y as i32); if y < -80 { return; }
        let l = self.lift((3, 9, 0), self.on_tabs); let d = box_at(W - LEFT - 68, y, 68, 68);
        self.g.zoom(d, 1.0 + 0.1 * l); if l > 0.0 { self.g.shadow(d, 0.5 * l); }
        self.g.lit_pane(d, 34, lit(l), l, 1.0); self.g.icon(Icon::Lock, d.x + 34, d.y + 34, 32, ink_on(l)); self.g.zoom(d, 1.0);
        if l > 0.0 { self.g.print(tr("Für Erwachsene"), d.x - 20, y + 18, 26, true, fade(WHITE, 0.85 * l), 2); }
        self.hits.push((d, Hit::Lock));
    }
    pub fn draw_pin(&mut self) {
        let dt = self.dt;
        let Some(p) = &mut self.pin else { return };
        if p.shake.go(0.0, dt, 26.0, 0.25) { self.moving = true; }
        let (typed, at, note, why, shake, born) = (p.typed.len(), p.at, p.note.clone(), p.why.clone(), p.shake.x, p.born);
        let e = since(born, 0.25); if e < 1.0 { self.moving = true; }
        self.hits.clear(); self.g.rect(0, 0, W, H, fade(settings::bg(), 0.96 * e));
        let (cx, y) = (W / 2, 150 + ((1.0 - e) * 40.0) as i32);
        self.g.icon(Icon::Lock, cx, y, 54, fade(WHITE, e));
        let title = match why { Why::Leave => tr("PIN eingeben"), Why::New => tr("Neue PIN festlegen"), Why::Again(_) => tr("PIN wiederholen") };
        self.g.print(title, cx, y + 50, 46, true, fade(WHITE, e), 1); self.g.print(&note, cx, y + 118, 27, false, fade(DIM, e), 1);
        for n in 0..4 { let d = box_at(cx - 114 + n as i32 * 60 + (shake * 40.0) as i32, y + 182, 28, 28); self.g.round(d, 14, fade(if n < typed { accent() } else { glass(60) }, e)); }
        for (n, t) in PAD.iter().enumerate() {
            let d = box_at(cx - 210 + (n as i32 % 3) * 146, y + 256 + (n as i32 / 3) * 130, 128, 112);
            let l = self.lift((12, 0, n), n == at); let k = ramp(l, 0.0, 1.0);
            self.g.zoom(d, 1.0 + 0.06 * l); self.g.lit_pane(d, 30, lit(l), l, e);
            let c = fade(if k > 0.5 { ink() } else { WHITE }, e);
            match *t { "<" => self.g.icon(Icon::Left, d.x + 64, d.y + 56, 34, c), "x" => { self.g.print(tr("Zurück"), d.x + 64, d.y + 38, 27, true, c, 1); } t => { self.g.print(t, d.x + 64, d.y + 27, 46, true, c, 1); } }
            self.g.zoom(d, 1.0); self.hits.push((d, Hit::Pad(n)));
        }
    }
}
/// The children's start page from all titles, started ones and next episodes.
pub fn rows(all: Vec<Item>, going: Vec<Item>) -> Vec<Row> {
    let ok: Vec<Item> = all.into_iter().filter(fits).collect();
    let known = |i: &Item| { let id = if i.series.is_empty() { &i.id } else { &i.series }; ok.iter().any(|x| &x.id == id) };
    let mut now: Vec<Item> = vec![]; for i in going { if known(&i) && !now.iter().any(|x| x.id == i.id || (!i.series.is_empty() && x.series == i.series)) { now.push(i); } }
    let mut out = vec![]; let mut add = |title: &str, items: Vec<Item>, shape, direct| if !items.is_empty() { out.push(Row { title: title.into(), items, shape, direct, grid: false }); };
    add(tr("Weiterschauen"), now, Shape::Wide, true);
    add(tr("Lieblinge"), ok.iter().filter(|i| i.favorite).cloned().collect(), Shape::Poster, false);
    add(tr("Serien"), ok.iter().filter(|i| i.kind == Kind::Series).cloned().collect(), Shape::Poster, false);
    let mut films = grid(ok.into_iter().filter(|i| i.kind == Kind::Movie).collect(), Shape::Poster); if let Some(f) = films.first_mut() { f.title = tr("Filme").into(); }
    out.extend(films); out
}
pub fn page() -> Page { Page::new(View::Kids, tr("Kinderkino")) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn ages() {
        for (t, a) in [("FSK-12", Some(12)), ("DE-6", Some(6)), ("FSK 0", Some(0)), ("16", Some(16)), ("TV-PG", Some(10)), ("G", Some(0)), ("12A", Some(12)), ("R", Some(18)), ("NR", None), ("", None), ("Unrated", None)] { assert_eq!(age(t), a, "{t}"); }
    }
    #[test] fn only_what_fits() {
        let i = |id: &str, kind, age, series: &str| Item { id: id.into(), kind, age, series: series.into(), ..Item::default() };
        let r = rows(vec![i("a", Kind::Movie, Some(6), ""), i("b", Kind::Movie, Some(16), ""), i("c", Kind::Movie, None, ""), i("s", Kind::Series, Some(0), ""), i("t", Kind::Series, Some(12), "")],
            vec![i("b", Kind::Movie, Some(16), ""), i("e1", Kind::Episode, None, "s"), i("e2", Kind::Episode, None, "s"), i("f", Kind::Episode, Some(0), "t")]);
        assert_eq!(r.iter().map(|r| (r.title.as_str(), r.items.iter().map(|i| i.id.as_str()).collect::<Vec<_>>())).collect::<Vec<_>>(), [("Weiterschauen", vec!["e1"]), ("Serien", vec!["s"]), ("Filme", vec!["a"])]);
    }
    #[test] fn pin_pad() {
        let mut p = Pin::new(Why::Leave, ""); assert_eq!((p.step(Key::Ok), p.typed.as_str()), (Pressed::Moved, "5"));
        p.step(Key::Down); p.step(Key::Down); p.step(Key::Ok); p.digit('7'); assert_eq!((p.digit('1'), p.typed.as_str()), (Pressed::Full, "5071"));
        for _ in 0..4 { assert_eq!(p.step(Key::Back), Pressed::Moved); } assert_eq!(p.step(Key::Back), Pressed::Close);
        assert!(seal("1234", "a") == seal("1234", "a") && seal("1234", "a") != seal("1235", "a") && seal("1234", "a") != seal("1234", "b"));
    }
}
