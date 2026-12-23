use super::*;
use crate::document::model::{Block, Inline};
use crate::storage::{
    ChapterDeletion, ChapterMerge, ChapterMetadataChange, ChapterSplit, StructuralCommand,
};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

/// A typed replacement between two positions.
pub(super) fn typed(start: Position, end: Position, text: &str) -> TextEdit<'_> {
    TextEdit {
        start,
        end,
        text,
        source: EditSource::Typing,
    }
}

/// Records a typed replacement that must change the text; returns the caret.
pub(super) fn edit(
    session: &mut EditingSession,
    start: Position,
    end: Position,
    text: &str,
) -> Position {
    match session.replace(typed(start, end, text)).unwrap() {
        EditOutcome::Applied { caret, .. } => caret,
        other => panic!("expected an applied edit, got {other:?}"),
    }
}

/// The caret of an applied edit, or `None` for an edit that changed nothing.
fn caret_of(outcome: EditOutcome) -> Option<Position> {
    match outcome {
        EditOutcome::Applied { caret, .. } => Some(caret),
        EditOutcome::Unchanged => None,
        EditOutcome::BoundaryKey(key) => panic!("unexpected boundary key {key:?}"),
    }
}

/// Undo, true when something was reverted.
pub(super) fn undo(session: &mut EditingSession) -> bool {
    session.undo().unwrap().is_some()
}

/// Redo, true when something was replayed.
pub(super) fn redo(session: &mut EditingSession) -> bool {
    session.redo().unwrap().is_some()
}

/// The book as the session holds it, without flushing.
fn book_of(session: &EditingSession) -> &OpenedBook {
    match &session.book {
        BookSlot::Home(book) => book,
        _ => panic!("the book is not at home"),
    }
}

/// The book after every edit is durable.
pub(super) fn durable(session: &mut EditingSession) -> &OpenedBook {
    session.flush_and_wait().unwrap();
    book_of(session)
}

/// The book as the disk holds it after every edit is durable.
fn settled(session: &mut EditingSession, library: &Library, id: Uuid) -> OpenedBook {
    session.flush_and_wait().unwrap();
    library.load(id).unwrap()
}

/// A structural step that failed because a file changed outside the session.
fn assert_storage_external<T: std::fmt::Debug>(result: std::result::Result<T, SessionError>) {
    assert!(
        matches!(
            result,
            Err(SessionError::Storage(StorageFailure::ExternalChange))
        ),
        "{result:?}"
    );
}

#[test]
fn text_and_structure_share_one_chronological_history() {
    let root = tempfile::tempdir().unwrap();
    let library = Library::open(root.path()).unwrap();
    let mut book = library.create("Book", "it-IT").unwrap();
    let id = book.manifest.book.id;
    let first = book.manifest.chapters[0].id;
    library.save_chapter(&mut book, first, "È 🌱").unwrap();
    let mut session = EditingSession::open(library.clone(), id).unwrap();
    let point = Position {
        chapter: first,
        offset: 3,
    };
    edit(&mut session, point, point, " fine");
    let split = ChapterSplit::prepare(durable(&mut session), first, 2).unwrap();
    let suffix = split.inserted_id();
    assert!(session.execute(StructuralCommand::Split(split)).unwrap());
    let point = Position {
        chapter: suffix,
        offset: 1,
    };
    edit(&mut session, point, point, "漢");
    assert_eq!(
        durable(&mut session).chapter_prose(suffix).unwrap(),
        "🌱漢 fine"
    );

    assert!(undo(&mut session));
    assert_eq!(
        durable(&mut session).chapter_prose(suffix).unwrap(),
        "🌱 fine"
    );
    assert!(undo(&mut session));
    assert_eq!(
        durable(&mut session).chapter_prose(first).unwrap(),
        "È 🌱 fine"
    );
    assert!(undo(&mut session));
    assert_eq!(durable(&mut session).chapter_prose(first).unwrap(), "È 🌱");
    assert!(!undo(&mut session));

    for _ in 0..3 {
        assert!(redo(&mut session));
    }
    assert!(!redo(&mut session));
    let saved = settled(&mut session, &library, id);
    assert_eq!(saved.manifest.chapters[1].id, suffix);
    assert_eq!(saved.chapter_prose(suffix).unwrap(), "🌱漢 fine");
}

#[test]
fn noops_preserve_redo_and_new_text_discards_structural_redo() {
    let root = tempfile::tempdir().unwrap();
    let library = Library::open(root.path()).unwrap();
    let book = library.create("Book", "it-IT").unwrap();
    let id = book.manifest.book.id;
    let first = book.manifest.chapters[0].id;
    let mut session = EditingSession::open(library.clone(), id).unwrap();
    let rename = ChapterMetadataChange::rename(durable(&mut session), first, Some("A")).unwrap();
    assert!(session
        .execute(StructuralCommand::Metadata(rename))
        .unwrap());
    assert!(undo(&mut session));

    let point = Position {
        chapter: first,
        offset: 0,
    };
    assert!(matches!(
        session.replace(typed(point, point, "\0")),
        Err(Error::UnsupportedText)
    ));
    assert_eq!(
        session.replace(typed(point, point, "")).unwrap(),
        EditOutcome::Unchanged
    );
    let noop = ChapterMetadataChange::rename(durable(&mut session), first, None).unwrap();
    assert!(!session.execute(StructuralCommand::Metadata(noop)).unwrap());
    assert!(redo(&mut session));
    assert!(undo(&mut session));
    edit(&mut session, point, point, "New");
    assert!(!redo(&mut session));
    assert!(undo(&mut session));
    assert_eq!(durable(&mut session).chapter_prose(first).unwrap(), "");
    assert_eq!(session.manifest().chapters[0].title, None);
}

