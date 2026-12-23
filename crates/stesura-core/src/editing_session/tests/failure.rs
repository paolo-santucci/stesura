//! Session tests for storage failure handling without poisoning (FR-24 to
//! FR-28, NFR-04, EC-09, EC-28 to EC-35, EC-40, EC-46). Time comes from a
//! manual clock and faults are injected on the worker thread, so no test sleeps
//! (NFR-09).

use super::*;
use crate::editing_session::clock::ManualClock;
use std::sync::mpsc;
use std::time::Duration;

pub(super) fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

/// A session on a book with one chapter per entry of `prose`, opened with a
/// manual clock that starts at the instant of opening.
pub(super) struct Rig {
    pub(super) root: tempfile::TempDir,
    pub(super) library: Library,
    pub(super) id: Uuid,
    pub(super) chapters: Vec<Uuid>,
    pub(super) clock: Arc<ManualClock>,
    pub(super) session: EditingSession,
}

pub(super) fn rig(prose: &[&str]) -> Rig {
    let (root, library, book) = book_with(prose);
    let id = book.manifest.book.id;
    let chapters = chapter_ids(&book);
    let clock = Arc::new(ManualClock::new());
    let session = EditingSession::open_with_clock(library.clone(), id, clock.clone()).unwrap();
    Rig {
        root,
        library,
        id,
        chapters,
        clock,
        session,
    }
}

impl Rig {
    pub(super) fn type_at(&mut self, chapter: usize, offset: usize, text: &str) {
        let point = Position {
            chapter: self.chapters[chapter],
            offset,
        };
        edit(&mut self.session, point, point, text);
    }

    pub(super) fn book_dir(&self) -> PathBuf {
        self.root.path().join("books").join(self.id.to_string())
    }

    pub(super) fn chapter_file(&self, chapter: usize) -> PathBuf {
        let name = format!("{}.md", self.chapters[chapter]);
        self.book_dir().join("manuscript").join(name)
    }

    pub(super) fn on_disk(&self, chapter: usize) -> String {
        fs::read_to_string(self.chapter_file(chapter)).unwrap()
    }

    /// Everything the session shows, chapter by chapter.
    pub(super) fn in_memory(&self) -> String {
        self.session.manuscript().project().text
    }

    /// Fails the `k`-th fault point of the next job (reaches: 1 intent
    /// staged, then per file 2 staged and 3 published for the first).
    pub(super) fn fail_next_job_at(&mut self, k: usize) {
        self.session.worker.next_hooks.fail_at = Some(k);
    }

    /// Holds the next job at the gate; send to the returned sender to open it.
    pub(super) fn hold_next_job(&mut self) -> mpsc::Sender<()> {
        let (open, gate) = mpsc::channel();
        self.session.worker.next_hooks.gate = Some(gate);
        open
    }

    /// Advances one debounce interval and polls; a job may start.
    pub(super) fn interval(&mut self) {
        self.clock.advance(ms(800));
        self.session.poll();
    }

    pub(super) fn failure(&self) -> StorageFailure {
        match self.session.flush_state() {
            FlushState::Failed(failure) => failure.clone(),
            state => panic!("expected a failed state, got {state:?}"),
        }
    }
}

/// Polls until the job in flight has answered. It never sleeps: the real-time
/// bound only turns a hung worker into a failure.
pub(super) fn drain(session: &mut EditingSession) {
    let give_up = std::time::Instant::now() + Duration::from_secs(30);
    while session.worker.in_flight.is_some() {
        session.poll();
        assert!(
            std::time::Instant::now() < give_up,
            "the worker did not answer"
        );
        std::thread::yield_now();
    }
}

/// Every word typed so far is in memory or on disk (NFR-04).
fn assert_nothing_lost(rig: &Rig, words: &[&str]) {
    let memory = rig.in_memory();
    for word in words {
        assert!(memory.contains(word), "{word} is not in memory");
    }
}

/// Leaves an intent pending on disk, as a process that stopped after staging
/// it: it would write `!` at the end of chapter 2.
fn stage_foreign_intent(rig: &Rig) {
    let mut other = rig.library.load(rig.id).unwrap();
    let mut theirs = Manuscript::from_book(&other).unwrap();
    let at = Position {
        chapter: rig.chapters[1],
        offset: 3,
    };
    theirs.replace(at, at, "!").unwrap();
    crate::storage::arm_fault(1);
    let stopped = rig
        .library
        .flush_manuscript(&mut other, &theirs, &HashSet::new());
    assert!(stopped.is_err());
    assert!(rig.library.has_pending_save(rig.id).unwrap());
}

