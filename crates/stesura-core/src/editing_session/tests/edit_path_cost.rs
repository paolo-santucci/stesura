//! L6: the per-edit cost of the edit path the continuous editor runs on every
//! keystroke, `EditingSession::replace` plus `SpanMap::apply`, on the
//! 150,000-word book (FR-80, NFR-01).
//!
//! The counters always run: typing makes no storage call on this thread, writes
//! no file and never reaches `flush_and_wait`. The p95 threshold applies only
//! when `STESURA_MEASURE=1` in a release build with one test thread (the M5
//! pattern of `measure.rs`); the figures are printed in every run. Time is read
//! through [`SystemClock`], the only clock the session tests may use.

use super::*;
use crate::editing_session::clock::{Clock, ManualClock, SystemClock};
use crate::editing_session::span_map::SpanMap;
use crate::storage::{reset_storage_calls, storage_calls_on_this_thread};
use crate::testing::book_fixture::{generate, NFR_01};
use std::time::Duration;

/// Edits timed by the cost measurement.
const TYPED_EDITS: usize = 1_000;
/// Edits of the counter test.
const COUNTED_EDITS: usize = 200;
/// Budget at the 95th percentile of one edit (NFR-01).
const EDIT_P95_BUDGET: Duration = Duration::from_millis(10);

/// A session on the 150,000-word fixture with a manual clock that never
/// advances, so that no debounce flush can start.
struct Rig {
    root: tempfile::TempDir,
    chapters: Vec<Uuid>,
    session: EditingSession,
}

fn rig() -> Rig {
    let sources = generate(NFR_01).unwrap();
    let prose: Vec<&str> = sources.iter().map(|chapter| chapter.source()).collect();
    let (root, library, book) = book_with(&prose);
    let chapters = chapter_ids(&book);
    let clock = Arc::new(ManualClock::new());
    let session = EditingSession::open_with_clock(library, book.manifest.book.id, clock).unwrap();
    Rig {
        root,
        chapters,
        session,
    }
}

/// p50, p95 and maximum, in the order of [`percentile`].
struct Figures {
    p50: Duration,
    p95: Duration,
    max: Duration,
}

/// The value at `per_cent` of an ascending, non-empty list.
fn percentile(sorted: &[Duration], per_cent: usize) -> Duration {
    sorted[(sorted.len() * per_cent / 100).min(sorted.len() - 1)]
}

impl Figures {
    fn of(mut durations: Vec<Duration>) -> Self {
        durations.sort();
        Self {
            p50: percentile(&durations, 50),
            p95: percentile(&durations, 95),
            max: *durations.last().unwrap(),
        }
    }

    fn table(&self, label: &str) -> String {
        format!(
            "{label}: p50 {:?}, p95 {:?}, max {:?}",
            self.p50, self.p95, self.max
        )
    }
}

/// True when the budget is enforced: asked for, in a release build.
fn enforcing() -> bool {
    let asked = std::env::var("STESURA_MEASURE").is_ok_and(|value| value == "1");
    if asked && cfg!(debug_assertions) {
        println!("STESURA_MEASURE=1 ignored: the budget needs a release build");
    }
    asked && !cfg!(debug_assertions)
}

/// Where an edit goes: the start, the middle or the end of the book.
#[derive(Clone, Copy, Debug)]
enum Place {
    Start,
    Middle,
    End,
}

impl Place {
    const ALL: [Place; 3] = [Place::Start, Place::Middle, Place::End];

    fn chapter(self, chapters: usize) -> usize {
        match self {
            Place::Start => 0,
            Place::Middle => chapters / 2,
            Place::End => chapters - 1,
        }
    }
}

impl Rig {
    /// One typed character at the start of the chapter of `place`, followed by
    /// the span map update the editor performs; returns the cost of both.
    fn type_one(&mut self, map: &mut SpanMap, place: Place, offset: usize) -> Duration {
        let point = Position {
            chapter: self.chapters[place.chapter(self.chapters.len())],
            offset,
        };
        let started = SystemClock.now();
        let outcome = self.session.replace(typed(point, point, "x")).unwrap();
        let EditOutcome::Applied { report, .. } = outcome else {
            panic!("expected an applied edit, got {outcome:?}");
        };
        map.apply(&report).unwrap();
        SystemClock.now() - started
    }
}

#[test]
fn the_percentile_of_a_sorted_list_is_the_value_at_that_rank() {
    let sorted: Vec<Duration> = [1, 2, 3, 4, 100].map(Duration::from_millis).to_vec();
    assert_eq!(
        (percentile(&sorted, 50), percentile(&sorted, 95)),
        (Duration::from_millis(3), Duration::from_millis(100))
    );
}

#[test]
fn a_thousand_typing_edits_over_the_long_book_stay_within_the_budget_when_enforced() {
    let mut rig = rig();
    let mut map = SpanMap::from_manuscript(rig.session.manuscript());
    let mut durations = Vec::with_capacity(TYPED_EDITS);

    for index in 0..TYPED_EDITS {
        let place = Place::ALL[index % Place::ALL.len()];
        durations.push(rig.type_one(&mut map, place, index / Place::ALL.len()));
    }

    let figures = Figures::of(durations);
    println!("{}", figures.table("replace + SpanMap::apply, NFR-01"));
    assert_eq!(
        map,
        SpanMap::from_manuscript(rig.session.manuscript()),
        "the followed map equals a rebuilt one"
    );
    if enforcing() {
        assert!(
            figures.p95 < EDIT_P95_BUDGET,
            "{}",
            figures.table("replace + SpanMap::apply, NFR-01")
        );
    }
}

#[test]
fn two_hundred_typing_edits_make_no_storage_call_write_no_file_and_never_flush() {
    let mut rig = rig();
    let mut map = SpanMap::from_manuscript(rig.session.manuscript());
    let files = snapshot(rig.root.path());
    reset_storage_calls();

    for index in 0..COUNTED_EDITS {
        let place = Place::ALL[index % Place::ALL.len()];
        let _ = rig.type_one(&mut map, place, index / Place::ALL.len());
    }

    // `flush_and_wait` would leave the session clean or start a flush job.
    let never_flushed = matches!(rig.session.flush_state(), FlushState::Dirty)
        && rig.session.worker.in_flight.is_none();
    assert_eq!(
        (
            storage_calls_on_this_thread(),
            snapshot(rig.root.path()) == files,
            never_flushed
        ),
        (0, true, true)
    );
}
