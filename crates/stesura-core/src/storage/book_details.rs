//! What a book is called and who wrote it, changed without opening the book.
//!
//! The details live in `[book]` of `book.toml`. A change is one atomic
//! replacement of that file, so it needs no journal: a reader sees the manifest
//! from before or after it. It must not run while the same book is open in a
//! session, whose baseline would then report an outside change.

use super::book_file::BookFile;
use super::{prepared_file, sync_directory, Library, Manifest};
use crate::{Error, Result};
use uuid::Uuid;

/// The details of a book an author can change on the shelf.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BookDetails {
    pub title: String,
    /// The name on the cover and the title page; `None` for an anonymous book.
    pub author: Option<String>,
    /// The language of the text, as a BCP 47 tag.
    pub language: String,
    /// The seed of the generated cover; `None` until another cover is asked for,
    /// and then the identifier of the book decides.
    pub cover_seed: Option<u32>,
}

/// A book title without surrounding space.
///
/// # Errors
/// [`Error::InvalidTitle`] when it is empty or holds a control character.
pub(super) fn book_title(title: &str) -> Result<String> {
    let title = title.trim();
    if title.is_empty() || title.chars().any(char::is_control) {
        return Err(Error::InvalidTitle);
    }
    Ok(title.to_owned())
}

/// The name of an author without surrounding space; `None` when nothing is left.
///
/// # Errors
/// [`Error::InvalidTitle`] when it holds a control character.
pub(super) fn author_name(name: Option<&str>) -> Result<Option<String>> {
    match name.map(str::trim).filter(|name| !name.is_empty()) {
        Some(name) if name.chars().any(char::is_control) => Err(Error::InvalidTitle),
        name => Ok(name.map(str::to_owned)),
    }
}

impl Library {
    /// Reads the manifest of book `id`, lets `change` edit its details and writes
    /// it back when they differ, atomically and durably, under the book lock.
    /// Returns the manifest now on disk. Unknown keys and comments are kept.
    ///
    /// # Errors
    ///
    /// - [`Error::InvalidTitle`]: the title is empty, or it or the author holds a
    ///   control character.
    /// - [`Error::RecoveryRequired`]: an interrupted save is pending.
    /// - [`Error::InvalidBook`], [`Error::UnsupportedVersion`],
    ///   [`Error::InvalidEncoding`]: the manifest cannot be trusted.
    /// - [`Error::Io`]: a read or the write failed.
    ///
    /// The old manifest or the complete new one is on disk in every case.
    pub fn change_book_details(
        &self,
        id: Uuid,
        change: impl FnOnce(&mut BookDetails),
    ) -> Result<Manifest> {
        let _lock = self.lock_book(id)?;
        self.require_no_pending(id)?;
        let book_dir = self.books.join(id.to_string());
        let source = BookFile::Manifest
            .read_text(&book_dir)?
            .ok_or(Error::InvalidBook)?;
        let mut manifest = Manifest::parse(&source)?;
        if manifest.book.id != id {
            return Err(Error::InvalidBook);
        }
        manifest.validate()?;

        let mut details = BookDetails {
            title: manifest.book.title.clone(),
            author: manifest.book.author.clone(),
            language: manifest.book.language.clone(),
            cover_seed: manifest.book.cover_seed,
        };
        change(&mut details);
        manifest.book.title = book_title(&details.title)?;
        manifest.book.author = author_name(details.author.as_deref())?;
        manifest.book.language = details.language;
        manifest.book.cover_seed = details.cover_seed;

        let next = manifest.render(&source, &[])?;
        if next != source {
            prepared_file(&book_dir, next.as_bytes())?
                .persist(book_dir.join("book.toml"))
                .map_err(|error| error.error)?;
            sync_directory(&book_dir)?;
        }
        Ok(manifest)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn library() -> (tempfile::TempDir, Library, Uuid) {
        let root = tempfile::tempdir().unwrap();
        let library = Library::open(root.path()).unwrap();
        let id = library
            .create("Il ponte", "it-IT")
            .unwrap()
            .manifest
            .book
            .id;
        (root, library, id)
    }

    fn manifest_text(library: &Library, id: Uuid) -> String {
        fs::read_to_string(library.books.join(id.to_string()).join("book.toml")).unwrap()
    }

    #[test]
    fn changed_details_are_read_back_by_the_book_and_the_listing() {
        let (_root, library, id) = library();

        let manifest = library
            .change_book_details(id, |details| {
                details.title = "  Le maree ".into();
                details.author = Some(" Elisa Marini ".into());
                details.language = "en-GB".into();
                details.cover_seed = Some(7);
            })
            .unwrap();

        assert_eq!(manifest.book.title, "Le maree");
        assert_eq!(manifest.book.author.as_deref(), Some("Elisa Marini"));
        assert_eq!(library.load(id).unwrap().manifest, manifest);
        assert_eq!(library.list().unwrap().books[0].manifest, manifest);
        assert_eq!(library.load(id).unwrap().load_report().unknown_keys, []);
    }

    #[test]
    fn unknown_keys_comments_and_chapters_survive() {
        let (_root, library, id) = library();
        let path = library.books.join(id.to_string()).join("book.toml");
        let before =
            manifest_text(&library, id).replacen("[book]", "# mine\n[book]\nmystery = true", 1);
        fs::write(&path, &before).unwrap();

        library
            .change_book_details(id, |details| details.author = Some("E. Marini".into()))
            .unwrap();
        let after = manifest_text(&library, id);
        assert!(after.contains("# mine\n[book]\nmystery = true"));
        assert!(after.contains("author = \"E. Marini\""));

        library
            .change_book_details(id, |details| details.author = None)
            .unwrap();
        assert_eq!(manifest_text(&library, id), before);
    }

    #[test]
    fn an_unusable_title_or_author_changes_nothing() {
        let (_root, library, id) = library();
        let before = manifest_text(&library, id);

        for title in ["", "  ", "a\nb"] {
            let result = library.change_book_details(id, |details| details.title = title.into());
            assert!(matches!(result, Err(Error::InvalidTitle)), "{title:?}");
        }
        let result =
            library.change_book_details(id, |details| details.author = Some("a\u{7}".into()));
        assert!(matches!(result, Err(Error::InvalidTitle)));
        assert_eq!(manifest_text(&library, id), before);
    }

    #[test]
    fn a_pending_save_refuses_the_change() {
        let (_root, library, id) = library();
        let book = library.books.join(id.to_string());
        fs::write(book.join(".pending-save.toml"), "x").unwrap();

        let result = library.change_book_details(id, |details| details.title = "Altro".into());

        assert!(matches!(result, Err(Error::RecoveryRequired)));
    }
}
