//! Session tests for structural requests, the boundary join and composite
//! actions (FR-05, FR-07, FR-08, FR-11, FR-12, FR-15, EC-08, EC-20 to EC-23,
//! EC-27, EC-36, EC-37).

use super::*;
use crate::document::model::{AnchorId, Body, ChapterDocument, Paragraph, SectionMark};
use crate::markdown::parse_body;
use crate::storage::{reset_storage_calls, storage_calls_on_this_thread};
use boundary::{BoundaryKey, BoundaryOutcome, BoundaryRefusal};

/// A session on a book with one chapter per entry of the prose it was built from.
struct Fixture {
    root: tempfile::TempDir,
    library: Library,
    id: Uuid,
    chapters: Vec<Uuid>,
    session: EditingSession,
}

fn open(root: tempfile::TempDir, library: Library, book: &OpenedBook) -> Fixture {
    let id = book.manifest.book.id;
    let session = EditingSession::open(library.clone(), id).unwrap();
    Fixture {
        root,
        library,
        id,
        chapters: chapter_ids(book),
        session,
    }
}

fn fixture(prose: &[&str]) -> Fixture {
    let (root, library, book) = book_with(prose);
    open(root, library, &book)
}

impl Fixture {
    fn at(&self, chapter: usize, offset: usize) -> Position {
        Position {
            chapter: self.chapters[chapter],
            offset,
        }
    }

    /// The separator between chapter `chapter` and the next one, as a range.
    fn separator(&self, chapter: usize, end_of_chapter: usize) -> (Position, Position) {
        (self.at(chapter, end_of_chapter), self.at(chapter + 1, 0))
    }

    /// Records a deletion of exactly the separator and returns its key.
    fn key_of_separator(&mut self, chapter: usize, end_of_chapter: usize) -> BoundaryKey {
        let (start, end) = self.separator(chapter, end_of_chapter);
        match self.session.replace(typed(start, end, "")).unwrap() {
            EditOutcome::BoundaryKey(key) => key,
            other => panic!("expected a boundary key, got {other:?}"),
        }
    }

    /// Everything the book holds on disk once every edit is durable.
    fn durable_files(&mut self) -> std::collections::BTreeMap<PathBuf, Vec<u8>> {
        self.session.flush_and_wait().unwrap();
        snapshot(self.root.path())
    }

    fn saved(&self) -> OpenedBook {
        self.library.load(self.id).unwrap()
    }
}

/// Every file of `before` is still on disk with the same bytes. A reverted
/// split or merge keeps its detached chapter file, so extra files are allowed.
fn assert_files_kept(
    before: &std::collections::BTreeMap<PathBuf, Vec<u8>>,
    after: &std::collections::BTreeMap<PathBuf, Vec<u8>>,
) {
    for (path, bytes) in before {
        assert_eq!(after.get(path), Some(bytes), "{} changed", path.display());
    }
}

fn joined(outcome: BoundaryOutcome) -> HistoryStep {
    match outcome {
        BoundaryOutcome::Joined(step) => step,
        other @ BoundaryOutcome::Refused(_) => panic!("expected a join, got {other:?}"),
    }
}

#[test]
fn backspace_at_an_untitled_chapter_start_joins_as_one_undoable_entry() {
    let mut f = fixture(&["ab", "cd"]);
    let before = f.durable_files();
    let manifest = f.session.manifest().clone();
    let key = f.key_of_separator(0, 2);
    assert_eq!(
        key,
        BoundaryKey {
            retained: f.chapters[0],
            removed: f.chapters[1],
        }
    );
    // Asking for the key changed nothing and recorded nothing.
    assert!(!f.session.can_undo());

    let step = joined(f.session.join_at_boundary(key).unwrap());

    assert_eq!(step.caret, f.at(0, 2));
    assert!(step.report.structure_changed);
    assert_eq!(f.session.manifest().chapters.len(), 1);
    assert_eq!(f.session.manuscript().project().text, "ab\ncd");
    assert_eq!(prose(&f.saved()), ["ab\ncd"]);

    let undone = f.session.undo().unwrap();
    assert!(undone.is_some());
    assert!(!f.session.can_undo(), "the join was one entry");
    assert_eq!(*f.session.manifest(), manifest);
    assert_eq!(chapter_ids(&f.saved()), f.chapters);
    assert_eq!(prose(&f.saved()), ["ab", "cd"]);
    assert_eq!(f.session.manuscript().project().text, "ab\ncd");
    assert_files_kept(&before, &f.durable_files());

    assert!(f.session.redo().unwrap().is_some());
    assert_eq!(f.session.manifest().chapters.len(), 1);
    assert_eq!(prose(&f.saved()), ["ab\ncd"]);
}

