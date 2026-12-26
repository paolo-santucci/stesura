//! Session tests for snapshots: the one of the day, those the author asks for and
//! the restore as one Undo step (STO-07, STO-09, BEN-15).

use super::*;
use crate::calendar::{parse_day, Calendar, Moment};
use crate::storage::{Snapshot, SnapshotInfo, SnapshotKind};
use std::sync::Mutex;

/// A calendar that shows the day it was told.
struct Days(Mutex<i64>);

impl Calendar for Days {
    fn now(&self) -> Option<Moment> {
        let day = *self.0.lock().unwrap();
        Some(Moment {
            seconds: day * 86_400,
            day: parse_day(&format!("1970-01-{:02}", day + 1)).unwrap(),
        })
    }
}

struct Rig {
    root: tempfile::TempDir,
    library: Library,
    id: Uuid,
    chapters: Vec<Uuid>,
    days: Arc<Days>,
    session: EditingSession,
}

fn rig(prose: &[&str]) -> Rig {
    let (root, library, book) = book_with(prose);
    let id = book.manifest.book.id;
    let days = Arc::new(Days(Mutex::new(0)));
    let mut session = EditingSession::open(library.clone(), id).unwrap();
    session.set_calendar(days.clone());
    Rig {
        root,
        library,
        id,
        chapters: chapter_ids(&book),
        days,
        session,
    }
}

impl Rig {
    fn type_at(&mut self, chapter: usize, text: &str) {
        let point = Position {
            chapter: self.chapters[chapter],
            offset: 0,
        };
        edit(&mut self.session, point, point, text);
    }

    /// What Take Snapshot does: save, then the library alone.
    fn take(&mut self) -> Option<SnapshotInfo> {
        self.session.flush_and_wait().unwrap();
        let now = self.days.now().unwrap();
        self.library.take_manual_snapshot(self.id, now).unwrap()
    }

    fn list(&self) -> Vec<SnapshotInfo> {
        self.library.snapshots(self.id).unwrap().snapshots
    }

    fn kinds(&self) -> Vec<SnapshotKind> {
        self.list().iter().map(|info| info.kind).collect()
    }

    fn read(&self, index: usize) -> Snapshot {
        let id = self.list().remove(index).id;
        self.library.read_snapshot(self.id, &id).unwrap()
    }

    fn texts(&self) -> Vec<String> {
        let chapters = self.session.manuscript().chapters().iter();
        chapters.map(|c| c.body().visible_text()).collect()
    }

    /// The texts, after checking that the disk holds the same.
    fn saved(&mut self) -> Vec<String> {
        let loaded = settled(&mut self.session, &self.library, self.id);
        assert_eq!(
            Manuscript::from_book(&loaded).unwrap(),
            *self.session.manuscript()
        );
        self.texts()
    }
}

fn old_texts(snapshot: &Snapshot) -> Vec<String> {
    let text = |id| snapshot.chapter(id).unwrap().body().visible_text();
    snapshot.chapters().iter().map(|c| text(c.id)).collect()
}

#[test]
fn the_first_save_of_a_day_keeps_the_book_as_it_was() {
    let mut rig = rig(&["one", "two"]);
    rig.session.flush_and_wait().unwrap();
    assert!(rig.list().is_empty(), "an unchanged book needs none");
    rig.type_at(0, "A ");
    assert!(rig.list().is_empty(), "typing writes nothing");
    rig.session.flush_and_wait().unwrap();
    rig.type_at(1, "B ");
    rig.session.flush_and_wait().unwrap();
    assert_eq!(rig.kinds(), [SnapshotKind::Daily]);
    assert_eq!(old_texts(&rig.read(0)), ["one", "two"]);

    *rig.days.0.lock().unwrap() = 1;
    rig.session.flush_and_wait().unwrap();
    assert_eq!(rig.kinds().len(), 1, "a new day without a change");
    rig.type_at(0, "C ");
    rig.session.flush_and_wait().unwrap();
    assert_eq!(old_texts(&rig.read(0)), ["A one", "B two"]);
}

#[test]
fn a_structural_change_can_be_the_first_of_the_day() {
    let mut rig = rig(&["one", "two"]);
    let chapter = rig.chapters[1];
    run(&mut rig.session, StructuralRequest::Delete { chapter });
    assert_eq!(old_texts(&rig.read(0)), ["one", "two"]);
    // Undoing it is the first change of the next day.
    *rig.days.0.lock().unwrap() = 1;
    assert!(undo(&mut rig.session));
    assert_eq!(rig.kinds(), [SnapshotKind::Daily; 2]);
    assert_eq!(old_texts(&rig.read(0)), ["one"]);
}

#[test]
fn a_day_snapshot_that_fails_does_not_hold_back_the_text() {
    let mut rig = rig(&["one"]);
    let book = rig.root.path().join("books").join(rig.id.to_string());
    fs::write(book.join("history"), "not a folder").unwrap();
    rig.type_at(0, "A ");
    assert_eq!(rig.saved(), ["A one"]);
    assert!(matches!(
        rig.session.take_day_failure(),
        Some(Error::InvalidSnapshot)
    ));
    assert!(rig.session.take_day_failure().is_none());
    // It is tried again with the next change.
    fs::remove_file(book.join("history")).unwrap();
    rig.type_at(0, "B ");
    rig.session.flush_and_wait().unwrap();
    assert_eq!(rig.kinds(), [SnapshotKind::Daily]);
}

#[test]
fn a_snapshot_the_author_asks_for_holds_what_is_not_saved_yet() {
    let mut rig = rig(&["one"]);
    rig.type_at(0, "A ");
    let taken = rig.take().unwrap();
    assert_eq!(taken.kind, SnapshotKind::Manual);
    assert_eq!(taken.words, 2);
    assert_eq!(old_texts(&rig.read(0)), ["A one"]);
    assert_eq!(rig.take(), None);
    assert_eq!(rig.kinds(), [SnapshotKind::Manual, SnapshotKind::Daily]);
}

