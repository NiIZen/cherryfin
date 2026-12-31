//! A film that goes on small in the corner while one looks around, and the way there and back: Back once ends a film, twice makes it small.
//! The picture lies on a video plane behind our window; what is drawn here is the hole it shines through.
use crate::lang::tr;
use crate::{dl::Rect, gfx::*, log, motion::{blend, mix, ramp, Spring}, jellyfin::{Kind, View}, player::fit, settings::{accent, get, K}, ui::*, App, Hit, Key};
use std::time::{Duration, Instant};

/// How long a second press may take.
pub const TWICE: Duration = Duration::from_millis(480);
const EDGE: i32 = 48;
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Stage {
    /// Back was pressed once: the film steps back a little and waits for the second press.
    Asking, Small, Growing,
    /// It goes for good: still playing it shrinks into its card and lets the page shine through.
    Leaving }
pub struct Mini { pub stage: Stage, k: Spring, since: Instant, beat: Instant, helped: bool,
    /// The button in focus: large, pause, end.
    pub at: Option<usize>,
    /// How far it has gone, from where and to where.
    gone: Spring, from: Rect, to: Option<Rect> }

/// Place in the corner for a film of this shape.
pub fn corner(w: i32, h: i32) -> Rect {
    let (w, h) = if w <= 0 || h <= 0 { (16, 9) } else { (w as i64, h as i64) };
    let bw = (270 * w / h).clamp(180, 480) as i32; let bh = (bw as i64 * h / w).clamp(120, 270) as i32 & !1; let bw = bw & !1;
    Rect { x: W - EDGE - bw, y: H - EDGE - bh, w: bw, h: bh }
}
/// Between the whole screen and the corner: it shrinks first and then swings over.
pub fn path(full: Rect, small: Rect, k: f32) -> Rect {
    let k = k.max(0.0); let mid = |p: i32, l: i32| p as f32 + l as f32 / 2.0;
    let (w, h) = (mix(full.w as f32, small.w as f32, k), mix(full.h as f32, small.h as f32, k));
    let (x, y) = (mix(mid(full.x, full.w), mid(small.x, small.w), k.powf(1.6)), mix(mid(full.y, full.h), mid(small.y, small.h), k.powf(1.25)));
    Rect { x: (x - w / 2.0).round() as i32, y: (y - h / 2.0).round() as i32, w: (w.round() as i32).max(2), h: (h.round() as i32).max(2) }
}
/// As large as fits into a card.
fn inside(c: Rect, size: (i32, i32)) -> Rect { let (w, h) = (size.0.max(1) as f32, size.1.max(1) as f32); if size.0 <= 0 || size.1 <= 0 { return c; } let z = (c.w as f32 / w).min(c.h as f32 / h); let (w, h) = ((w * z) as i32, (h * z) as i32); box_at(c.x + (c.w - w) / 2, c.y + (c.h - h) / 2, w, h) }
fn way(size: (i32, i32), k: f32) -> Rect { path(fit(size.0, size.1), corner(size.0, size.1), k) }

impl App {
    /// A film fills the screen.
    pub fn full(&self) -> bool { self.player.is_some() && self.mini.is_none() }
    /// The film the screen belongs to; none while it runs in the corner.
    pub fn film(&self) -> Option<&crate::Player> { self.player.as_ref().filter(|_| self.mini.is_none()) }
    fn small(&self) -> bool { self.mini.as_ref().is_some_and(|m| m.stage == Stage::Small) }
    /// Whether the keys belong to the small film.
    pub fn mini_focus(&self) -> bool { self.mini.as_ref().is_some_and(|m| m.at.is_some()) }