#[test]
fn an_external_change_suspends_retries_and_keeps_every_edit_possible() {
    for edit_during_flush in [false, true] {
        let mut rig = rig(&["one", "two"]);
        rig.type_at(0, 3, " alpha");
        let open = rig.hold_next_job();
        rig.interval();
        assert_eq!(rig.session.worker.in_flight, Some(1));
        if edit_during_flush {
            rig.type_at(0, 9, " beta");
        }
        fs::write(rig.chapter_file(1), "changed outside").unwrap();
        let external = snapshot(rig.root.path());
        open.send(()).unwrap();
        drain(&mut rig.session);

        assert!(matches!(rig.failure(), StorageFailure::ExternalChange));
        assert_eq!(snapshot(rig.root.path()), external, "no file written");
        assert!(!rig.session.requires_reopen());
        assert!(rig.session.next_flush_deadline().is_none());
        // Edits, Undo and Redo are still accepted (FR-24).
        rig.type_at(1, 0, "gamma ");
        assert!(undo(&mut rig.session));
        assert!(redo(&mut rig.session));
        // No automatic retry over 10 intervals (M5D-08).
        for _ in 0..10 {
            rig.interval();
            assert!(rig.session.worker.in_flight.is_none());
        }
        assert_eq!(rig.session.worker.last_generation, 1);
        // An explicit flush fails the same way and writes nothing (EC-29).
        let again = rig.session.flush_and_wait().unwrap_err();
        assert!(matches!(again, StorageFailure::ExternalChange), "{again:?}");
        assert_eq!(snapshot(rig.root.path()), external);
        assert_nothing_lost(&rig, &["alpha", "gamma"]);
        if edit_during_flush {
            assert_nothing_lost(&rig, &["beta"]);
        }
    }
}

#[test]
fn a_fault_after_staging_is_recovered_and_the_next_interval_writes_the_rest() {
    for edit_during_flush in [false, true] {
        let mut rig = rig(&["one", "two"]);
        rig.type_at(0, 3, "A");
        rig.fail_next_job_at(2);
        let open = rig.hold_next_job();
        rig.interval();
        if edit_during_flush {
            rig.type_at(0, 4, "B");
        }
        open.send(()).unwrap();
        drain(&mut rig.session);

        assert!(
            matches!(
                rig.failure(),
                StorageFailure::RecoveryRequired { recovered: true }
            ),
            "{:?}",
            rig.failure()
        );
        assert!(!rig.session.requires_reopen());
        assert!(!rig.library.has_pending_save(rig.id).unwrap());
        // The retry is one interval after the failure, not before.
        let failed_at = rig.clock.now();
        assert_eq!(rig.session.next_flush_deadline(), Some(failed_at + ms(800)));
        rig.clock.advance(ms(799));
        rig.session.poll();
        assert!(rig.session.worker.in_flight.is_none());
        rig.clock.advance(ms(1));
        rig.session.poll();
        drain(&mut rig.session);

        assert!(matches!(rig.session.flush_state(), FlushState::Clean));
        let expected = if edit_during_flush { "oneAB" } else { "oneA" };
        assert_eq!(rig.on_disk(0), expected);
        assert_nothing_lost(&rig, &[expected]);
    }
}

#[test]
fn a_fault_after_the_first_of_two_files_is_partially_published_and_recovered() {
    for edit_during_flush in [false, true] {
        let mut rig = rig(&["one", "two"]);
        rig.type_at(0, 3, "A");
        rig.type_at(1, 3, "B");
        rig.fail_next_job_at(3);
        let open = rig.hold_next_job();
        rig.interval();
        if edit_during_flush {
            rig.type_at(1, 4, "C");
        }
        open.send(()).unwrap();
        drain(&mut rig.session);

        assert!(
            matches!(
                rig.failure(),
                StorageFailure::PartiallyPublished { recovered: true }
            ),
            "{:?}",
            rig.failure()
        );
        // The replay finished the intent: both files hold the session text.
        assert_eq!(rig.on_disk(0), "oneA");
        assert_eq!(rig.on_disk(1), "twoB");
        rig.interval();
        drain(&mut rig.session);
        assert!(matches!(rig.session.flush_state(), FlushState::Clean));
        assert_eq!(
            rig.on_disk(1),
            if edit_during_flush { "twoBC" } else { "twoB" }
        );
    }
}