#[test]
fn delete_at_the_end_of_a_chapter_gives_the_same_key_and_join() {
    let mut f = fixture(&["ab", "cd"]);
    let projection = f.session.manuscript().project();
    // The projection holds "ab", the virtual newline, "cd": Delete at offset 2.
    let outcome = f
        .session
        .replace_projected(&projection, 2, 3, "", EditSource::Typing)
        .unwrap();
    let EditOutcome::BoundaryKey(key) = outcome else {
        panic!("expected a boundary key, got {outcome:?}");
    };
    assert_eq!(key, f.key_of_separator(0, 2));

    let step = joined(f.session.join_at_boundary(key).unwrap());

    assert_eq!(step.caret, f.at(0, 2));
    assert_eq!(prose(&f.saved()), ["ab\ncd"]);
}

#[test]
fn a_titled_chapter_refuses_the_join_and_forces_no_barrier() {
    let (root, library, mut book) = book_with(&["ab", "cd"]);
    let second = book.manifest.chapters[1].id;
    library
        .set_chapter_title(&mut book, second, Some("Two"))
        .unwrap();
    let mut f = open(root, library, &book);
    let point = f.at(0, 0);
    edit(&mut f.session, point, point, "x");
    let files = snapshot(f.root.path());
    let manifest = f.session.manifest().clone();
    let text = f.session.manuscript().project().text;
    reset_storage_calls();

    let outcome = f
        .session
        .join_at_boundary(BoundaryKey {
            retained: f.chapters[0],
            removed: f.chapters[1],
        })
        .unwrap();

    assert!(matches!(
        outcome,
        BoundaryOutcome::Refused(BoundaryRefusal::TitledChapter)
    ));
    assert_eq!(storage_calls_on_this_thread(), 0, "no barrier flush");
    assert_eq!(snapshot(f.root.path()), files);
    assert_eq!(*f.session.manifest(), manifest);
    assert_eq!(f.session.manuscript().project().text, text);
    assert!(f.session.can_undo());
    assert!(!f.session.can_redo());
    assert!(matches!(f.session.flush_state(), FlushState::Dirty));
}

/// A chapter of one paragraph that ends in the anchor `anchor`.
fn anchored(id: Uuid, text: &str, anchor: AnchorId) -> ChapterDocument {
    let body = parse_body(text);
    let Block::Paragraph(paragraph) = &body.blocks()[0] else {
        panic!("the text is one paragraph");
    };
    let mut content = paragraph.content().to_vec();
    content.push(Inline::Anchor(anchor));
    let paragraph = Paragraph::new(paragraph.style(), content).unwrap();
    let body = Body::new(
        SectionMark::Unmarked,
        vec![Block::Paragraph(paragraph)],
        body.ending(),
    )
    .unwrap();
    ChapterDocument::new(id, None, body)
}

