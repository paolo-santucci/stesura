//! Session tests for the background flush (FR-16 to FR-22, NFR-05, EC-02,
//! EC-41, EC-42). Time comes from a manual clock and the worker is held by a
//! gate, so no test sleeps (NFR-09).

use super::*;
use crate::editing_session::clock::ManualClock;
use std::sync::mpsc;
use std::time::Duration;

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

/// A session on a book with one chapter per entry of `prose`, opened with a
/// manual clock that starts at the instant of opening.
struct Rig {
    root: tempfile::TempDir,
    id: Uuid,
    chapters: Vec<Uuid>,
    clock: Arc<ManualClock>,
    session: EditingSession,
}

fn rig(prose: &[&str]) -> Rig {
    let (root, library, book) = book_with(prose);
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
    fn type_at(&mut self, chapter: usize, offset: usize, text: &str) {
        let point = Position {
            chapter: self.chapters[chapter],
            offset,
        };
        edit(&mut self.session, point, point, text);
    }

    fn chapter_file(&self, chapter: usize) -> PathBuf {
        self.root
            .path()
            .join("books")
            .join(self.id.to_string())
            .join("manuscript")
            .join(format!("{}.md", self.chapters[chapter]))
    }

    fn on_disk(&self, chapter: usize) -> String {
        fs::read_to_string(self.chapter_file(chapter)).unwrap()
    }

    /// The files that differ from `before`.
    fn changed_since(&self, before: &BTreeMap<PathBuf, Vec<u8>>) -> Vec<PathBuf> {
        snapshot(self.root.path())
            .into_iter()
            .filter(|(path, bytes)| before.get(path) != Some(bytes))
            .map(|(path, _)| path)
            .collect()
    }

    /// Holds the next job at the gate; send to the returned sender to open it.
    fn hold_next_job(&mut self) -> mpsc::Sender<()> {
        let (open, gate) = mpsc::channel();
        self.session.worker.next_hooks.gate = Some(gate);
        open
    }
}

