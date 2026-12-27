//! Telling the words the author wrote from those that only came or went (GOA-03).
//!
//! The words of the story change when the author types, pastes or cuts, and that is
//! writing. They change too when a page changes its kind, a chapter is deleted or comes
//! back, a passage goes to the Darlings, a snapshot is restored or another program
//! writes the files. The session keeps the sum of those second changes, so whoever
//! counts takes it from the difference of two totals.

use super::*;

impl EditingSession {
    /// The words that came into the story since the session was opened without being
    /// written, less those that left it without being cut.
    ///
    /// Between two moments, the words written are the change of the story's word count
    /// less the change of this number; they are negative when more was cut.
    #[must_use]
    pub fn carried_words(&self) -> i64 {
        self.carried
    }

    /// Makes `live` the text of the session, for a change that is not writing.
    pub(super) fn take_over(&mut self, live: Manuscript) {
        self.carried += live.word_change_since(&self.live);
        self.live = live;
    }

    /// As [`EditingSession::record_passage_edit`], for text that moves and is not
    /// written. Undo and Redo of the entry are not writing either.
    pub(super) fn record_carried_edit(
        &mut self,
        live: Manuscript,
        caret_before: Position,
        caret: Position,
        changes: Vec<ChapterChange>,
    ) -> EditOutcome {
        let words = live.word_change_since(&self.live);
        let outcome = self.record_passage_edit(live, caret_before, caret, changes);
        self.history.carry_latest(words);
        self.carried += words;
        outcome
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{edit, redo, run, undo};
    use super::*;
    use crate::manuscript::SectionPlace;
    use crate::page_kind::ChapterKind;
    use std::fs;
    use std::path::PathBuf;

    struct Rig {
        _root: tempfile::TempDir,
        folder: PathBuf,
        chapters: Vec<Uuid>,
        session: EditingSession,
        opening: i64,
    }

    /// A session on a book with one chapter for each Markdown source.
    fn rig(sources: &[&str]) -> Rig {
        let root = tempfile::tempdir().unwrap();
        let library = Library::open(root.path()).unwrap();
        let mut book = library.create("Book", "it-IT").unwrap();
        for _ in 1..sources.len() {
            library.append_chapter(&mut book, None, "seed").unwrap();
        }
        let id = book.manifest.book.id;
        let chapters: Vec<Uuid> = book.manifest.chapters.iter().map(|c| c.id).collect();
        let folder = library.book_folder(id);
        for (chapter, source) in chapters.iter().zip(sources) {
            fs::write(
                folder.join("manuscript").join(format!("{chapter}.md")),
                source,
            )
            .unwrap();
        }
        let session = EditingSession::open(library, id).unwrap();
        let opening = total(&session);
        Rig {
            _root: root,
            folder,
            chapters,
            session,
            opening,
        }
    }

    fn total(session: &EditingSession) -> i64 {
        i64::try_from(session.manuscript().story_words()).unwrap()
    }

    impl Rig {
        fn at(&self, chapter: usize, offset: usize) -> Position {
            Position {
                chapter: self.chapters[chapter],
                offset,
            }
        }

        fn type_at(&mut self, chapter: usize, offset: usize, text: &str) {
            let at = self.at(chapter, offset);
            edit(&mut self.session, at, at, text);
        }

        fn written(&self) -> i64 {
            total(&self.session) - self.opening - self.session.carried_words()
        }

        /// The words written stay `expected` through Undo and Redo of what was done.
        fn assert_never_written(&mut self) {
            assert_eq!(self.written(), 0);
            assert!(undo(&mut self.session));
            assert_eq!(self.written(), 0, "after Undo");
            assert!(redo(&mut self.session));
            assert_eq!(self.written(), 0, "after Redo");
        }
    }

    #[test]
    fn typing_cutting_and_undoing_are_writing() {
        let mut rig = rig(&["uno due"]);
        rig.type_at(0, 7, " tre quattro");
        assert_eq!(rig.written(), 2);
        assert!(undo(&mut rig.session));
        assert_eq!(rig.written(), 0);
        let (start, end) = (rig.at(0, 0), rig.at(0, 7));
        edit(&mut rig.session, start, end, "");
        assert_eq!(rig.written(), -2);
        assert_eq!(rig.session.carried_words(), 0);
    }

    #[test]
    fn structure_is_not_writing() {
        type Request = fn(&[Uuid]) -> StructuralRequest;
        let requests: [Request; 5] = [
            |ids| StructuralRequest::Split {
                chapter: ids[0],
                offset: 4,
            },
            // The cut falls inside a word, which then counts twice.
            |ids| StructuralRequest::Split {
                chapter: ids[0],
                offset: 1,
            },
            |ids| StructuralRequest::Merge {
                retained: ids[0],
                removed: ids[1],
            },
            |ids| StructuralRequest::Delete { chapter: ids[1] },
            |ids| StructuralRequest::SetKind {
                chapter: ids[1],
                kind: ChapterKind::Dedication,
            },
        ];
        for request in requests {
            let mut rig = rig(&["uno due", "tre quattro cinque"]);
            let request = request(&rig.chapters);
            run(&mut rig.session, request);
            rig.assert_never_written();
        }
    }

    #[test]
    fn a_chapter_with_notes_that_is_joined_is_counted_once() {
        let mut rig = rig(&["uno due", "tre quattro cinque"]);
        let sketch = SketchOf::Chapter(rig.chapters[1]);
        assert!(rig.session.write_sketch(sketch, "Una nota").unwrap());
        let (retained, removed) = (rig.chapters[0], rig.chapters[1]);
        run(
            &mut rig.session,
            StructuralRequest::Merge { retained, removed },
        );
        rig.assert_never_written();
    }

    #[test]
    fn moves_and_darlings_are_not_writing() {
        let mut rig = rig(&["uno due\n\n***\n\ntre quattro", "cinque"]);
        let from = SectionPlace {
            chapter: rig.chapters[0],
            index: 1,
        };
        let to = SectionPlace {
            chapter: rig.chapters[1],
            index: 1,
        };
        assert!(matches!(
            rig.session.move_section(from, to).unwrap(),
            EditOutcome::Applied { .. }
        ));
        rig.assert_never_written();

        let (start, end) = (rig.at(0, 0), rig.at(0, 3));
        assert!(matches!(
            rig.session.cut_to_darlings(start, end, None).unwrap(),
            EditOutcome::Applied { .. }
        ));
        assert_eq!(rig.session.carried_words(), -1);
        rig.assert_never_written();

        let darling = rig.session.manuscript().items().darlings()[0].id;
        let place = rig.at(1, 0);
        rig.session.restore_darling(darling, Some(place)).unwrap();
        rig.assert_never_written();

        let chapter = rig.chapters[1];
        rig.session.delete_to_darlings(chapter, None).unwrap();
        rig.assert_never_written();
    }

    #[test]
    fn typing_after_a_move_counts_and_undo_takes_back_both() {
        let mut rig = rig(&["uno due tre"]);
        let (start, end) = (rig.at(0, 0), rig.at(0, 4));
        let _ = rig.session.cut_to_darlings(start, end, None).unwrap();
        rig.type_at(0, 7, " quattro");
        assert_eq!((rig.written(), rig.session.carried_words()), (1, -1));
        assert!(undo(&mut rig.session));
        assert!(undo(&mut rig.session));
        assert_eq!((rig.written(), rig.session.carried_words()), (0, 0));
    }

    #[test]
    fn text_written_by_another_program_is_not_writing() {
        for choice in [Reconcile::KeepMine, Reconcile::ReloadAndReapply] {
            let mut rig = rig(&["uno due", "tre"]);
            rig.type_at(0, 7, " mia");
            let file = format!("{}.md", rig.chapters[1]);
            let other = "tre quattro cinque sei";
            fs::write(rig.folder.join("manuscript").join(file), other).unwrap();
            assert!(rig.session.flush_and_wait().is_err());
            rig.session.reconcile(choice).unwrap().unwrap();
            assert_eq!(rig.written(), 1, "{choice:?}");
        }
    }
}
