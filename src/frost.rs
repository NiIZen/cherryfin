//! The look "Liquid Glass": panes that show what lies behind them, soft and bent at the edge, with light on their rim.
use crate::{dl::{Color, Rect, P}, gfx::{Gfx, Pixels, Tex, H, W}, settings::{accent, get, K}};
use std::{cell::Cell, collections::HashMap};

/// Off screen: the page as it is, and the same smaller and smaller. The second one ends up as the soft picture, the last one as a very soft one for windows with text.
#[derive(Default)]
pub struct Frost { stage: [Option<Tex>; 6], /** The soft picture belongs to what is on screen right now. */ pub ready: Cell<bool>, rims: HashMap<i32, Tex>, before: Option<P>, broken: bool }

const SIZES: [(i32, i32); 6] = [(W, H), (W / 2, H / 2), (W / 4, H / 4), (W / 8, H / 8), (W / 16, H / 16), (W / 2, H / 2)];
/// Steps in which the edge bends the picture.
const STEPS: i32 = 4;
/// Factors as SDL_ComposeCustomBlendMode packs them: only where nothing is yet (1 - what is there, 1, added).
const BELOW: i32 = 1 | 10 << 4 | 2 << 8 | 1 << 16 | 10 << 20 | 2 << 24;

pub fn liquid() -> bool { get(K::Glass) == 1 }

/// Where the edge of a pane shows its picture from, 0 at the rim and 1 where it lies flat: from further inside, a little mirrored.
fn bend(t: f32) -> f32 { t + 0.9 * (1.0 - t) * (1.0 - t) }
/// Cuts a side of a pane into pieces: from, to, and where the picture for it begins and ends.
fn pieces(from: f32, len: f32, edge: f32) -> Vec<[f32; 4]> {
    let n = STEPS as f32; let at = |k: i32| k as f32 / n; let mut v = vec![];
    for k in 0..STEPS { v.push([from + edge * at(k), from + edge * at(k + 1), from + edge * bend(at(k)), from + edge * bend(at(k + 1))]); }
    v.push([from + edge, from + len - edge, from + edge, from + len - edge]);
    for k in (0..STEPS).rev() { let end = from + len; v.push([end - edge * at(k + 1), end - edge * at(k), end - edge * bend(at(k + 1)), end - edge * bend(at(k))]); }
    v.retain(|p| p[1] - p[0] > 0.01); v
}
/// Light on the rim of a corner of radius `r`: brightest at the top left, answered at the bottom right.
fn rim(r: i32) -> Pixels {
    let w = 2 * r + 1; let c = w as f32 / 2.0;
    Pixels { w, h: w, data: (0..w * w).map(|i| {
        let (x, y) = ((i % w) as f32 + 0.5 - c, (i / w) as f32 + 0.5 - c); let len = (x * x + y * y).sqrt().max(0.001);
        let deep = c - len; let cover = (deep + 0.5).clamp(0.0, 1.0); let k = (x * -0.45 + y * -0.89) / len;
        let light = 0.2 + 0.7 * k.max(0.0).powi(2) + 0.38 * (-k).max(0.0).powi(3);
        let line = 1.0 - ((deep - 0.7) / 1.5).clamp(0.0, 1.0); let glow = (-deep.max(0.0) / (r as f32 * 0.2).max(2.0)).exp() * (0.05 + 0.13 * k.max(0.0));
        (((cover * (line * light + glow)).clamp(0.0, 1.0) * 255.0) as u32) << 24 | 0xffffff
    }).collect() }
}