#[test]
fn a_pending_intent_of_another_process_is_recovered_at_flush_time() {
    let mut rig = rig(&["one", "two"]);
    rig.type_at(0, 3, "A");
    stage_foreign_intent(&rig);

    rig.interval();
    drain(&mut rig.session);

    assert!(matches!(
        rig.failure(),
        StorageFailure::RecoveryRequired { recovered: true }
    ));
    assert_eq!(rig.on_disk(1), "two!");
    rig.interval();
    drain(&mut rig.session);
    assert!(matches!(rig.session.flush_state(), FlushState::Clean));
    assert_eq!(rig.on_disk(0), "oneA");
}

#[test]
fn a_replay_that_keeps_both_versions_is_an_external_change_with_a_retained_copy() {
    let mut rig = rig(&["one", "two"]);
    rig.type_at(0, 3, "A");
    stage_foreign_intent(&rig);
    // A third text lands where the stopped intent was going to write.
    fs::write(rig.chapter_file(1), "a third text").unwrap();

    rig.interval();
    drain(&mut rig.session);

    assert!(matches!(rig.failure(), StorageFailure::ExternalChange));
    assert_eq!(rig.on_disk(1), "a third text");
    assert!(rig.session.next_flush_deadline().is_none());
    assert!(!rig.library.has_pending_save(rig.id).unwrap());
    assert_eq!(rig.library.retained_copies(rig.id).unwrap().len(), 1);
    assert_nothing_lost(&rig, &["oneA"]);
}

#[test]
fn a_missing_manifest_is_unrecoverable_and_only_retry_recovery_touches_the_disk() {
    let mut rig = rig(&["one", "two"]);
    let manifest = rig.book_dir().join("book.toml");
    let saved = fs::read(&manifest).unwrap();
    rig.type_at(0, 3, "A");
    // A pending intent makes the worker recover and reload, and the reload
    // meets the missing manifest.
    stage_foreign_intent(&rig);
    fs::remove_file(&manifest).unwrap();
    rig.interval();
    drain(&mut rig.session);

    assert!(
        matches!(rig.failure(), StorageFailure::Unrecoverable { .. }),
        "{:?}",
        rig.failure()
    );
    assert!(rig.session.requires_reopen());
    assert_nothing_lost(&rig, &["oneA"]);
    rig.type_at(0, 4, "B");
    assert!(rig.session.next_flush_deadline().is_none());
    for _ in 0..10 {
        rig.interval();
        assert!(rig.session.worker.in_flight.is_none());
    }
    assert_eq!(rig.session.worker.last_generation, 1);

    // Still unreadable: the recovery fails the same way and the state stays.
    let failure = rig.session.retry_recovery().unwrap_err();
    assert!(failure.requires_reopen(), "{failure:?}");
    assert!(rig.session.requires_reopen());
    assert_nothing_lost(&rig, &["oneAB"]);

    fs::write(&manifest, saved).unwrap();
    rig.session.retry_recovery().unwrap();
    assert!(matches!(rig.session.flush_state(), FlushState::Dirty));
    assert!(!rig.session.requires_reopen());
    rig.interval();
    drain(&mut rig.session);
    assert!(matches!(rig.session.flush_state(), FlushState::Clean));
    assert_eq!(rig.on_disk(0), "oneAB");
}

#[test]
fn retry_recovery_outside_unrecoverable_touches_nothing() {
    let mut rig = rig(&["one"]);
    let before = snapshot(rig.root.path());
    rig.session.retry_recovery().unwrap();
    assert!(matches!(rig.session.flush_state(), FlushState::Clean));
    rig.type_at(0, 3, "A");
    fs::write(rig.chapter_file(0), "changed outside").unwrap();
    rig.interval();
    drain(&mut rig.session);
    assert!(matches!(rig.failure(), StorageFailure::ExternalChange));
    let external = snapshot(rig.root.path());

    rig.session.retry_recovery().unwrap();

    assert!(matches!(rig.failure(), StorageFailure::ExternalChange));
    assert_eq!(snapshot(rig.root.path()), external);
    assert_ne!(external, before);
}

