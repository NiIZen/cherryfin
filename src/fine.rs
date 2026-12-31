//! Winding with the pointer: OK held on the seek bar takes hold of it, and the further up the pointer is pulled, the finer it
//! winds. The bar widens under the pointer and shows time marks; pulled, a magnifier spreads them around the needle and runs
//! back into the bar at both ends. After a jump the old place stays
//! marked for a while, with a button that leads back.
use crate::{dl::*, gfx::*, lang::tf, log, motion::{mix, ramp, Spring}, page::*, settings::accent, ui::{box_at, fade}, App, Ctl, Hit, WIDE};
use std::time::{Duration, Instant};

/// Height of the wide bar and its needle; length of the magnifier, and how much of the film it shows when pulled all the way.
pub const TALL: i32 = 46;
const LONG: i32 = 680;
/// The swelling above the needle while it winds finely: half its width and its height.
const SWELL: (i32, i32) = (130, 30);
const SHOWS: f32 = 90_000.0;
/// Between these heights above the bar it goes from coarse to fine.
const NEAR: f32 = 40.0;
const FAR: f32 = 360.0;
/// Shorter jumps need no way back; how long it is offered.
const JUMP: i64 = 15_000;
const STAY: Duration = Duration::from_secs(12);
const VIOLET: Color = Color { r: 184, g: 140, b: 255, a: 255 };

const DARK: Color = Color { r: 50, g: 50, b: 60, a: 240 };

/// A stretch of time marks: a place on the screen and its time, pixels for a millisecond, first and last time.
struct Marks { from: (i32, f32), px: f32, ends: (f32, f32), needle: Option<i32> }
struct Grip { t: f32, from: (i32, i32), x: i32, since: Instant, pulled: bool }
#[derive(Default)]
pub struct Fine {
    grip: Option<Grip>, /** How fine it is: 0 is the bar itself. */ zoom: Spring, /** How far the swelling has risen; it swings a little. */ rise: Spring,
    /// Shown place and length of the film, kept while the magnifier closes.
    last: (f32, f32), mask: Option<Tex>, swell: Option<Tex>, known: bool,
    back: Option<(i64, Instant)>,
    /// Room for the name of the chapter beside the time.
    pub tag: Spring,
    /// Dots of the chapters in this picture: place, radius and strength.
    dots: Vec<(i32, i32, i32, f32)>,
}
/// How fine the bar winds with the pointer that far above it.
fn pull(up: i32) -> f32 { ((up as f32 - NEAR) / (FAR - NEAR)).clamp(0.0, 1.0) }
/// Pixels for a millisecond.
fn scale(zoom: f32, dur: f32) -> f32 { let base = WIDE as f32 / dur.max(1.0); base * ((LONG as f32 / SHOWS / base).max(4.0)).powf(zoom) }
/// Distance of the small and the large marks in milliseconds.
fn marks(px: f32) -> (i64, i64) {
    const STEPS: [i64; 12] = [1, 2, 5, 10, 20, 30, 60, 120, 300, 600, 1200, 3600];
    let small = STEPS.into_iter().find(|s| *s as f32 * 1000.0 * px >= 13.0).unwrap_or(3600);
    (small * 1000, STEPS.into_iter().find(|s| s % small == 0 && *s as f32 * 1000.0 * px >= 124.0).unwrap_or(3600) * 1000)
}
/// The chapter that runs at `t`.
pub fn chapter(l: &[(i64, String)], t: i64) -> Option<usize> { l.iter().rposition(|c| c.0 <= t) }
/// Where the magnifier is, and the length of the film.
fn f_last(f: &Fine, dur: i64) -> (f32, f32) { if f.last.1 > 0.0 { f.last } else { (0.0, dur.max(1) as f32) } }
/// Strength of the magnifier at `u` from its middle (0) to an end (1): full in the middle, running out into the bar.
fn bell(u: f32) -> f32 { 1.0 - ramp(u, 0.42, 1.0) }
/// Outline of the swelling: it leaves the bar without an edge and is round on top.
fn swell(u: f32) -> f32 { let c = (u.clamp(-1.0, 1.0) * std::f32::consts::FRAC_PI_2).cos(); c * c }
/// The place to go back to after a jump: whoever jumps again soon still searches, and wants the first one.
fn way_back(old: Option<i64>, from: i64, to: i64) -> Option<i64> { let b = old.unwrap_or(from); ((b - to).abs() > JUMP).then_some(b) }

