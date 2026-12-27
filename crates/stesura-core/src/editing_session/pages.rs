//! Adding a page of any kind to a book through the session (DOC-04).

use super::*;
use crate::page_kind::{place_for, ChapterKind};

impl EditingSession {
    /// Adds an empty page of `kind` at the place [`place_for`] gives it for an
    /// author who is on page `current`. One history entry, whose step has the
    /// caret on the new page.
    ///
    /// # Errors
    /// [`SessionError::Rejected`] with [`Error::InvalidLocation`] for an unknown
    /// page and [`Error::InvalidStructuralEdit`] for a second Contents. Otherwise
    /// as [`EditingSession::run_composite`].
    pub fn add_page(
        &mut self,
        kind: ChapterKind,
        current: Uuid,
    ) -> std::result::Result<Option<HistoryStep>, SessionError> {
        self.close_group();
        self.flush_and_wait().map_err(SessionError::Storage)?;
        let pages = self.live.chapters();
        let caret = pages.iter().position(|page| page.id() == current);
        let caret = caret.ok_or(SessionError::Rejected(Error::InvalidLocation))?;
        let kinds: Vec<_> = pages.iter().map(|page| page.kind()).collect();
        let destination = place_for(kind, &kinds, caret);
        let before = Position {
            chapter: current,
            offset: pages[caret].body().offsets().len(),
        };
        // A split at the end of a page is the one way a page comes to be; the new
        // one then gets its kind and its place.
        let steps = [
            CompositeStep::Structure(StructuralRequest::Split {
                chapter: current,
                offset: before.offset,
            }),
            CompositeStep::Place {
                following: current,
                kind,
                destination,
            },
        ];
        self.run_steps(&steps, |after| {
            let added = after.chapters()[destination].id();
            let after = Position {
                chapter: added,
                offset: 0,
            };
            (before, after)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::typed;
    use super::*;
    use crate::manuscript::SectionPlace;
    use ChapterKind::*;

    struct Fixture {
        _root: tempfile::TempDir,
        library: Library,
        book: Uuid,
        session: EditingSession,
    }

    /// A book of untitled chapters with these texts.
    fn fixture(texts: &[&str]) -> Fixture {
        let root = tempfile::tempdir().unwrap();
        let library = Library::open(root.path()).unwrap();
        let mut book = library.create("Book", "it-IT").unwrap();
        let first = book.manifest.chapters[0].id;
        library.save_chapter(&mut book, first, texts[0]).unwrap();
        for text in &texts[1..] {
            library.append_chapter(&mut book, None, text).unwrap();
        }
        let id = book.manifest.book.id;
        Fixture {
            session: EditingSession::open(library.clone(), id).unwrap(),
            _root: root,
            library,
            book: id,
        }
    }

    impl Fixture {
        fn page(&self, index: usize) -> Uuid {
            self.session.manuscript().chapters()[index].id()
        }

        /// The kind and the text of every page, the same in memory and on disk.
        fn pages(&mut self) -> Vec<(ChapterKind, String)> {
            self.session.flush_and_wait().unwrap();
            let read = |manuscript: &Manuscript| -> Vec<_> {
                let pages = manuscript.chapters().iter();
                pages
                    .map(|page| (page.kind(), page.body().visible_text()))
                    .collect()
            };
            let saved = self.library.load(self.book).unwrap();
            let kinds = saved.manifest.chapters.iter().map(|entry| entry.kind);
            let saved = read(&Manuscript::from_book(&saved).unwrap());
            assert!(saved.iter().map(|(kind, _)| *kind).eq(kinds));
            assert_eq!(read(self.session.manuscript()), saved);
            saved
        }

        fn kinds(&mut self) -> Vec<ChapterKind> {
            self.pages().into_iter().map(|(kind, _)| kind).collect()
        }

        fn rejected(outcome: std::result::Result<Option<HistoryStep>, SessionError>) -> Error {
            match outcome {
                Err(SessionError::Rejected(error)) => error,
                other => panic!("{other:?}"),
            }
        }
    }

    #[test]
    fn every_kind_is_added_in_its_place_in_one_step_that_undo_and_redo_repeat() {
        for kind in ChapterKind::ALL {
            let mut f = fixture(&["uno", "due"]);
            let caret = f.page(1);
            let step = f.session.add_page(kind, caret).unwrap().unwrap();
            let index = place_for(kind, &[Chapter, Chapter], 1);
            assert_eq!(step.caret.chapter, f.page(index), "{kind:?}");
            let mut expected = vec![(Chapter, "uno".to_owned()), (Chapter, "due".to_owned())];
            let without = expected.clone();
            expected.insert(index, (kind, String::new()));
            assert_eq!(f.pages(), expected, "{kind:?}");
            f.session.undo().unwrap().unwrap();
            assert_eq!(f.pages(), without, "{kind:?}");
            f.session.redo().unwrap().unwrap();
            assert_eq!(f.pages(), expected, "{kind:?}");
        }
    }

    #[test]
    fn a_kind_survives_an_edit_a_move_and_the_split_and_merge_of_its_text() {
        let mut f = fixture(&["uno due", "tre"]);
        let (first, second) = (f.page(0), f.page(1));
        let set = StructuralRequest::SetKind {
            chapter: first,
            kind: Prologue,
        };
        f.session.execute(set).unwrap().unwrap();
        let at = |offset| Position {
            chapter: first,
            offset,
        };
        let _ = f.session.replace(typed(at(0), at(3), "UNO")).unwrap();
        assert_eq!(f.kinds(), [Prologue, Chapter]);
        let split = StructuralRequest::Split {
            chapter: first,
            offset: 3,
        };
        f.session.execute(split).unwrap().unwrap();
        assert_eq!(f.kinds(), [Prologue, Chapter, Chapter]);
        let removed = f.page(1);
        let merge = StructuralRequest::Merge {
            retained: first,
            removed,
        };
        f.session.execute(merge).unwrap().unwrap();
        assert_eq!(f.kinds(), [Prologue, Chapter]);
        let reorder = StructuralRequest::Reorder {
            chapter: second,
            destination: 0,
        };
        f.session.execute(reorder).unwrap().unwrap();
        assert_eq!(f.kinds(), [Chapter, Prologue]);
    }

    #[test]
    fn a_deleted_page_comes_back_with_its_kind() {
        let mut f = fixture(&["uno", "due"]);
        let first = f.page(0);
        for request in [
            StructuralRequest::SetKind {
                chapter: first,
                kind: Epigraph,
            },
            StructuralRequest::Delete { chapter: first },
            StructuralRequest::Restore { chapter: first },
        ] {
            f.session.execute(request).unwrap().unwrap();
        }
        assert_eq!(f.kinds(), [Epigraph, Chapter]);
    }

    #[test]
    fn a_page_with_text_is_never_the_contents_and_the_contents_takes_no_text() {
        let mut f = fixture(&["uno", "due"]);
        let first = f.page(0);
        let set = StructuralRequest::SetKind {
            chapter: first,
            kind: Contents,
        };
        assert!(matches!(
            Fixture::rejected(f.session.execute(set)),
            Error::ProtectedContent
        ));
        f.session.add_page(Contents, first).unwrap().unwrap();
        let contents = f.page(0);
        let start = Position {
            chapter: contents,
            offset: 0,
        };
        let typed = f.session.replace(typed(start, start, "x"));
        assert!(matches!(typed, Err(Error::GeneratedContents)));
        assert!(matches!(
            Fixture::rejected(f.session.add_page(Contents, first)),
            Error::InvalidStructuralEdit
        ));
        assert_eq!(f.kinds(), [Contents, Chapter, Chapter]);
    }

    #[test]
    fn a_section_goes_only_to_a_page_of_the_story() {
        let mut f = fixture(&["uno", "tre"]);
        let (first, second) = (f.page(0), f.page(1));
        let place = |chapter, index| SectionPlace { chapter, index };
        let _ = f.session.insert_section(place(first, 1)).unwrap();
        let set = |kind| StructuralRequest::SetKind {
            chapter: second,
            kind,
        };
        f.session.execute(set(Dedication)).unwrap().unwrap();
        let moved = f.session.move_section(place(first, 1), place(second, 0));
        assert!(matches!(moved, Err(Error::InvalidStructuralEdit)));
        assert!(f.session.insert_section(place(second, 0)).is_err());
        assert!(f.session.chapter_to_section(second, first).is_err());
        assert!(f.session.chapter_to_section(first, second).is_err());

        f.session.execute(set(Epilogue)).unwrap().unwrap();
        f.session.chapter_to_section(second, first).unwrap();
        assert_eq!(f.kinds(), [Chapter]);
        f.session.undo().unwrap().unwrap();
        assert_eq!(f.kinds(), [Chapter, Epilogue]);
    }

    #[test]
    fn the_roles_follow_the_kinds_and_the_numbering_of_the_book() {
        let mut f = fixture(&["uno", "due"]);
        let numbers = |session: &EditingSession| -> Vec<_> {
            let roles = session.manuscript().page_roles();
            roles.iter().map(|role| role.number).collect()
        };
        for index in [0, 2] {
            let caret = f.page(index);
            f.session.add_page(Part, caret).unwrap().unwrap();
        }
        assert_eq!(f.kinds(), [Part, Chapter, Part, Chapter]);
        assert_eq!(numbers(&f.session), [Some(1), Some(1), Some(2), Some(2)]);
        let restart = StructuralRequest::RestartNumbering { by_part: true };
        f.session.execute(restart).unwrap().unwrap();
        assert_eq!(numbers(&f.session), [Some(1), Some(1), Some(2), Some(1)]);
        f.session.undo().unwrap().unwrap();
        assert_eq!(numbers(&f.session), [Some(1), Some(1), Some(2), Some(2)]);
    }
}
