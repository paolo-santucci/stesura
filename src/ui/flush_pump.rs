//! Deadline timer and poll for the background flush.
//!
//! The pump is one `glib::timeout_add_local_once` armed at the session's
//! `next_flush_deadline`. It is re-armed after every state-changing session
//! call and after each `poll`, and it hands the polled [`FlushState`] to the
//! banner and the corner status as a [`FlushSnapshot`] (M6D-16, FR-15, FR-16).
//!
//! Close and library return use [`FlushPump::wait_clean`]: it requests a
//! flush and polls through the main loop for at most the budget, so the page
//! stays responsive. Interface code never calls `flush_and_wait`, which blocks.
//!
//! The decisions ([`decide_pump`], [`CleanWait`]) are pure and take the clock as
//! a parameter; only [`FlushPump`] touches GLib.

use gtk::glib;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};
use stesura_core::editing_session::{EditingSession, FlushState, StorageFailure};

/// Longest wait for a clean session when the window closes (OQ-M6-06).
pub(super) const CLOSE_BUDGET: Duration = Duration::from_secs(2);

/// Pause between two polls while [`FlushPump::wait_clean`] waits.
const WAIT_POLL_INTERVAL: Duration = Duration::from_millis(25);

/// What the pump does with its timer after a state change or a poll.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum PumpDecision {
    /// Fire once after this long (zero when the deadline has passed).
    Arm(Duration),
    /// Leave the timer off.
    Disarm,
}

/// Decides the timer for the session's current state.
///
/// * `state`: the session's flush state.
/// * `deadline`: its `next_flush_deadline`.
/// * `now`: the caller's clock reading.
///
/// After `ExternalChange` and `Unrecoverable` it never arms: those wait for
/// the author and are not retried automatically (FR-67), whatever deadline the
/// session reports.
pub(super) fn decide_pump(
    state: &FlushState,
    deadline: Option<Instant>,
    now: Instant,
) -> PumpDecision {
    let waits_for_author = matches!(
        state,
        FlushState::Failed(StorageFailure::ExternalChange | StorageFailure::Unrecoverable { .. })
    );
    if waits_for_author {
        return PumpDecision::Disarm;
    }
    match deadline {
        Some(at) => PumpDecision::Arm(at.saturating_duration_since(now)),
        None => PumpDecision::Disarm,
    }
}

/// The flush state as the banner and the corner status read it. The class of a
/// failure is not carried: the banner reads it from the session's `FlushState`
/// on every poll (FR-62), so a copy here could only go stale.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum FlushSnapshot {
    /// Every edit is durable.
    Saved,
    /// Edits wait for a flush, or one is running.
    Saving,
    /// The last flush failed.
    Failed,
}

impl FlushSnapshot {
    /// Maps a polled state to its snapshot.
    pub(super) fn from_state(state: &FlushState) -> Self {
        match state {
            FlushState::Clean => Self::Saved,
            FlushState::Dirty => Self::Saving,
            FlushState::Failed(_) => Self::Failed,
        }
    }
}

/// How a wait for a clean session ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum WaitOutcome {
    /// Every edit is durable.
    Clean,
    /// A flush failed; the text is not durable.
    Failed,
    /// The budget passed with the text still not durable.
    TimedOut,
}

/// The budget of one wait for `Clean`, with the clock injected by the caller.
#[derive(Clone, Copy, Debug)]
pub(super) struct CleanWait {
    expires: Instant,
}

impl CleanWait {
    /// Starts a wait of `budget` from `start`.
    pub(super) fn new(budget: Duration, start: Instant) -> Self {
        Self {
            expires: start + budget,
        }
    }

    /// Reads one poll: `Some` when the wait is over, `None` to keep waiting.
    ///
    /// The state is judged before the clock, so a flush that completes exactly
    /// at the budget is `Clean`, not `TimedOut`. The first failure ends the
    /// wait: nothing is retried automatically here.
    pub(super) fn step(&mut self, state: &FlushState, now: Instant) -> Option<WaitOutcome> {
        match state {
            FlushState::Clean => Some(WaitOutcome::Clean),
            FlushState::Failed(_) => Some(WaitOutcome::Failed),
            FlushState::Dirty if now >= self.expires => Some(WaitOutcome::TimedOut),
            FlushState::Dirty => None,
        }
    }
}

/// The part of the editing session the pump drives.
///
/// A trait so the pump is testable without a book on disk; the session is the
/// only production implementor.
pub(super) trait FlushHost {
    /// The current flush state.
    fn flush_state(&self) -> FlushState;
    /// Drains a finished flush and starts one that is due; never blocks.
    fn poll(&mut self) -> FlushState;
    /// Makes a pending flush due now and starts it; never blocks.
    fn request_flush(&mut self) -> FlushState;
    /// When `poll` must be called next.
    fn next_flush_deadline(&self) -> Option<Instant>;
}

