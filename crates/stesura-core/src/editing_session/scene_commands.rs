//! Scene-break commands of the session (M6D-14).
//!
//! The Enter gesture needs three structural edits the text path cannot make,
//! because a scene break is one atomic U+FFFC and a stanza has no empty line:
//! turning an empty paragraph into a scene break, ending a stanza, and turning
//! the paragraph after a scene break into the start of a new chapter. Each is one
//! history entry. The block arithmetic is the chapter document's
//! (`ChapterDocument::with_scene_break_at` and its siblings); this module owns
//! only the history, the dirty state and the structural composite.

use super::*;
use crate::document::model::ChapterDocument;

impl EditingSession {
    /// Turns the empty text paragraph at `at` into a scene break followed by an
    /// empty body paragraph, and puts the caret in that paragraph. The edit is
    /// memory only, one closed history entry that marks the chapter for the next
    /// flush; the report is `old: at..at, new_len: 2` (the break's U+FFFC and a
    /// separator).
    ///
    /// # Errors
    /// [`Error::InvalidLocation`] for an unknown chapter, an offset past the end
    /// and any position that is not an empty text paragraph (a non-empty
    /// paragraph, a stanza, a scene break). Nothing changes on error and the open
    /// group stays open. Never a storage error.
    pub fn insert_scene_break(&mut self, at: Position) -> Result<EditOutcome> {
        let Some(current) = self
            .live
            .chapters()
            .iter()
            .find(|chapter| chapter.id() == at.chapter)
        else {
            return Err(Error::InvalidLocation);
        };
        let current = Arc::clone(current);
        let edited = current.with_scene_break_at(at.offset)?;
        Ok(self.record_block_edit(&current, edited, at, 2))
    }

    /// Ends the stanza after the line that ends at `at`: the earlier lines stay a
    /// stanza, an empty body paragraph follows with the caret in it, and the later
    /// lines, if any, form a stanza after it. Memory only, one closed history
    /// entry; the report is `old: at..at, new_len: 1`.
    ///
    /// # Errors
    /// [`Error::InvalidLocation`] for an unknown chapter, an offset past the end
    /// and any position that is not the end of a stanza line. Nothing changes on
    /// error. Never a storage error.
    pub fn end_stanza(&mut self, at: Position) -> Result<EditOutcome> {
        let Some(current) = self
            .live
            .chapters()
            .iter()
            .find(|chapter| chapter.id() == at.chapter)
        else {
            return Err(Error::InvalidLocation);
        };
        let current = Arc::clone(current);
        let edited = current.with_stanza_end_at(at.offset)?;
        Ok(self.record_block_edit(&current, edited, at, 1))
    }

    /// Turns the empty paragraph at `at`, which must directly follow a scene
    /// break, into the first block of a new untitled chapter placed after its
    /// chapter: the break is removed and the chapter is cut there. It is one
    /// composite (a text step, the barrier, a split) and so one history entry.
    /// The returned caret is the start of the new chapter. A chapter that
    /// continues after the empty paragraph moves into the new chapter whole.
    ///
    /// # Errors
    /// [`SessionError::Rejected`] with [`Error::InvalidLocation`] when the chapter
    /// is unknown or `at` is not an empty paragraph right after a scene break,
    /// and with [`Error::ProtectedContent`] when the block before the break is
    /// one the edit may not join. [`SessionError::Storage`] when the barrier or
    /// a write fails; memory, history and the chapter list are then as before,
    /// as for [`EditingSession::run_composite`].
    pub fn chapter_from_scene_break(
        &mut self,
        at: Position,
    ) -> std::result::Result<Option<HistoryStep>, SessionError> {
        let Some(document) = self
            .live
            .chapters()
            .iter()
            .find(|chapter| chapter.id() == at.chapter)
        else {
            return Err(SessionError::Rejected(Error::InvalidLocation));
        };
        let removal = document
            .scene_break_removal_before(at.offset)
            .map_err(SessionError::Rejected)?;
        let chapter = at.chapter;
        // Removing the break joins the empty paragraph to the one before it; the
        // cut at the same place then gives the new chapter an empty paragraph first.
        let steps = vec![
            CompositeStep::Text {
                start: Position {
                    chapter,
                    offset: removal.start,
                },
                end: Position {
                    chapter,
                    offset: removal.end,
                },
                text: String::new(),
            },
            CompositeStep::Structure(StructuralRequest::Split {
                chapter,
                offset: removal.start,
            }),
        ];
        let Some(mut step) = self.run_composite(steps)? else {
            return Ok(None);
        };
        // A composite that ends in a structural step reports the start of the
        // book as its caret; the writer belongs in the chapter just cut off.
        let chapters = &self.manifest.chapters;
        let cut_off = chapters
            .iter()
            .position(|candidate| candidate.id == chapter)
            .and_then(|index| chapters.get(index + 1));
        if let Some(cut_off) = cut_off {
            step.caret = Position {
                chapter: cut_off.id,
                offset: 0,
            };
        }
        Ok(Some(step))
    }

