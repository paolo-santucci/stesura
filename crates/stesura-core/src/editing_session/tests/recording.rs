//! Session tests for recording and grouping of edits (FR-01 to FR-06, FR-13,
//! FR-14, FR-20). Time comes from a manual clock, so no test sleeps (NFR-09).

use super::*;
use crate::editing_session::clock::ManualClock;
use crate::storage::{reset_storage_calls, storage_calls_on_this_thread};
use std::time::Duration;

/// A session on a book with one chapter per entry of `prose`, opened with
/// a manual clock that starts at the instant of opening.
struct Rig {
    root: tempfile::TempDir,
    library: Library,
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
    fn at(&self, chapter: usize, offset: usize) -> Position {
        Position {
            chapter: self.chapters[chapter],
            offset,
        }
    }

    /// Types `text` at a caret, without selection.
    fn type_at(&mut self, chapter: usize, offset: usize, text: &str) -> Position {
        let point = self.at(chapter, offset);
        edit(&mut self.session, point, point, text)
    }

    /// Presses Backspace at `caret`: removes the scalar before it.
    fn backspace(&mut self, chapter: usize, caret: usize) -> Position {
        let (start, end) = (self.at(chapter, caret - 1), self.at(chapter, caret));
        edit(&mut self.session, start, end, "")
    }

    fn text(&self) -> String {
        self.session.manuscript().project().text
    }

    /// How many Undo steps the history holds, by undoing all of them.
    fn undo_all(&mut self) -> usize {
        let mut steps = 0;
        while undo(&mut self.session) {
            steps += 1;
        }
        steps
    }

    fn chapter_file(&self, chapter: usize) -> PathBuf {
        self.root
            .path()
            .join("books")
            .join(self.id.to_string())
            .join("manuscript")
            .join(format!("{}.md", self.chapters[chapter]))
    }
}

#[test]
fn a_hundred_typed_edits_call_no_storage_and_change_no_file() {
    let mut rig = rig(&["one", "two", "three"]);
    let files = snapshot(rig.root.path());
    reset_storage_calls();

    for offset in 0..100 {
        rig.type_at(1, offset % 3, "x");
    }

    assert_eq!(storage_calls_on_this_thread(), 0);
    assert_eq!(snapshot(rig.root.path()), files);
    assert!(rig.text().contains("xxx"));
    assert!(matches!(rig.session.flush_state(), FlushState::Dirty));
}

#[test]
fn typing_within_a_second_is_one_group_and_a_pause_of_a_second_starts_another() {
    let mut rig = rig(&["", "other"]);
    rig.type_at(0, 0, "a");
    rig.type_at(0, 1, "b");
    rig.clock.advance(Duration::from_millis(999));
    rig.type_at(0, 2, "c");
    rig.clock.advance(Duration::from_millis(1000));
    rig.type_at(0, 3, "d");

    assert_eq!(rig.text(), "abcd\nother");
    assert!(undo(&mut rig.session));
    assert_eq!(rig.text(), "abc\nother");
    assert!(undo(&mut rig.session));
    assert_eq!(rig.text(), "\nother");
    assert!(!undo(&mut rig.session));
}

#[test]
fn replacing_a_range_with_equal_text_is_unchanged_and_keeps_redo() {
    let mut rig = rig(&["hello"]);
    rig.type_at(0, 5, "!");
    assert!(undo(&mut rig.session));
    assert!(rig.session.can_redo());

    let outcome = rig
        .session
        .replace(typed(rig.at(0, 0), rig.at(0, 2), "he"))
        .unwrap();

    assert_eq!(outcome, EditOutcome::Unchanged);
    assert!(rig.session.can_redo());
    assert!(!rig.session.can_undo());
    assert!(redo(&mut rig.session));
    assert_eq!(rig.text(), "hello!");
}

#[test]
fn undo_and_redo_return_the_caret_the_place_and_the_report() {
    let mut rig = rig(&["", "next"]);
    let chapter = rig.chapters[0];
    let applied = rig
        .session
        .replace(typed(rig.at(0, 0), rig.at(0, 0), "ab"))
        .unwrap();
    let EditOutcome::Applied { caret, report } = applied else {
        panic!("expected an applied edit");
    };
    let forward = ChangeReport {
        chapters: vec![ChapterChange {
            chapter,
            old: 0..0,
            new_len: 2,
        }],
        structure_changed: false,
    };
    assert_eq!(caret, rig.at(0, 2));
    assert_eq!(report, forward);

    let undone = rig.session.undo().unwrap().unwrap();

    assert_eq!(undone.caret, rig.at(0, 0));
    assert_eq!(undone.report, forward.invert());
    assert_eq!(
        undone.place,
        Place {
            chapter,
            range: 0..0,
        }
    );
    let redone = rig.session.redo().unwrap().unwrap();
    assert_eq!(redone.caret, rig.at(0, 2));
    assert_eq!(redone.report, forward);
    assert_eq!(
        redone.place,
        Place {
            chapter,
            range: 0..2,
        }
    );
}

#[test]
fn a_rejected_edit_leaves_the_open_group_open() {
    let mut rig = rig(&["", "other"]);
    rig.type_at(0, 0, "a");

    let invalid = rig
        .session
        .replace(typed(rig.at(0, 99), rig.at(0, 99), "x"));
    let unsupported = rig.session.replace(typed(rig.at(0, 1), rig.at(0, 1), "\0"));
    assert!(matches!(invalid, Err(Error::InvalidLocation)));
    assert!(matches!(unsupported, Err(Error::UnsupportedText)));
    rig.type_at(0, 1, "b");

    assert_eq!(rig.text(), "ab\nother");
    assert_eq!(rig.undo_all(), 1);
    assert_eq!(rig.text(), "\nother");
}