#[test]
fn history_availability_tracks_branching_and_storage_failure() {
    let root = tempfile::tempdir().unwrap();
    let library = Library::open(root.path()).unwrap();
    let mut book = library.create("Book", "it-IT").unwrap();
    let id = book.manifest.book.id;
    let first = book.manifest.chapters[0].id;
    let mut session = EditingSession::open(library.clone(), id).unwrap();
    let point = Position {
        chapter: first,
        offset: 0,
    };

    assert!(!session.can_undo());
    assert!(!session.can_redo());
    assert!(!session.requires_reopen());
    edit(&mut session, point, point, "Draft");
    assert!(session.can_undo());
    assert!(!session.can_redo());
    assert!(undo(&mut session));
    assert!(!session.can_undo());
    assert!(session.can_redo());
    assert_eq!(
        session.replace(typed(point, point, "")).unwrap(),
        EditOutcome::Unchanged
    );
    assert!(session.can_redo());
    edit(&mut session, point, point, "New");
    assert!(session.can_undo());
    assert!(!session.can_redo());

    book = library.load(id).unwrap();
    library.save_chapter(&mut book, first, "External").unwrap();
    // A storage failure does not poison the session (FR-24): Undo of text is
    // in memory, and the change shows only when the text is flushed.
    assert!(undo(&mut session));
    assert!(!session.can_undo());
    assert!(session.can_redo());
    assert!(redo(&mut session));
    assert!(matches!(
        session.flush_and_wait(),
        Err(StorageFailure::ExternalChange)
    ));
    assert!(!session.requires_reopen());
    assert!(session.can_undo());
    assert!(!session.can_redo());
    assert_eq!(
        library.load(id).unwrap().chapter_prose(first).unwrap(),
        "External"
    );
}

#[test]
fn mixed_history_retains_exactly_the_latest_fifty_actions() {
    let root = tempfile::tempdir().unwrap();
    let library = Library::open(root.path()).unwrap();
    let book = library.create("Book", "it-IT").unwrap();
    let id = book.manifest.book.id;
    let first = book.manifest.chapters[0].id;
    let mut session = EditingSession::open(library.clone(), id).unwrap();

    let initial =
        ChapterMetadataChange::rename(durable(&mut session), first, Some("Initial")).unwrap();
    assert!(session
        .execute(StructuralCommand::Metadata(initial))
        .unwrap());
    for offset in 0..25 {
        let title = format!("Chapter {offset}");
        let rename =
            ChapterMetadataChange::rename(durable(&mut session), first, Some(&title)).unwrap();
        assert!(session
            .execute(StructuralCommand::Metadata(rename))
            .unwrap());
        let point = Position {
            chapter: first,
            offset,
        };
        edit(&mut session, point, point, "è");
    }

    for _ in 0..50 {
        assert!(session.can_undo());
        assert!(undo(&mut session));
    }
    assert!(!session.can_undo());
    assert!(!undo(&mut session));
    let saved = settled(&mut session, &library, id);
    assert_eq!(saved.manifest.chapters[0].title.as_deref(), Some("Initial"));
    assert_eq!(saved.chapter_prose(first).unwrap(), "");

    for _ in 0..50 {
        assert!(session.can_redo());
        assert!(redo(&mut session));
    }
    assert!(!session.can_redo());
    assert!(!redo(&mut session));
    let saved = settled(&mut session, &library, id);
    assert_eq!(
        saved.manifest.chapters[0].title.as_deref(),
        Some("Chapter 24")
    );
    assert_eq!(saved.chapter_prose(first).unwrap(), "è".repeat(25));
}

#[test]
fn projected_edit_maps_unicode_and_preserves_chapter_identity() {
    let root = tempfile::tempdir().unwrap();
    let library = Library::open(root.path()).unwrap();
    let mut book = library.create("Book", "it-IT").unwrap();
    let id = book.manifest.book.id;
    let first = book.manifest.chapters[0].id;
    library.save_chapter(&mut book, first, "È🌱").unwrap();
    let second = library.append_chapter(&mut book, None, "漢fine").unwrap();
    let mut session = EditingSession::open(library.clone(), id).unwrap();
    let projection = session.manuscript().project();

    let outcome = session
        .replace_projected(&projection, 1, 4, "é", EditSource::Typing)
        .unwrap();
    assert_eq!(
        caret_of(outcome),
        Some(Position {
            chapter: first,
            offset: 2,
        })
    );
    let saved = settled(&mut session, &library, id);
    assert_eq!(saved.chapter_prose(first).unwrap(), "Èé");
    assert_eq!(saved.chapter_prose(second).unwrap(), "fine");
    assert_eq!(saved.manifest.chapters[1].id, second);

    assert!(undo(&mut session));
    let saved = settled(&mut session, &library, id);
    assert_eq!(saved.chapter_prose(first).unwrap(), "È🌱");
    assert_eq!(saved.chapter_prose(second).unwrap(), "漢fine");
    assert!(redo(&mut session));
    let saved = settled(&mut session, &library, id);
    assert_eq!(saved.chapter_prose(first).unwrap(), "Èé");
    assert_eq!(saved.chapter_prose(second).unwrap(), "fine");
}

#[test]
fn stale_projection_with_identical_text_cannot_edit_reordered_chapters() {
    let root = tempfile::tempdir().unwrap();
    let library = Library::open(root.path()).unwrap();
    let mut book = library.create("Book", "it-IT").unwrap();
    let id = book.manifest.book.id;
    let first = book.manifest.chapters[0].id;
    library.save_chapter(&mut book, first, "same").unwrap();
    let second = library.append_chapter(&mut book, None, "same").unwrap();
    let mut session = EditingSession::open(library.clone(), id).unwrap();
    let stale = session.manuscript().project();
    let reorder = ChapterMetadataChange::reorder(durable(&mut session), second, 0).unwrap();
    assert!(session
        .execute(StructuralCommand::Metadata(reorder))
        .unwrap());
    let current = session.manuscript().project();
    assert_eq!(stale.text, current.text);
    assert!(matches!(
        session.replace_projected(&stale, 0, 1, "X", EditSource::Typing),
        Err(Error::StaleProjection)
    ));
    assert!(matches!(
        session.replace_projected(&current, 0, 99, "X", EditSource::Typing),
        Err(Error::InvalidLocation)
    ));
    assert!(matches!(
        session.replace_projected(&current, 1, 0, "X", EditSource::Typing),
        Err(Error::InvalidLocation)
    ));
    assert!(!session.requires_reopen());
    assert!(undo(&mut session));
    assert!(!session.can_undo());
    assert!(session.can_redo());
    let saved = settled(&mut session, &library, id);
    assert_eq!(saved.manifest.chapters[0].id, first);
    assert_eq!(saved.chapter_prose(first).unwrap(), "same");
    assert_eq!(saved.chapter_prose(second).unwrap(), "same");
}

