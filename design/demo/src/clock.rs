//! Recording only: a clock that stands still until the recorder moves it, picture by picture.
use std::{ops::{Add, AddAssign, Sub, SubAssign}, sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed}, time::Duration};
static AT: AtomicU64 = AtomicU64::new(1_000_000_000_000);
pub static REEL: AtomicBool = AtomicBool::new(false);
pub fn reel() -> bool { REEL.load(Relaxed) }
/// A camera picture is wanted: no more recording, the clock runs by itself from now on.
pub fn free() { if REEL.swap(false, Relaxed) { std::thread::spawn(|| { let (from, t) = (AT.load(Relaxed), std::time::Instant::now()); loop { AT.store(from + t.elapsed().as_micros() as u64, Relaxed); std::thread::sleep(Duration::from_millis(2)); } }); } }
pub fn step(us: u64) { AT.fetch_add(us, Relaxed); }
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Hash)]
pub struct Instant(u64);
impl Instant {
    pub fn now() -> Self { Instant(AT.load(Relaxed)) }
    pub fn elapsed(&self) -> Duration { Duration::from_micros(AT.load(Relaxed).saturating_sub(self.0)) }
    pub fn duration_since(&self, o: Instant) -> Duration { Duration::from_micros(self.0.saturating_sub(o.0)) }
    pub fn saturating_duration_since(&self, o: Instant) -> Duration { self.duration_since(o) }
    pub fn checked_sub(&self, d: Duration) -> Option<Instant> { self.0.checked_sub(d.as_micros() as u64).map(Instant) }
}
impl Add<Duration> for Instant { type Output = Instant; fn add(self, d: Duration) -> Instant { Instant(self.0 + d.as_micros() as u64) } }
impl Sub<Duration> for Instant { type Output = Instant; fn sub(self, d: Duration) -> Instant { Instant(self.0 - d.as_micros() as u64) } }
impl Sub<Instant> for Instant { type Output = Duration; fn sub(self, o: Instant) -> Duration { self.duration_since(o) } }
impl AddAssign<Duration> for Instant { fn add_assign(&mut self, d: Duration) { *self = *self + d; } }
impl SubAssign<Duration> for Instant { fn sub_assign(&mut self, d: Duration) { *self = *self - d; } }