#[test]
fn a_worker_panic_is_unrecoverable_and_retry_recovery_starts_a_new_worker() {
    let mut rig = rig(&["one"]);
    rig.type_at(0, 3, "A");
    rig.session.worker.next_hooks.panic = true;
    rig.interval();
    drain(&mut rig.session);

    assert!(rig.session.requires_reopen());
    assert!(matches!(rig.session.book, BookSlot::Lost));
    assert_nothing_lost(&rig, &["oneA"]);
    rig.type_at(0, 4, "B");

    rig.session.retry_recovery().unwrap();
    assert!(matches!(rig.session.book, BookSlot::Home(_)));
    rig.interval();
    drain(&mut rig.session);

    assert!(matches!(rig.session.flush_state(), FlushState::Clean));
    assert_eq!(rig.on_disk(0), "oneAB");
}

/// Makes a directory read-only until dropped, so the temporary tree can be
/// removed even when a test fails.
struct ReadOnly(PathBuf);

impl ReadOnly {
    fn new(directory: PathBuf) -> Self {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&directory, fs::Permissions::from_mode(0o555)).unwrap();
        Self(directory)
    }
}

impl Drop for ReadOnly {
    fn drop(&mut self) {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&self.0, fs::Permissions::from_mode(0o755));
    }
}

#[test]
fn a_store_that_fails_every_write_gets_one_attempt_per_interval() {
    let mut rig = rig(&["one"]);
    rig.type_at(0, 3, "A");
    // No file can be created in the book directory, so every write fails
    // before anything is staged.
    let _read_only = ReadOnly::new(rig.book_dir());
    let mut outcomes = Vec::new();
    for round in 1..=10u64 {
        // Within the interval nothing is started.
        rig.clock.advance(ms(799));
        rig.session.poll();
        assert!(rig.session.worker.in_flight.is_none(), "round {round}");
        rig.clock.advance(ms(1));
        rig.session.poll();
        drain(&mut rig.session);
        assert_eq!(rig.session.worker.last_generation, round);
        outcomes.push(matches!(
            rig.failure(),
            StorageFailure::NothingWritten { .. }
        ));
    }
    assert_eq!(outcomes, [true; 10]);
    assert_nothing_lost(&rig, &["oneA"]);
    assert!(rig.session.can_undo());
}

#[test]
fn close_on_a_clean_empty_session_writes_nothing() {
    let rig = rig(&["one", "two"]);
    let before = snapshot(rig.root.path());
    let root = rig.root;
    let session = rig.session;

    assert!(session.close().is_ok());

    assert_eq!(snapshot(root.path()), before);
}

#[test]
fn close_makes_every_edit_durable_and_drops_the_history() {
    let mut rig = rig(&["one", "two"]);
    rig.type_at(0, 3, "A");
    rig.type_at(1, 3, "B");
    let (root, library, id, chapters) = (rig.root, rig.library, rig.id, rig.chapters);

    assert!(rig.session.close().is_ok());

    let reopened = EditingSession::open(library, id).unwrap();
    assert!(!reopened.can_undo());
    let book = match &reopened.book {
        BookSlot::Home(book) => book,
        _ => panic!("the book is not at home"),
    };
    assert_eq!(book.chapter_prose(chapters[0]).unwrap(), "oneA");
    assert_eq!(book.chapter_prose(chapters[1]).unwrap(), "twoB");
    drop(root);
}

#[test]
fn close_with_a_failing_store_hands_the_session_back_with_the_prose() {
    let mut rig = rig(&["one", "two"]);
    rig.type_at(0, 3, "A");
    fs::write(rig.chapter_file(1), "changed outside").unwrap();
    let external = snapshot(rig.root.path());

    let Err(back) = rig.session.close() else {
        panic!("the flush must fail");
    };
    let (mut session, failure) = *back;

    assert!(
        matches!(failure, StorageFailure::ExternalChange),
        "{failure:?}"
    );
    assert!(session.manuscript().project().text.contains("oneA"));
    assert_eq!(snapshot(rig.root.path()), external);
    // The returned session is still a session: edits and Undo work.
    let point = Position {
        chapter: rig.chapters[0],
        offset: 0,
    };
    edit(&mut session, point, point, "Z");
    assert!(undo(&mut session));
}