    /// Records the replacement of one chapter by a version that differs only in
    /// block structure, as one closed history entry, and returns what the view
    /// needs. `new_len` scalars were inserted at `at`; the caret follows them.
    pub(super) fn record_block_edit(
        &mut self,
        current: &Arc<ChapterDocument>,
        edited: ChapterDocument,
        at: Position,
        new_len: usize,
    ) -> EditOutcome {
        let edited = Arc::new(edited);
        let before = self.live.clone();
        self.live.replace_shared(current, &edited);
        let caret = Position {
            chapter: at.chapter,
            offset: at.offset + new_len,
        };
        let changes = vec![ChapterChange {
            chapter: at.chapter,
            old: at.offset..at.offset,
            new_len,
        }];
        let report = ChangeReport {
            chapters: changes.clone(),
            structure_changed: false,
        };
        self.identify.insert(at.chapter);
        let when = self.clock.now().saturating_duration_since(self.origin);
        // `record_group` closes the open typing group first and drops the redo
        // branch, as every edit that joins nothing does.
        self.history.record_group(
            vec![Step::Text {
                before,
                after: self.live.clone(),
            }],
            at,
            caret,
            changes,
            when,
        );
        self.deletion_run = None;
        self.mark_dirty();
        EditOutcome::Applied { caret, report }
    }