#[test]
fn projected_batch_is_one_durable_history_action() {
    let root = tempfile::tempdir().unwrap();
    let library = Library::open(root.path()).unwrap();
    let mut book = library.create("Book", "it-IT").unwrap();
    let id = book.manifest.book.id;
    let first = book.manifest.chapters[0].id;
    library.save_chapter(&mut book, first, "È🌱").unwrap();
    let second = library.append_chapter(&mut book, None, "漢fine").unwrap();
    let mut session = EditingSession::open(library.clone(), id).unwrap();
    let projection = session.manuscript().project();
    let edits = [
        ProjectedEdit {
            start: 1,
            end: 2,
            replacement: "",
        },
        ProjectedEdit {
            start: 2,
            end: 2,
            replacement: "é",
        },
    ];

    let outcome = session
        .replace_projected_batch(&projection, &edits, EditSource::Typing)
        .unwrap();
    assert_eq!(
        caret_of(outcome),
        Some(Position {
            chapter: second,
            offset: 1,
        })
    );
    let saved = settled(&mut session, &library, id);
    assert_eq!(saved.chapter_prose(first).unwrap(), "È");
    assert_eq!(saved.chapter_prose(second).unwrap(), "é漢fine");
    assert!(undo(&mut session));
    assert!(!session.can_undo());
    let saved = settled(&mut session, &library, id);
    assert_eq!(saved.chapter_prose(first).unwrap(), "È🌱");
    assert_eq!(saved.chapter_prose(second).unwrap(), "漢fine");
    assert!(redo(&mut session));
    assert!(!session.can_redo());
    let saved = settled(&mut session, &library, id);
    assert_eq!(saved.chapter_prose(first).unwrap(), "È");
    assert_eq!(saved.chapter_prose(second).unwrap(), "é漢fine");
}

#[test]
fn invalid_projected_batch_preserves_prose_and_redo() {
    let root = tempfile::tempdir().unwrap();
    let library = Library::open(root.path()).unwrap();
    let mut book = library.create("Book", "it-IT").unwrap();
    let id = book.manifest.book.id;
    let first = book.manifest.chapters[0].id;
    library.save_chapter(&mut book, first, "È").unwrap();
    let mut session = EditingSession::open(library.clone(), id).unwrap();
    let point = Position {
        chapter: first,
        offset: 1,
    };
    edit(&mut session, point, point, "🌱");
    assert!(undo(&mut session));
    let projection = session.manuscript().project();
    let edits = [
        ProjectedEdit {
            start: 0,
            end: 1,
            replacement: "漢",
        },
        ProjectedEdit {
            start: 1,
            end: 99,
            replacement: "",
        },
    ];

    assert!(matches!(
        session.replace_projected_batch(&projection, &edits, EditSource::Typing),
        Err(Error::InvalidLocation)
    ));
    assert!(!session.requires_reopen());
    assert!(!session.can_undo());
    assert!(session.can_redo());
    assert_eq!(durable(&mut session).chapter_prose(first).unwrap(), "È");
    assert_eq!(
        settled(&mut session, &library, id)
            .chapter_prose(first)
            .unwrap(),
        "È"
    );
    assert!(redo(&mut session));
    assert_eq!(
        settled(&mut session, &library, id)
            .chapter_prose(first)
            .unwrap(),
        "È🌱"
    );
}

#[test]
fn empty_and_net_noop_batches_preserve_redo() {
    let root = tempfile::tempdir().unwrap();
    let library = Library::open(root.path()).unwrap();
    let book = library.create("Book", "it-IT").unwrap();
    let id = book.manifest.book.id;
    let first = book.manifest.chapters[0].id;
    let mut session = EditingSession::open(library.clone(), id).unwrap();
    let point = Position {
        chapter: first,
        offset: 0,
    };
    edit(&mut session, point, point, "Draft");
    assert!(undo(&mut session));
    let projection = session.manuscript().project();
    assert_eq!(
        session
            .replace_projected_batch(&projection, &[], EditSource::Typing)
            .unwrap(),
        EditOutcome::Unchanged
    );
    let edits = [
        ProjectedEdit {
            start: 0,
            end: 0,
            replacement: "🌱",
        },
        ProjectedEdit {
            start: 0,
            end: 1,
            replacement: "",
        },
    ];
    assert_eq!(
        session
            .replace_projected_batch(&projection, &edits, EditSource::Typing)
            .unwrap(),
        EditOutcome::Unchanged
    );
    assert!(!session.can_undo());
    assert!(session.can_redo());
    assert_eq!(
        settled(&mut session, &library, id)
            .chapter_prose(first)
            .unwrap(),
        ""
    );
    assert!(redo(&mut session));
    assert_eq!(
        settled(&mut session, &library, id)
            .chapter_prose(first)
            .unwrap(),
        "Draft"
    );
}

#[test]
fn staged_group_previews_without_writing_and_commits_one_action() {
    let root = tempfile::tempdir().unwrap();
    let library = Library::open(root.path()).unwrap();
    let mut book = library.create("Book", "it-IT").unwrap();
    let id = book.manifest.book.id;
    let first = book.manifest.chapters[0].id;
    library.save_chapter(&mut book, first, "È🌱").unwrap();
    let second = library.append_chapter(&mut book, None, "漢").unwrap();
    let mut session = EditingSession::open(library.clone(), id).unwrap();
    let projection = session.manuscript().project();
    let mut group = session.begin_projected_group(&projection).unwrap();
    group
        .replace(&ProjectedEdit {
            start: 1,
            end: 4,
            replacement: "é",
        })
        .unwrap();
    assert_eq!(group.preview().text, "Èé\n");
    group
        .replace(&ProjectedEdit {
            start: 3,
            end: 3,
            replacement: "漢",
        })
        .unwrap();
    assert_eq!(group.preview().text, "Èé\n漢");
    let saved = settled(&mut session, &library, id);
    assert_eq!(saved.chapter_prose(first).unwrap(), "È🌱");
    assert!(!session.can_undo());

    let outcome = session
        .commit_projected_group(group, EditSource::Typing)
        .unwrap();
    assert_eq!(
        caret_of(outcome),
        Some(Position {
            chapter: second,
            offset: 1,
        })
    );
    let saved = settled(&mut session, &library, id);
    assert_eq!(saved.chapter_prose(first).unwrap(), "Èé");
    assert!(undo(&mut session));
    assert!(!session.can_undo());
    let saved = settled(&mut session, &library, id);
    assert_eq!(saved.chapter_prose(first).unwrap(), "È🌱");
    assert!(redo(&mut session));
    let saved = settled(&mut session, &library, id);
    assert_eq!(saved.chapter_prose(first).unwrap(), "Èé");
}

