//! The letters beside an A-Z list. They show where the list is, swell under the pointer, and whoever slides along them pulls
//! the list with them. The keys reach them with Right from the last column; held down, Up and Down get faster by themselves.
use crate::{dl::*, gfx::*, motion::{mix, Spring}, page::*, settings::{accent, ink}, ui::{box_at, fade}, App, Hit};
use std::time::{Duration, Instant};

const MID: i32 = W - 36;
/// How wide the pointer may miss the letters.
const REACH: i32 = 72;
/// First line and height of a line for so many letters.
fn lines(n: usize) -> (i32, i32) { let step = (H - 200) / n.max(20) as i32; (130 + ((H - 200) - step * n as i32) / 2, step) }
fn letter_at(y: i32, n: usize) -> usize { let (y0, step) = lines(n); ((y - y0).max(0) / step).min(n as i32 - 1) as usize }
/// How many lines one press or notch moves, from how many came in quick succession.
fn pace(run: u32) -> usize { match run { 0..=9 => 1, 10..=24 => 2, _ => 3 } }

#[derive(Default)]
pub struct Strip {
    /// How far the letters are out, where the wave and the mark are, and the large letter beside them.
    show: Spring, hand: Spring, mark: Spring, big: Spring, count: usize,
    /// The button is held on the letters.
    pub drag: bool,
    /// Since when and from which height the pointer is on them, and whether it pulls the list already.
    inside: Option<(Instant, i32)>, live: bool,
    /// The last quick move, and the run of presses or notches: direction, time, how many.
    quick: Option<Instant>, run: Option<(bool, Instant, u32)>,
}
impl Strip {
    /// Counts presses that follow each other within `gap`; how many lines to move this time.
    pub fn hurry(&mut self, down: bool, gap: u64) -> usize {
        let now = Instant::now();
        let n = match self.run { Some((d, t, n)) if d == down && t.elapsed() < Duration::from_millis(gap) => n + 1, _ => 0 };
        self.run = Some((down, now, n)); if n > 5 { self.quick = Some(now); } pace(n)
    }
}
impl App {
    fn letters(&mut self) -> usize { if !self.bare() || self.menu.is_some() { return 0; } let n = self.page_mut().map_or(0, |p| p.letters.len()); if n > 1 { n } else { 0 } }
    fn strip_go(&mut self, n: usize) {
        self.on_tabs = false; self.notice.clear(); let Some(p) = self.page_mut() else { return };
        if p.rail != Some(n) || p.on_buttons { p.on_buttons = false; p.jump(n); self.focus_at = Instant::now(); }
    }
    /// The pointer moved. True while the letters hold on to it.
    pub fn strip_motion(&mut self) -> bool {
        let n = self.letters(); let y = self.mouse.1;
        if n == 0 { self.strip.drag = false; self.strip.inside = None; return false; }
        if self.strip.drag { self.strip.inside.get_or_insert((Instant::now(), y)); self.strip_go(letter_at(y, n)); return true; }
        if !matches!(self.hover, Some(Hit::Letter(_))) {
            if self.strip.inside.take().is_some() { self.strip.live = false; if let Some(p) = self.page_mut() { p.rail = None; } }
            return false;
        }
        // Whoever only parks the pointer at the edge moves nothing; sliding along the letters does.
        let (since, from) = *self.strip.inside.get_or_insert((Instant::now(), y));
        if (y - from).abs() > lines(n).1 * 5 / 4 && since.elapsed() > Duration::from_millis(150) { self.strip.live = true; }
        if self.strip.live { self.strip_go(letter_at(y, n)); }
        true
    }
    pub fn strip_press(&mut self) { let n = self.letters(); if n > 0 { self.strip.drag = true; self.strip.live = true; self.strip_go(letter_at(self.mouse.1, n)); } }
    /// The wheel: letter by letter on the letters, else line by line and faster when turned quickly. False if this page has none.
    pub fn strip_wheel(&mut self, dir: i32) -> bool {
        let n = self.letters(); if n == 0 { return false; }
        if self.pointer && matches!(self.hover, Some(Hit::Letter(_))) {
            let Some(p) = self.page_mut() else { return false }; let l = p.focused().map(|i| i.letter);
            let at = p.rail.or_else(|| p.letters.iter().position(|x| Some(x.0) == l)).unwrap_or(0);
            // Afterwards the list stays there until the pointer slides on.
            self.strip.live = false; self.strip.inside = Some((Instant::now(), self.mouse.1)); self.strip_go((at as i32 + dir).clamp(0, n as i32 - 1) as usize); return true;
        }
        let k = self.strip.hurry(dir > 0, 110); let Some(p) = self.page_mut() else { return false }; p.rail = None;
        let mut moved = false; for _ in 0..k { moved |= p.wheel(dir); } if moved { self.focus_at = Instant::now(); self.rest = true; } true
    }
    pub fn draw_strip(&mut self, page: &Page) {
        let n = page.letters.len(); if n < 2 { self.strip = Strip::default(); return; }
        if !self.pointer { self.strip.drag = false; self.strip.inside = None; self.strip.live = false; }
        let (y0, step) = lines(n); let mid = |k: usize| y0 + k as i32 * step + step / 2;
        let l = page.focused().map(|i| i.letter); let cur = page.rail.unwrap_or_else(|| page.letters.iter().position(|x| Some(x.0) == l).unwrap_or(0));
        let over = self.strip.drag || self.strip.inside.is_some(); let keys = page.rail.is_some() && !self.on_tabs && !over;
        let fast = self.strip.quick.is_some_and(|t| t.elapsed() < Duration::from_millis(700)) || self.rolls();
        let (hand, dt) = (if over { self.mouse.1.clamp(mid(0), mid(n - 1)) } else { mid(cur) } as f32, self.dt); let s = &mut self.strip;
        if s.count != n { *s = Strip { count: n, hand: Spring::at(hand), mark: Spring::at(mid(cur) as f32), ..Strip::default() }; }
        // From rest the wave starts where the pointer is instead of rushing there.
        if s.show.x < 0.02 { s.hand = Spring::at(hand); }
        let mut m = s.show.go(if over || keys { 1.0 } else if fast { 0.6 } else { 0.0 }, dt, 16.0, 0.85);
        m |= s.hand.go(hand, dt, 34.0, 1.0); m |= s.mark.go(mid(cur) as f32, dt, if over { 48.0 } else { 26.0 }, 0.85);
        m |= s.big.go(if s.drag || s.live || keys || fast { 1.0 } else { 0.0 }, dt, 18.0, 0.75);
        let (show, hand, mark, big) = (s.show.x.clamp(0.0, 1.1), s.hand.x, s.mark.x, s.big.x); if m || fast { self.moving = true; }
        // How much a height belongs to the wave, and where it moves aside to.
        let wave = |y: f32| { let d = (y - hand) / (step as f32 * 1.7); (-d * d).exp() * show };
        let aside = |y: f32| y + ((y - hand) / (step as f32 * 1.3)).tanh() * step as f32 * 0.5 * show;
        let lit = show.min(1.0);
        self.g.round(box_at(MID - 28, y0 - 22, 56, step * n as i32 + 44), 28, Color { r: 20, g: 20, b: 24, a: (150.0 * lit) as u8 }); self.g.rim(box_at(MID - 28, y0 - 22, 56, step * n as i32 + 44), 28, lit);
        let w = wave(mark); let pill = box_at(MID - 20 - (24.0 * w) as i32, aside(mark) as i32 - 18, 40, 36); let a = accent();
        self.g.zoom(pill, 1.0 + 0.4 * w); self.g.round(pill, 18, if over || keys { a } else { fade(WHITE, 0.16 + 0.1 * lit) });
        for (k, (l, _)) in page.letters.iter().enumerate() {
            let y = mid(k) as f32; let w = wave(y); let on = k == cur;
            // Drawn large and scaled down, so that growing is smooth.
            let d = box_at(MID - 24 - (24.0 * w) as i32, aside(y) as i32 - 24, 48, 48); self.g.zoom(d, mix(0.5, 0.9, w));
            let under = (mark - y).abs() < step as f32 * 0.45; let c = if on && under && (over || keys) { ink() } else if on { WHITE } else { fade(WHITE, 0.4 + 0.25 * lit + 0.35 * w) };
            self.g.print(&l.to_string(), d.x + 24, d.y - 2, 42, true, c, 1); self.g.zoom(d, 1.0);
            let (top, end) = (if k == 0 { y0 - 24 } else { y0 + k as i32 * step }, if k + 1 == n { H } else { y0 + (k as i32 + 1) * step });
            self.hits.push((box_at(W - REACH, top, REACH, end - top), Hit::Letter(k)));
        }
        if big > 0.02 {
            let d = box_at(W - 250, (if over { hand } else { mark }) as i32 - 64, 128, 128); let d = Rect { y: d.y.clamp(90, H - 160), ..d };
            self.g.zoom(d, mix(0.6, 1.0, big)); let a = big.min(1.0); self.g.shadow(d, 0.6 * a); self.g.pane(d, 34, Color { r: 50, g: 50, b: 56, a: 242 }, a);
            self.g.print(&page.letters[cur].0.to_string(), d.x + 64, d.y + 16, 78, true, fade(WHITE, a), 1); self.g.zoom(d, 1.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn finds_letters() {
        for n in [2, 20, 27] { let (y0, step) = lines(n); for k in 0..n { assert_eq!(letter_at(y0 + k as i32 * step + step / 2, n), k); } assert_eq!((letter_at(0, n), letter_at(H, n)), (0, n - 1)); }
    }
    #[test] fn hurries() {
        let mut s = Strip::default(); let l: Vec<usize> = (0..30).map(|_| s.hurry(true, 5000)).collect();
        assert_eq!((l[0], l[9], l[10], l[29]), (1, 1, 2, 3)); assert_eq!(s.hurry(false, 5000), 1);
    }
}
