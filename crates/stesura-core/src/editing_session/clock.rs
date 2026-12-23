//! Time source for the session, replaceable in tests.
//!
//! This is the only file of the session that reads the system clock (NFR-09).
//! Everything else receives `Instant` values from a [`Clock`], so debounce and
//! grouping tests advance time explicitly and never sleep.

// Not yet read by the session; TASK-21 and TASK-23 wire it in.
#![allow(dead_code)]

use std::time::Instant;

/// A monotonic time source shared between the session and its tests.
pub trait Clock: Send + Sync {
    /// Monotonic now. Production reads `Instant::now()`; tests advance a
    /// manual clock.
    fn now(&self) -> Instant;
}

/// The production clock: a thin wrapper over [`Instant::now`].
#[derive(Clone, Copy, Debug, Default)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> Instant {
        Instant::now()
    }
}

/// Test clock that only moves when told to.
#[cfg(test)]
pub(crate) struct ManualClock {
    now: std::sync::Mutex<Instant>,
}

#[cfg(test)]
impl ManualClock {
    /// Starts at the current system instant, which serves as the origin t0.
    pub(crate) fn new() -> Self {
        Self {
            now: std::sync::Mutex::new(Instant::now()),
        }
    }

    /// Moves the clock forward by exactly `by` (zero is allowed).
    pub(crate) fn advance(&self, by: std::time::Duration) {
        let mut now = self.now.lock().expect("manual clock lock");
        *now += by;
    }
}

#[cfg(test)]
impl Clock for ManualClock {
    fn now(&self) -> Instant {
        *self.now.lock().expect("manual clock lock")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::time::Duration;

    #[test]
    fn system_clock_never_decreases() {
        let clock = SystemClock;
        let mut previous = clock.now();
        for _ in 0..1000 {
            let next = clock.now();
            assert!(next >= previous);
            previous = next;
        }
    }

    #[test]
    fn manual_clock_advances_by_exactly_the_given_duration() {
        let clock = ManualClock::new();
        let t0 = clock.now();
        clock.advance(Duration::from_millis(250));
        assert_eq!(clock.now(), t0 + Duration::from_millis(250));
        clock.advance(Duration::ZERO);
        assert_eq!(clock.now(), t0 + Duration::from_millis(250));
    }

    #[test]
    fn clocks_are_usable_as_shared_trait_objects() {
        fn assert_send_sync<T: Send + Sync>(_: &T) {}
        let system: Arc<dyn Clock> = Arc::new(SystemClock);
        let manual: Arc<dyn Clock> = Arc::new(ManualClock::new());
        assert_send_sync(&system);
        assert_send_sync(&manual);
    }
}
