//! Copying the books of one library into another, for the author who chooses
//! another folder. The source is only read; a book arrives complete or not at all.

use super::imported_book::IMPORTED;
use super::{directory, durable_create, sync_directory, Library};
use crate::{Error, Result};
use std::fs;
use std::io;
use std::path::Path;
use uuid::Uuid;

/// The settings at the root of a library that go with its books.
const SETTINGS: [&str; 8] = [
    "library.toml",
    "shelves.toml",
    super::pen_names::FILE_NAME,
    super::volumes::FILE_NAME,
    "custom-words.toml",
    "page.toml",
    "goals.toml",
    "publishing.toml",
];

/// What a copy did, book by book.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CopiedBooks {
    pub copied: Vec<Uuid>,
    /// Books left out, each still whole in the source: one that is already in this
    /// library, is damaged or has an interrupted save.
    pub skipped: Vec<Uuid>,
}

impl Library {
    /// Copies every book of `source` that this library does not have, and each
    /// settings file and each folder of `imported/` it does not have. Nothing of
    /// `source` is changed and nothing
    /// here is replaced.
    ///
    /// Each book is copied under its lock into a staging directory and appears
    /// under its own name with one rename, so an interruption leaves whole books.
    ///
    /// # Errors
    /// The first failure to read or write. The books copied before it stay.
    pub fn copy_books_from(&self, source: &Library) -> Result<CopiedBooks> {
        let result = self.copy_missing_books(source)?;
        for name in SETTINGS {
            let from = source.root.join(name);
            let is_file = fs::symlink_metadata(&from).is_ok_and(|entry| entry.is_file());
            if is_file {
                match durable_create(&self.root.join(name), &fs::read(from)?) {
                    Err(error) if error.kind() != io::ErrorKind::AlreadyExists => {
                        return Err(error.into());
                    }
                    _ => {}
                }
            }
        }
        // The pages of a bound shelf are folders of the same shape as a book.
        if source.has_volume_folder()? {
            self.make_volume_folder()?;
            self.volume_pages()
                .copy_missing_books(&source.volume_pages())?;
        }
        self.copy_kept_originals(&source.root.join(IMPORTED))?;
        sync_directory(&self.root)?;
        Ok(result)
    }

    /// Copies the books of `source` that are not here, each whole or not at all.
    fn copy_missing_books(&self, source: &Library) -> Result<CopiedBooks> {
        directory(&self.books)?;
        let listing = source.list()?;
        let mut result = CopiedBooks::default();
        result
            .skipped
            .extend(listing.damaged.iter().map(|book| book.id));
        for book in &listing.books {
            let id = book.manifest.book.id;
            let target = self.books.join(id.to_string());
            if fs::symlink_metadata(&target).is_ok() || source.has_pending_save(id)? {
                result.skipped.push(id);
                continue;
            }
            let _lock = source.lock_book(id)?;
            let stage = tempfile::tempdir_in(&self.books)?;
            copy_directory(&source.books.join(id.to_string()), stage.path())?;
            fs::rename(stage.path(), &target)?;
            sync_directory(&self.books)?;
            result.copied.push(id);
        }
        Ok(result)
    }

    /// Copies each folder of `from` that the `imported/` folder here does not have.
    fn copy_kept_originals(&self, from: &Path) -> Result<()> {
        if !fs::symlink_metadata(from).is_ok_and(|entry| entry.is_dir()) {
            return Ok(());
        }
        let to = self.root.join(IMPORTED);
        fs::create_dir_all(&to)?;
        directory(&to)?;
        for entry in fs::read_dir(from)? {
            let entry = entry?;
            let target = to.join(entry.file_name());
            let is_left_over = entry.file_name().as_encoded_bytes().starts_with(b".");
            if is_left_over || !entry.file_type()?.is_dir() || fs::symlink_metadata(&target).is_ok()
            {
                continue;
            }
            let stage = tempfile::tempdir_in(&to)?;
            copy_directory(&entry.path(), stage.path())?;
            fs::rename(stage.path(), target)?;
        }
        Ok(sync_directory(&to)?)
    }
}

/// Copies the files and folders below `from` into the existing directory `to`.
/// Lock files and leftovers of interrupted writes are not part of a book.
///
/// # Errors
/// [`Error::InvalidBook`] for a link or a special file, which a book never holds.
fn copy_directory(from: &Path, to: &Path) -> Result<()> {
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let name = entry.file_name();
        let bytes = name.as_encoded_bytes();
        if bytes == b".write-lock" || bytes.starts_with(b".tmp") {
            continue;
        }
        let kind = entry.file_type()?;
        let target = to.join(&name);
        if kind.is_dir() {
            fs::create_dir(&target)?;
            copy_directory(&entry.path(), &target)?;
        } else if kind.is_file() {
            durable_create(&target, &fs::read(entry.path())?)?;
        } else {
            return Err(Error::InvalidBook);
        }
    }
    sync_directory(to)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::tests::snapshot;

    fn library() -> (tempfile::TempDir, Library) {
        let root = tempfile::tempdir().unwrap();
        let library = Library::open(root.path()).unwrap();
        (root, library)
    }

    #[test]
    fn books_and_settings_arrive_whole_and_the_source_stays() {
        let (from, source) = library();
        let (_to, target) = library();
        let mut book = source.create("Il ponte", "it-IT").unwrap();
        source.save(&mut book, "Elisa arrivò. 🌱").unwrap();
        let id = book.manifest.book.id;
        source
            .change_shelves(&[id], |shelves| shelves.add_shelf("Finiti").map(drop))
            .unwrap();
        let before = snapshot(from.path());

        let result = target.copy_books_from(&source).unwrap();

        assert_eq!(result.copied, [id]);
        assert!(result.skipped.is_empty());
        assert_eq!(
            target.load(id).unwrap().prose().unwrap(),
            "Elisa arrivò. 🌱"
        );
        assert_eq!(target.shelves().unwrap(), source.shelves().unwrap());
        assert_eq!(snapshot(from.path()), before);
    }

    #[test]
    fn what_the_target_has_is_never_replaced() {
        let (_from, source) = library();
        let (_to, target) = library();
        let mut book = source.create("Il ponte", "it-IT").unwrap();
        let id = book.manifest.book.id;
        source.save(&mut book, "prima").unwrap();
        target.copy_books_from(&source).unwrap();
        source.save(&mut book, "dopo").unwrap();

        let result = target.copy_books_from(&source).unwrap();

        assert_eq!(result.skipped, [id]);
        assert_eq!(target.load(id).unwrap().prose().unwrap(), "prima");
    }

    #[test]
    fn a_book_with_an_interrupted_save_or_a_link_does_not_arrive() {
        let (_from, source) = library();
        let (_to, target) = library();
        let pending = source.create("A", "it-IT").unwrap().manifest.book.id;
        fs::write(
            source
                .books
                .join(pending.to_string())
                .join(".pending-save.toml"),
            "x",
        )
        .unwrap();
        assert_eq!(target.copy_books_from(&source).unwrap().skipped, [pending]);

        let linked = source.create("B", "it-IT").unwrap().manifest.book.id;
        std::os::unix::fs::symlink("/etc", source.books.join(linked.to_string()).join("x"))
            .unwrap();
        assert!(target.copy_books_from(&source).is_err());
        assert!(target.list().unwrap().books.is_empty());
    }
}