impl FlushHost for EditingSession {
    fn flush_state(&self) -> FlushState {
        EditingSession::flush_state(self).clone()
    }
    fn poll(&mut self) -> FlushState {
        EditingSession::poll(self).clone()
    }
    fn request_flush(&mut self) -> FlushState {
        EditingSession::request_flush(self).clone()
    }
    fn next_flush_deadline(&self) -> Option<Instant> {
        EditingSession::next_flush_deadline(self)
    }
}

/// Owns the one flush timer of a book.
///
/// Main thread only. No host borrow is held while a callback runs, so a
/// snapshot or completion callback may call back into the host.
pub(super) struct FlushPump<H: FlushHost + 'static> {
    host: Rc<RefCell<H>>,
    on_snapshot: Rc<dyn Fn(FlushSnapshot)>,
    source: RefCell<Option<glib::SourceId>>,
    waiting: Cell<bool>,
}

impl<H: FlushHost + 'static> FlushPump<H> {
    /// Creates a disarmed pump; `on_snapshot` receives every polled state.
    pub(super) fn new(host: Rc<RefCell<H>>, on_snapshot: Rc<dyn Fn(FlushSnapshot)>) -> Rc<Self> {
        Rc::new(Self {
            host,
            on_snapshot,
            source: RefCell::new(None),
            waiting: Cell::new(false),
        })
    }

    /// Re-arms the timer from the session's state. Call it after every
    /// state-changing session call. It does nothing during a wait, which polls
    /// by itself and re-arms the pump when it ends.
    pub(super) fn rearm(self: &Rc<Self>) {
        if self.waiting.get() {
            return;
        }
        if let Some(old) = self.source.borrow_mut().take() {
            old.remove();
        }
        let (state, deadline) = {
            let host = self.host.borrow();
            (host.flush_state(), host.next_flush_deadline())
        };
        let PumpDecision::Arm(after) = decide_pump(&state, deadline, Instant::now()) else {
            return;
        };
        let pump = Rc::downgrade(self);
        let id = glib::timeout_add_local_once(after, move || {
            let Some(pump) = pump.upgrade() else {
                return;
            };
            // The source has fired and removed itself: forget its id.
            pump.source.borrow_mut().take();
            let state = pump.host.borrow_mut().poll();
            (pump.on_snapshot)(FlushSnapshot::from_state(&state));
            pump.rearm();
        });
        *self.source.borrow_mut() = Some(id);
    }

    /// Makes a pending flush due now without blocking: window deactivation,
    /// "Try again" (FR-16, FR-63).
    pub(super) fn request_flush(self: &Rc<Self>) {
        let state = self.host.borrow_mut().request_flush();
        (self.on_snapshot)(FlushSnapshot::from_state(&state));
        self.rearm();
    }

    /// Requests a flush and waits for `Clean` through the main loop for at most
    /// `budget`, then calls `done` once. The page stays responsive meanwhile.
    ///
    /// One wait at a time: the caller (close, library return) does not start a
    /// second one before `done` runs.
    pub(super) fn wait_clean(
        self: &Rc<Self>,
        budget: Duration,
        done: impl FnOnce(WaitOutcome) + 'static,
    ) {
        debug_assert!(!self.waiting.get(), "one wait at a time");
        self.waiting.set(true);
        if let Some(old) = self.source.borrow_mut().take() {
            old.remove();
        }
        let state = self.host.borrow_mut().request_flush();
        let wait = CleanWait::new(budget, Instant::now());
        self.wait_step(wait, state, Box::new(done));
    }

    /// Judges one polled state; ends the wait or schedules the next poll.
    fn wait_step(
        self: &Rc<Self>,
        mut wait: CleanWait,
        state: FlushState,
        done: Box<dyn FnOnce(WaitOutcome)>,
    ) {
        (self.on_snapshot)(FlushSnapshot::from_state(&state));
        if let Some(outcome) = wait.step(&state, Instant::now()) {
            self.waiting.set(false);
            done(outcome);
            self.rearm();
            return;
        }
        let pump = Rc::clone(self);
        let id = glib::timeout_add_local_once(WAIT_POLL_INTERVAL, move || {
            pump.source.borrow_mut().take();
            let state = pump.host.borrow_mut().poll();
            pump.wait_step(wait, state, done);
        });
        *self.source.borrow_mut() = Some(id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use stesura_core::Error;

    const BUDGET: Duration = Duration::from_secs(2);

    fn unrecoverable() -> StorageFailure {
        StorageFailure::Unrecoverable {
            cause: Arc::new(Error::Serialization),
        }
    }

    #[test]
    fn dirty_state_with_a_deadline_arms_the_timer_for_the_remaining_time() {
        let now = Instant::now();
        let decision = decide_pump(
            &FlushState::Dirty,
            Some(now + Duration::from_millis(800)),
            now,
        );
        assert_eq!(decision, PumpDecision::Arm(Duration::from_millis(800)));
    }

    #[test]
    fn a_deadline_in_the_past_arms_for_zero_never_negative() {
        let now = Instant::now();
        let decision = decide_pump(&FlushState::Dirty, Some(now), now + Duration::from_secs(1));
        assert_eq!(decision, PumpDecision::Arm(Duration::ZERO));
    }

    #[test]
    fn clean_state_disarms() {
        let now = Instant::now();
        assert_eq!(
            decide_pump(&FlushState::Clean, None, now),
            PumpDecision::Disarm
        );
    }

    #[test]
    fn dirty_state_without_a_deadline_disarms() {
        let now = Instant::now();
        assert_eq!(
            decide_pump(&FlushState::Dirty, None, now),
            PumpDecision::Disarm
        );
    }

    #[test]
    fn external_change_never_arms_even_with_a_deadline() {
        let now = Instant::now();
        let state = FlushState::Failed(StorageFailure::ExternalChange);
        assert_eq!(decide_pump(&state, Some(now), now), PumpDecision::Disarm);
    }

    #[test]
    fn unrecoverable_never_arms_even_with_a_deadline() {
        let now = Instant::now();
        let state = FlushState::Failed(unrecoverable());
        assert_eq!(decide_pump(&state, Some(now), now), PumpDecision::Disarm);
    }

    #[test]
    fn retryable_failure_arms_for_its_retry_deadline() {
        let now = Instant::now();
        let state = FlushState::Failed(StorageFailure::RecoveryRequired { recovered: true });
        let decision = decide_pump(&state, Some(now + Duration::from_secs(5)), now);
        assert_eq!(decision, PumpDecision::Arm(Duration::from_secs(5)));
    }

    /// One value of every failure class, so no class falls out of a mapping.
    fn every_failure_class() -> Vec<StorageFailure> {
        vec![
            StorageFailure::ExternalChange,
            StorageFailure::NothingWritten {
                cause: Arc::new(Error::Serialization),
            },
            StorageFailure::PartiallyPublished { recovered: false },
            StorageFailure::RecoveryRequired { recovered: true },
            unrecoverable(),
        ]
    }

    #[test]
    fn every_failure_class_is_a_failed_snapshot() {
        for failure in every_failure_class() {
            assert_eq!(
                FlushSnapshot::from_state(&FlushState::Failed(failure)),
                FlushSnapshot::Failed
            );
        }
    }

    #[test]
    fn every_failure_class_ends_a_wait_as_failed() {
        let start = Instant::now();
        for failure in every_failure_class() {
            let mut wait = CleanWait::new(BUDGET, start);
            let outcome = wait.step(&FlushState::Failed(failure), start);
            assert_eq!(outcome, Some(WaitOutcome::Failed));
        }
    }

    #[test]
    fn snapshot_maps_each_state() {
        assert_eq!(
            FlushSnapshot::from_state(&FlushState::Clean),
            FlushSnapshot::Saved
        );
        assert_eq!(
            FlushSnapshot::from_state(&FlushState::Dirty),
            FlushSnapshot::Saving
        );
        assert_eq!(
            FlushSnapshot::from_state(&FlushState::Failed(StorageFailure::ExternalChange)),
            FlushSnapshot::Failed
        );
    }

    #[test]
    fn wait_completing_at_half_a_second_is_clean() {
        let start = Instant::now();
        let mut wait = CleanWait::new(BUDGET, start);
        assert!(wait
            .step(&FlushState::Dirty, start + Duration::from_millis(400))
            .is_none());
        let outcome = wait.step(&FlushState::Clean, start + Duration::from_millis(500));
        assert!(matches!(outcome, Some(WaitOutcome::Clean)));
    }

    #[test]
    fn wait_that_never_completes_times_out_at_the_budget() {
        let start = Instant::now();
        let mut wait = CleanWait::new(BUDGET, start);
        let before = start + BUDGET - Duration::from_millis(1);
        assert!(wait.step(&FlushState::Dirty, before).is_none());
        let outcome = wait.step(&FlushState::Dirty, start + BUDGET);
        assert!(matches!(outcome, Some(WaitOutcome::TimedOut)));
    }

    #[test]
    fn wait_clean_exactly_at_the_budget_is_clean_not_timed_out() {
        let start = Instant::now();
        let mut wait = CleanWait::new(BUDGET, start);
        let outcome = wait.step(&FlushState::Clean, start + BUDGET);
        assert!(matches!(outcome, Some(WaitOutcome::Clean)));
    }

    #[test]
    fn wait_fails_on_the_first_failure() {
        let start = Instant::now();
        let mut wait = CleanWait::new(BUDGET, start);
        let state = FlushState::Failed(StorageFailure::ExternalChange);
        let outcome = wait.step(&state, start + Duration::from_millis(10));
        assert_eq!(outcome, Some(WaitOutcome::Failed));
    }
}