    /// Back during a film.
    pub fn step_back(&mut self) {
        self.menu = None; self.bar = None; self.hint = None; self.page_at = Instant::now() - Duration::from_secs(9);
        let now = Instant::now(); self.mini = Some(Mini { stage: Stage::Asking, k: Spring::default(), since: now, beat: now, helped: false, at: None, gone: Spring::default(), from: box_at(0, 0, W, H), to: None }); self.dirty = true;
    }
    pub fn shrink(&mut self) {
        log!("film goes on in the corner");
        if !self.signed_in { return; }
        self.tell_page();
        if let Some(m) = &mut self.mini { m.stage = Stage::Small; m.since = Instant::now(); } self.dirty = true;
    }
    pub fn grow(&mut self) {
        let Some(m) = &mut self.mini else { return }; if m.stage == Stage::Small { log!("film fills the screen again"); }
        m.stage = Stage::Growing; m.at = None; self.context = None; self.menu = None; self.sheet.on = false; self.surprise = None; self.review = None; self.map = None; self.press = None;
        self.osd = Instant::now(); self.dirty = true;
    }
    /// The blue key: small and large by turns.
    pub fn mini_turn(&mut self) { if self.full() { if self.signed_in { self.step_back(); self.shrink(); } } else if self.small() && self.pin.is_none() && self.form.is_none() { self.grow(); } }
    /// The page behind has to know how far the film got.
    fn tell_page(&mut self) { if let Some((id, pos)) = self.player.as_ref().filter(|p| !p.item.visit).map(|p| (p.item.id.clone(), p.pos)) { for i in self.items_mut() { if i.id == id { i.resume_ms = pos; } } } }
    /// Whether the film is on its way out.
    pub fn parting(&self) -> bool { self.mini.as_ref().is_some_and(|m| m.stage == Stage::Leaving) }
    /// Ends the film softly. Whatever cannot wait calls `stop`.
    pub fn leave(&mut self) {
        if self.parting() { return; }
        if get(K::Motion) == 2 || !self.signed_in || !self.player.as_ref().is_some_and(|p| p.started) { return self.stop(); }
        if self.mini.is_none() { self.step_back(); }
        self.tell_page();
        if let (Some(m), Some(p)) = (&mut self.mini, &self.player) {
            m.from = way((p.item.width, p.item.height), m.k.x); m.stage = Stage::Leaving; m.since = Instant::now(); m.at = None;
            p.hush(&self.luna, 450);
        }
        self.dirty = true;
    }
    /// The card of the film on the page behind, if it can be seen.
    fn card_of(&mut self, id: &str) -> Option<Rect> {
        let seen: Vec<_> = self.hits.iter().filter_map(|(d, h)| if let Hit::Card(r, c) = h { Some((*d, *r, *c)) } else { None }).collect();
        let page = self.page_mut()?;
        seen.into_iter().find(|(d, r, c)| d.y + d.h * 2 / 3 < H && d.y > -d.h / 3 && d.x > -d.w / 3 && d.x + d.w * 2 / 3 < W
            && page.rows.get(*r).and_then(|r| r.items.get(*c)).is_some_and(|i| i.id == id && matches!(i.kind, Kind::Movie | Kind::Episode))).map(|x| x.0)
    }
    fn draw_leaving(&mut self) {
        let Some((id, size)) = self.player.as_ref().map(|p| (p.item.id.clone(), (p.item.width, p.item.height))) else { return };
        let to = match self.mini.as_ref().and_then(|m| m.to) { Some(t) => t, None => {
            let (k, from) = self.mini.as_ref().map_or((0.0, box_at(0, 0, W, H)), |m| (m.k.x, m.from));
            if k > 0.9 { grow(from, 0.86) } else if let Some(c) = self.card_of(&id) { inside(c, size) } else { let f = fit(size.0, size.1); grow(Rect { y: f.y - 30, ..f }, 0.52) }
        } };
        let dt = self.dt; let (Some(m), Some(p)) = (&mut self.mini, &mut self.player) else { return };
        m.to = Some(to); let moving = m.gone.go(1.0, dt, 8.5, 1.0); let (q, k) = (m.gone.x, m.k.x);
        let d = blend(m.from, to, q); let v = blend(m.from, to, if moving { m.gone.ahead(0.07).clamp(0.0, 1.0) } else { q });
        // The TV moves the picture a little later than we draw: its place goes ahead, its size does not, so it always fills the hole.
        let v = box_at(v.x + (v.w - d.w) / 2, v.y + (v.h - d.h) / 2, d.w, d.h);
        p.place(self.g.sdl, Rect { x: v.x - 2, y: v.y - 2, w: v.w + 4 & !1, h: v.h + 4 & !1 });
        self.moving = true; self.g.clip(None); (self.g.ox, self.g.oy, self.g.dim) = (0.0, 0.0, 1.0);
        // The dark around it lifts first, then the film turns transparent on its way.
        let there = 1.0 - ramp(q, 0.28, 0.9); let dark = veil(k) * (1.0 - ramp(q, 0.0, 0.6));
        if dark > 0.0 { self.g.rect(0, 0, W, H, shade((255.0 * dark) as u8)); }
        self.g.shadow(d, 0.8 * there * (k * 4.0 + q * 3.0).min(1.0));
        self.g.punch(d, mix(22.0 * (k * 5.0).clamp(0.0, 1.0), 18.0, q) as i32, there);
    }
    pub fn mini_tick(&mut self) {
        let Some(m) = &mut self.mini else { return };
        match m.stage {
            Stage::Asking if m.since.elapsed() > TWICE => { self.left = Some(Instant::now()); self.leave(); }
            Stage::Leaving if m.gone.x > 0.985 || m.since.elapsed() > Duration::from_secs(2) => self.stop(),
            Stage::Small => {
                if m.beat.elapsed() > Duration::from_secs(5) { m.beat = Instant::now(); self.dirty = true; }
                if !m.helped && m.since.elapsed() > Duration::from_secs(7) { m.helped = true; self.dirty = true; }
            }
            _ => {}
        }
    }
    /// True when the key was meant for the small film.
    pub fn mini_key(&mut self, k: Key) -> bool {
        let Some(m) = self.mini.as_mut() else { return false };
        // Whoever goes on at once does not have to wait for the end.
        if m.stage == Stage::Leaving { if k != Key::Back { self.stop(); } return k == Key::Back; }
        if m.stage != Stage::Small { if k == Key::Back && m.stage == Stage::Asking { self.shrink(); } else { self.grow(); } return true; }
        let paused = self.player.as_ref().is_some_and(|p| p.paused || p.hold);
        match k { Key::Toggle => { self.pause(!paused); return true; } Key::Play => { self.pause(false); return true; } Key::Pause => { self.pause(true); return true; } Key::Stop => { self.leave(); return true; } _ => {} }
        let Some(n) = m.at else {
            let home = self.on_tabs && self.over.is_empty();
            if home && k == Key::Up { m.at = Some(0); return true; }
            // The way back out of the start page leads into the film, not out of the app.
            if home && k == Key::Back && self.tab == 0 { self.grow(); return true; }
            return false;
        };
        match k { Key::Left if n > 0 => m.at = Some(n - 1), Key::Right => m.at = Some((n + 1).min(2)), Key::Ok => self.mini_do(n), _ => m.at = None }
        true
    }
    /// Below the last row lies the small film.
    pub fn mini_reach(&mut self) { if self.small() { if let Some(m) = &mut self.mini { m.at = Some(0); } } }
    pub fn mini_do(&mut self, n: usize) {
        match n { 0 => self.grow(), 1 => { let paused = self.player.as_ref().is_some_and(|p| p.paused || p.hold); self.pause(!paused); } _ => self.leave() }
    }