#[test]
fn discarded_or_invalid_staged_group_preserves_redo() {
    let root = tempfile::tempdir().unwrap();
    let library = Library::open(root.path()).unwrap();
    let book = library.create("Book", "it-IT").unwrap();
    let id = book.manifest.book.id;
    let first = book.manifest.chapters[0].id;
    let mut session = EditingSession::open(library.clone(), id).unwrap();
    let point = Position {
        chapter: first,
        offset: 0,
    };
    edit(&mut session, point, point, "Draft");
    assert!(undo(&mut session));
    let projection = session.manuscript().project();
    let insert = ProjectedEdit {
        start: 0,
        end: 0,
        replacement: "🌱",
    };
    let mut abandoned = session.begin_projected_group(&projection).unwrap();
    abandoned.replace(&insert).unwrap();
    drop(abandoned);
    let mut invalid = session.begin_projected_group(&projection).unwrap();
    invalid.replace(&insert).unwrap();
    let out_of_range = ProjectedEdit {
        start: 1,
        end: 99,
        replacement: "",
    };
    assert!(matches!(
        invalid.replace(&out_of_range),
        Err(Error::InvalidLocation)
    ));
    assert!(matches!(
        invalid.replace(&insert),
        Err(Error::StaleProjection)
    ));
    assert!(matches!(
        session.commit_projected_group(invalid, EditSource::Typing),
        Err(Error::StaleProjection)
    ));
    assert!(!session.requires_reopen());
    assert!(!session.can_undo());
    assert!(session.can_redo());
    assert_eq!(
        settled(&mut session, &library, id)
            .chapter_prose(first)
            .unwrap(),
        ""
    );
    assert!(redo(&mut session));
}

#[test]
fn staged_group_rejects_reordered_identical_chapters() {
    let root = tempfile::tempdir().unwrap();
    let library = Library::open(root.path()).unwrap();
    let mut book = library.create("Book", "it-IT").unwrap();
    let id = book.manifest.book.id;
    let first = book.manifest.chapters[0].id;
    library.save_chapter(&mut book, first, "same").unwrap();
    let second = library.append_chapter(&mut book, None, "same").unwrap();
    let mut session = EditingSession::open(library.clone(), id).unwrap();
    let projection = session.manuscript().project();
    let mut group = session.begin_projected_group(&projection).unwrap();
    group
        .replace(&ProjectedEdit {
            start: 0,
            end: 1,
            replacement: "X",
        })
        .unwrap();
    let reorder = ChapterMetadataChange::reorder(durable(&mut session), second, 0).unwrap();
    assert!(session
        .execute(StructuralCommand::Metadata(reorder))
        .unwrap());
    assert!(matches!(
        session.commit_projected_group(group, EditSource::Typing),
        Err(Error::StaleProjection)
    ));
    assert!(!session.requires_reopen());
    let saved = settled(&mut session, &library, id);
    assert_eq!(saved.manifest.chapters[0].id, second);
    assert_eq!(saved.chapter_prose(first).unwrap(), "same");
    assert_eq!(saved.chapter_prose(second).unwrap(), "same");
    assert!(undo(&mut session));
    assert!(!session.can_undo());
}

#[test]
fn staged_group_rejects_another_book_and_changed_prose() {
    let root = tempfile::tempdir().unwrap();
    let library = Library::open(root.path()).unwrap();
    let book = library.create("Book", "it-IT").unwrap();
    let id = book.manifest.book.id;
    let first = book.manifest.chapters[0].id;
    let another = library.create("Another", "it-IT").unwrap();
    let mut other = EditingSession::open(library.clone(), another.manifest.book.id).unwrap();
    let mut session = EditingSession::open(library.clone(), id).unwrap();
    let projection = session.manuscript().project();
    let insert = ProjectedEdit {
        start: 0,
        end: 0,
        replacement: "🌱",
    };
    let mut wrong_book = session.begin_projected_group(&projection).unwrap();
    wrong_book.replace(&insert).unwrap();
    assert!(matches!(
        other.commit_projected_group(wrong_book, EditSource::Typing),
        Err(Error::StaleProjection)
    ));
    assert!(!other.can_undo());
    let mut stale = session.begin_projected_group(&projection).unwrap();
    stale.replace(&insert).unwrap();
    let point = Position {
        chapter: first,
        offset: 0,
    };
    edit(&mut session, point, point, "New");
    assert!(matches!(
        session.commit_projected_group(stale, EditSource::Typing),
        Err(Error::StaleProjection)
    ));
    let saved = settled(&mut session, &library, id);
    assert_eq!(saved.chapter_prose(first).unwrap(), "New");
    assert!(undo(&mut session));
    assert!(!session.can_undo());
}

/// A conflict found by the flush does not block the session any more (FR-24).
#[test]
fn storage_conflict_blocks_further_history_until_reopen() {
    let root = tempfile::tempdir().unwrap();
    let library = Library::open(root.path()).unwrap();
    let mut book = library.create("Book", "it-IT").unwrap();
    let id = book.manifest.book.id;
    let first = book.manifest.chapters[0].id;
    let mut session = EditingSession::open(library.clone(), id).unwrap();
    let point = Position {
        chapter: first,
        offset: 0,
    };
    edit(&mut session, point, point, "Draft");
    book = library.load(id).unwrap();
    library.save_chapter(&mut book, first, "External").unwrap();

    assert!(matches!(
        session.flush_and_wait(),
        Err(StorageFailure::ExternalChange)
    ));
    assert!(!session.requires_reopen());
    assert!(undo(&mut session));
    assert!(redo(&mut session));
    edit(&mut session, point, point, "New");
    assert_eq!(session.manuscript().project().text, "NewDraft");
    assert_eq!(
        library.load(id).unwrap().chapter_prose(first).unwrap(),
        "External"
    );
    let mut reopened = EditingSession::open(library.clone(), id).unwrap();
    assert!(!undo(&mut reopened));
    assert_eq!(book_of(&reopened).chapter_prose(first).unwrap(), "External");
}