impl Gfx {
    fn aim_at(&self, t: P) -> bool { unsafe { (self.sdl.SDL_SetRenderTarget)(self.r, t) == 0 } }
    fn stage(&mut self, n: usize) -> Option<Tex> {
        if self.frost.stage[n].is_none() { let (w, h) = SIZES[n]; self.frost.stage[n] = self.canvas(w, h); }
        self.frost.stage[n]
    }
    /// The page from here to `stage_end` goes past the soft picture first. Does nothing with the plain look.
    pub fn stage_begin(&mut self) {
        self.frost.before = None; if !liquid() || self.frost.broken { return; }
        if (0..6).any(|n| self.stage(n).is_none()) { crate::log!("no liquid glass on this TV"); self.frost.broken = true; return; }
        let Some(t) = self.frost.stage[0] else { return }; if !self.aim_at(t.t) { self.frost.broken = true; return; }
        self.frost.before = Some(self.target); self.wipe(255);
    }
    pub fn stage_end(&mut self) {
        let Some(back) = self.frost.before.take() else { return };
        (self.ox, self.oy, self.slide, self.dim) = (0.0, 0.0, 0.0, 1.0); self.zoom(Rect { x: 0, y: 0, w: 0, h: 0 }, 1.0);
        let s: Vec<Tex> = self.frost.stage.iter().flatten().copied().collect();
        // Halving takes the mean of four pixels; three times down and twice up again is an even blur, once more down and up a wide one.
        for (from, to) in [(0, 1), (1, 2), (2, 3), (3, 2), (2, 1), (3, 4), (4, 3), (3, 2), (2, 5)] { if self.aim_at(s[to].t) { self.whole(s[from], SIZES[to]); } }
        self.aim_at(back); self.whole(s[0], SIZES[0]); self.frost.ready.set(true);
    }
    /// The soft picture under a pane, in place of what is there.
    fn lens(&self, d: Rect, radius: i32, soft: bool, a: f32) {
        let Some(t) = self.frost.stage[if soft { 5 } else { 1 }] else { return };
        self.punch(d, radius, a); let m = self.map(d); let edge = (radius as f32).min(30.0).min(m.w / 2.0).min(m.h / 2.0);
        let half = |from: f32, to: f32, max: i32| { let (a, b) = (from.min(to) / 2.0, from.max(to) / 2.0); let p = (a.round() as i32).clamp(0, max - 1); (p, ((b - a).round() as i32).clamp(1, max - p)) };
        let (across, down) = (pieces(m.x, m.w, edge), pieces(m.y, m.h, edge));
        self.under(t, BELOW, |put| for y in &down { for x in &across {
            let ((sx, sw), (sy, sh)) = (half(x[2], x[3], W / 2), half(y[2], y[3], H / 2)); put(Rect { x: sx, y: sy, w: sw, h: sh }, [x[0], y[0], x[1] - x[0], y[1] - y[0]]);
        } });
    }
    /// Light along the edge of a box; nothing with the plain look.
    pub fn rim(&mut self, d: Rect, radius: i32, a: f32) {
        if !liquid() || a <= 0.0 { return; } let r = radius.min(d.w / 2).min(d.h / 2).clamp(3, 120);
        let t = match self.frost.rims.get(&r) { Some(t) => *t, None => { let t = self.upload(&rim(r)); self.frost.rims.insert(r, t); t } };
        self.edge(t, d, r, a);
    }
    /// A surface things stand on: a plain box in `c`, or glass. `a` fades it as a whole.
    pub fn pane(&mut self, d: Rect, radius: i32, c: Color, a: f32) {
        if a <= 0.0 { return; }
        if !liquid() { return self.round(d, radius, Color { a: (c.a as f32 * a.min(1.0)) as u8, ..c }); }
        let (a, thick) = (a.min(1.0), c.a as f32 / 255.0);
        // Where only a film or an empty page lies behind, a tint has to do.
        let tint = if self.frost.ready.get() { self.lens(d, radius, thick > 0.9, a); if thick > 0.9 { 0.56 } else { 0.12 + 0.36 * thick * thick } } else { thick * if thick > 0.9 { 0.84 } else { 0.66 } };
        self.round(d, radius, Color { r: 26, g: 26, b: 32, a: (255.0 * tint * a) as u8 }); self.rim(d, radius, a);
    }
    /// A pane that fills with the accent colour as `l` goes from 0 to 1; `plain` is how it looks without glass.
    pub fn lit_pane(&mut self, d: Rect, radius: i32, plain: Color, l: f32, a: f32) {
        if !liquid() { return self.pane(d, radius, plain, a); }
        let l = l.clamp(0.0, 1.0); if l < 1.0 { self.pane(d, radius, Color { r: 70, g: 70, b: 76, a: 150 }, a); }
        if l > 0.0 { let c = accent(); self.round(d, radius, Color { a: (240.0 * l * a.min(1.0)) as u8, ..c }); self.rim(d, radius, a); }
    }
    /// The same as a disc over a film: its edge is smooth, and the picture shines through while nobody points at it.
    pub fn film_disc(&mut self, d: Rect, l: f32, a: f32) {
        let (l, a) = (l.clamp(0.0, 1.0), a.min(1.0)); if a <= 0.0 { return; }
        if liquid() && self.frost.ready.get() { return self.lit_pane(d, d.w / 2, Color { r: 40, g: 40, b: 46, a: 200 }, l, a); }
        let top = if liquid() { accent() } else { Color { r: 255, g: 255, b: 255, a: 255 } }; let mix = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * l) as u8;
        self.mild(d, Color { r: mix(28, top.r), g: mix(28, top.g), b: mix(34, top.b), a: ((150.0 + 92.0 * l) * a) as u8 }); self.rim(d, d.w / 2, 0.7 * a);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn pieces_cover_a_side() {
        for (len, edge) in [(300.0, 28.0), (68.0, 34.0), (60.0, 30.0)] {
            let p = pieces(10.0, len, edge); assert_eq!((p[0][0], p.last().unwrap()[1]), (10.0, 10.0 + len));
            assert!(p.windows(2).all(|w| (w[0][1] - w[1][0]).abs() < 0.01)); assert!(p.iter().all(|x| x[2] >= 9.9 && x[3] <= 10.1 + len), "{p:?}");
            // The flat middle shows what lies right behind it.
            assert!(p.iter().filter(|x| x[0] >= 10.0 + edge && x[1] <= 10.0 + len - edge).all(|x| x[0] == x[2] && x[1] == x[3]));
        }
    }
    #[test] fn light_on_the_rim() {
        let p = rim(34); let at = |x: i32, y: i32| p.data[(y * p.w + x) as usize] >> 24;
        assert_eq!(at(0, 0), 0); assert!(at(34, 1) > 120 && at(34, 1) > at(1, 34) && at(34, 67) > at(67, 34), "{} {} {} {}", at(34, 1), at(1, 34), at(34, 67), at(67, 34)); assert!(at(34, 34) < 12);
    }
}