    pub fn draw_mini(&mut self) {
        if self.mini.is_some() && self.player.is_none() { self.mini = None; }
        let (Some(m), Some(p)) = (&mut self.mini, &mut self.player) else { return };
        let still = get(K::Motion) == 2;
        let (to, speed, damp) = match m.stage { Stage::Asking => (if still { 0.0 } else { 0.2 }, 9.0, 1.0), Stage::Leaving => return self.draw_leaving(), Stage::Small => (1.0, 11.0, 0.84), Stage::Growing => (0.0, 13.0, 1.0) };
        let moving = m.k.go(to, self.dt, speed, damp);
        let (k, stage, at, help) = (m.k.x, m.stage, m.at, m.stage == Stage::Small && !m.helped && m.at.is_none());
        let size = (p.item.width, p.item.height); let d = way(size, k);
        // The TV moves the picture a little later than we draw: on the way up it goes ahead, so that the hole never shows an edge.
        let ahead = if moving { k.min(m.k.ahead(0.07)).max(0.0) } else { k };
        let v = way(size, ahead); p.place(self.g.sdl, if k == 0.0 && !moving { fit(size.0, size.1) } else { Rect { x: v.x - 2, y: v.y - 2, w: v.w + 4 & !1, h: v.h + 4 & !1 } });
        let (paused, busy, pos, dur, title) = (p.paused, p.busy(), p.shown_pos(), p.dur, if p.item.kind == Kind::Episode && !p.item.sub.is_empty() { p.item.sub.clone() } else { p.item.title.clone() });
        if moving { self.moving = true; }
        if stage == Stage::Growing && !moving { self.mini = None; self.osd = Instant::now(); self.moving = true; }
        self.g.clip(None); (self.g.ox, self.g.oy, self.g.dim) = (0.0, 0.0, 1.0);
        let r = mix(0.0, 22.0, (k * 5.0).clamp(0.0, 1.0)) as i32; let near = ramp(k, 0.75, 1.0);
        let dark = veil(k); if dark > 0.0 { self.g.rect(0, 0, W, H, shade((255.0 * dark) as u8)); }
        self.g.shadow(d, 0.8 * (k * 4.0).min(1.0));
        let over = self.pointer && matches!(self.hover, Some(Hit::Mini(_)));
        let l = self.lift((15, 0, 0), stage == Stage::Small && (at.is_some() || over));
        if l > 0.0 { self.g.round(Rect { x: d.x - 5, y: d.y - 5, w: d.w + 10, h: d.h + 10 }, r + 5, fade(accent(), l)); }
        self.g.punch(d, r, 1.0);
        if near <= 0.0 { return; }
        let (cx, cy) = (d.x + d.w / 2, d.y + d.h / 2);
        // How far it got, along the lower edge.
        let (bx, bw) = (d.x + 18, d.w - 36); let bar = |w: i32| box_at(bx, d.y + d.h - 16, w.max(5), 5);
        if l > 0.0 { self.g.round(d, r, fade(shade(150), l)); }
        if dur > 0 { self.g.round(bar(bw), 2, fade(shade(110), near)); self.g.round(bar(bw), 2, fade(glass(90), near)); self.g.round(bar((bw as i64 * pos.clamp(0, dur) / dur) as i32), 2, fade(accent(), near)); }
        let quiet = near * (1.0 - l);
        if busy && quiet > 0.0 { self.g.print(tr("Lädt …"), cx, cy - 14, 22, true, fade(WHITE, quiet), 1); }
        else if paused && quiet > 0.0 { self.g.mild(box_at(cx - 34, cy - 34, 68, 68), fade(shade(150), quiet)); self.g.icon(Icon::Pause, cx, cy, 30, fade(WHITE, quiet)); }
        if stage == Stage::Small { self.hits.push((d, Hit::Mini(0))); }
        for (n, icon) in [Icon::Grow, if paused { Icon::Play } else { Icon::Pause }, Icon::Close].into_iter().enumerate() {
            let hit = Hit::Mini(n); let base = box_at(cx - 32 + (n as i32 - 1) * 90, cy - 32, 64, 64);
            // The large button stands for the whole picture.
            let f = self.lift((15, 1, n), if self.pointer { over && self.hover == Some(hit) } else { at == Some(n) });
            if l <= 0.0 { continue; }
            let b = grow(base, 1.0 + 0.1 * f); self.g.film_disc(b, f, l); self.g.icon(icon, cx + (n as i32 - 1) * 90, cy, b.w * 28 / 64, fade(ink_on(f), l));
            if stage == Stage::Small { self.hits.push((base, hit)); }
        }
        if l > 0.0 && d.h > 180 { let t = self.g.cut(&title, 22, true, d.w - 40); self.g.print(&t, cx, d.y + 16, 22, true, fade(WHITE, l), 1); }
        let h = self.lift((15, 2, 0), help && k > 0.9);
        if h > 0.0 {
            let t = if self.over.is_empty() && matches!(self.tabs.get(self.tab).map(|p| &p.view), Some(View::Home | View::Kids)) { tr("Oben Zurück drücken: Film wieder groß") } else { tr("Ganz unten Runter drücken: zum Film") };
            let w = self.g.label(t, 22, true, 0).map_or(0, |t| t.w) + 40; let q = box_at(W - EDGE - w, d.y - 60, w, 44);
            self.g.pane(q, 22, Color { r: 40, g: 40, b: 46, a: 235 }, h); self.g.print(t, q.x + w / 2, q.y + 8, 22, true, fade(WHITE, h), 1);
        }
    }
}
use crate::dl::Color;
/// How dark the page is while the film leaves: black at first, like the bars above and below it.
fn veil(k: f32) -> f32 { (1.0 - ramp(k, 0.0, 0.16)).max(0.5 * (1.0 - ramp(k, 0.2, 0.75))) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn places() {
        assert_eq!((corner(3840, 2160), corner(3840, 1600), corner(0, 0)), (Rect { x: 1392, y: 762, w: 480, h: 270 }, Rect { x: 1392, y: 832, w: 480, h: 200 }, Rect { x: 1392, y: 762, w: 480, h: 270 }));
        let old = corner(1440, 1080); assert_eq!((old.w, old.h), (360, 270));
        for s in [(3840, 2160), (3840, 1600), (1440, 1080), (1080, 1920)] {
            let (full, small) = (fit(s.0, s.1), corner(s.0, s.1)); assert_eq!((way(s, 0.0), way(s, 1.0)), (full, small));
            // On its way it never leaves the screen and only gets smaller.
            let mut last = full.w + 1;
            for n in 0..=100 { let r = way(s, n as f32 / 100.0); assert!(r.x >= -1 && r.y >= -1 && r.x + r.w <= W + 1 && r.y + r.h <= H + 1, "{s:?} {n} {r:?}"); assert!(r.w <= last); last = r.w; }
        }
    }
    #[test] fn into_the_card() { let c = Rect { x: 100, y: 500, w: 412, h: 232 }; assert_eq!(inside(c, (3840, 2160)), Rect { x: 100, y: 500, w: 412, h: 231 }); let w = inside(c, (3840, 1600)); assert_eq!((w.x, w.w, w.h, w.y), (100, 412, 171, 530)); assert_eq!(inside(c, (0, 0)), c); }
    #[test] fn fades() { assert_eq!((veil(0.0), veil(1.0)), (1.0, 0.0)); assert!(veil(0.2) == 0.5 && veil(1.05) == 0.0 && veil(-0.1) == 1.0); }
}