// Text and structural history behaviour, observed through the session.

/// A fresh library holding one book with a chapter per entry of `prose`.
fn book_with(prose: &[&str]) -> (tempfile::TempDir, Library, OpenedBook) {
    let root = tempfile::tempdir().unwrap();
    let library = Library::open(root.path()).unwrap();
    let mut book = library.create("Book", "it-IT").unwrap();
    let first = book.manifest.chapters[0].id;
    library.save_chapter(&mut book, first, prose[0]).unwrap();
    for text in &prose[1..] {
        library.append_chapter(&mut book, None, text).unwrap();
    }
    (root, library, book)
}

/// Every file below the books directory with its bytes, to prove that a
/// refused operation wrote nothing.
fn snapshot(root: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut files = BTreeMap::new();
    let mut pending = vec![root.join("books")];
    // Walk the whole tree: chapters, manifests, archives and journals.
    while let Some(directory) = pending.pop() {
        for entry in fs::read_dir(directory).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                pending.push(path);
            } else {
                let bytes = fs::read(&path).unwrap();
                files.insert(path, bytes);
            }
        }
    }
    files
}

fn chapter_ids(book: &OpenedBook) -> Vec<Uuid> {
    book.manifest.chapters.iter().map(|c| c.id).collect()
}

fn prose(book: &OpenedBook) -> Vec<String> {
    chapter_ids(book)
        .into_iter()
        .map(|id| book.chapter_prose(id).unwrap().to_owned())
        .collect()
}

/// A file changed by another handle since this session read it (FR-20).
fn assert_external_change<T: std::fmt::Debug>(result: Result<T>) {
    assert!(matches!(result, Err(Error::ExternalChange)), "{result:?}");
}

#[test]
fn mixed_structural_commands_undo_and_redo_in_order() {
    // The first pass edits a restored chapter externally between two Undo
    // steps; the second completes the round trip undisturbed.
    for external_save in [true, false] {
        let (_root, library, start) = book_with(&["È 🌱", "漢字"]);
        let id = start.manifest.book.id;
        let first = start.manifest.chapters[0].id;
        let other = start.manifest.chapters[1].id;
        let mut session = EditingSession::open(library.clone(), id).unwrap();

        let split = ChapterSplit::prepare(durable(&mut session), first, 2).unwrap();
        let suffix = split.inserted_id();
        assert!(session.execute(StructuralCommand::Split(split)).unwrap());
        let merge = ChapterMerge::prepare(durable(&mut session), first, suffix).unwrap();
        assert!(session.execute(StructuralCommand::Merge(merge)).unwrap());
        let rename =
            ChapterMetadataChange::rename(durable(&mut session), first, Some("Title")).unwrap();
        assert!(session
            .execute(StructuralCommand::Metadata(rename))
            .unwrap());
        let movement = ChapterMetadataChange::reorder(durable(&mut session), other, 0).unwrap();
        assert!(session
            .execute(StructuralCommand::Metadata(movement))
            .unwrap());
        let deletion = ChapterDeletion::prepare(durable(&mut session), other).unwrap();
        assert!(session
            .execute(StructuralCommand::Delete(deletion))
            .unwrap());
        let final_manifest = session.manifest().clone();

        assert!(undo(&mut session));
        if external_save {
            let mut external = library.load(id).unwrap();
            library
                .save_chapter(&mut external, other, "Later 漢字")
                .unwrap();
            assert_storage_external(session.undo());
            // The failed Undo did not move the cursor and left the session usable.
            assert!(!session.requires_reopen());
            assert!(session.can_undo());
            let saved = library.load(id).unwrap();
            assert_eq!(saved.chapter_prose(other).unwrap(), "Later 漢字");
            continue;
        }
        for _ in 0..4 {
            assert!(undo(&mut session));
        }
        assert!(!undo(&mut session));
        assert_eq!(durable(&mut session).manifest, start.manifest);
        assert_eq!(chapter_ids(durable(&mut session)), [first, other]);
        assert_eq!(prose(durable(&mut session)), ["È 🌱", "漢字"]);

        for _ in 0..5 {
            assert!(redo(&mut session));
        }
        assert!(!redo(&mut session));
        let saved = settled(&mut session, &library, id);
        assert_eq!(saved.manifest, final_manifest);
        // Merging the halves of a split paragraph keeps two paragraphs:
        // visible text is left + virtual newline + right (plan TASK-31).
        assert_eq!(prose(&saved), ["È \n🌱"]);
    }
}

#[test]
fn text_edit_after_structural_undo_shares_the_single_history() {
    let (_root, library, start) = book_with(&["È 🌱", "漢字"]);
    let id = start.manifest.book.id;
    let first = start.manifest.chapters[0].id;
    let mut session = EditingSession::open(library.clone(), id).unwrap();

    let split = ChapterSplit::prepare(durable(&mut session), first, 2).unwrap();
    assert!(session.execute(StructuralCommand::Split(split)).unwrap());
    assert!(undo(&mut session));
    let point = Position {
        chapter: first,
        offset: 0,
    };
    edit(&mut session, point, point, "A ");
    assert!(!redo(&mut session));

    let split = ChapterSplit::prepare(durable(&mut session), first, 4).unwrap();
    assert!(session.execute(StructuralCommand::Split(split)).unwrap());
    assert_eq!(prose(durable(&mut session)), ["A È ", "🌱", "漢字"]);

    assert!(undo(&mut session));
    assert_eq!(prose(durable(&mut session)), ["A È 🌱", "漢字"]);
    assert!(undo(&mut session));
    assert!(!undo(&mut session));
    let saved = settled(&mut session, &library, id);
    assert_eq!(saved.manifest, start.manifest);
    assert_eq!(prose(&saved), ["È 🌱", "漢字"]);
}