#[test]
fn an_anchor_repeated_across_chapters_survives_the_join_as_written() {
    // EC-23. Loading demotes an anchor that repeats across chapters to an unknown
    // node, and a write refuses a duplicate, so the book never holds two typed
    // anchors with one identifier: the join cannot meet DuplicateIdentifier. It
    // must not panic, and both spellings must reach the merged chapter.
    let (root, library, book) = book_with(&["a", "b"]);
    let spelling = "[]{#a-00000000-0000-4000-8000-000000000002}";
    let book_dir = root
        .path()
        .join("books")
        .join(book.manifest.book.id.to_string());
    for (index, text) in ["a", "b"].into_iter().enumerate() {
        let path = book_dir.join(&book.manifest.chapters[index].file);
        fs::write(path, format!("{text}{spelling}")).unwrap();
    }
    let mut f = open(root, library, &book);

    let outcome = f.session.join_at_boundary(BoundaryKey {
        retained: f.chapters[0],
        removed: f.chapters[1],
    });

    assert!(
        matches!(outcome, Ok(BoundaryOutcome::Joined(_))),
        "{outcome:?}"
    );
    let merged = fs::read_to_string(book_dir.join(&book.manifest.chapters[0].file)).unwrap();
    assert_eq!(merged.matches(spelling).count(), 2, "{merged}");
    assert_eq!(f.session.manifest().chapters.len(), 1);
}

#[test]
fn joining_chapters_that_hold_an_anchor_puts_the_caret_at_the_join() {
    let mut f = fixture(&["a", "b"]);
    let chapters = vec![
        anchored(f.chapters[0], "ab", AnchorId::new()),
        anchored(f.chapters[1], "c", AnchorId::new()),
    ];
    f.session.live = Manuscript::new(chapters).unwrap();
    f.session.mark_dirty();
    f.session.flush_and_wait().unwrap();

    let step = joined(
        f.session
            .join_at_boundary(BoundaryKey {
                retained: f.chapters[0],
                removed: f.chapters[1],
            })
            .unwrap(),
    );

    // The anchor is one scalar of the retained chapter.
    assert_eq!(step.caret, f.at(0, 3));
    assert_eq!(f.session.manifest().chapters.len(), 1);
}

#[test]
fn a_key_for_chapters_that_are_not_adjacent_is_rejected() {
    let mut f = fixture(&["a", "b", "c"]);
    let files = snapshot(f.root.path());
    let keys = [
        BoundaryKey {
            retained: f.chapters[0],
            removed: f.chapters[2],
        },
        BoundaryKey {
            retained: f.chapters[1],
            removed: f.chapters[0],
        },
    ];
    for key in keys {
        let result = f.session.join_at_boundary(key);
        assert!(
            matches!(result, Err(SessionError::Rejected(Error::InvalidLocation))),
            "{result:?}"
        );
    }
    assert_eq!(snapshot(f.root.path()), files);
    assert_eq!(f.session.manifest().chapters.len(), 3);
    assert!(!f.session.can_undo());
}

#[test]
fn a_composite_of_text_rename_and_split_is_one_entry() {
    let mut f = fixture(&["alpha", "beta"]);
    let start = f.session.manifest().clone();
    let original = f.session.manuscript().clone();
    let steps = vec![
        CompositeStep::Text {
            start: f.at(0, 0),
            end: f.at(0, 0),
            text: "X".to_owned(),
        },
        CompositeStep::Structure(StructuralRequest::Rename {
            chapter: f.chapters[1],
            title: Some("Two".to_owned()),
        }),
        CompositeStep::Structure(StructuralRequest::Split {
            chapter: f.chapters[0],
            offset: 3,
        }),
    ];

    let step = f.session.run_composite(steps).unwrap().unwrap();

    assert!(step.report.structure_changed);
    let done = f.saved();
    assert_eq!(prose(&done), ["Xal", "pha", "beta"]);
    assert_eq!(done.manifest.chapters[2].title.as_deref(), Some("Two"));
    assert_eq!(
        *f.session.manuscript(),
        Manuscript::from_book(&done).unwrap()
    );
    let after = f.session.manuscript().clone();

    assert!(f.session.undo().unwrap().is_some());
    assert!(!f.session.can_undo(), "the composite was one Undo step");
    assert_eq!(f.session.manifest().chapters, start.chapters);
    assert_eq!(prose(&f.saved()), ["alpha", "beta"]);
    assert_eq!(*f.session.manuscript(), original);

    assert!(f.session.redo().unwrap().is_some());
    assert!(!f.session.can_redo(), "one Redo replays all three steps");
    assert_eq!(prose(&f.saved()), ["Xal", "pha", "beta"]);
    assert_eq!(f.saved().manifest, done.manifest);
    assert_eq!(f.session.manuscript().project(), after.project());
}

