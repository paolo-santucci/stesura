//! Test-support for the `fixture` feature: stages the state a fault at the first
//! publish step of a text save leaves behind, so the shell can exercise
//! recovery without a hand-written intent (FR-65, MR-21). Never part of a
//! shipped build.

use crate::document::BookDocument;
use crate::storage::{Library, OpenedBook};
use crate::{Error, Result};
use uuid::Uuid;

/// Stages the pending save a fault at the first publish step of
/// [`Library::save_document`] would leave: the intent that replaces the prose of
/// `chapter` with `after_prose` is built by the real builder and is durable,
/// and nothing else is written. [`Library::has_pending_save`] is then true and
/// [`Library::recover_pending`] rolls the save forward.
///
/// `book` is not changed; it keeps describing the disk it was loaded from. A
/// prose equal to the current one stages nothing and returns `Ok`.
///
/// # Errors
///
/// - [`Error::InvalidLocation`]: no chapter has that id.
/// - [`Error::ProtectedContent`]: the chapter is not plain prose.
/// - Those of [`Library::save_document`] before publishing, among them
///   [`Error::UnsupportedText`], [`Error::ExternalChange`] when the disk no
///   longer matches `book`, and [`Error::RecoveryRequired`].
pub fn stage_pending_text_save(
    library: &Library,
    book: &OpenedBook,
    chapter: Uuid,
    after_prose: &str,
) -> Result<()> {
    let mut next: BookDocument = book.document().clone();
    let target = next.chapter_mut(chapter).ok_or(Error::InvalidLocation)?;
    if !target.body().is_plain_prose() {
        return Err(Error::ProtectedContent);
    }
    let end = target.body().offsets().len();
    target.replace(0..end, after_prose)?;
    library.stage_document_intent(book, &next)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::{Library, RecoveryOutcome};
    use crate::Error;
    use std::fs;

    fn book_with_one_chapter() -> (tempfile::TempDir, Library, crate::storage::OpenedBook) {
        let root = tempfile::tempdir().unwrap();
        let library = Library::open(root.path()).unwrap();
        let created = library.create("Staged", "it-IT").unwrap();
        let book = library.load(created.manifest.book.id).unwrap();
        (root, library, book)
    }

    #[test]
    fn staging_leaves_a_pending_save_that_recovery_replays() {
        let (_root, library, book) = book_with_one_chapter();
        let id = book.manifest.book.id;
        let chapter = book.manifest.chapters[0].id;

        stage_pending_text_save(&library, &book, chapter, "Dopo: È 🌱").unwrap();

        assert!(library.has_pending_save(id).unwrap());
        assert_eq!(book.chapter_prose(chapter).unwrap(), "");
        assert_eq!(
            library.recover_pending(id).unwrap(),
            RecoveryOutcome::Replayed
        );
        assert!(!library.has_pending_save(id).unwrap());
        let reloaded = library.load(id).unwrap();
        assert_eq!(reloaded.chapter_prose(chapter).unwrap(), "Dopo: È 🌱");
    }

    #[test]
    fn a_stale_baseline_is_an_external_change_and_stages_nothing() {
        let (_root, library, book) = book_with_one_chapter();
        let id = book.manifest.book.id;
        let chapter = book.manifest.chapters[0].id;
        let path = library.chapter_path(id, chapter).unwrap();
        let mut source = fs::read_to_string(&path).unwrap();
        source.push_str("edited outside\n");
        fs::write(&path, source).unwrap();

        let result = stage_pending_text_save(&library, &book, chapter, "after");

        assert!(matches!(result, Err(Error::ExternalChange)));
        assert!(!library.has_pending_save(id).unwrap());
    }

    #[test]
    fn an_unknown_chapter_is_refused() {
        let (_root, library, book) = book_with_one_chapter();
        let result = stage_pending_text_save(&library, &book, uuid::Uuid::new_v4(), "x");
        assert!(matches!(result, Err(Error::InvalidLocation)));
        assert!(!library.has_pending_save(book.manifest.book.id).unwrap());
    }
}