#[test]
fn cross_chapter_replace_undo_redo_preserves_ids_and_unicode() {
    let (_root, library, start) = book_with(&["È 🌱", "漢字 due", "terzo"]);
    let id = start.manifest.book.id;
    let ids = chapter_ids(&start);
    let mut session = EditingSession::open(library.clone(), id).unwrap();
    let from = Position {
        chapter: ids[0],
        offset: 2,
    };
    let to = Position {
        chapter: ids[1],
        offset: 3,
    };

    edit(&mut session, from, to, "nuovo");
    let edited = ["È nuovo", "due", "terzo"];
    assert_eq!(prose(&settled(&mut session, &library, id)), edited);

    assert!(undo(&mut session));
    let saved = settled(&mut session, &library, id);
    assert_eq!(chapter_ids(&saved), ids);
    assert_eq!(prose(&saved), ["È 🌱", "漢字 due", "terzo"]);

    assert!(redo(&mut session));
    let saved = settled(&mut session, &library, id);
    assert_eq!(chapter_ids(&saved), ids);
    assert_eq!(prose(&saved), edited);
}

const PLACEHOLDER_ID: &str = "0b9f3a4e-6c1d-4a52-9d7e-3f8a1c2b4d5e";

/// Replaces the bytes of the only chapter of a fresh book, so that a session
/// opened afterwards reads `source` from disk. Returns the book id, the chapter
/// id and the chapter file.
fn book_with_source(source: &str) -> (tempfile::TempDir, Library, Uuid, Uuid, PathBuf) {
    let (root, library, start) = book_with(&["seed"]);
    let book = start.manifest.book.id;
    let chapter = start.manifest.chapters[0].id;
    let file = root
        .path()
        .join("books")
        .join(book.to_string())
        .join("manuscript")
        .join(format!("{chapter}.md"));
    fs::write(&file, source).unwrap();
    (root, library, book, chapter, file)
}

#[test]
fn resolving_a_placeholder_is_a_replace_over_its_one_scalar_and_undo_restores_the_bytes() {
    let original = format!("x[long reminder]{{#p-{PLACEHOLDER_ID} .placeholder}}y");
    let (_root, library, book, chapter, file) = book_with_source(&original);
    let mut session = EditingSession::open(library, book).unwrap();
    let at = |offset| Position { chapter, offset };

    edit(&mut session, at(1), at(2), "");
    session.flush_and_wait().unwrap();
    assert_eq!(fs::read_to_string(&file).unwrap(), "xy");

    assert!(undo(&mut session));
    session.flush_and_wait().unwrap();
    assert_eq!(fs::read_to_string(&file).unwrap(), original);

    assert!(redo(&mut session));
    session.flush_and_wait().unwrap();
    assert_eq!(fs::read_to_string(&file).unwrap(), "xy");
}

#[test]
fn a_note_anchor_keeps_its_identifier_across_edit_save_and_reload() {
    let original = format!("a[]{{#a-{PLACEHOLDER_ID}}}b");
    let (_root, library, book, chapter, file) = book_with_source(&original);
    let mut session = EditingSession::open(library.clone(), book).unwrap();
    let at = |offset| Position { chapter, offset };

    edit(&mut session, at(0), at(0), "Z");
    edit(&mut session, at(3), at(3), "Z");
    session.flush_and_wait().unwrap();
    let edited = format!("Za[]{{#a-{PLACEHOLDER_ID}}}Zb");
    assert_eq!(fs::read_to_string(&file).unwrap(), edited);

    let reloaded = library.load(book).unwrap();
    let body = reloaded.document().chapters().next().unwrap().body();
    let [Block::Paragraph(paragraph)] = body.blocks() else {
        panic!("expected one paragraph, got {:?}", body.blocks());
    };
    let anchors: Vec<Uuid> = paragraph
        .content()
        .iter()
        .filter_map(|inline| match inline {
            Inline::Anchor(id) => Some(id.uuid()),
            _ => None,
        })
        .collect();
    assert_eq!(anchors, [Uuid::parse_str(PLACEHOLDER_ID).unwrap()]);
}

#[test]
fn invalid_and_noop_text_edits_add_no_history() {
    let (_root, library, start) = book_with(&["È 🌱", "漢字"]);
    let id = start.manifest.book.id;
    let first = start.manifest.chapters[0].id;
    let mut session = EditingSession::open(library.clone(), id).unwrap();
    let point = Position {
        chapter: first,
        offset: 1,
    };

    assert!(matches!(
        session.replace(typed(point, point, "\0")),
        Err(Error::UnsupportedText)
    ));
    assert!(!session.requires_reopen());
    assert!(!session.can_undo());
    assert_eq!(
        session.replace(typed(point, point, "")).unwrap(),
        EditOutcome::Unchanged
    );
    assert!(!session.can_undo());

    edit(&mut session, point, point, "A");
    assert!(undo(&mut session));
    edit(&mut session, point, point, "B");
    assert!(!redo(&mut session));
    assert!(undo(&mut session));
    assert!(!undo(&mut session));
    assert_eq!(
        prose(&settled(&mut session, &library, id)),
        ["È 🌱", "漢字"]
    );
}

#[test]
fn failed_inverse_changes_nothing_and_requires_reopen() {
    let (root, library, start) = book_with(&["È 🌱", "漢字"]);
    let id = start.manifest.book.id;
    let first = start.manifest.chapters[0].id;
    let mut session = EditingSession::open(library.clone(), id).unwrap();
    let split = ChapterSplit::prepare(durable(&mut session), first, 2).unwrap();
    let suffix = split.inserted_id();
    assert!(session.execute(StructuralCommand::Split(split)).unwrap());
    let mut external = library.load(id).unwrap();
    library
        .save_chapter(&mut external, suffix, "Later")
        .unwrap();
    let manifest = session.manifest().clone();
    let in_memory = prose(durable(&mut session));
    let files = snapshot(root.path());

    assert_storage_external(session.undo());

    assert_eq!(snapshot(root.path()), files);
    assert_eq!(*session.manifest(), manifest);
    assert_eq!(prose(book_of(&session)), in_memory);
    // The cursor did not move: the same Undo fails the same way and Redo has
    // nothing to replay. The session is not poisoned (FR-24).
    assert!(!session.requires_reopen());
    let point = Position {
        chapter: first,
        offset: 0,
    };
    assert_storage_external(session.undo());
    assert!(!redo(&mut session));
    edit(&mut session, point, point, "New");
    assert_eq!(snapshot(root.path()), files);
}

