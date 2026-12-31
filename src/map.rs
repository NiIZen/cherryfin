//! The film map: from a film to its people, from a person to the films, and on. Only what the library holds.
use crate::lang::{tf, tr};
use crate::{dl::*, gfx::*, jellyfin::*, log, motion::{mix, ramp}, page::Act, settings::bg, ui::{box_at, fade, since}, App, Hit, How, Key, Msg, LEFT};
use serde_json::{json, Value};
use std::{collections::HashMap, path::Path, sync::{atomic::{AtomicUsize, Ordering::Relaxed}, Arc, Mutex}, time::Instant};

/// Who plays in what. Films keep their people, people know their films by number.
#[derive(Default)]
pub struct Cast { pub films: Vec<Item>, people: HashMap<String, (Item, Vec<usize>)> }
impl Cast {
    pub fn new(films: Vec<Item>) -> Self {
        let mut people: HashMap<String, (Item, Vec<usize>)> = HashMap::new();
        for (n, f) in films.iter().enumerate() { for p in f.people.iter().filter(|p| ![tr("Drehbuch"), tr("Produktion")].contains(&p.sub.as_str())) { let e = people.entry(p.id.clone()).or_insert_with(|| (p.clone(), vec![])); if e.1.last() != Some(&n) { e.1.push(n); } e.0.still |= p.still; } }
        Cast { films, people }
    }
    fn count(&self, id: &str) -> usize { self.people.get(id).map_or(0, |p| p.1.len()) }
    /// What lies around a film or a person. People who lead on come first.
    pub fn around(&self, i: &Item) -> Vec<Item> {
        if i.kind == Kind::Person {
            let mut l: Vec<&Item> = self.people.get(&i.id).into_iter().flat_map(|p| &p.1).map(|n| &self.films[*n]).collect(); l.sort_by(|a, b| b.crowd.unwrap_or(0.0).total_cmp(&a.crowd.unwrap_or(0.0)));
            return l.into_iter().map(|f| Item { sub: f.people.iter().find(|p| p.id == i.id).map(|p| p.sub.clone()).unwrap_or_default(), ..f.clone() }).collect();
        }
        let Some(f) = self.films.iter().find(|f| f.id == i.id) else { return vec![] }; let mut seen: Vec<&str> = vec![];
        let mut l: Vec<(usize, Item)> = f.people.iter().filter(|p| ![tr("Drehbuch"), tr("Produktion")].contains(&p.sub.as_str())).filter(|p| { let new = !seen.contains(&p.id.as_str()); seen.push(&p.id); new }).map(|p| { let n = self.count(&p.id).saturating_sub(1); (n, Item { tag: match n { 0 => String::new(), 1 => tr("1 weiterer Titel").into(), n => tf("{} weitere Titel", &[&n]) }, ..p.clone() }) }).collect();
        if l.iter().filter(|x| x.0 > 0).count() >= 4 { l.retain(|x| x.0 > 0); } l.sort_by_key(|x| std::cmp::Reverse(x.0.min(1))); l.into_iter().map(|x| x.1).collect()
    }
}
/// Who is worth a place: who directed it and the first ones of the cast.
fn leading(v: &Value) -> Vec<Item> {
    let l = || v["People"].as_array().into_iter().flatten(); let of = |t: &'static str| l().filter(move |p| p["Type"] == t);
    of("Actor").take(4).chain(of("Director").take(2)).chain(of("Actor").skip(4).take(12)).map(person).collect()
}
/// The library with its people. Asking takes the server a while, so what is known stays on the TV and only new titles are asked for.
fn load(c: &Client, mut films: Vec<Item>, at: &Path) -> Cast {
    let t = Instant::now(); films.retain(|i| matches!(i.kind, Kind::Movie | Kind::Series)); let mut known = match crate::read_json(at) { Value::Object(o) => o, _ => Default::default() };
    let ids: Vec<String> = films.iter().filter(|i| !known.contains_key(&i.id)).map(|i| i.id.clone()).collect(); let parts: Vec<&[String]> = ids.chunks(30).collect(); let next = AtomicUsize::new(0); let got = Mutex::new(vec![]);
    std::thread::scope(|s| for _ in 0..3 { s.spawn(|| while let Some(p) = parts.get(next.fetch_add(1, Relaxed)) {
        match c.get(&format!("/Items?userId={}&ids={}&fields=People&enableTotalRecordCount=false", c.user, p.join(","))) { Ok(v) => for x in v["Items"].as_array().into_iter().flatten() { let l: Vec<Value> = leading(x).iter().map(|p| json!([p.id, p.title, p.sub, p.still])).collect(); got.lock().unwrap().push((s_of(x), json!(l))); }, Err(e) => log!("map: {e}") }
    }); });
    let new = got.into_inner().unwrap(); if !new.is_empty() { known.extend(new); known.retain(|k, _| films.iter().any(|f| &f.id == k)); if let Err(e) = std::fs::write(at, Value::Object(known.clone()).to_string()) { log!("map not saved: {e}"); } }
    let w = |v: &Value| v.as_str().unwrap_or("").to_string();
    for f in &mut films { f.people = known.get(&f.id).and_then(Value::as_array).into_iter().flatten().map(|p| { let id = w(&p[0]); Item { poster_of: id.clone(), id, title: w(&p[1]), sub: w(&p[2]), still: p[3] == true, kind: Kind::Person, ..Item::default() } }).collect(); }
    let c = Cast::new(films); log!("map: {} titles, {} asked for, {} people in {:?}", c.films.len(), ids.len(), c.people.len(), t.elapsed()); c
}
fn s_of(v: &Value) -> String { s(v, "Id") }
pub const MOST: usize = 10;
/// `at` 0 is the middle, then the places around it. `from` turns to the next ten.
#[derive(Default)]
pub struct Map { pub trail: Vec<Item>, pub around: Vec<Item>, pub at: usize, from: usize, since: Option<Instant>, pub cast: Option<Arc<Cast>>, error: String, start: Option<Item> }
impl Map {
    pub fn new(start: Option<Item>) -> Self { Map { start, ..Map::default() } }
    /// Items on screen; the last one leads to more.
    fn shown(&self) -> Vec<Item> {
        let n = self.around.len(); if n <= MOST { return self.around.clone(); } let step = MOST - 1;
        let mut l: Vec<Item> = self.around.iter().skip(self.from).take(step).cloned().collect(); l.push(Item { id: "more".into(), title: tr("Weitere").into(), kind: Kind::Door, tag: tf("{} von {}", &[&(self.from / step + 1), &n]), ..Item::default() }); if let Some(x) = l.last_mut() { x.tag = tf("Seite {} von {}", &[&(self.from / step + 1), &n.div_ceil(step)]); } l
    }
    fn go(&mut self, i: Item) { self.trail.push(i); self.settle(); }
    fn settle(&mut self) { self.from = 0; self.since = None; self.around = match (&self.cast, self.trail.last()) { (Some(c), Some(i)) => c.around(i), _ => vec![] }; self.at = usize::from(!self.around.is_empty()); }
    pub fn fill(&mut self, r: Result<Arc<Cast>, String>, dice: usize) {
        match r { Ok(c) => { self.cast = Some(c.clone()); if self.trail.is_empty() { let l: Vec<&Item> = c.films.iter().filter(|f| f.people.len() > 3).collect(); if let Some(i) = self.start.take().or_else(|| l.get(dice % l.len().max(1)).map(|i| (*i).clone())) { self.go(i); } else { self.error = "Zu deinen Filmen kennt der Server keine Darsteller".into(); } } } Err(e) => self.error = e }
    }
    /// Which place lies in a direction.
    pub fn step(&mut self, k: Key) {
        let n = self.shown().len(); let (x, y) = place(self.at, n); let (dx, dy) = match k { Key::Left => (-1.0, 0.0), Key::Right => (1.0, 0.0), Key::Up => (0.0, -1.0), _ => (0.0, 1.0) };
        let best = (0..=n).filter(|m| *m != self.at).filter_map(|m| { let (a, b) = place(m, n); let (a, b) = (a - x, b - y); let far = (a * a + b * b).sqrt(); let along = (a * dx + b * dy) / far.max(1.0); (along > 0.3).then_some((far * (1.6 - along), m)) }).min_by(|a, b| a.0.total_cmp(&b.0)); if let Some(b) = best { self.at = b.1; }
    }
}
/// Where a place lies on the screen: the middle, then clockwise from the top.
fn place(at: usize, n: usize) -> (f32, f32) { if at == 0 { return (960.0, 540.0); } let a = std::f32::consts::TAU * (at - 1) as f32 / n.max(1) as f32 - std::f32::consts::FRAC_PI_2; (960.0 + 740.0 * a.cos(), 535.0 + 365.0 * a.sin()) }