#[test]
fn restoring_the_book_is_one_step_with_a_snapshot_before_it() {
    let mut rig = rig(&["one", "two"]);
    let _ = rig.take().unwrap();
    let snapshot = rig.read(0);
    rig.type_at(0, "A ");
    let first = rig.chapters[0];
    run(
        &mut rig.session,
        StructuralRequest::Split {
            chapter: first,
            offset: 2,
        },
    );
    rig.type_at(1, "B ");
    let changed = rig.saved();
    assert_eq!(changed, ["A ", "one", "B two"]);

    let restored = rig
        .session
        .restore_snapshot(&snapshot, RestoreScope::Book, None);
    let step = restored.unwrap().unwrap();
    assert!(step.report.structure_changed);
    assert_eq!(rig.saved(), ["one", "two"]);
    assert_eq!(rig.kinds()[0], SnapshotKind::BeforeRestore);
    assert_eq!(old_texts(&rig.read(0)), changed);
    // The chapter the snapshot did not have waits in the Darlings, and comes back.
    let darlings = rig.session.manuscript().items().darlings();
    assert_eq!(darlings.len(), 1);
    assert_eq!(darlings[0].reading_text(), "one");
    let darling = darlings[0].id;

    assert!(undo(&mut rig.session));
    assert_eq!(rig.saved(), changed);
    assert!(rig.session.manuscript().items().darlings().is_empty());
    assert!(redo(&mut rig.session));
    assert_eq!(rig.saved(), ["one", "two"]);
    let back = rig.session.restore_darling(darling, None).unwrap();
    assert!(matches!(back, DarlingRestore::Restored(_)));
    assert_eq!(rig.saved(), ["one", "one", "two"]);
}

#[test]
fn editing_after_a_restore_and_undoing_it_all_returns_to_the_start() {
    // Two sections without an identifier: the first save after an edit adds them.
    let mut rig = rig(&["one", "two"]);
    let book = rig.root.path().join("books").join(rig.id.to_string());
    let file = book.join(format!("manuscript/{}.md", rig.chapters[0]));
    fs::write(&file, "a\n\n***\n\nb").unwrap();
    rig.session = EditingSession::open(rig.library.clone(), rig.id).unwrap();
    rig.session.set_calendar(rig.days.clone());
    let _ = rig.take().unwrap();
    let snapshot = rig.read(0);
    rig.type_at(0, "X");
    let edited = rig.saved();
    let _ = rig
        .session
        .restore_snapshot(&snapshot, RestoreScope::Chapter(rig.chapters[0]), None)
        .unwrap()
        .unwrap();
    rig.type_at(0, "Y");
    let last = rig.saved();
    for _ in 0..2 {
        assert!(undo(&mut rig.session) && undo(&mut rig.session));
        assert_eq!(rig.saved(), edited);
        assert!(redo(&mut rig.session) && redo(&mut rig.session));
        assert_eq!(rig.saved(), last);
    }
}

#[test]
fn restoring_what_is_already_there_does_nothing() {
    let mut rig = rig(&["one", "two"]);
    let _ = rig.take().unwrap();
    let snapshot = rig.read(0);
    for scope in [RestoreScope::Book, RestoreScope::Chapter(rig.chapters[1])] {
        let restored = rig.session.restore_snapshot(&snapshot, scope, None);
        assert_eq!(restored.unwrap(), None);
    }
    assert_eq!(rig.kinds(), [SnapshotKind::Manual]);
    assert!(!rig.session.can_undo());
}

#[test]
fn nothing_is_restored_without_a_snapshot_of_now() {
    let mut rig = rig(&["one", "two"]);
    let _ = rig.take().unwrap();
    let snapshot = rig.read(0);
    rig.type_at(0, "A ");
    rig.session.flush_and_wait().unwrap();
    let history = rig.root.path().join("books").join(rig.id.to_string());
    let history = history.join("history");
    fs::rename(&history, history.with_file_name("away")).unwrap();
    fs::write(&history, "not a folder").unwrap();
    let refused = rig
        .session
        .restore_snapshot(&snapshot, RestoreScope::Book, None);
    assert!(matches!(
        refused,
        Err(SessionError::Rejected(Error::InvalidSnapshot))
    ));
    assert_eq!(rig.saved(), ["A one", "two"]);
}

#[test]
fn a_passage_of_a_snapshot_goes_to_the_darlings_and_the_text_stays() {
    let mut rig = rig(&["one two three"]);
    let _ = rig.take().unwrap();
    let snapshot = rig.read(0);
    let chapter = snapshot.chapter(rig.chapters[0]).unwrap();
    rig.type_at(0, "A ");
    let words = rig.session.keep_in_darlings(&chapter, 4..7, None).unwrap();
    assert!(matches!(words, EditOutcome::Applied { .. }));
    assert_eq!(rig.saved(), ["A one two three"]);
    let darlings = rig.session.manuscript().items().darlings().to_vec();
    assert_eq!(darlings[0].reading_text(), "two");
    assert!(undo(&mut rig.session));
    assert!(rig.session.manuscript().items().darlings().is_empty());
    assert_eq!(rig.saved(), ["A one two three"]);

    let nothing = rig.session.keep_in_darlings(&chapter, 3..4, None);
    assert_eq!(nothing.unwrap(), EditOutcome::Unchanged);
    let past = rig.session.keep_in_darlings(&chapter, 4..99, None);
    assert!(matches!(past, Err(Error::InvalidLocation)));
}
