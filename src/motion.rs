//! Springs for things that should feel physical, and what the menu needs to unfold from its button.
use crate::{dl::Rect, settings::{get, K}, Menu};

#[derive(Clone, Copy, Default, Debug)]
pub struct Spring { pub x: f32, v: f32 }
impl Spring {
    pub fn at(x: f32) -> Self { Spring { x, v: 0.0 } }
    /// Where it will be shortly if it keeps its speed.
    pub fn ahead(&self, secs: f32) -> f32 { self.x + self.v * secs }
    /// A push that swings out by itself.
    pub fn kick(&mut self, v: f32) { if get(K::Motion) == 0 { self.v = v; } }
    /// Moves towards `to`; `speed` is how stiff it is, `damp` below 1 lets it swing past. True while moving.
    pub fn go(&mut self, to: f32, dt: f32, speed: f32, damp: f32) -> bool {
        let damp = match get(K::Motion) { 0 => damp, 1 => damp.max(1.0), _ => { *self = Spring::at(to); return false; } };
        let n = (dt / 0.004).ceil().max(1.0); let h = dt / n;
        for _ in 0..n as usize { self.v += ((to - self.x) * speed * speed - 2.0 * damp * speed * self.v) * h; self.x += self.v * h; }
        let near = 0.002 * to.abs().clamp(1.0, 100.0);
        if (self.x - to).abs() < near && self.v.abs() < near * 10.0 { *self = Spring::at(to); false } else { true }
    }
}
/// Everything runs that many times slower, for screenshots of movements; in tenths.
pub static SLOW: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(10);
pub fn slow() -> f32 { SLOW.load(std::sync::atomic::Ordering::Relaxed) as f32 / 10.0 }
/// Scrolls towards `to` in pixels: starts softly and keeps its speed when the goal moves on.
pub fn glide(x: &mut f32, v: &mut f32, to: f32, dt: f32) -> bool {
    let mut s = Spring { x: *x, v: *v }; s.go(to, dt, get(K::Scroll) as f32, 1.0);
    if (s.x - to).abs() < 0.2 && s.v.abs() < 6.0 { s = Spring::at(to); }
    (*x, *v) = (s.x, s.v); *x != to
}
/// Frames come at a fixed pace; measuring them wobbles, which the eye sees as jerks.
pub fn steady(dt: f32) -> f32 { let n = (dt * 60.0).round().max(1.0); if (dt * 60.0 - n).abs() < 0.4 || dt < 1.0 / 60.0 { n / 60.0 } else { dt } }
pub fn mix(a: f32, b: f32, k: f32) -> f32 { a + (b - a) * k }
pub fn blend(a: Rect, b: Rect, k: f32) -> Rect {
    let m = |a: i32, b: i32| mix(a as f32, b as f32, k).round() as i32;
    Rect { x: m(a.x, b.x), y: m(a.y, b.y), w: m(a.w, b.w).max(1), h: m(a.h, b.h).max(1) }
}
/// 0 before `from`, 1 after `to`, soft in between.
pub fn ramp(x: f32, from: f32, to: f32) -> f32 { let t = ((x - from) / (to - from)).clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) }

/// One of the large buttons in the middle of a film: lit up, pressed down, its arrow turning.
#[derive(Clone, Copy, Default)]
pub struct Round { pub over: Spring, pub press: Spring, pub turn: Spring, /** Where the arrow turns to, and the last press. */ goal: f32, last: Option<std::time::Instant> }
/// Presses closer together than this belong to one run.
const RUN: std::time::Duration = std::time::Duration::from_millis(900);
impl Round {
    /// A single press lets the arrow swing; from the second one on each adds a whole turn, so that it goes round and round.
    fn wind(&mut self, dir: f32, now: std::time::Instant) {
        if self.last.replace(now).is_some_and(|t| now - t < RUN.mul_f32(slow())) { self.goal += dir * std::f32::consts::TAU; } else { self.turn.kick(20.0 * dir); }
    }
    /// Moves the arrow on; true while it does.
    pub fn spin(&mut self, dt: f32) -> bool {
        let far = self.goal != 0.0; let moving = self.turn.go(self.goal, dt, if far { 11.0 } else { 13.0 }, if far { 0.78 } else { 0.55 });
        // Whole turns look the same as none.
        if !moving { self.goal = 0.0; self.turn = Spring::default(); } moving
    }
}

