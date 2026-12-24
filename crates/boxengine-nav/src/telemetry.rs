//! Monotonic timestamp used **only** for path-search telemetry.
//!
//! `std::time::Instant::now()` panics on `wasm32-unknown-unknown` ("time not
//! implemented on this platform"), so the telemetry clock is a shim instead of
//! the std type:
//!
//! - native targets: micros since the first call in this process;
//! - `wasm32`: the clock is absent, every read is `0`, so `elapsed_us == 0`
//!   means **"not measured"**, never "instant".
//!
//! Nothing in path finding depends on the value; it is reported, not used.

use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Instant(u64);

impl Instant {
    #[inline]
    pub fn now() -> Self {
        Self(now_us())
    }

    #[inline]
    pub fn elapsed(&self) -> Duration {
        Duration::from_micros(now_us().saturating_sub(self.0))
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn now_us() -> u64 {
    use std::sync::OnceLock;
    use std::time::Instant as StdInstant;
    static START: OnceLock<StdInstant> = OnceLock::new();
    START.get_or_init(StdInstant::now).elapsed().as_micros() as u64
}

#[cfg(target_arch = "wasm32")]
fn now_us() -> u64 {
    0
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;

    #[test]
    fn elapsed_is_monotonic_and_non_decreasing() {
        let a = Instant::now();
        std::thread::sleep(Duration::from_millis(2));
        let b = Instant::now();
        assert!(a.elapsed() >= Duration::from_millis(2));
        assert!(b.elapsed() <= a.elapsed());
    }
}
