//! MC-03 measurements: recording latency, flush cost and history memory
//! (FR-30, NFR-01, NFR-02, NFR-03, NFR-06, NFR-09).
//!
//! Every correctness assertion always runs: counts, zero storage calls on the
//! recording thread, shared chapter allocations, one file per flush. The timing
//! and memory thresholds apply only when `STESURA_MEASURE=1` in a release build
//! with one test thread (OQ-M5-24); the numbers are printed. No wall-clock
//! assertion runs in CI. Time is read through [`SystemClock`], the only clock
//! the session tests may use.

use super::*;
use crate::document::model::ChapterDocument;
use crate::editing_session::clock::{Clock, ManualClock, SystemClock};
use crate::storage::{reset_storage_calls, storage_calls_on_this_thread};
use crate::testing::book_fixture::{generate, FixtureSpec, NFR_01, NFR_02};
use std::sync::{mpsc, Weak};
use std::time::Duration;

/// Edits recorded by the latency measurements.
const TYPED_EDITS: usize = 1_000;
/// Groups held by the memory measurement (the history limit).
const GROUPS: usize = 50;
/// Recording budget at the 95th percentile (NFR-01).
const RECORD_P95_BUDGET: Duration = Duration::from_millis(10);
/// Provisional resident growth ceiling of 50 groups (NFR-03), in KiB.
const MEMORY_CEILING_KIB: u64 = 64 * 1024;
/// Edits timed through the full projection comparison.
const PROJECTED_EDITS: usize = 100;

/// A session on a generated fixture book with a manual clock.
struct Rig {
    root: tempfile::TempDir,
    id: Uuid,
    chapters: Vec<Uuid>,
    clock: Arc<ManualClock>,
    session: EditingSession,
}

fn rig(spec: FixtureSpec) -> Rig {
    let sources = generate(spec).unwrap();
    let prose: Vec<&str> = sources.iter().map(|chapter| chapter.source()).collect();
    let (root, library, book) = book_with(&prose);
    let id = book.manifest.book.id;
    let chapters = chapter_ids(&book);
    let clock = Arc::new(ManualClock::new());
    let session = EditingSession::open_with_clock(library, id, clock.clone()).unwrap();
    Rig {
        root,
        id,
        chapters,
        clock,
        session,
    }
}

impl Rig {
    /// Types one character at the start of a chapter, at `offset`.
    fn type_at(&mut self, chapter: usize, offset: usize) {
        let point = Position {
            chapter: self.chapters[chapter],
            offset,
        };
        edit(&mut self.session, point, point, "x");
    }

    fn chapter_file(&self, chapter: usize) -> PathBuf {
        self.root
            .path()
            .join("books")
            .join(self.id.to_string())
            .join("manuscript")
            .join(format!("{}.md", self.chapters[chapter]))
    }

    /// Records `TYPED_EDITS` edits spread evenly over every chapter and returns
    /// the duration of each one.
    fn type_spread(&mut self) -> Vec<Duration> {
        let chapters = self.chapters.len();
        let mut durations = Vec::with_capacity(TYPED_EDITS);
        for index in 0..TYPED_EDITS {
            let started = SystemClock.now();
            self.type_at(index % chapters, index / chapters);
            durations.push(SystemClock.now() - started);
        }
        durations
    }
}

/// True when the budgets are enforced: asked for, in a release build.
fn enforcing() -> bool {
    let asked = std::env::var("STESURA_MEASURE").is_ok_and(|value| value == "1");
    if asked && cfg!(debug_assertions) {
        println!("STESURA_MEASURE=1 ignored: budgets need a release build");
    }
    asked && !cfg!(debug_assertions)
}

/// p50, p95 and maximum of a set of durations.
struct Percentiles {
    p50: Duration,
    p95: Duration,
    max: Duration,
}

impl Percentiles {
    fn of(mut durations: Vec<Duration>) -> Self {
        durations.sort();
        let at = |per_cent: usize| {
            durations[(durations.len() * per_cent / 100).min(durations.len() - 1)]
        };
        Self {
            p50: at(50),
            p95: at(95),
            max: *durations.last().unwrap(),
        }
    }

    fn table(&self, label: &str) -> String {
        format!(
            "{label}: p50 {:?}, p95 {:?}, max {:?}",
            self.p50, self.p95, self.max
        )
    }

    /// Prints the table and, when budgets are enforced, requires the p95.
    fn report(&self, label: &str) {
        println!("{}", self.table(label));
        if enforcing() {
            assert!(self.p95 < RECORD_P95_BUDGET, "{}", self.table(label));
        }
    }
}

/// Resident set size of this process in KiB, from `/proc/self/status`.
fn resident_kib() -> u64 {
    let status = fs::read_to_string("/proc/self/status").unwrap();
    let line = status
        .lines()
        .find(|line| line.starts_with("VmRSS:"))
        .unwrap();
    line.split_whitespace().nth(1).unwrap().parse().unwrap()
}

