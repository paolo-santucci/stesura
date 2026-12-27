//! Finding out whether something else changed an open book on disk (STO-04).
//!
//! No notice of the file system is needed, because the folder given by the
//! document portal sends none for changes made outside the sandbox. The caller
//! asks from time to time instead: first for the cheap [`BookStamp`], and only
//! when that differs for a [`BaselineCheck`], which reads the book. Both work on
//! any thread, so a slow disk never blocks the interface.

use super::baseline::Baseline;
use super::book_file::BookDir;
use super::{Library, OpenedBook};
use crate::{Error, Result};
use std::ffi::OsString;
use std::fs;
use std::path::PathBuf;
use std::time::SystemTime;
use uuid::Uuid;

/// Names, sizes and times of the files of a book. Two equal stamps mean that
/// nothing was written in between; a different one may be a save of Stesura.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BookStamp(Vec<(PathBuf, OsString, u64, Option<SystemTime>)>);

/// Compares an open book with the disk, away from the session that holds it.
pub struct BaselineCheck {
    library: Library,
    id: Uuid,
    baseline: Baseline,
}

impl BaselineCheck {
    /// Whether the files differ from what the session read or wrote last, and the
    /// book on disk is whole. A book that cannot be read now, because a copy is
    /// still under way or the disk is gone, is not a change to take over.
    #[must_use]
    pub fn finds_another_version(&self) -> bool {
        let book_dir = self.library.books.join(self.id.to_string());
        let differs = matches!(self.baseline.verify(&book_dir), Err(Error::ExternalChange));
        differs && self.library.load(self.id).is_ok()
    }
}

impl OpenedBook {
    pub(crate) fn disk_check(&self, library: &Library) -> BaselineCheck {
        BaselineCheck {
            library: library.clone(),
            id: self.manifest.book.id,
            baseline: self.baseline.clone(),
        }
    }
}

impl Library {
    /// The stamp of book `id` now. Takes no lock and reads no file.
    ///
    /// # Errors
    /// [`Error::Io`] when the folder of the book cannot be read, and
    /// [`Error::InvalidBook`] when one of its folders is not a directory.
    pub fn book_stamp(&self, id: Uuid) -> Result<BookStamp> {
        let book_dir = self.books.join(id.to_string());
        let mut stamp = Vec::new();
        let manifest = fs::metadata(book_dir.join("book.toml"))?;
        stamp.push((
            PathBuf::new(),
            OsString::from("book.toml"),
            manifest.len(),
            manifest.modified().ok(),
        ));
        for dir in BookDir::ALL {
            let relative = dir.relative_path();
            for name in dir.read_names(&book_dir)? {
                let entry = fs::symlink_metadata(book_dir.join(&relative).join(&name))?;
                stamp.push((relative.clone(), name, entry.len(), entry.modified().ok()));
            }
        }
        Ok(BookStamp(stamp))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opened() -> (tempfile::TempDir, Library, OpenedBook) {
        let root = tempfile::tempdir().unwrap();
        let library = Library::open(root.path()).unwrap();
        let mut book = library.create("Il ponte", "it-IT").unwrap();
        library.save(&mut book, "prima").unwrap();
        (root, library, book)
    }

    fn chapter(library: &Library, book: &OpenedBook) -> PathBuf {
        let folder = library.books.join(book.manifest.book.id.to_string());
        folder.join(&book.manifest.chapters[0].file)
    }

    #[test]
    fn an_untouched_book_has_the_same_stamp_and_no_other_version() {
        let (_root, library, book) = opened();
        let id = book.manifest.book.id;

        assert_eq!(
            library.book_stamp(id).unwrap(),
            library.book_stamp(id).unwrap()
        );
        assert!(!book.disk_check(&library).finds_another_version());
    }

    #[test]
    fn a_save_of_the_session_changes_the_stamp_and_is_no_other_version() {
        let (_root, library, mut book) = opened();
        let id = book.manifest.book.id;
        let before = library.book_stamp(id).unwrap();

        library.save(&mut book, "prima e dopo").unwrap();

        assert_ne!(library.book_stamp(id).unwrap(), before);
        assert!(!book.disk_check(&library).finds_another_version());
    }

    #[test]
    fn a_chapter_or_a_note_from_outside_is_another_version() {
        let (_root, library, book) = opened();
        let id = book.manifest.book.id;
        let before = library.book_stamp(id).unwrap();

        fs::write(chapter(&library, &book), "da fuori\n").unwrap();

        assert_ne!(library.book_stamp(id).unwrap(), before);
        assert!(book.disk_check(&library).finds_another_version());
    }

    #[test]
    fn a_book_that_is_not_whole_is_not_taken_over() {
        let (_root, library, book) = opened();
        fs::remove_file(chapter(&library, &book)).unwrap();
        assert!(!book.disk_check(&library).finds_another_version());

        fs::remove_dir_all(library.books.join(book.manifest.book.id.to_string())).unwrap();
        assert!(!book.disk_check(&library).finds_another_version());
        assert!(library.book_stamp(book.manifest.book.id).is_err());
    }
}