#[test]
fn a_composite_ending_in_text_leaves_that_text_to_the_next_flush() {
    let mut f = fixture(&["alpha", "beta"]);
    let steps = vec![
        CompositeStep::Structure(StructuralRequest::Rename {
            chapter: f.chapters[1],
            title: Some("Two".to_owned()),
        }),
        CompositeStep::Text {
            start: f.at(1, 0),
            end: f.at(1, 0),
            text: "Z".to_owned(),
        },
    ];

    let step = f.session.run_composite(steps).unwrap().unwrap();

    assert_eq!(step.caret, f.at(1, 1));
    assert!(matches!(f.session.flush_state(), FlushState::Dirty));
    assert_eq!(prose(&f.saved()), ["alpha", "beta"]);
    f.session.flush_and_wait().unwrap();
    assert_eq!(prose(&f.saved()), ["alpha", "Zbeta"]);
    assert!(f.session.undo().unwrap().is_some());
    assert!(!f.session.can_undo());
    assert_eq!(prose(&f.saved()), ["alpha", "beta"]);
    assert_eq!(f.saved().manifest.chapters[1].title, None);
}

#[test]
fn a_composite_whose_last_step_fails_changes_nothing() {
    let mut f = fixture(&["alpha", "beta"]);
    let before = f.durable_files();
    let manifest = f.session.manifest().clone();
    let manuscript = f.session.manuscript().clone();
    let steps = vec![
        CompositeStep::Text {
            start: f.at(0, 0),
            end: f.at(0, 0),
            text: "X".to_owned(),
        },
        CompositeStep::Structure(StructuralRequest::Rename {
            chapter: f.chapters[1],
            title: Some("Two".to_owned()),
        }),
        CompositeStep::Structure(StructuralRequest::Rename {
            chapter: Uuid::new_v4(),
            title: None,
        }),
    ];

    let result = f.session.run_composite(steps);

    assert!(
        matches!(result, Err(SessionError::Rejected(Error::InvalidLocation))),
        "{result:?}"
    );
    assert_eq!(snapshot(f.root.path()), before);
    assert_eq!(*f.session.manuscript(), manuscript);
    assert_eq!(*f.session.manifest(), manifest);
    assert!(!f.session.can_undo());
    assert!(!f.session.can_redo());
    assert!(matches!(f.session.flush_state(), FlushState::Clean));
}

#[test]
fn a_composite_whose_first_text_step_is_invalid_applies_nothing() {
    let mut f = fixture(&["alpha"]);
    let files = snapshot(f.root.path());
    let steps = vec![CompositeStep::Text {
        start: f.at(0, 0),
        end: f.at(0, 0),
        text: "\u{fffc}".to_owned(),
    }];

    let result = f.session.run_composite(steps);

    assert!(
        matches!(result, Err(SessionError::Rejected(_))),
        "{result:?}"
    );
    assert_eq!(snapshot(f.root.path()), files);
    assert!(!f.session.can_undo());
}

#[test]
fn an_empty_composite_is_none_and_runs_no_barrier() {
    let mut f = fixture(&["alpha", "beta"]);
    let point = f.at(0, 0);
    edit(&mut f.session, point, point, "x");
    let files = snapshot(f.root.path());
    reset_storage_calls();

    assert!(matches!(f.session.run_composite(Vec::new()), Ok(None)));

    assert_eq!(storage_calls_on_this_thread(), 0);
    assert_eq!(snapshot(f.root.path()), files);
    assert!(matches!(f.session.flush_state(), FlushState::Dirty));
}

