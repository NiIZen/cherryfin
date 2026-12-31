//! Tabs open by pointing at them. Whoever only crosses the bar on the way elsewhere must not turn the page.
use std::time::{Duration, Instant};

/// Holding still that long means this tab; a hand that keeps moving within it gets there a little later.
const STILL: Duration = Duration::from_millis(150);
const INSIDE: Duration = Duration::from_millis(380);
/// Smaller movements count as holding still.
const CALM: i32 = 14;
/// How far the pointer has to go once the bar has rolled in under it.
const AWAY: i32 = 32;

#[derive(Default)]
pub struct Aim { on: Option<(usize, Instant)>, still: Option<((i32, i32), Instant)>, block: Option<(i32, i32)> }
fn far(a: (i32, i32), b: (i32, i32), by: i32) -> bool { (a.0 - b.0).pow(2) + (a.1 - b.1).pow(2) > by * by }
impl Aim {
    /// The page moves under the resting pointer: what comes to lie there was not chosen.
    pub fn rolled(&mut self, at: (i32, i32)) { self.off(); self.block = Some(at); }
    pub fn off(&mut self) { self.on = None; self.still = None; }
    /// False as long as the tab only came to lie under the pointer.
    pub fn over(&mut self, tab: usize, at: (i32, i32), now: Instant) -> bool {
        if self.block.is_some_and(|b| !far(at, b, AWAY)) { return false; } self.block = None;
        if self.on.is_none_or(|o| o.0 != tab) { self.on = Some((tab, now)); self.still = None; }
        if self.still.is_none_or(|s| far(at, s.0, CALM)) { self.still = Some((at, now)); }
        true
    }
    /// The tab to open now, named once.
    pub fn due(&mut self, now: Instant) -> Option<usize> {
        let ((tab, since), (_, still)) = (self.on?, self.still?);
        if now - still < STILL && now - since < INSIDE { return None; } self.still = None; self.block = None; Some(tab)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn ms(n: u64) -> Duration { Duration::from_millis(n) }
    #[test] fn pointing_opens_crossing_does_not() {
        let t = Instant::now(); let mut a = Aim::default();
        // Straight across three tabs in 300 ms.
        for n in 0..30 { a.over(n / 10, (600 + n as i32 * 16, 66), t + ms(n as u64 * 10)); assert_eq!(a.due(t + ms(n as u64 * 10)), None); }
        // Coming to rest, trembling a little, opens the last one, and only once.
        for n in 30..60 { a.over(2, (1064 + n % 3, 66), t + ms(n as u64 * 10)); if let Some(x) = a.due(t + ms(n as u64 * 10)) { assert_eq!((x, n >= 44), (2, true)); a.off(); return; } }
        panic!("never opened");
    }
    #[test] fn a_moving_hand_gets_there() {
        let t = Instant::now(); let mut a = Aim::default(); let mut got = None;
        for n in 0..60u64 { a.over(1, (600 + (n as i32 % 6) * 20, 66), t + ms(n * 10)); if a.due(t + ms(n * 10)).is_some() { got = Some(n); break; } }
        assert_eq!(got, Some(38));
    }
    #[test] fn rolled_in_is_not_chosen() {
        let t = Instant::now(); let mut a = Aim::default(); a.rolled((800, 50));
        assert!(!a.over(1, (810, 55), t)); assert_eq!(a.due(t + ms(900)), None);
        assert!(a.over(1, (850, 60), t + ms(900))); assert_eq!(a.due(t + ms(1100)), Some(1)); assert_eq!(a.due(t + ms(2000)), None);
    }
}