impl App {
    /// `start` is the film whose page is open; without one a film from the library begins.
    pub fn map_open(&mut self, start: Option<Item>) {
        let start = start.or_else(|| self.tabs[0].rows.first().and_then(|r| r.items.iter().find(|i| i.kind == Kind::Movie)).cloned());
        let mut m = Map::new(start);
        if let Some(c) = &self.cast { m.fill(Ok(c.clone()), 0); } else { let (have, at) = (self.index.items.clone(), self.lines_at.with_file_name("cast.json")); self.fetch(move |c| { let have = if have.is_empty() { c.index() } else { Ok(have) }; Ok(Msg::Cast(have.map(|h| Arc::new(load(&c, h, &at))))) }); }
        self.map = Some(m); self.dirty = true;
    }
    pub fn map_came(&mut self, r: Result<Arc<Cast>, String>) { if let Ok(c) = &r { self.cast = Some(c.clone()); } let dice = self.stamp as usize; if let Some(m) = &mut self.map { m.fill(r, dice); } }
    pub fn map_key(&mut self, k: Key) {
        let Some(mut m) = self.map.take() else { return };
        match k {
            Key::Back => { m.trail.pop(); if m.trail.is_empty() { self.page_at = Instant::now(); return; } m.settle(); }
            Key::Left | Key::Right | Key::Up | Key::Down => m.step(k),
            Key::Ok | Key::Play | Key::Toggle if m.at == 0 => if let Some(i) = m.trail.last().cloned() { self.page_at = Instant::now(); if k != Key::Ok && i.kind == Kind::Movie { return self.act(Act::Play, i); } return self.open(i, false); },
            Key::Ok => { let l = m.shown(); match l.get(m.at - 1).cloned() { Some(i) if i.id == "more" => { m.from += MOST - 1; if m.from >= m.around.len() { m.from = 0; } m.since = None; m.at = m.shown().len(); } Some(i) => m.go(i), None => {} } }
            _ => {}
        }
        self.map = Some(m);
    }
    pub fn draw_map(&mut self) {
        let Some(mut m) = self.map.take() else { return };
        let t = since(*m.since.get_or_insert_with(Instant::now), 0.55); if t < 1.0 { self.moving = true; }
        self.hits.clear(); self.g.rect(0, 0, W, H, bg());
        let Some(mid) = m.trail.last().cloned() else { let n = if m.error.is_empty() { tr("Die Filmkarte wird gezeichnet …").into() } else { crate::lang::l(&m.error) }; self.g.print(&n, W / 2, 500, 40, true, WHITE, 1); self.map = Some(m); return };
        if mid.kind != Kind::Person { self.draw_back(Some(&mid), 0.0); self.g.rect(0, 0, W, H, fade(bg(), 0.45)); }
        let l = m.shown(); let n = l.len(); let c = place(0, n);
        // Paths first, everything else lies on them.
        for k in 1..=n { let p = place(k, n); let on = m.at == k; let e = ramp(t, 0.03 * k as f32, 0.03 * k as f32 + 0.6); let steps = 26; for s in 4..steps { let f = s as f32 / steps as f32; if f > e { break; } let r = if on { 7 } else { 4 }; self.g.round(box_at(mix(c.0, p.0, f) as i32 - r / 2, mix(c.1, p.1, f) as i32 - r / 2, r, r), r / 2, fade(WHITE, if on { 0.8 } else { 0.22 })); } }
        for k in (1..=n).filter(|k| *k != m.at).chain((m.at > 0 && m.at <= n).then_some(m.at)) {
            let i = &l[k - 1]; let e = ramp(t, 0.03 * k as f32, 0.03 * k as f32 + 0.6); let p = place(k, n); let (x, y) = (mix(c.0, p.0, e) as i32, mix(c.1, p.1, e) as i32);
            let (w, h) = if i.kind == Kind::Person { (138, 138) } else if i.kind == Kind::Door { (110, 110) } else { (126, 189) }; let up = if i.kind == Kind::Person || i.kind == Kind::Door { 24 } else { 26 }; self.node(i, (x, y - up), (w, h), m.at == k, k, e);
            let a = ramp(e, 0.5, 1.0) * if m.at == k { 1.0 } else { 0.8 }; let top = y - up + h / 2 + if w == h { 12 } else { 22 }; let name = self.g.cut(&i.title, 23, true, 300); self.g.print(&name, x, top, 23, true, fade(WHITE, a), 1);
            let under = if i.tag.is_empty() { i.sub.clone() } else { i.tag.clone() }; let under = self.g.cut(&under, 20, false, 280); self.g.print(&under, x, top + 30, 20, false, fade(DIM, a), 1);
        }
        let (w, h) = if mid.kind == Kind::Person { (250, 250) } else { (210, 315) }; self.node(&mid, (c.0 as i32, c.1 as i32 - 30), (w, h), m.at == 0, 0, 1.0);
        let name = self.g.cut(&mid.title, 29, true, 640); self.g.print(&name, c.0 as i32, c.1 as i32 - 30 + h / 2 + 32, 29, true, fade(WHITE, ramp(t, 0.2, 0.7)), 1);
        if n == 0 { self.g.print(tr("Von hier führt kein Weg weiter"), W / 2, 860, 28, false, DIM, 1); }
        // The way so far.
        let way: Vec<&str> = m.trail.iter().rev().take(4).map(|i| i.title.as_str()).collect::<Vec<_>>().into_iter().rev().collect(); if m.trail.len() > 1 { let t = self.g.cut(&way.join("  ›  "), 23, false, 620); self.g.print(&t, LEFT, 44, 23, false, DIM, 0); }
        self.g.print(if m.at == 0 { if mid.kind == Kind::Person { tr("OK: alle Titel") } else { tr("OK: zum Film") } } else { tr("Zurück: ein Schritt zurück") }, W - LEFT, 44, 23, false, DIM, 2);
        self.map = Some(m);
    }
    fn node(&mut self, i: &Item, (x, y): (i32, i32), (w, h): (i32, i32), on: bool, n: usize, a: f32) {
        let l = self.lift((14, 0, n), on); let d = box_at(x - w / 2, y - h / 2, w, h); let round = if matches!(i.kind, Kind::Person | Kind::Door) { h / 2 } else { 16 };
        self.g.zoom(d, 1.0 + 0.12 * l); if l > 0.0 { self.g.shadow(d, 0.7 * l); self.g.round(box_at(d.x - 5, d.y - 5, w + 10, h + 10), round + 5, fade(crate::settings::accent(), l)); }
        let id = i.id.clone(); let pic = if i.kind == Kind::Door || (i.kind == Kind::Person && !i.still) { None } else { self.picture(&format!("m{w}{id}"), || format!("/Items/{id}/Images/Primary?fillWidth={w}&fillHeight={h}&quality=88&format=Jpg"), How::Card(w, h, round as f32)) };
        match pic { Some(t) => self.g.tex(t, d, a), None => { self.g.round(d, round, Color { r: 44, g: 44, b: 50, a: (255.0 * a) as u8 }); if i.kind == Kind::Door { self.g.icon(Icon::Right, x, y, h / 3, fade(WHITE, a)); } else { let t: String = i.title.split(' ').filter_map(|w| w.chars().next()).take(2).collect(); self.g.print(&t, x, y - h / 6, h / 4, true, fade(DIM, a), 1); } } }
        self.g.zoom(d, 1.0); self.hits.push((d, Hit::Node(n)));
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn who(id: &str, sub: &str) -> Item { Item { id: id.into(), title: id.into(), sub: sub.into(), kind: Kind::Person, ..Item::default() } }
    fn film(id: &str, people: Vec<Item>) -> Item { Item { id: id.into(), title: id.into(), people, ..Item::default() } }
    #[test] fn from_film_to_film() {
        let c = Cast::new(vec![film("f", vec![who("solo", "A"), who("keanu", "Neo"), who("keanu", "Neo 2"), who("autor", "Drehbuch"), who("lana", "Regie")]), film("g", vec![who("keanu", "John")]), film("h", vec![who("lana", "Regie")])]);
        let l = c.around(&c.films[0]); assert_eq!(l.iter().map(|i| (i.id.as_str(), i.tag.as_str())).collect::<Vec<_>>(), [("keanu", "1 weiterer Titel"), ("lana", "1 weiterer Titel"), ("solo", "")]);
        let l = c.around(&l[0]); assert_eq!(l.iter().map(|i| (i.id.as_str(), i.sub.as_str())).collect::<Vec<_>>(), [("f", "Neo"), ("g", "John")]); assert!(c.around(&film("weg", vec![])).is_empty());
    }
    #[test] fn ways() {
        let mut m = Map::new(None); m.fill(Ok(Arc::new(Cast::new(vec![film("f", (0..24).map(|n| who(&format!("p{n}"), "x")).collect())]))), 5);
        assert_eq!((m.trail.len(), m.around.len(), m.shown().len(), m.at), (1, 24, MOST, 1)); assert_eq!(m.shown()[9].tag, "Seite 1 von 3");
        m.step(Key::Down); assert_eq!(m.at, 0); m.step(Key::Up); assert_eq!(m.at, 1); m.step(Key::Right); assert_eq!(m.at, 2); for k in [Key::Left, Key::Right, Key::Up, Key::Down] { for at in 0..=MOST { m.at = at; m.step(k); assert!(m.at <= MOST); } }
    }
}
