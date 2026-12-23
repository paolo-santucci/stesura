//! Pure debounce policy for background flushes.
//!
//! The schedule never reads a clock and does no I/O: the caller passes the
//! `Instant` of every event. A flush is due at the earlier of 800 ms after the
//! last edit and 5000 ms after the first unflushed edit (FR-16, NFR-05); the
//! 5000 ms bound is inclusive (OQ-M5-32). After a failed flush a retry is due
//! 800 ms later and again 800 ms after each further failure (M5D-08).

use std::time::{Duration, Instant};

/// Quiet period after the last edit before a flush is due.
const QUIET_PERIOD: Duration = Duration::from_millis(800);
/// Longest time an edit may stay unflushed under continuous typing.
const MAX_UNFLUSHED: Duration = Duration::from_millis(5000);
/// Interval between retries after a failed flush.
const RETRY_INTERVAL: Duration = Duration::from_millis(800);

/// When the next flush of unsaved edits is due.
#[derive(Clone, Debug, Default)]
pub struct FlushSchedule {
    last_edit: Option<Instant>,
    first_unflushed: Option<Instant>,
    retry_at: Option<Instant>,
    suspended: bool,
}

impl FlushSchedule {
    /// A clean schedule with no deadline.
    pub fn new() -> Self {
        Self::default()
    }

    /// Records an edit at `now`. The first edit since the last durable flush
    /// starts the 5000 ms window; later edits only move the quiet period.
    pub fn note_edit(&mut self, now: Instant) {
        self.last_edit = Some(now);
        if self.first_unflushed.is_none() {
            self.first_unflushed = Some(now);
        }
    }

    /// The instant the next flush is due, or `None` when clean or suspended.
    /// A pending retry takes precedence over the edit-based deadline. An
    /// instant that would overflow is treated as absent, never as a panic.
    pub fn due_at(&self) -> Option<Instant> {
        if self.suspended {
            return None;
        }
        if self.retry_at.is_some() {
            return self.retry_at;
        }
        let quiet_deadline = self.last_edit?.checked_add(QUIET_PERIOD);
        let cap_deadline = self.first_unflushed?.checked_add(MAX_UNFLUSHED);
        match (quiet_deadline, cap_deadline) {
            (Some(quiet), Some(cap)) => Some(quiet.min(cap)),
            (Some(only), None) | (None, Some(only)) => Some(only),
            (None, None) => None,
        }
    }

    /// Whether a flush is due at `now` (inclusive of the deadline).
    pub fn is_due(&self, now: Instant) -> bool {
        self.due_at().is_some_and(|due| now >= due)
    }

    /// Records a failed flush at `now`: the next attempt is due 800 ms later.
    /// The edits stay unflushed.
    pub fn record_failure(&mut self, now: Instant) {
        self.retry_at = now.checked_add(RETRY_INTERVAL);
    }

    /// Makes the pending flush due at `now`, ahead of its deadline. It does
    /// nothing when no edit is pending or the schedule is suspended, so a
    /// request never overrides the stop after an external change or an
    /// unrecoverable failure (M5D-08).
    pub fn make_due(&mut self, now: Instant) {
        if self.suspended || !self.is_dirty() {
            return;
        }
        self.retry_at = Some(now);
    }

    /// Stops all deadlines while an external change or an unrecoverable
    /// failure needs a decision. Unflushed edits stay counted as dirty.
    pub fn suspend(&mut self) {
        self.suspended = true;
    }

    /// Lifts [`suspend`](Self::suspend); the previous deadline applies again.
    pub fn resume(&mut self) {
        self.suspended = false;
    }

    /// Forgets all unflushed edits and any retry after a durable flush.
    pub fn clear(&mut self) {
        self.last_edit = None;
        self.first_unflushed = None;
        self.retry_at = None;
    }