impl Fine {
    pub fn held(&self) -> Option<i64> { self.grip.as_ref().map(|g| g.t as i64) }
    /// How far the magnifier is out.
    pub fn open(&self) -> f32 { ramp(self.zoom.x, 0.0, 0.3) }
    pub fn clear(&mut self) { self.grip = None; self.back = None; self.zoom = Spring::default(); self.rise = Spring::default(); self.last = (0.0, 0.0); }
    /// Height of the swelling in pixels.
    pub fn risen(&self) -> i32 { (SWELL.1 as f32 * self.rise.x.max(0.0)).round() as i32 }
    pub fn back(&self) -> Option<i64> { self.back.filter(|b| b.1.elapsed() < STAY).map(|b| b.0) }
    /// Whether the way it works still has to be told.
    pub fn hint(&self) -> bool { !self.known && self.zoom.x < 0.2 }
    /// Lets go without jumping.
    pub fn drop(&mut self) -> bool { self.grip.take().is_some() }
}
impl App {
    pub fn fine_press(&mut self) {
        let Some(dur) = self.player.as_ref().map(|p| p.dur).filter(|d| *d > 0) else { return };
        let (x, y) = self.mouse; let t = (x - LEFT).clamp(0, WIDE) as f32 * dur as f32 / WIDE as f32;
        self.fine.last = (t, dur as f32); self.fine.grip = Some(Grip { t, from: (x, y), x, since: Instant::now(), pulled: false });
    }
    /// The pointer moved. True while the bar holds on to it.
    pub fn fine_motion(&mut self) -> bool {
        let (x, y) = self.mouse; let f = &mut self.fine; let Some(g) = &mut f.grip else { return false };
        if (x - g.from.0).abs().max((y - g.from.1).abs()) > 14 { g.pulled = true; }
        let dur = f.last.1; if g.pulled { g.t = (g.t + (x - g.x) as f32 / scale(f.zoom.x, dur)).clamp(0.0, dur); }
        g.x = x; self.hover = Some(Hit::Ctl(Ctl::Bar)); true
    }
    /// Let go: true if that was more than a click.
    pub fn fine_release(&mut self) -> bool {
        let Some(g) = self.fine.grip.take() else { return false };
        if !g.pulled && g.since.elapsed() < Duration::from_millis(350) { return false; }
        log!("wound to {} with zoom {:.2}", crate::clock(g.t as i64), self.fine.zoom.x); self.fine_go(g.t as i64); true
    }
    /// Jumps and remembers where it was.
    pub fn fine_go(&mut self, t: i64) {
        let Some(p) = &mut self.player else { return }; let from = p.shown_pos(); p.go(t);
        let old = self.fine.back(); if old.is_some() || (t - from).abs() > JUMP { self.fine.back = way_back(old, from, t).map(|b| (b, Instant::now())); }
    }
    pub fn fine_back(&mut self) { if let (Some(t), Some(p)) = (self.fine.back(), &mut self.player) { p.go(t); } self.fine.back = None; }