/// Closes `GROUPS` groups of three typed characters, each in another chapter, and
/// returns a weak handle to every chapter version the edits produced.
fn record_groups(rig: &mut Rig) -> Vec<Weak<ChapterDocument>> {
    let mut produced = Vec::new();
    for group in 0..GROUPS {
        let chapter = group * 2;
        for offset in 0..3 {
            rig.type_at(chapter, offset);
            produced.push(Arc::downgrade(
                &rig.session.manuscript().chapters()[chapter],
            ));
        }
        rig.session.close_group();
    }
    produced
}

#[test]
fn a_thousand_typed_edits_over_a_hundred_chapters_call_no_storage_and_write_no_file() {
    let mut rig = rig(NFR_01);
    let files = snapshot(rig.root.path());
    reset_storage_calls();

    let durations = rig.type_spread();

    assert_eq!(
        (
            durations.len(),
            storage_calls_on_this_thread(),
            snapshot(rig.root.path()) == files
        ),
        (TYPED_EDITS, 0, true)
    );
    Percentiles::of(durations).report("record, NFR-01");
}

#[test]
fn edits_return_while_a_flush_holds_the_book_and_then_one_flush_follows() {
    let mut rig = rig(NFR_01);
    let (open, gate) = mpsc::channel();
    rig.session.worker.next_hooks.gate = Some(gate);
    rig.type_at(0, 0);
    rig.clock.advance(Duration::from_millis(800));
    rig.session.poll();
    assert_eq!(rig.session.worker.in_flight, Some(1));

    let durations = rig.type_spread();

    // Every edit returned while the worker still held the book at the gate.
    assert!(rig.session.worker.try_reply().unwrap().is_none());
    open.send(()).unwrap();
    rig.session.flush_and_wait().unwrap();
    assert!(matches!(rig.session.flush_state(), FlushState::Clean));
    Percentiles::of(durations).report("record during a held flush, NFR-01");
}

#[test]
fn one_edit_in_one_chapter_then_a_flush_writes_exactly_that_chapter_file() {
    let mut rig = rig(NFR_01);
    let before = snapshot(rig.root.path());

    rig.type_at(42, 0);
    rig.session.flush_and_wait().unwrap();

    let changed: Vec<PathBuf> = snapshot(rig.root.path())
        .into_iter()
        .filter(|(path, bytes)| before.get(path) != Some(bytes))
        .map(|(path, _)| path)
        .collect();
    assert_eq!(changed, vec![rig.chapter_file(42)]);
}

#[test]
fn fifty_groups_keep_at_most_one_live_chapter_version_per_group_and_share_the_rest() {
    let mut rig = rig(NFR_02);
    let initial: Vec<Arc<ChapterDocument>> = rig.session.manuscript().chapters().to_vec();

    let produced = record_groups(&mut rig);

    let held = produced
        .iter()
        .filter(|weak| weak.upgrade().is_some())
        .count();
    assert!(
        held <= GROUPS,
        "{held} chapter versions are held for {GROUPS} groups"
    );
    while undo(&mut rig.session) {}
    let shared = rig
        .session
        .manuscript()
        .chapters()
        .iter()
        .zip(&initial)
        .filter(|(now, first)| Arc::ptr_eq(now, first))
        .count();
    assert_eq!(
        shared,
        initial.len(),
        "Undo restores the original allocations"
    );
}

#[test]
fn fifty_groups_grow_the_resident_set_within_the_budget() {
    let mut rig = rig(NFR_02);
    let baseline = resident_kib();

    let produced = record_groups(&mut rig);

    let growth = resident_kib().saturating_sub(baseline);
    println!(
        "history memory, NFR-03: {} KiB resident growth for {GROUPS} groups (ceiling {MEMORY_CEILING_KIB} KiB)",
        growth
    );
    assert_eq!(produced.len(), GROUPS * 3);
    if enforcing() {
        assert!(growth < MEMORY_CEILING_KIB, "{growth} KiB");
    }
}

#[test]
fn replace_projected_is_reported_beside_the_position_api() {
    let mut rig = rig(NFR_01);
    let mut durations = Vec::with_capacity(PROJECTED_EDITS);

    for index in 0..PROJECTED_EDITS {
        let started = SystemClock.now();
        let expected = rig.session.manuscript().project();
        let outcome = rig
            .session
            .replace_projected(&expected, index, index, "x", EditSource::Typing)
            .unwrap();
        durations.push(SystemClock.now() - started);
        assert!(matches!(outcome, EditOutcome::Applied { .. }));
    }

    // Reported only: the full comparison is not optimised (M5D-17).
    println!(
        "{}",
        Percentiles::of(durations).table("replace_projected incl. projection, NFR-01")
    );
}