/// The menu as drawn, which lags behind the real one and outlives it while folding up.
pub struct Look {
    pub open: Spring, pub row: Spring, pub scroll: Spring, pub tall: Spring, pub tab: Spring, pub tab_w: Spring, pub slide: Spring,
    /// The button just pressed, squeezed and swinging back.
    pub pop: Spring,
    pub shown: Option<(Menu, usize, Vec<String>)>, pub film: bool,
    /// The menu stands on its button: headings below, the first entry right above them, the rest upwards.
    pub feet: bool,
    /// Where the buttons are.
    pub from: [Rect; 8],
    /// Back, pause and on; `swap` is 0 for the play sign and 1 for the pause sign.
    pub rounds: [Round; 3], pub swap: Spring,
}
impl Look {
    /// Answers a press of one of the three.
    pub fn tap(&mut self, n: usize) { if n != 1 { self.rounds[n].wind(n as f32 - 1.0, std::time::Instant::now()); } }
    pub fn new(from: Rect) -> Self { let s = Spring::default(); Look { open: s, row: s, scroll: s, tall: s, tab: s, tab_w: s, slide: s, pop: s, shown: None, film: false, feet: false, from: [from; 8], rounds: Default::default(), swap: s } }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn springs_settle() {
        for dt in [0.008, 0.0167, 0.05] {
            let (mut s, mut most, mut n) = (Spring::at(0.0), 0f32, 0);
            while s.go(1.0, dt, 22.0, 0.8) { most = most.max(s.x); n += 1; assert!(n < 200); }
            assert!(s.x == 1.0 && most > 1.0 && most < 1.05, "{most}"); assert!(n as f32 * dt < 0.6, "{n} {dt}");
        }
    }
    #[test] fn pushes_swing_out() {
        let (mut s, mut most, mut n) = (Spring::default(), 0f32, 0); s.kick(20.0);
        while s.go(0.0, 1.0 / 60.0, 13.0, 0.55) { most = most.max(s.x); n += 1; assert!(n < 120); }
        assert!(most > 0.6 && most < 1.1, "{most}");
    }
    #[test] fn arrows_go_round() {
        use std::time::{Duration, Instant};
        let (t, mut r) = (Instant::now(), Round::default()); let ms = |n| t + Duration::from_millis(n);
        r.wind(1.0, t); assert_eq!(r.goal, 0.0);
        // Three more in quick succession: three whole turns, always onwards, then at rest as if nothing had been.
        let (mut most, mut n) = (0f32, 0u64);
        loop { n += 1; if [15, 30, 45].contains(&n) { r.wind(1.0, ms(n * 16)); } let go = r.spin(1.0 / 60.0); most = most.max(r.turn.x); if !go && n > 45 { break; } assert!(n < 240); }
        assert!((3.0..3.15).contains(&(most / std::f32::consts::TAU)), "{most}"); assert_eq!((r.turn.x, r.goal), (0.0, 0.0));
        // Much later it is a single press again.
        r.wind(-1.0, ms(5000)); assert_eq!(r.goal, 0.0); r.spin(1.0 / 60.0); assert!(r.turn.x < 0.0);
    }
    #[test] fn scrolling() {
        let (mut x, mut v, mut most, mut n) = (0.0, 0.0, 0f32, 0);
        // The goal runs ahead as with a held key: no stops in between, no swinging past the end.
        while glide(&mut x, &mut v, if n < 8 { 256.0 } else if n < 16 { 512.0 } else { 768.0 }, 1.0 / 60.0) { most = most.max(x); n += 1; if n > 4 && n < 24 { assert!(v > 300.0, "{n} {v}"); } assert!(n < 80); }
        assert!(x == 768.0 && most <= 768.3, "{most}");
        assert_eq!((steady(0.0151), steady(0.0176), steady(0.0338)), (1.0 / 60.0, 1.0 / 60.0, 2.0 / 60.0));
    }
    #[test] fn blending() {
        let r = |x, w| Rect { x, y: 0, w, h: 10 };
        assert_eq!(blend(r(0, 10), r(100, 50), 0.5), r(50, 30)); assert_eq!((ramp(0.0, 0.2, 0.6), ramp(2.0, 0.2, 0.6)), (0.0, 1.0)); assert!((ramp(0.4, 0.2, 0.6) - 0.5).abs() < 0.001);
    }
}
