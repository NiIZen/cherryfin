//! Favourite scenes: one press keeps the place in the film, later it starts right there.
use crate::lang::{tf, tr};
use crate::{clock, jellyfin::*, log, page::Act, quotes, App, Drawn};
use serde_json::{json, Value};

pub const ROW: &str = "Lieblingsszenen";
fn pack(i: &Item) -> Value {
    let t = i.trick.as_ref().map(|t| json!([t.w, t.h, t.cols, t.rows, t.count, t.every]));
    json!({ "id": i.series, "t": i.title, "s": i.other, "q": i.sub, "ms": i.resume_ms, "d": i.runtime_ms, "p": i.poster_of, "b": i.backdrop_of, "src": i.source, "k": t })
}
fn unpack(v: &Value) -> Option<Item> {
    let (id, ms) = (s(v, "id"), v["ms"].as_i64()?); if id.is_empty() { return None; } let n = |k: usize| v["k"][k].as_i64();
    let trick = (|| Some(Trick { w: n(0)? as i32, h: n(1)? as i32, cols: n(2)?, rows: n(3)?, count: n(4)?, every: n(5)?.max(1) }))();
    Some(Item { id: format!("{id}{}", ms / 1000), series: id, title: s(v, "t"), other: s(v, "s"), sub: s(v, "q"), resume_ms: ms, runtime_ms: v["d"].as_i64().unwrap_or(0), poster_of: s(v, "p"), backdrop_of: s(v, "b"), source: s(v, "src"), trick, tag: clock(ms), kind: Kind::Scene, ..Item::default() })
}
/// Kept scenes, the latest first.
pub fn all(prefs: &Value) -> Vec<Item> { prefs["scenes"].as_array().into_iter().flatten().rev().filter_map(unpack).collect() }
pub fn row(prefs: &Value) -> Option<Row> { let items = all(prefs); (!items.is_empty()).then(|| Row { title: tr(ROW).into(), items, shape: Shape::Wide, direct: true, grid: false }) }
/// Adds a scene; one within a few seconds of another is the same.
fn add(prefs: &mut Value, i: &Item) -> bool {
    if near(prefs, &i.series, i.resume_ms).is_some() { return false; }
    if !prefs["scenes"].is_array() { prefs["scenes"] = json!([]); } let Some(l) = prefs["scenes"].as_array_mut() else { return false };
    l.push(pack(i)); if l.len() > 500 { l.remove(0); } true
}
/// Where the kept scene around this moment is in the list.
fn near(prefs: &Value, id: &str, ms: i64) -> Option<usize> { prefs["scenes"].as_array()?.iter().position(|v| v["id"] == id && (v["ms"].as_i64().unwrap_or(0) - ms).abs() < 5000) }
impl App {
    /// Scenes can be kept from films of the library, not from trailers.
    pub fn can_keep(&self) -> bool { !crate::settings::kids() && self.film().is_some_and(|p| !p.item.source.is_empty() && !p.item.clip) }
    /// This very moment is kept.
    pub fn kept_here(&self) -> bool { self.film().is_some_and(|p| near(&self.prefs, &p.item.id, p.shown_pos()).is_some()) }
    /// The bookmark: keeps the scene, pressed again right after it lets it go.
    pub fn toggle_scene(&mut self) {
        let Some(n) = self.film().and_then(|p| near(&self.prefs, &p.item.id, p.shown_pos())) else { return self.keep_scene() };
        if let Some(l) = self.prefs["scenes"].as_array_mut() { l.remove(n); } log!("scene dropped"); self.save_prefs(); self.scenes_changed(); self.tell(tr("Szene entfernt"));
    }
    /// Kept scenes of the running film in their order.
    pub fn scenes_here(&self) -> Vec<Item> { let Some(p) = &self.player else { return vec![] }; let mut l: Vec<_> = all(&self.prefs).into_iter().filter(|i| i.series == p.item.id).collect(); l.sort_by_key(|i| i.resume_ms); l }
    pub fn keep_scene(&mut self) {
        let Some(p) = self.player.as_ref().filter(|p| p.started && !p.item.source.is_empty() && !p.item.clip) else { return }; let (i, ms) = (&p.item, p.shown_pos());
        let words = match &self.sub_drawn { Drawn::Text(l) if !l.is_empty() => Some(l.join(" ")), _ => quotes::said(&self.lines_at, &i.id, ms) };
        let part = self.parts.chapters.iter().rfind(|c| c.0 <= ms).map(|c| c.1.clone()).filter(|c| !c.is_empty());
        let x = Item { series: i.id.clone(), resume_ms: ms, sub: words.map(|w| crate::lang::quoted(&w)).or(part).unwrap_or_default(), other: i.sub.clone(), ..i.clone() };
        if add(&mut self.prefs, &x) { log!("scene kept"); self.save_prefs(); self.scenes_changed(); self.tell(&tf("Szene bei {} gemerkt  ·  zu finden unter Favoriten", &[&clock(ms)])); } else { self.tell(tr("Diese Szene ist schon gemerkt")); }
    }
    pub fn drop_scene(&mut self, x: &Item) {
        if let Some(l) = self.prefs["scenes"].as_array_mut() { l.retain(|v| !(v["id"] == x.series.as_str() && v["ms"] == x.resume_ms)); }
        self.save_prefs(); self.scenes_changed(); self.say(tr("Szene entfernt"));
    }
    /// Pages that show scenes get the new list.
    fn scenes_changed(&mut self) {
        let new = row(&self.prefs);
        for p in self.tabs.iter_mut().chain(&mut self.over).filter(|p| p.view == View::Favorites && p.loaded) { let mut r = std::mem::take(&mut p.rows); r.retain(|r| r.title != tr(ROW)); if let Some(n) = &new { r.insert(0, n.clone()); } p.refresh(None, r, None); }
    }
    pub fn scene_act(&mut self, a: Act, i: Item) { match a { Act::Drop => self.drop_scene(&i), Act::Details => { let t = i.title.clone(); let id = if i.other.is_empty() { i.series } else { i.poster_of }; self.push(View::Detail(id), &t); } _ => self.play_scene(&i) } }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn keeping() {
        let mut p = json!({}); let i = |ms| Item { series: "f".into(), title: "T".into(), sub: "„x“".into(), resume_ms: ms, trick: Some(Trick { w: 320, h: 180, cols: 10, rows: 10, count: 50, every: 10_000 }), ..Item::default() };
        assert!(row(&p).is_none() && add(&mut p, &i(60_000)) && !add(&mut p, &i(62_000)) && add(&mut p, &i(90_000)));
        assert_eq!((near(&p, "f", 94_000), near(&p, "f", 66_000), near(&p, "g", 60_000)), (Some(1), None, None));
        let l = all(&p); assert_eq!((l.len(), l[0].resume_ms, l[1].id.as_str(), l[1].tag.as_str(), l[1].trick.as_ref().map(|t| t.w), l[1].kind), (2, 90_000, "f60", "1:00", Some(320), Kind::Scene)); assert!(unpack(&json!({"ms": 1})).is_none());
    }
}