#[test]
fn command_prepared_for_another_book_is_rejected() {
    let (root, library, book) = book_with(&["È 🌱", "漢字"]);
    let other = library.create("Other", "en").unwrap();
    let first = book.manifest.chapters[0].id;
    let rename = ChapterMetadataChange::rename(&book, first, Some("A")).unwrap();
    let mut session = EditingSession::open(library.clone(), other.manifest.book.id).unwrap();
    let files = snapshot(root.path());

    assert_external_change(session.execute(StructuralCommand::Metadata(rename)));

    assert!(!session.can_undo());
    assert!(!session.requires_reopen());
    assert_eq!(snapshot(root.path()), files);
}

#[test]
fn out_of_band_structure_change_blocks_execute_and_undo() {
    // One session per operation; neither conflict poisons its session.
    for use_undo in [false, true] {
        let (root, library, start) = book_with(&["È 🌱", "漢字"]);
        let id = start.manifest.book.id;
        let first = start.manifest.chapters[0].id;
        let mut session = EditingSession::open(library.clone(), id).unwrap();
        let rename =
            ChapterMetadataChange::rename(durable(&mut session), first, Some("A")).unwrap();
        assert!(session
            .execute(StructuralCommand::Metadata(rename))
            .unwrap());
        let mut external = library.load(id).unwrap();
        library
            .set_chapter_title(&mut external, first, Some("B"))
            .unwrap();
        let files = snapshot(root.path());

        if use_undo {
            assert_storage_external(session.undo());
        } else {
            let next =
                ChapterMetadataChange::rename(durable(&mut session), first, Some("C")).unwrap();
            assert_external_change(session.execute(StructuralCommand::Metadata(next)));
        }

        assert!(!session.requires_reopen());
        assert_eq!(snapshot(root.path()), files);
        let saved = library.load(id).unwrap();
        assert_eq!(saved.manifest.chapters[0].title.as_deref(), Some("B"));
    }
}

#[test]
fn deletion_undo_redo_restores_chapter_and_rejects_tampered_archive() {
    let (root, library, mut book) = book_with(&["È 🌱", "漢字", "terzo"]);
    let id = book.manifest.book.id;
    let middle = book.manifest.chapters[1].id;
    library
        .set_chapter_title(&mut book, middle, Some("Titolo"))
        .unwrap();
    let mut session = EditingSession::open(library.clone(), id).unwrap();
    let deletion = ChapterDeletion::prepare(durable(&mut session), middle).unwrap();
    assert!(session
        .execute(StructuralCommand::Delete(deletion))
        .unwrap());
    let detached = session.manifest().clone();

    assert!(undo(&mut session));
    let saved = settled(&mut session, &library, id);
    assert_eq!(saved.manifest, book.manifest);
    assert_eq!(saved.manifest.chapters[1].id, middle);
    assert_eq!(saved.manifest.chapters[1].title.as_deref(), Some("Titolo"));
    assert_eq!(prose(&saved), ["È 🌱", "漢字", "terzo"]);
    assert!(redo(&mut session));
    assert_eq!(settled(&mut session, &library, id).manifest, detached);

    let archive = root
        .path()
        .join(format!("books/{id}/.deleted-{middle}.toml"));
    let record = fs::read_to_string(&archive).unwrap();
    fs::write(&archive, record.replace("Titolo", "Altered")).unwrap();
    let files = snapshot(root.path());

    assert_storage_external(session.undo());

    assert!(!session.requires_reopen());
    assert_eq!(snapshot(root.path()), files);
    assert_eq!(*session.manifest(), detached);
}

// Owned library handle: a session does not borrow from its creator.

/// A session on a one-chapter book, returned after the handle that created
/// the library was dropped, next to a clone of that handle.
fn open_session() -> (tempfile::TempDir, Library, EditingSession) {
    let root = tempfile::tempdir().unwrap();
    let creator = Library::open(root.path()).unwrap();
    let id = creator.create("Book", "it-IT").unwrap().manifest.book.id;
    let session = EditingSession::open(creator.clone(), id).unwrap();
    (root, creator.clone(), session)
}

fn start_of_first_chapter(session: &EditingSession) -> Position {
    Position {
        chapter: session.manifest().chapters[0].id,
        offset: 0,
    }
}

#[test]
fn session_edits_and_replays_after_its_creator_handle_is_dropped() {
    let (_root, library, mut session) = open_session();
    let id = session.manifest().book.id;
    let point = start_of_first_chapter(&session);
    edit(&mut session, point, point, "È 🌱");
    assert!(undo(&mut session));
    assert_eq!(prose(&settled(&mut session, &library, id)), [""]);
    assert!(redo(&mut session));
    assert_eq!(prose(&settled(&mut session, &library, id)), ["È 🌱"]);
}

#[test]
fn cloned_library_saves_after_the_session_is_dropped() {
    let (_root, library, mut session) = open_session();
    let id = session.manifest().book.id;
    let point = start_of_first_chapter(&session);
    edit(&mut session, point, point, "Draft");
    drop(session);

    let mut book = library.load(id).unwrap();
    library.save(&mut book, "漢字").unwrap();

    assert_eq!(prose(&library.load(id).unwrap()), ["漢字"]);
}

#[test]
fn change_through_a_clone_conflicts_with_the_live_session() {
    let (root, library, mut session) = open_session();
    let id = session.manifest().book.id;
    let point = start_of_first_chapter(&session);
    let mut external = library.load(id).unwrap();
    library.save(&mut external, "Clone 漢字").unwrap();
    let files = snapshot(root.path());

    // Recording touches memory only; the conflict shows at the flush, and the
    // prose of the session stays in memory (FR-24).
    edit(&mut session, point, point, "Session");
    assert!(matches!(
        session.flush_and_wait(),
        Err(StorageFailure::ExternalChange)
    ));

    assert!(!session.requires_reopen());
    assert_eq!(session.manuscript().project().text, "Session");
    assert_eq!(snapshot(root.path()), files);
}

#[test]
fn second_of_two_independently_opened_libraries_conflicts() {
    let (root, library, start) = book_with(&["È 🌱"]);
    let id = start.manifest.book.id;
    let mut first = EditingSession::open(library, id).unwrap();
    let other = Library::open(root.path()).unwrap();
    let mut second = EditingSession::open(other, id).unwrap();
    let point = start_of_first_chapter(&first);
    edit(&mut first, point, point, "First ");
    first.flush_and_wait().unwrap();
    let files = snapshot(root.path());

    edit(&mut second, point, point, "Second ");
    assert!(matches!(
        second.flush_and_wait(),
        Err(StorageFailure::ExternalChange)
    ));

    assert!(!second.requires_reopen());
    assert_eq!(second.manuscript().project().text, "Second È 🌱");
    assert_eq!(snapshot(root.path()), files);
}

