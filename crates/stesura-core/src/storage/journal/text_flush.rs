//! Text flush of a whole manuscript with per-chapter identity.
//!
//! The editing worker saves the manuscript after a burst of edits. Chapters
//! whose text the user typed need section identity (MR-08); chapters whose
//! content came from Undo or Redo must be written as they are, so Undo
//! restores the bytes before the edit and Redo the identifiers the edit
//! persisted. [`Library::flush_manuscript`] takes the set of chapters to
//! identify and decides per chapter.

use super::text_save::{manuscript_document, SectionIdentity};
use super::*;
use crate::manuscript::Manuscript;
use std::collections::HashSet;

impl Library {
    /// Saves a text-only edit of the complete manuscript, giving section
    /// identity only to the chapters in `identify`.
    ///
    /// Like [`Library::save_manuscript`], the chapters to save are those of
    /// `manuscript` that differ from the document `opened` holds, and only the
    /// files whose bytes differ are written (NFR-06). A written chapter whose id
    /// is in `identify` is handed to section identity assignment (FR-09,
    /// FR-12); a written chapter that is not in `identify` is written exactly as
    /// the manuscript holds it, which is right for content that came from Undo or
    /// Redo (MR-08). An id in `identify` that names no changed chapter has no
    /// effect. The baseline of `opened` is verified before anything is written
    /// (NFR-10).
    ///
    /// # Errors
    ///
    /// Exactly those of [`Library::save_manuscript`].
    pub(crate) fn flush_manuscript(
        &self,
        opened: &mut OpenedBook,
        manuscript: &Manuscript,
        identify: &HashSet<Uuid>,
    ) -> Result<()> {
        let next = manuscript_document(opened, manuscript)?;
        self.write_document(opened, &next, SectionIdentity::AssignOnly(identify))
    }
}

#[cfg(test)]
mod tests {
    use super::super::fault;
    use super::super::tests::fixture;
    use super::*;
    use crate::document::model::SectionMark;
    use crate::manuscript::Position;
    use crate::markdown::parse_body;
    use crate::storage::tests::snapshot;

    const BARE: &str = "a\n\n***\n\nb";

    /// The three-chapter fixture with a bare section break in chapter 2,
    /// loaded; the chapter ids in manifest order.
    fn book_with_bare_break() -> (tempfile::TempDir, Library, OpenedBook, [Uuid; 3]) {
        let (root, library, book) = fixture();
        let id = book.manifest.book.id;
        let chapters = [0, 1, 2].map(|index| book.manifest.chapters[index].id);
        let path = library.chapter_path(id, chapters[1]).unwrap();
        fs::write(path, BARE).unwrap();
        let opened = library.load(id).unwrap();
        (root, library, opened, chapters)
    }

    /// The manuscript of `opened` with one letter typed at the start of `chapter`.
    fn typed_in(opened: &OpenedBook, chapter: Uuid) -> Manuscript {
        let at = Position { chapter, offset: 0 };
        let mut manuscript = Manuscript::from_book(opened).unwrap();
        manuscript.replace(at, at, "X").unwrap();
        manuscript
    }

    fn marks(text: &str) -> Vec<SectionMark> {
        parse_body(text).sections().collect()
    }

    fn chapter_file(library: &Library, opened: &OpenedBook, chapter: Uuid) -> PathBuf {
        library
            .chapter_path(opened.manifest.book.id, chapter)
            .unwrap()
    }

    #[test]
    fn identified_chapter_is_the_only_file_written_and_gets_identity() {
        let (root, library, mut opened, chapters) = book_with_bare_break();
        let manuscript = typed_in(&opened, chapters[1]);
        let before = snapshot(root.path());
        let identify = HashSet::from([chapters[1]]);

        library
            .flush_manuscript(&mut opened, &manuscript, &identify)
            .unwrap();

        let after = snapshot(root.path());
        let written = chapter_file(&library, &opened, chapters[1]);
        let differing: Vec<&PathBuf> = after
            .iter()
            .filter(|file| !before.contains(file))
            .map(|(path, _)| path)
            .collect();
        assert_eq!(differing, [&written]);
        let saved = fs::read_to_string(written).unwrap();
        assert_eq!(marks(&saved).len(), 2);
        assert!(marks(&saved)
            .iter()
            .all(|mark| matches!(mark, SectionMark::Marked(_))));
    }

    #[test]
    fn chapter_outside_the_identify_set_is_written_as_given() {
        let (_root, library, mut opened, chapters) = book_with_bare_break();
        let manuscript = typed_in(&opened, chapters[1]);

        library
            .flush_manuscript(&mut opened, &manuscript, &HashSet::new())
            .unwrap();

        let saved = fs::read_to_string(chapter_file(&library, &opened, chapters[1])).unwrap();
        assert_eq!(saved, "Xa\n\n***\n\nb");
    }

    #[test]
    fn equal_prose_writes_nothing_with_any_identify_set() {
        let (root, library, mut opened, chapters) = book_with_bare_break();
        let manuscript = Manuscript::from_book(&opened).unwrap();
        let before = snapshot(root.path());

        for identify in [HashSet::new(), HashSet::from(chapters)] {
            library
                .flush_manuscript(&mut opened, &manuscript, &identify)
                .unwrap();
        }

        assert_eq!(snapshot(root.path()), before);
    }

    #[test]
    fn external_edit_is_refused_before_any_write() {
        let (root, library, mut opened, chapters) = book_with_bare_break();
        let manuscript = typed_in(&opened, chapters[1]);
        fs::write(chapter_file(&library, &opened, chapters[2]), "external").unwrap();
        let before = snapshot(root.path());

        let result = library.flush_manuscript(&mut opened, &manuscript, &HashSet::from(chapters));

        assert!(matches!(result, Err(Error::ExternalChange)));
        assert_eq!(snapshot(root.path()), before);
    }

    #[test]
    fn a_fault_at_each_point_gives_the_error_of_save_manuscript() {
        for stop in 1..=3 {
            let (_root, library, mut opened, chapters) = book_with_bare_break();
            let manuscript = typed_in(&opened, chapters[1]);
            fault::fail_at(stop);
            let flushed = library.flush_manuscript(&mut opened, &manuscript, &HashSet::new());

            let (_other_root, other, mut other_opened, other_chapters) = book_with_bare_break();
            let other_manuscript = typed_in(&other_opened, other_chapters[1]);
            fault::fail_at(stop);
            let saved = other.save_manuscript(&mut other_opened, &other_manuscript);

            assert!(matches!(flushed, Err(Error::Io(_))), "stop {stop}");
            assert!(matches!(saved, Err(Error::Io(_))), "stop {stop}");
        }
        fault::fail_at(usize::MAX);
    }
}
