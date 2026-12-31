//! A second subtitle above the first one, say the original over the German.
use crate::lang::tr;
use crate::{dl::*, gfx::{H, W}, jellyfin::*, log, settings::{get, K}, subs, App, Drawn, Msg};
use std::{thread, time::Instant};

#[derive(Default)]
pub struct Second { pub at: Option<usize>, pub subs: Option<subs::Subs>, key: Option<usize>, pub drawn: Drawn, /// Upper edge of the first subtitle, so the second does not jump while that one pauses.
    pub top: i32 }

/// The track in the remembered language, unless the first subtitle speaks it already.
pub fn partner(l: &[Sub], first: usize, lang: &str) -> Option<usize> {
    if lang.is_empty() || l.get(first).is_none_or(|s| s.lang == lang) { return None; }
    l.iter().position(|s| s.lang == lang && !s.forced)
}
impl App {
    pub fn second_of(&self, i: &Item, first: Option<usize>) -> Option<usize> { partner(&i.subs, first?, self.prefs["sub2"].as_str().unwrap_or("")) }
    pub fn clear_second(&mut self) { let old = std::mem::take(&mut self.second); self.free_drawn(old.drawn); }
    pub fn free_drawn(&self, d: Drawn) { if let Drawn::Pictures(v) = d { for (t, _) in v { self.g.free(t); } } }
    /// Loads and shows a second track for the running film.
    pub fn load_second(&mut self, n: Option<usize>) {
        self.clear_second(); self.dirty = true;
        let (Some(n), Some(p)) = (n, &self.player) else { return }; let Some(s) = p.item.subs.get(n).cloned() else { return };
        self.second.at = Some(n);
        let (c, tx, i, g) = (self.client.clone(), self.tx.clone(), p.item.clone(), self.generation);
        thread::spawn(move || { let t = Instant::now(); let r = c.subtitles(&i, &s); log!("second subtitle: track {} after {:?}", s.index, t.elapsed()); let _ = tx.send(Msg::Second(g, n, r)); });
    }
    pub fn second_came(&mut self, generation: usize, n: usize, r: Result<subs::Subs, String>) {
        if generation != self.generation || self.second.at != Some(n) { return; }
        match r { Ok(s) => self.second.subs = Some(s), Err(e) => { log!("second subtitle: {e}"); self.second.at = None; self.tell(tr("Der zweite Untertitel ist nicht verfügbar")); } }
    }
    /// Chosen from the list: 0 is off.
    pub fn pick_second(&mut self, i: &Item, first: Option<usize>, n: usize) {
        let n = n.checked_sub(1);
        if n.is_some() && n == first { return self.tell(tr("Dieser Untertitel läuft schon als erster")); }
        // Without a first one it simply becomes that.
        if let (Some(s), None) = (n, first) { let a = self.film().map_or_else(|| self.tracks(i).0, |p| p.audio); self.picks.insert(i.id.clone(), (a, Some(s))); if self.full() { self.pick_sub(Some(s)); } return; }
        match n { Some(s) => self.prefs["sub2"] = serde_json::json!(i.subs[s].lang), None => if let Some(o) = self.prefs.as_object_mut() { o.remove("sub2"); } }
        self.save_prefs(); if self.full() { self.load_second(n); }
    }
    /// What a track shows at a moment, ready to draw.
    pub fn drawn(&self, s: &subs::Subs, key: Option<usize>) -> Drawn {
        match s.show(key) {
            subs::Shown::Nothing => Drawn::default(), subs::Shown::Text(t) => Drawn::Text(t),
            subs::Shown::Picture(f) => {
                let k = W as f32 / f.canvas.0 as f32; let off = (H as f32 - f.canvas.1 as f32 * k) / 2.0;
                Drawn::Pictures(f.sprites.iter().map(|s| (self.g.upload(&s.pic), Rect { x: (s.x as f32 * k) as i32, y: (s.y as f32 * k + off) as i32, w: (s.pic.w as f32 * k) as i32, h: (s.pic.h as f32 * k) as i32 })).collect())
            }
        }
    }
    pub fn tick_second(&mut self) -> bool {
        let (Some(p), Some(s)) = (&self.player, &self.second.subs) else { return false };
        let key = s.key(p.exact_pos() - get(K::SubDelay) as i64); if key == self.second.key { return false; }
        let next = self.drawn(s, key); self.second.key = key; let old = std::mem::replace(&mut self.second.drawn, next); self.free_drawn(old); true
    }
    /// Draws both, the second right above the first.
    pub fn draw_both(&mut self, raised: bool) {
        let pitch = get(K::SubSize) * 13 / 10; let floor = if raised { H - 330 } else { H - get(K::SubPlace) };
        self.g.dim = get(K::SubAlpha) as f32 / 100.0;
        let top = match &self.sub_drawn {
            Drawn::Pictures(v) => { for (t, d) in v { self.g.tex(*t, *d, 1.0); } v.iter().map(|x| x.1.y).min() }
            Drawn::Text(l) => { let l = l.clone(); self.draw_words(&l, W / 2, floor); (!l.is_empty()).then_some(floor - l.len() as i32 * pitch) }
        };
        if let Some(t) = top { self.second.top = t; } else if self.second.top == 0 { self.second.top = floor - pitch; }
        let base = if raised { self.second.top.min(floor - pitch) } else { self.second.top } - 10;
        match std::mem::take(&mut self.second.drawn) {
            // A few discs place text at the upper edge; that stays where it is.
            Drawn::Pictures(v) => { let low = v.iter().map(|x| x.1.y + x.1.h).max().unwrap_or(0); let by = if low > H / 2 { base - low } else { 0 }; for (t, d) in &v { self.g.tex(*t, Rect { y: d.y + by, ..*d }, 0.92); } self.second.drawn = Drawn::Pictures(v); }
            Drawn::Text(l) => { if !l.is_empty() { self.g.dim *= 0.85; self.draw_words(&l, W / 2, base); } self.second.drawn = Drawn::Text(l); }
        }
        self.g.dim = 1.0;
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn finds_the_partner() {
        let s = |l: &str, forced| Sub { index: 0, title: String::new(), pgs: false, lang: l.into(), forced, external: false };
        let l = [s("ger", false), s("eng", true), s("eng", false)];
        assert_eq!((partner(&l, 0, "eng"), partner(&l, 2, "eng"), partner(&l, 0, ""), partner(&l, 0, "fre"), partner(&l, 9, "eng")), (Some(2), None, None, None, None));
    }
}