#[test]
fn edit_across_a_chapter_holding_an_unknown_block_is_protected_and_writes_nothing() {
    let (root, library, start) = book_with(&["first", "second", "third"]);
    let id = start.manifest.book.id;
    let middle = start.manifest.chapters[1].id;
    let file = root
        .path()
        .join("books")
        .join(id.to_string())
        .join("manuscript")
        .join(format!("{middle}.md"));
    fs::write(&file, "> quoted").unwrap();
    let mut session = EditingSession::open(library, id).unwrap();
    let projection = session.manuscript().project();
    let end = projection.text.chars().count() - 2;
    let files = snapshot(root.path());

    let result = session.replace_projected(&projection, 2, end, "x", EditSource::Typing);

    assert!(matches!(result, Err(Error::ProtectedContent)), "{result:?}");
    assert!(!session.requires_reopen());
    assert!(!session.can_undo());
    assert_eq!(snapshot(root.path()), files);
}

// Typed failures: what is refused before a write, and what a write reports.

#[test]
fn requests_refused_before_a_write_keep_the_session_and_the_files() {
    let (root, library, start) = book_with(&["È 🌱", "漢字"]);
    let id = start.manifest.book.id;
    let first = start.manifest.chapters[0].id;
    let mut session = EditingSession::open(library, id).unwrap();
    let projection = session.manuscript().project();
    let at = |offset| Position {
        chapter: first,
        offset,
    };
    let files = snapshot(root.path());

    assert!(matches!(
        session.replace(typed(at(9), at(9), "x")),
        Err(Error::InvalidLocation)
    ));
    assert!(matches!(
        session.replace(typed(at(2), at(1), "x")),
        Err(Error::InvalidLocation)
    ));
    assert!(matches!(
        session.replace_projected(&projection, 0, 99, "x", EditSource::Typing),
        Err(Error::InvalidLocation)
    ));
    assert!(matches!(
        session.replace_projected(&projection, 2, 1, "x", EditSource::Typing),
        Err(Error::InvalidLocation)
    ));
    for text in ["\r", "\0"] {
        assert!(matches!(
            session.replace(typed(at(0), at(0), text)),
            Err(Error::UnsupportedText)
        ));
        assert!(matches!(
            session.replace_projected(&projection, 0, 0, text, EditSource::Typing),
            Err(Error::UnsupportedText)
        ));
    }

    assert!(!session.requires_reopen());
    assert!(!session.can_undo());
    assert_eq!(prose(durable(&mut session)), ["È 🌱", "漢字"]);
    assert_eq!(snapshot(root.path()), files);
}

#[derive(Clone, Copy, Debug)]
enum Write {
    Text,
    Execute,
    Undo,
    Redo,
}

#[test]
fn a_failed_write_is_typed_and_requires_reopen() {
    for write in [Write::Text, Write::Execute, Write::Undo, Write::Redo] {
        for delete_chapter in [false, true] {
            let (root, library, start) = book_with(&["È 🌱"]);
            let id = start.manifest.book.id;
            let first = start.manifest.chapters[0].id;
            let mut session = EditingSession::open(library.clone(), id).unwrap();
            let point = Position {
                chapter: first,
                offset: 0,
            };
            edit(&mut session, point, point, "Draft ");
            if matches!(write, Write::Redo) {
                assert!(undo(&mut session));
            }
            if delete_chapter {
                let chapter = format!("books/{id}/manuscript/{first}.md");
                fs::remove_file(root.path().join(chapter)).unwrap();
            } else {
                let mut external = library.load(id).unwrap();
                library.save(&mut external, "External").unwrap();
            }
            let files = snapshot(root.path());

            // Recording, Undo and Redo of text touch memory only: the failure
            // shows at the flush. A structural command flushes first.
            let failure = match write {
                Write::Text => {
                    edit(&mut session, point, point, "New");
                    session.flush_and_wait().unwrap_err()
                }
                Write::Execute => {
                    let rename =
                        ChapterMetadataChange::rename(book_of(&session), first, Some("A")).unwrap();
                    let error = session
                        .execute(StructuralCommand::Metadata(rename))
                        .unwrap_err();
                    assert!(matches!(error, Error::ExternalChange), "{error:?}");
                    match session.flush_state() {
                        FlushState::Failed(failure) => failure.clone(),
                        state => panic!("expected a failed state, got {state:?}"),
                    }
                }
                Write::Undo => {
                    // The text equals the baseline again, so there is nothing
                    // to write and no conflict to see until the next edit.
                    assert!(undo(&mut session));
                    session.flush_and_wait().unwrap();
                    edit(&mut session, point, point, "Again");
                    session.flush_and_wait().unwrap_err()
                }
                Write::Redo => {
                    assert!(redo(&mut session));
                    session.flush_and_wait().unwrap_err()
                }
            };

            // A deleted chapter and a rewritten one both differ from the
            // baseline, so both are an external change (FR-20, EC-34).
            assert!(
                matches!(failure, StorageFailure::ExternalChange),
                "{write:?}, deleted: {delete_chapter}: {failure:?}"
            );
            // The session keeps accepting edits (FR-24).
            assert!(!session.requires_reopen());
            let more = edit(&mut session, point, point, "More");
            assert_eq!(more.offset, 4);
            assert!(session
                .begin_projected_group(&session.manuscript().project())
                .is_ok());
            assert_eq!(snapshot(root.path()), files);
        }
    }
}

#[test]
fn a_new_session_has_nothing_to_replay_and_writes_nothing() {
    let (root, library, start) = book_with(&[""]);
    let mut session = EditingSession::open(library, start.manifest.book.id).unwrap();
    let files = snapshot(root.path());

    assert!(!undo(&mut session));
    assert!(!redo(&mut session));

    assert!(!session.can_undo());
    assert!(!session.can_redo());
    assert_eq!(snapshot(root.path()), files);
}

mod failure;
mod flush;
mod measure;
mod reconcile;
mod recording;
mod structural;