/// Polls until the job in flight has answered. It never sleeps: the real-time
/// bound only turns a hung worker into a failure.
fn drain(session: &mut EditingSession) {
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

#[test]
fn a_due_flush_runs_on_the_worker_and_writes_only_the_edited_chapter() {
    let mut rig = rig(&["one", "two", "three"]);
    let before = snapshot(rig.root.path());
    let open = rig.hold_next_job();
    let t0 = rig.clock.now();
    rig.type_at(1, 3, "!");
    assert_eq!(rig.session.next_flush_deadline(), Some(t0 + ms(800)));

    rig.clock.advance(ms(799));
    rig.session.poll();
    assert!(rig.session.worker.in_flight.is_none());
    rig.clock.advance(ms(1));
    let state = rig.session.poll();

    assert!(matches!(state, FlushState::Dirty), "{state:?}");
    assert_eq!(rig.session.worker.in_flight, Some(1));
    assert!(rig.changed_since(&before).is_empty());
    open.send(()).unwrap();
    drain(&mut rig.session);
    assert!(matches!(rig.session.flush_state(), FlushState::Clean));
    assert_eq!(rig.changed_since(&before), [rig.chapter_file(1)]);
    assert_eq!(rig.on_disk(1), "two!");
}

#[test]
fn continuous_typing_is_flushed_at_exactly_five_seconds() {
    let mut rig = rig(&["", "other"]);
    let open = rig.hold_next_job();
    let t0 = rig.clock.now();
    for step in 0..10 {
        rig.type_at(0, step, "x");
        let deadline = rig.session.next_flush_deadline().unwrap();
        assert!(deadline <= t0 + ms(5000), "{step}");
        rig.session.poll();
        assert!(rig.session.worker.in_flight.is_none(), "{step}");
        rig.clock.advance(ms(if step < 9 { 500 } else { 499 }));
    }
    rig.session.poll();
    assert!(rig.session.worker.in_flight.is_none());

    rig.clock.advance(ms(1));
    rig.session.poll();

    assert_eq!(rig.session.worker.in_flight, Some(1));
    // Typing goes on while the job is held.
    rig.type_at(0, 10, "y");
    rig.clock.advance(ms(500));
    rig.type_at(0, 11, "z");
    open.send(()).unwrap();
    rig.session.flush_and_wait().unwrap();
    assert_eq!(rig.on_disk(0), "xxxxxxxxxxyz");
}

#[test]
fn an_edit_during_a_flush_does_not_wait_and_one_more_flush_follows() {
    let mut rig = rig(&["one", "two"]);
    let open = rig.hold_next_job();
    rig.type_at(0, 3, "A");
    rig.clock.advance(ms(800));
    rig.session.poll();
    assert_eq!(rig.session.worker.in_flight, Some(1));

    rig.type_at(0, 4, "B");
    rig.type_at(0, 5, "C");

    // The edits returned while the worker still holds the book.
    assert!(rig.session.worker.try_reply().unwrap().is_none());
    assert!(matches!(rig.session.book, BookSlot::Away));
    assert_eq!(rig.session.worker.last_generation, 1);
    open.send(()).unwrap();
    drain(&mut rig.session);
    assert!(matches!(rig.session.flush_state(), FlushState::Dirty));
    assert_eq!(rig.on_disk(0), "oneA", "no intermediate text is written");
    assert!(rig.session.worker.in_flight.is_none());

    rig.clock.advance(ms(800));
    rig.session.poll();
    assert_eq!(rig.session.worker.in_flight, Some(2));
    drain(&mut rig.session);

    assert!(matches!(rig.session.flush_state(), FlushState::Clean));
    assert_eq!(rig.on_disk(0), "oneABC");
    assert_eq!(rig.session.worker.last_generation, 2);
}

#[test]
fn flush_and_wait_on_a_clean_session_starts_no_job_and_touches_no_file() {
    let mut rig = rig(&["one", "two"]);
    let before = snapshot(rig.root.path());

    rig.session.flush_and_wait().unwrap();
    rig.clock.advance(ms(60_000));
    let state = rig.session.poll();

    assert!(matches!(state, FlushState::Clean), "{state:?}");
    assert_eq!(rig.session.worker.last_generation, 0);
    assert_eq!(snapshot(rig.root.path()), before);
}

#[test]
fn flush_and_wait_blocks_on_the_job_in_flight_and_then_flushes_newer_edits() {
    let mut rig = rig(&["one"]);
    let open = rig.hold_next_job();
    rig.type_at(0, 3, "A");
    rig.clock.advance(ms(800));
    rig.session.poll();
    rig.type_at(0, 4, "B");
    open.send(()).unwrap();

    rig.session.flush_and_wait().unwrap();

    assert_eq!(rig.on_disk(0), "oneAB");
    assert!(matches!(rig.session.flush_state(), FlushState::Clean));
    assert_eq!(rig.session.worker.last_generation, 2);
    assert!(rig.session.next_flush_deadline().is_none());
}

#[test]
fn undo_while_a_job_holds_the_book_stays_in_memory_and_the_next_flush_writes_it() {
    let mut rig = rig(&["one"]);
    let open = rig.hold_next_job();
    rig.type_at(0, 3, "A");
    rig.clock.advance(ms(800));
    rig.session.poll();
    assert_eq!(rig.session.worker.in_flight, Some(1));

    assert!(undo(&mut rig.session));

    assert_eq!(rig.session.manuscript().project().text, "one");
    assert!(matches!(rig.session.flush_state(), FlushState::Dirty));
    assert!(rig.session.worker.try_reply().unwrap().is_none());
    open.send(()).unwrap();
    drain(&mut rig.session);
    assert_eq!(rig.on_disk(0), "oneA");
    assert!(matches!(rig.session.flush_state(), FlushState::Dirty));
    rig.session.flush_and_wait().unwrap();
    assert_eq!(rig.on_disk(0), "one");
}

#[test]
fn a_clean_session_has_no_flush_deadline() {
    let mut rig = rig(&["one"]);
    assert!(rig.session.next_flush_deadline().is_none());
    rig.type_at(0, 3, "A");
    assert!(rig.session.next_flush_deadline().is_some());
    rig.session.flush_and_wait().unwrap();
    assert!(rig.session.next_flush_deadline().is_none());
}

#[test]
fn a_reply_of_another_generation_is_unrecoverable_and_never_applied() {
    let mut rig = rig(&["one"]);
    let open = rig.hold_next_job();
    rig.type_at(0, 3, "A");
    rig.clock.advance(ms(800));
    rig.session.poll();
    // The session now expects another job than the one that answers.
    rig.session.worker.in_flight = Some(2);
    open.send(()).unwrap();

    drain(&mut rig.session);

    assert!(rig.session.requires_reopen());
    assert!(matches!(rig.session.book, BookSlot::Lost));
    assert_eq!(rig.session.manuscript().project().text, "oneA");
    assert!(rig.session.can_undo());
}