#[test]
fn the_history_holds_fifty_closed_groups_and_evicts_the_oldest() {
    let mut rig = rig(&[""]);
    for offset in 0..51 {
        rig.type_at(0, offset, "x");
        rig.clock.advance(Duration::from_millis(1000));
    }

    assert_eq!(rig.undo_all(), 50);

    assert_eq!(rig.text(), "x");
    assert!(!undo(&mut rig.session));
    assert_eq!(rig.session.history.closed_len(), 50);
}

#[test]
fn a_backspace_run_is_one_deletion_group_apart_from_the_typing_around_it() {
    let mut rig = rig(&["abcdef"]);
    rig.type_at(0, 6, "g");
    rig.clock.advance(Duration::from_millis(1000));
    for caret in (3..=6).rev() {
        rig.backspace(0, caret);
        rig.clock.advance(Duration::from_millis(10));
    }
    rig.type_at(0, 2, "!");
    assert_eq!(rig.text(), "ab!g");

    let steps = rig.session.undo().unwrap().unwrap();
    assert_eq!(rig.text(), "abg");
    assert_eq!(steps.caret, rig.at(0, 2));
    let steps = rig.session.undo().unwrap().unwrap();
    assert_eq!(rig.text(), "abcdefg");
    assert_eq!(steps.caret, rig.at(0, 6));
    assert!(undo(&mut rig.session));
    assert_eq!(rig.text(), "abcdef");
    assert!(!undo(&mut rig.session));
}

#[test]
fn a_paste_and_a_paragraph_break_are_groups_of_their_own() {
    let mut rig = rig(&[""]);
    rig.type_at(0, 0, "a");
    let paste = TextEdit {
        start: rig.at(0, 1),
        end: rig.at(0, 1),
        text: "bc",
        source: EditSource::Paste,
    };
    let EditOutcome::Applied { .. } = rig.session.replace(paste).unwrap() else {
        panic!("expected an applied paste");
    };
    rig.type_at(0, 3, "d");
    rig.type_at(0, 4, "\n");
    rig.type_at(0, 5, "e");

    assert_eq!(rig.text(), "abcd\ne");
    assert_eq!(rig.undo_all(), 5);
}

#[test]
fn a_selection_across_chapters_keeps_chapters_and_titles_in_one_group() {
    let (root, library, mut book) = book_with(&["first one", "second", "third part"]);
    let id = book.manifest.book.id;
    let ids = chapter_ids(&book);
    for (index, title) in ["A", "B", "C"].into_iter().enumerate() {
        library
            .set_chapter_title(&mut book, ids[index], Some(title))
            .unwrap();
    }
    let mut session = EditingSession::open(library.clone(), id).unwrap();
    let manifest = session.manifest().clone();
    let from = Position {
        chapter: ids[0],
        offset: 6,
    };
    let to = Position {
        chapter: ids[2],
        offset: 6,
    };

    edit(&mut session, from, to, "Z");

    assert_eq!(session.manuscript().project().text, "first Z\n\npart");
    assert_eq!(*session.manifest(), manifest);
    assert_eq!(chapter_ids(&settled(&mut session, &library, id)), ids);
    assert!(undo(&mut session));
    assert_eq!(
        session.manuscript().project().text,
        "first one\nsecond\nthird part"
    );
    assert!(!undo(&mut session));
    drop(root);
}

#[test]
fn deleting_exactly_a_separator_changes_nothing_and_typing_over_it_appends() {
    let mut rig = rig(&["one", "two"]);
    let files = snapshot(rig.root.path());
    let key = BoundaryKey {
        retained: rig.chapters[0],
        removed: rig.chapters[1],
    };

    let deletion = rig
        .session
        .replace(typed(rig.at(0, 3), rig.at(1, 0), ""))
        .unwrap();

    assert_eq!(deletion, EditOutcome::BoundaryKey(key));
    assert_eq!(rig.text(), "one\ntwo");
    assert!(!rig.session.can_undo());
    assert_eq!(snapshot(rig.root.path()), files);

    let (start, end) = (rig.at(0, 3), rig.at(1, 0));
    let caret = edit(&mut rig.session, start, end, "X");

    assert_eq!(rig.text(), "oneX\ntwo");
    assert_eq!(caret, rig.at(0, 4));
    assert_eq!(rig.session.manifest().chapters.len(), 2);
}

#[test]
fn flush_and_wait_writes_the_text_once_and_a_second_flush_writes_nothing() {
    let mut rig = rig(&["one", "two", "three"]);
    let before = snapshot(rig.root.path());
    rig.type_at(1, 3, "!");

    rig.session.flush_and_wait().unwrap();

    assert_eq!(fs::read_to_string(rig.chapter_file(1)).unwrap(), "two!");
    assert!(matches!(rig.session.flush_state(), FlushState::Clean));
    let after = snapshot(rig.root.path());
    let changed: Vec<_> = after
        .iter()
        .filter(|(path, bytes)| before.get(*path) != Some(*bytes))
        .map(|(path, _)| path.clone())
        .collect();
    assert_eq!(changed, [rig.chapter_file(1)]);
    rig.session.flush_and_wait().unwrap();
    assert_eq!(snapshot(rig.root.path()), after);
    assert!(rig.session.can_undo());
    assert_eq!(
        settled(&mut rig.session, &rig.library, rig.id).manifest,
        *rig.session.manifest()
    );
}
