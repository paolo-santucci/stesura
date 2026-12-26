//! Where a deleted book goes when the system trash does not take it (LIB-04).
//!
//! The trash of the desktop portal refuses a folder that the portal itself granted,
//! so in the sandbox a library folder has no system trash. The book then moves,
//! whole and unchanged, to `deleted-books/<book-uuid>` of its library, where the
//! author finds it with a file manager. Nothing here ever deletes a file, and
//! moving the folder back to `books/` brings the book back.

use super::{sync_directory, Library};
use crate::{Error, Result};
use std::fs;
use std::io::ErrorKind;
use std::path::PathBuf;
use uuid::Uuid;

const FOLDER: &str = "deleted-books";

impl Library {
    /// Moves book `id` out of the books and returns its new folder. The caller has
    /// closed the book.
    ///
    /// # Errors
    ///
    /// - [`Error::InvalidLocation`]: a deleted book with the same identifier is
    ///   there already. Nothing is moved.
    /// - [`Error::InvalidBook`]: `deleted-books` is not a folder.
    /// - [`Error::Io`]: the folder could not be made or the book could not be moved.
    pub fn set_book_aside(&self, id: Uuid) -> Result<PathBuf> {
        let folder = self.root.join(FOLDER);
        match fs::create_dir(&folder) {
            Err(error) if error.kind() != ErrorKind::AlreadyExists => return Err(error.into()),
            _ => {}
        }
        // Not a link: the book must stay in the library.
        if !fs::symlink_metadata(&folder)?.is_dir() {
            return Err(Error::InvalidBook);
        }
        let target = folder.join(id.to_string());
        // A folder can only replace an empty one, so nothing kept there is lost
        // even if the entry appears between the check and the move.
        if fs::symlink_metadata(&target).is_ok() {
            return Err(Error::InvalidLocation);
        }
        {
            let _lock = self.lock_book(id)?;
            fs::rename(self.books.join(id.to_string()), &target)?;
        }
        sync_directory(&folder)?;
        sync_directory(&self.books)?;
        Ok(target)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn library() -> (tempfile::TempDir, Library, Uuid) {
        let root = tempfile::tempdir().unwrap();
        let library = Library::open(root.path()).unwrap();
        let mut book = library.create("Il ponte", "it-IT").unwrap();
        library.save(&mut book, "Elisa. 🌱").unwrap();
        (root, library, book.manifest.book.id)
    }

    #[test]
    fn a_book_set_aside_is_whole_and_comes_back_when_moved_back() {
        let (_root, library, id) = library();
        let kept = library.set_book_aside(id).unwrap();
        assert!(library.list().unwrap().books.is_empty());
        assert!(library.list().unwrap().damaged.is_empty());

        fs::rename(kept, library.book_folder(id)).unwrap();
        assert_eq!(library.load(id).unwrap().prose().unwrap(), "Elisa. 🌱");
    }

    #[test]
    fn a_deleted_book_is_never_replaced() {
        let (_root, library, id) = library();
        let kept = library.folder().join(FOLDER).join(id.to_string());
        fs::create_dir_all(&kept).unwrap();
        fs::write(kept.join("book.toml"), "prima").unwrap();

        assert!(matches!(
            library.set_book_aside(id),
            Err(Error::InvalidLocation)
        ));
        assert_eq!(fs::read_to_string(kept.join("book.toml")).unwrap(), "prima");
        assert_eq!(library.list().unwrap().books.len(), 1);
    }

    #[test]
    fn a_link_in_the_place_of_the_folder_is_refused() {
        let (_root, library, id) = library();
        let outside = tempfile::tempdir().unwrap();
        std::os::unix::fs::symlink(outside.path(), library.folder().join(FOLDER)).unwrap();
        assert!(matches!(
            library.set_book_aside(id),
            Err(Error::InvalidBook)
        ));
        assert_eq!(library.list().unwrap().books.len(), 1);
    }
}