    /// Records that the atomic inline at `at` says something else: it keeps its
    /// place, and its one scalar is drawn again. With `completes`, the change belongs
    /// to the entry that inserted it, when that is still the latest.
    pub(super) fn record_atom_change(
        &mut self,
        current: &Arc<ChapterDocument>,
        edited: ChapterDocument,
        at: Position,
        completes: bool,
    ) -> EditOutcome {
        let before = self.live.clone();
        self.live.replace_shared(current, &Arc::new(edited));
        self.identify.insert(at.chapter);
        self.deletion_run = None;
        let changes = vec![ChapterChange {
            chapter: at.chapter,
            old: at.offset..at.offset + 1,
            new_len: 1,
        }];
        let caret = Position {
            chapter: at.chapter,
            offset: at.offset + 1,
        };
        let report = ChangeReport {
            chapters: changes.clone(),
            structure_changed: false,
        };
        if !(completes && self.history.amend_latest(&before, &self.live)) {
            let after = self.live.clone();
            let when = self.clock.now().saturating_duration_since(self.origin);
            let step = vec![Step::Text { before, after }];
            self.history.record_group(step, caret, caret, changes, when);
        }
        self.mark_dirty();
        EditOutcome::Applied { caret, report }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{edit, redo, undo};
    use super::*;
    use crate::manuscript::{BlockKind, ParagraphStyle};
    use std::fs;

    const BREAK: char = '\u{FFFC}';

    struct Fixture {
        _root: tempfile::TempDir,
        library: Library,
        id: Uuid,
        chapter: Uuid,
        file: std::path::PathBuf,
    }

    /// A book of one chapter holding `text`, as the file says.
    fn fixture(text: &str) -> Fixture {
        let root = tempfile::tempdir().unwrap();
        let library = Library::open(root.path()).unwrap();
        let book = library.create("Book", "en").unwrap();
        let id = book.manifest.book.id;
        let chapter = book.manifest.chapters[0].id;
        let path = root
            .path()
            .join("books")
            .join(id.to_string())
            .join(format!("manuscript/{chapter}.md"));
        fs::write(&path, text).unwrap();
        Fixture {
            file: path,
            _root: root,
            library,
            id,
            chapter,
        }
    }

    impl Fixture {
        fn session(&self) -> EditingSession {
            EditingSession::open(self.library.clone(), self.id).unwrap()
        }

        fn at(&self, offset: usize) -> Position {
            Position {
                chapter: self.chapter,
                offset,
            }
        }
    }

    fn kinds(session: &EditingSession, chapter: Uuid) -> Vec<BlockKind> {
        let layout = session.manuscript().chapter_layout(chapter).unwrap();
        layout.blocks.iter().map(|block| block.kind).collect()
    }

    fn text(session: &EditingSession, chapter: Uuid) -> String {
        session.manuscript().chapter_layout(chapter).unwrap().text
    }

    fn body() -> BlockKind {
        BlockKind::Paragraph(ParagraphStyle::Body)
    }

    fn line(first: bool, last: bool) -> BlockKind {
        BlockKind::StanzaLine { first, last }
    }

    /// A session on `A` followed by an empty paragraph, typed in.
    fn a_then_empty() -> (Fixture, EditingSession) {
        let fixture = fixture("A");
        let mut session = fixture.session();
        let end = fixture.at(1);
        edit(&mut session, end, end, "\n");
        (fixture, session)
    }

    fn applied(outcome: Result<EditOutcome>) -> (Position, ChangeReport) {
        match outcome.unwrap() {
            EditOutcome::Applied { caret, report } => (caret, report),
            other => panic!("expected an applied edit, got {other:?}"),
        }
    }

    #[test]
    fn a_scene_break_replaces_the_empty_paragraph_and_is_one_undo_step() {
        let (fixture, mut session) = a_then_empty();
        let chapter = fixture.chapter;

        let (caret, report) = applied(session.insert_scene_break(fixture.at(2)));

        assert_eq!(caret, fixture.at(4));
        assert_eq!(
            report,
            ChangeReport {
                chapters: vec![ChapterChange {
                    chapter,
                    old: 2..2,
                    new_len: 2
                }],
                structure_changed: false,
            }
        );
        assert_eq!(
            kinds(&session, chapter),
            [body(), BlockKind::SceneBreak, body()]
        );
        let layout = session.manuscript().chapter_layout(chapter).unwrap();
        assert_eq!(layout.blocks[2].range, 4..4);
        assert_eq!(layout.text, format!("A\n{BREAK}\n"));

        assert!(undo(&mut session));
        assert_eq!(kinds(&session, chapter), [body(), body()]);
        assert_eq!(text(&session, chapter), "A\n");
        assert!(redo(&mut session));
        assert_eq!(text(&session, chapter), format!("A\n{BREAK}\n"));
    }

    #[test]
    fn a_scene_break_marks_the_chapter_dirty_for_the_next_flush() {
        let (fixture, mut session) = a_then_empty();
        let _ = applied(session.insert_scene_break(fixture.at(2)));
        session.flush_and_wait().unwrap();
        let prose = fs::read_to_string(&fixture.file).unwrap();
        assert!(prose.contains("***"), "{prose:?}");
    }

    #[test]
    fn a_scene_break_elsewhere_than_on_an_empty_paragraph_changes_nothing() {
        let (fixture, mut session) = a_then_empty();
        let before = session.manuscript().clone();
        for position in [
            fixture.at(1),
            fixture.at(0),
            fixture.at(99),
            Position {
                chapter: Uuid::new_v4(),
                offset: 0,
            },
        ] {
            let result = session.insert_scene_break(position);
            assert!(matches!(result, Err(Error::InvalidLocation)), "{result:?}");
        }
        assert_eq!(*session.manuscript(), before);
        // The typed paragraph break is still the newest history entry.
        assert!(undo(&mut session));
        assert_eq!(text(&session, fixture.chapter), "A");
    }

    #[test]
    fn a_stanza_ends_after_the_line_and_is_one_undo_step() {
        let fixture = fixture("| ab\n| cd");
        let mut session = fixture.session();
        let chapter = fixture.chapter;

        let (caret, report) = applied(session.end_stanza(fixture.at(2)));

        assert_eq!(caret, fixture.at(3));
        assert_eq!(
            report.chapters,
            vec![ChapterChange {
                chapter,
                old: 2..2,
                new_len: 1
            }]
        );
        assert!(!report.structure_changed);
        assert_eq!(
            kinds(&session, chapter),
            [line(true, true), body(), line(true, true)]
        );
        assert_eq!(text(&session, chapter), "ab\n\ncd");

        assert!(undo(&mut session));
        assert_eq!(
            kinds(&session, chapter),
            [line(true, false), line(false, true)]
        );
        assert_eq!(text(&session, chapter), "ab\ncd");
    }

    #[test]
    fn the_last_line_of_a_stanza_ends_it_with_an_empty_paragraph() {
        let fixture = fixture("| ab\n| cd");
        let mut session = fixture.session();
        let (caret, report) = applied(session.end_stanza(fixture.at(5)));
        assert_eq!(caret, fixture.at(6));
        assert_eq!(report.chapters[0].new_len, 1);
        assert_eq!(
            kinds(&session, fixture.chapter),
            [line(true, false), line(false, true), body()]
        );
    }

    #[test]
    fn a_stanza_end_in_the_middle_of_a_line_or_outside_a_stanza_changes_nothing() {
        let fixture = fixture("| ab\n| cd\n\nprose");
        let mut session = fixture.session();
        let before = session.manuscript().clone();
        for offset in [0, 1, 3, 4, 10, 99] {
            let result = session.end_stanza(fixture.at(offset));
            assert!(
                matches!(result, Err(Error::InvalidLocation)),
                "{offset}: {result:?}"
            );
        }
        assert_eq!(*session.manuscript(), before);
        assert!(!session.can_undo());
    }

    /// A session on `A`, an empty paragraph typed in, then turned into a break
    /// and the paragraph after it. The text is `A\n{BREAK}\n`.
    fn after_a_scene_break() -> (Fixture, EditingSession) {
        let (fixture, mut session) = a_then_empty();
        let _ = applied(session.insert_scene_break(fixture.at(2)));
        (fixture, session)
    }

    #[test]
    fn a_chapter_starts_after_the_scene_break_in_one_undo_step() {
        let (fixture, mut session) = after_a_scene_break();
        let first = fixture.chapter;

        let step = session
            .chapter_from_scene_break(fixture.at(4))
            .unwrap()
            .expect("the chapter is cut");

        let chapters = &session.manifest().chapters;
        assert_eq!(chapters.len(), 2);
        assert_eq!(chapters[0].id, first);
        assert_eq!(chapters[1].title, None);
        let second = chapters[1].id;
        assert_eq!(text(&session, first), "A");
        assert_eq!(kinds(&session, first), [body()]);
        assert_eq!(text(&session, second), "");
        assert_eq!(kinds(&session, second), [body()]);
        assert!(step.report.structure_changed);
        assert_eq!(
            step.caret,
            Position {
                chapter: second,
                offset: 0
            }
        );

        // Undo: the scene-break state, then the empty paragraph, then the single paragraph.
        assert!(undo(&mut session));
        assert_eq!(session.manifest().chapters.len(), 1);
        assert_eq!(text(&session, first), format!("A\n{BREAK}\n"));
        assert!(undo(&mut session));
        assert_eq!(text(&session, first), "A\n");
        assert!(undo(&mut session));
        assert_eq!(text(&session, first), "A");
        assert!(!undo(&mut session));

        for _ in 0..3 {
            assert!(redo(&mut session));
        }
        assert_eq!(session.manifest().chapters.len(), 2);
        assert_eq!(text(&session, first), "A");
    }

    #[test]
    fn the_chapter_after_the_break_takes_the_blocks_that_follow() {
        let fixture = fixture("| ab\n| cd\n\n***\n\nnext");
        let mut session = fixture.session();
        let first = fixture.chapter;
        // Split the paragraph "next" off an empty one, so the break is followed by it.
        let start = fixture.at(8);
        let tail = session.manuscript().chapter_layout(first).unwrap();
        assert_eq!(tail.blocks.last().unwrap().range.start, 8, "{tail:?}");
        edit(&mut session, start, start, "\n");

        let step = session.chapter_from_scene_break(fixture.at(8)).unwrap();

        assert!(step.is_some());
        let second = session.manifest().chapters[1].id;
        assert_eq!(text(&session, first), "ab\ncd");
        assert_eq!(
            kinds(&session, first),
            [line(true, false), line(false, true)]
        );
        assert_eq!(text(&session, second), "\nnext");
        assert_eq!(kinds(&session, second), [body(), body()]);
    }

    #[test]
    fn a_position_not_right_after_a_scene_break_is_rejected_and_nothing_changes() {
        let (fixture, mut session) = after_a_scene_break();
        let before = session.manuscript().clone();
        for position in [
            fixture.at(0),
            fixture.at(1),
            fixture.at(2),
            fixture.at(99),
            Position {
                chapter: Uuid::new_v4(),
                offset: 0,
            },
        ] {
            let result = session.chapter_from_scene_break(position);
            assert!(
                matches!(result, Err(SessionError::Rejected(Error::InvalidLocation))),
                "{result:?}"
            );
        }
        assert_eq!(*session.manuscript(), before);
        assert_eq!(session.manifest().chapters.len(), 1);
    }

    #[test]
    fn a_failing_barrier_leaves_text_history_and_chapters_as_before() {
        let (fixture, mut session) = after_a_scene_break();
        let before = session.manuscript().clone();
        let mut book = fixture.library.load(fixture.id).unwrap();
        fixture
            .library
            .save_chapter(&mut book, fixture.chapter, "External")
            .unwrap();

        let result = session.chapter_from_scene_break(fixture.at(4));

        assert!(
            matches!(
                result,
                Err(SessionError::Storage(StorageFailure::ExternalChange))
            ),
            "{result:?}"
        );
        assert_eq!(*session.manuscript(), before);
        assert_eq!(session.manifest().chapters.len(), 1);
        // The scene break is still the newest entry of the history.
        assert!(undo(&mut session));
        assert_eq!(text(&session, fixture.chapter), "A\n");
    }
}