#[test]
fn dropping_a_session_with_a_job_in_flight_starts_no_further_write() {
    let mut rig = rig(&["one"]);
    rig.type_at(0, 3, "A");
    let open = rig.hold_next_job();
    rig.interval();
    assert_eq!(rig.session.worker.in_flight, Some(1));
    rig.type_at(0, 4, "B");
    let chapter_file = rig.chapter_file(0);
    let session = rig.session;
    open.send(()).unwrap();

    drop(session);

    // The job in flight finished; the edit made meanwhile was never written.
    assert_eq!(fs::read_to_string(chapter_file).unwrap(), "oneA");
}

#[test]
fn dropping_a_session_after_a_worker_panic_does_not_panic() {
    let mut rig = rig(&["one"]);
    rig.type_at(0, 3, "A");
    rig.session.worker.next_hooks.panic = true;
    rig.interval();
    drain(&mut rig.session);
    assert!(rig.session.requires_reopen());

    drop(rig.session);
}

#[test]
fn request_flush_starts_a_job_at_once_without_advancing_the_clock() {
    let mut rig = rig(&["one"]);
    rig.type_at(0, 3, "A");
    let open = rig.hold_next_job();

    let state = rig.session.request_flush();

    assert!(matches!(state, FlushState::Dirty), "{state:?}");
    assert_eq!(rig.session.worker.in_flight, Some(1));
    assert_eq!(rig.session.worker.last_generation, 1);
    open.send(()).unwrap();
    drain(&mut rig.session);
    assert!(matches!(rig.session.poll(), FlushState::Clean));
    assert_eq!(rig.on_disk(0), "oneA");
}

#[test]
fn request_flush_leaves_a_clean_session_and_a_running_job_alone() {
    let mut rig = rig(&["one"]);
    assert!(matches!(rig.session.request_flush(), FlushState::Clean));
    assert_eq!(rig.session.worker.last_generation, 0);

    rig.type_at(0, 3, "A");
    let open = rig.hold_next_job();
    rig.session.request_flush();
    rig.type_at(0, 4, "B");
    let deadline = rig.session.next_flush_deadline();
    rig.session.request_flush();
    assert_eq!(rig.session.worker.last_generation, 1);
    assert_eq!(rig.session.next_flush_deadline(), deadline);
    open.send(()).unwrap();
    drain(&mut rig.session);
}

#[test]
fn request_flush_starts_no_job_after_the_two_suspending_failures() {
    let mut rig = rig(&["one", "two"]);
    rig.type_at(0, 3, " alpha");
    rig.interval();
    drain(&mut rig.session);
    rig.type_at(0, 9, " beta");
    fs::write(rig.chapter_file(1), "changed outside").unwrap();
    rig.interval();
    drain(&mut rig.session);
    assert!(matches!(rig.failure(), StorageFailure::ExternalChange));
    let jobs = rig.session.worker.last_generation;

    rig.clock.advance(ms(600_000));
    for _ in 0..5 {
        rig.session.request_flush();
        rig.session.poll();
    }

    assert_eq!(rig.session.worker.last_generation, jobs);
    assert!(rig.session.worker.in_flight.is_none());
    assert!(rig.session.next_flush_deadline().is_none());
}

#[test]
fn request_flush_after_a_retryable_failure_starts_exactly_one_job_now() {
    let mut rig = rig(&["one"]);
    rig.type_at(0, 3, "A");
    let read_only = ReadOnly::new(rig.book_dir());
    rig.interval();
    drain(&mut rig.session);
    assert!(matches!(
        rig.failure(),
        StorageFailure::NothingWritten { .. }
    ));
    assert_eq!(rig.session.worker.last_generation, 1);
    drop(read_only);

    // The retry is 800 ms away; the request makes it due now.
    rig.session.request_flush();
    assert_eq!(rig.session.worker.last_generation, 2);
    drain(&mut rig.session);
    assert!(matches!(rig.session.poll(), FlushState::Clean));
    assert_eq!(rig.on_disk(0), "oneA");
}