    /// The seek bar at height `y`: a line `flat` pixels high that widens by `open` under the pointer and then carries time marks.
    /// Pulled up, the part around the needle goes over to a finer scale. `needle` is where the needle stands.
    pub fn draw_line(&mut self, y: i32, flat: i32, open: f32, needle: Option<i32>, pos: i64, dur: i64, a: f32) {
        self.fine.dots.clear();
        let up = y - self.mouse.1; let f = &mut self.fine;
        let to = f.grip.as_ref().filter(|g| g.pulled).map_or(0.0, |_| pull(up)); if to > 0.5 { f.known = true; }
        if f.zoom.x != to && f.zoom.go(to, self.dt, 13.0, 1.0) { self.moving = true; }
        let high = ramp(to, 0.0, 0.35); if f.rise.x != high && f.rise.go(high, self.dt, 17.0, 0.58) { self.moving = true; }
        if let Some(g) = &f.grip { f.last.0 = g.t; }
        let (k, o) = (f.open(), open.clamp(0.0, 1.0)); let h = mix(flat as f32, TALL as f32, open).round() as i32;
        let all = box_at(LEFT, y - h / 2, WIDE, h); let r = (h / 2).min(12); let on = |c: Color, k: f32| fade(c, a * k);
        let place = |t: i64| if dur > 0 { (WIDE as i64 * t.clamp(0, dur) / dur) as i32 } else { 0 };
        // Wide it is dark glass, so that marks and needle stand out on both sides of the film's place.
        let seen = on(accent(), mix(1.0, 0.3, o));
        // As a line it needs a dark ground of its own on bright pictures.
        if o < 1.0 { self.g.round(all, r, on(shade(90), 1.0 - o)); self.g.round(all, r, on(glass(90), 1.0 - o)); }
        if o > 0.0 { self.g.round(all, r, on(DARK, o)); }
        if o <= 0.0 { self.g.round(Rect { w: place(pos).max(h), ..all }, r, seen); } else { self.g.clip(Some(Rect { w: place(pos).max(1), ..all })); self.g.round(all, r, seen); self.g.clip(None); }
        let (t, len) = f_last(&self.fine, dur); let (cx, half) = (LEFT + (WIDE as f32 * t / len) as i32, LONG as f32 / 2.0);
        let part = move |x: i32| k * bell((x - cx).abs() as f32 / half);
        let base = Marks { from: (LEFT, 0.0), px: WIDE as f32 / len, ends: (0.0, len), needle };
        // The chapter under the needle stands out.
        let at = needle.map(|n| if self.fine.grip.is_some() { t as i64 } else { (n - LEFT) as i64 * dur / WIDE as i64 }).and_then(|t| chapter(&self.parts.chapters, t));
        let dots: Vec<f32> = (0..self.parts.chapters.len()).map(|n| if o > 0.0 { self.lift((3, 14, n), at == Some(n)) } else { 0.0 }).collect();
        let tall = self.fine.risen(); let wide = SWELL.0.min(cx - LEFT - 8).min(W - LEFT - 8 - cx).max(24);
        let up = move |x: i32| if (x - cx).abs() < wide { (tall as f32 * swell((x - cx) as f32 / wide as f32)) as i32 } else { 0 };
        self.draw_marks(y, h, &base, pos, &|x| 1.0 - part(x), o, a); self.place_dots(y - h / 2, &base, &dots, &|x| 1.0 - part(x), &up, o, a); let px = scale(self.fine.zoom.x, len); let here = cx + ((pos as f32 - t) * px) as i32;
        if tall > 0 {
            let tex = *self.fine.swell.get_or_insert_with(|| { let (w, h) = (2 * SWELL.0, 2 * SWELL.1); self.g.upload(&Pixels { w, h, data: (0..w * h).map(|n| {
                let top = h as f32 * (1.0 - swell((n % w) as f32 / SWELL.0 as f32 - 1.0 + 0.5 / SWELL.0 as f32)); (((n / w) as f32 + 1.0 - top).clamp(0.0, 1.0) * 255.0) as u32
            }).map(|a| a << 24 | 0xffffff).collect() }) });
            // Narrower close to an end of the bar, so that it never hangs over.
            let d = box_at(cx - wide, y - h / 2 - tall, 2 * wide, tall);
            self.g.stain(tex, d, on(Color { a: mix(DARK.a as f32, 254.0, k) as u8, ..DARK }, o)); let to = here.min(d.x + d.w); if to > d.x { self.g.clip(Some(Rect { w: to - d.x, ..d })); self.g.stain(tex, d, on(accent(), 0.3 * o)); self.g.clip(None); }
        }
        if k <= 0.0 { return; }
        let mask = *self.fine.mask.get_or_insert_with(|| self.g.upload(&Pixels { w: LONG, h: 1, data: (0..LONG).map(|x| ((bell(((x as f32 + 0.5) * 2.0 / LONG as f32 - 1.0).abs()) * 255.0) as u32) << 24 | 0xffffff).collect() }));
        let d = box_at(cx - LONG / 2, y - h / 2, LONG, h); let edge = (LEFT + 3, W - LEFT - 3);
        let lens = |from: i32, to: i32, c: Color| { let (x0, x1) = (from.max(edge.0), to.min(edge.1)); if x1 > x0 { self.g.clip(Some(Rect { x: x0, w: x1 - x0, ..d })); self.g.stain(mask, d, c); self.g.clip(None); } };
        lens(d.x, d.x + LONG, on(DARK, k)); lens(d.x, here, on(accent(), 0.3 * k));
        let near = Marks { from: (cx, t), px, ends: ((t - half / px).max(0.0), (t + half / px).min(len)), needle };
        self.draw_marks(y, h, &near, pos, &part, o, a); self.place_dots(y - h / 2, &near, &dots, &part, &up, o, a);
    }
    /// The chapters above the wide bar, as dots that rise out of it and ride on the swelling: cuts through it would mix with the time marks.
    fn place_dots(&mut self, top: i32, m: &Marks, big: &[f32], weight: &dyn Fn(i32) -> f32, up: &dyn Fn(i32) -> i32, o: f32, a: f32) {
        if o <= 0.05 { return; }
        let mut last = i32::MIN / 2;
        for (n, l) in big.iter().enumerate() {
            let c = self.parts.chapters[n].0 as f32; if c <= 1000.0 || c <= m.ends.0 || c >= m.ends.1 { continue; }
            let x = m.from.0 + ((c - m.from.1) * m.px).round() as i32; if !(LEFT..=W - LEFT).contains(&x) || x - last < 14 && *l <= 0.0 { continue; }
            last = x; let b = weight(x) * a * o; if b <= 0.02 { continue; }
            let (r, y) = (5 + (2.0 * l).round() as i32, top - (12.0 * o) as i32 - up(x)); self.fine.dots.push((x, y, r, b));
        }
    }
    /// They come last: the shadow of the preview would darken them.
    pub fn draw_dots(&mut self) {
        for (x, y, r, b) in std::mem::take(&mut self.fine.dots) { let dot = |r: i32, c: Color| self.g.round(box_at(x - r, y - r, 2 * r, 2 * r), r, c); dot(r + 2, shade((110.0 * b) as u8)); dot(r, fade(WHITE, b)); }
    }
    /// Marks, times and chapters on the bar, as strong as `weight` says at each place; `o` is how wide the bar is.
    fn draw_marks(&mut self, y: i32, h: i32, m: &Marks, pos: i64, weight: &dyn Fn(i32) -> f32, o: f32, a: f32) {
        let place = |v: i64| m.from.0 + ((v as f32 - m.from.1) * m.px).round() as i32; let shown = |x: i32| if (LEFT..=W - LEFT).contains(&x) { weight(x) } else { 0.0 };
        // As a line it is cut where chapters begin.
        for n in 0..if o < 1.0 { self.parts.chapters.len() } else { 0 } {
            let c = self.parts.chapters[n].0; if c <= 1000 || c as f32 <= m.ends.0 || c as f32 >= m.ends.1 { continue; }
            let x = place(c); self.g.rect(x - 1, y - h / 2, 3, h, fade(BLACK, 0.6 * a * (1.0 - o) * shown(x)));
        }
        if o <= 0.05 { return; }
        let ((small, large), top) = (marks(m.px), y - h / 2 + (5.0 * o) as i32);
        for v in m.ends.0 as i64 / small + 1..=m.ends.1 as i64 / small {
            let v = v * small; let x = place(v); let (b, big) = (shown(x) * a * o, v % large == 0); if b <= 0.02 || x < LEFT + 8 || x > W - LEFT - 8 { continue; }
            self.g.rect(x - 1, top, if big { 3 } else { 2 }, (if big { 13.0 } else { 8.0 } * o) as i32, fade(WHITE, b * if v <= pos { 0.95 } else { 0.5 }));
            // Where both scales fade into each other neither shows its times, they would lie on top of each other.
            let free = m.needle.map_or(1.0, |n| ramp((x - n).abs() as f32, 34.0, 60.0)) * ramp(shown(x), 0.8, 1.0);
            if big && x > LEFT + 44 && x < W - LEFT - 44 { self.g.print(&crate::clock(v), x, y - 4, 20, true, fade(WHITE, 0.9 * b * free), 1); }
        }
    }
    /// Mark and button of the way back; gives the room it takes below the bar.
    pub fn draw_way_back(&mut self, y: i32, tall: i32, dur: i64, a: f32) -> Option<(i32, i32)> {
        let t = self.fine.back().filter(|_| dur > 0 && self.fine.grip.is_none())?;
        let mark = LEFT + (WIDE as i64 * t.min(dur) / dur) as i32; let h = tall.max(30); self.g.round(box_at(mark - 5, y - h / 2, 10, h), 5, fade(VIOLET, a));
        let hit = Hit::Ctl(Ctl::Return); let l = self.lift((3, 12, 0), self.hover == Some(hit) && self.pointer);
        let text = tf("Zurück zu {}", &[&crate::clock(t)]); let w = self.g.label(&text, 26, true, 0).map_or(0, |t| t.w) + 84;
        // The times stand at both ends of the bar.
        let d = box_at((mark - w / 2).clamp(LEFT + 150, W - LEFT - 170 - w), y + 26 + (tall - 14).max(0) / 3, w, 54); self.g.lit_pane(d, 27, crate::ui::lit(l), l, a);
        let c = crate::ui::ink_on(l); self.g.icon(Icon::Left, d.x + 32, d.y + 27, 24, fade(c, a)); self.g.print(&text, d.x + 54, d.y + 11, 26, true, fade(c, a), 0);
        self.hits.push((d, hit)); Some((d.x, d.x + d.w))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn finds_the_chapter() { let l = [(0, "a".to_string()), (60_000, "b".into())]; assert_eq!((chapter(&l, 0), chapter(&l, 59_999), chapter(&l, 60_000), chapter(&[], 5)), (Some(0), Some(0), Some(1), None)); }
    #[test] fn finer_the_higher() {
        assert_eq!((pull(0), pull(40), pull(200), pull(900)), (0.0, 0.0, 0.5, 1.0));
        let film = 98.0 * 60_000.0; let base = WIDE as f32 / film;
        assert!((scale(0.0, film) - base).abs() < 1e-7);
        // All the way up the magnifier shows a minute and a half; ten pixels are less than two seconds then.
        assert!((LONG as f32 / scale(1.0, film) - SHOWS).abs() < 50.0); assert!(10.0 / scale(1.0, film) < 2000.0);
        assert!(scale(1.0, 60_000.0) > 3.9 * scale(0.0, 60_000.0)); assert_eq!(marks(scale(1.0, film)), (2000, 20_000));
    }
    #[test] fn marks_fit() { for z in 0..=20 { for min in [1.0, 25.0, 98.0, 240.0] { let (s, l) = marks(scale(z as f32 / 20.0, min * 60_000.0)); assert!(l >= s && l % s == 0, "{z} {min}: {s} {l}"); } } }
    #[test] fn runs_out_into_the_bar() { assert_eq!((bell(0.0), bell(0.4), bell(1.0)), (1.0, 1.0, 0.0)); assert!(bell(0.7) > 0.2 && bell(0.7) < 0.8); }
    #[test] fn swells_without_an_edge() { assert_eq!(swell(0.0), 1.0); assert!(swell(1.0) < 1e-6 && swell(0.97) < 0.01 && swell(-0.97) < 0.01); assert!((swell(0.5) - 0.5).abs() < 1e-3); }
    #[test] fn back_to_the_first_place() {
        assert_eq!(way_back(None, 60_000, 600_000), Some(60_000)); assert_eq!(way_back(Some(60_000), 600_000, 900_000), Some(60_000));
        assert_eq!(way_back(Some(60_000), 600_000, 61_000), None);
    }
}