    /// Whether any edit is not yet durable.
    pub fn is_dirty(&self) -> bool {
        self.last_edit.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editing_session::clock::{Clock, ManualClock};

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    #[test]
    fn clean_schedule_has_no_deadline() {
        let schedule = FlushSchedule::new();
        assert_eq!(schedule.due_at(), None);
        assert!(!schedule.is_dirty());
    }

    #[test]
    fn one_edit_is_due_800_ms_later_and_not_at_799() {
        let clock = ManualClock::new();
        let t0 = clock.now();
        let mut schedule = FlushSchedule::new();
        schedule.note_edit(t0);
        assert_eq!(schedule.due_at(), Some(t0 + ms(800)));
        assert!(!schedule.is_due(t0 + ms(799)));
        assert!(schedule.is_due(t0 + ms(800)));
    }

    #[test]
    fn a_later_edit_moves_the_quiet_deadline() {
        let clock = ManualClock::new();
        let t0 = clock.now();
        let mut schedule = FlushSchedule::new();
        schedule.note_edit(t0);
        schedule.note_edit(t0 + ms(500));
        assert_eq!(schedule.due_at(), Some(t0 + ms(1300)));
    }

    #[test]
    fn continuous_typing_is_capped_inclusively_at_5000_ms() {
        let clock = ManualClock::new();
        let t0 = clock.now();
        let mut schedule = FlushSchedule::new();
        let mut at = 0;
        while at <= 4600 {
            schedule.note_edit(t0 + ms(at));
            at += 500;
        }
        assert_eq!(schedule.due_at(), Some(t0 + ms(5000)));
        assert!(!schedule.is_due(t0 + ms(4999)));
        assert!(schedule.is_due(t0 + ms(5000)));
    }

    #[test]
    fn clear_removes_deadline_and_dirtiness() {
        let clock = ManualClock::new();
        let t0 = clock.now();
        let mut schedule = FlushSchedule::new();
        schedule.note_edit(t0);
        schedule.record_failure(t0 + ms(800));
        schedule.clear();
        assert_eq!(schedule.due_at(), None);
        assert!(!schedule.is_dirty());
        schedule.note_edit(t0 + ms(9000));
        assert_eq!(schedule.due_at(), Some(t0 + ms(9800)));
    }

    #[test]
    fn failures_retry_every_800_ms_and_stay_dirty() {
        let clock = ManualClock::new();
        let t0 = clock.now();
        let mut schedule = FlushSchedule::new();
        schedule.note_edit(t0);
        let mut attempts = 0;
        let mut now = t0;
        for _ in 0..10 {
            now += ms(800);
            assert!(schedule.is_due(now));
            attempts += 1;
            schedule.record_failure(now);
            assert_eq!(schedule.due_at(), Some(now + ms(800)));
            assert!(!schedule.is_due(now + ms(799)));
            assert!(schedule.is_dirty());
        }
        assert_eq!(attempts, 10);
    }

    #[test]
    fn suspend_hides_the_deadline_until_resume() {
        let clock = ManualClock::new();
        let t0 = clock.now();
        let mut schedule = FlushSchedule::new();
        schedule.note_edit(t0);
        schedule.suspend();
        assert_eq!(schedule.due_at(), None);
        assert!(!schedule.is_due(t0 + ms(60_000)));
        assert!(schedule.is_dirty());
        schedule.resume();
        assert_eq!(schedule.due_at(), Some(t0 + ms(800)));
    }

    #[test]
    fn a_huge_clock_jump_does_not_overflow() {
        let clock = ManualClock::new();
        let t0 = clock.now();
        clock.advance(Duration::from_secs(u64::MAX / 4));
        let mut schedule = FlushSchedule::new();
        schedule.note_edit(clock.now());
        schedule.record_failure(clock.now());
        let _ = schedule.due_at();
        assert!(t0 <= clock.now());
    }

    #[test]
    fn make_due_brings_a_pending_deadline_to_now() {
        let clock = ManualClock::new();
        let mut schedule = FlushSchedule::new();
        schedule.note_edit(clock.now());
        let now = clock.now() + ms(10);
        assert!(!schedule.is_due(now));
        schedule.make_due(now);
        assert!(schedule.is_due(now));
    }

    #[test]
    fn make_due_does_nothing_when_clean_or_suspended() {
        let clock = ManualClock::new();
        let mut schedule = FlushSchedule::new();
        schedule.make_due(clock.now());
        assert_eq!(schedule.due_at(), None);
        schedule.note_edit(clock.now());
        schedule.suspend();
        schedule.make_due(clock.now());
        assert_eq!(schedule.due_at(), None);
        schedule.resume();
        assert_eq!(schedule.due_at(), Some(clock.now() + ms(800)));
    }
}