#[test]
fn execute_while_the_flush_failed_retries_the_barrier_and_changes_nothing() {
    let mut f = fixture(&["alpha", "beta"]);
    let point = f.at(0, 0);
    edit(&mut f.session, point, point, "x");
    let mut external = f.saved();
    f.library
        .save_chapter(&mut external, f.chapters[0], "External")
        .unwrap();
    assert!(matches!(
        f.session.flush_and_wait(),
        Err(StorageFailure::ExternalChange)
    ));
    let files = snapshot(f.root.path());
    let manifest = f.session.manifest().clone();
    let text = f.session.manuscript().project().text;

    let result = f.session.execute(StructuralRequest::Rename {
        chapter: f.chapters[1],
        title: Some("Two".to_owned()),
    });

    assert_storage_external(result);
    assert!(matches!(
        f.session.flush_state(),
        FlushState::Failed(StorageFailure::ExternalChange)
    ));
    assert_eq!(snapshot(f.root.path()), files);
    assert_eq!(*f.session.manifest(), manifest);
    assert_eq!(f.session.manuscript().project().text, text);
    assert!(f.session.can_undo());
}

#[test]
fn execute_records_one_entry_per_request_and_none_for_a_noop() {
    let mut f = fixture(&["alpha", "beta", "gamma"]);
    let [a, b, c] = [f.chapters[0], f.chapters[1], f.chapters[2]];

    let rename = f
        .session
        .execute(StructuralRequest::Rename {
            chapter: a,
            title: Some("One".to_owned()),
        })
        .unwrap()
        .unwrap();
    assert!(rename.report.structure_changed);
    let noop = f.session.execute(StructuralRequest::Rename {
        chapter: a,
        title: Some("One".to_owned()),
    });
    assert!(matches!(noop, Ok(None)), "{noop:?}");

    assert!(f
        .session
        .execute(StructuralRequest::Reorder {
            chapter: c,
            destination: 0,
        })
        .unwrap()
        .is_some());
    assert_eq!(chapter_ids(&f.saved()), [c, a, b]);

    let split = f
        .session
        .execute(StructuralRequest::Split {
            chapter: b,
            offset: 2,
        })
        .unwrap()
        .unwrap();
    let suffix = f.session.manifest().chapters[3].id;
    assert_eq!(
        split.caret,
        Position {
            chapter: suffix,
            offset: 0,
        }
    );
    assert_eq!(prose(&f.saved()), ["gamma", "alpha", "be", "ta"]);

    let merge = f
        .session
        .execute(StructuralRequest::Merge {
            retained: b,
            removed: suffix,
        })
        .unwrap()
        .unwrap();
    assert_eq!(
        merge.caret,
        Position {
            chapter: b,
            offset: 2,
        }
    );

    let delete = f
        .session
        .execute(StructuralRequest::Delete { chapter: c })
        .unwrap()
        .unwrap();
    assert!(delete.report.structure_changed);
    assert_eq!(chapter_ids(&f.saved()), [a, b]);

    // Six entries: the no-op recorded none.
    let mut undone = 0;
    while f.session.undo().unwrap().is_some() {
        undone += 1;
    }
    assert_eq!(undone, 5);
    assert_eq!(chapter_ids(&f.saved()), [a, b, c]);
}

#[test]
fn execute_rejects_invalid_requests_and_changes_nothing() {
    let mut f = fixture(&["alpha"]);
    let files = snapshot(f.root.path());
    let only = f.chapters[0];
    let requests = [
        (
            StructuralRequest::Delete { chapter: only },
            Error::InvalidStructuralEdit,
        ),
        (
            StructuralRequest::Rename {
                chapter: only,
                title: Some("bad\ntitle".to_owned()),
            },
            Error::InvalidTitle,
        ),
        (
            StructuralRequest::Split {
                chapter: only,
                offset: 99,
            },
            Error::InvalidLocation,
        ),
        (
            StructuralRequest::Rename {
                chapter: Uuid::new_v4(),
                title: None,
            },
            Error::InvalidLocation,
        ),
    ];
    for (request, expected) in requests {
        let result = f.session.execute(request);
        match result {
            Err(SessionError::Rejected(error)) => {
                assert_eq!(
                    std::mem::discriminant(&error),
                    std::mem::discriminant(&expected),
                    "{error:?}"
                );
            }
            other => panic!("expected a rejection, got {other:?}"),
        }
    }
    assert_eq!(snapshot(f.root.path()), files);
    assert!(!f.session.can_undo());
    assert!(matches!(f.session.flush_state(), FlushState::Clean));
}
