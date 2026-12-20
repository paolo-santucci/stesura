//! Classifying the books of a library without opening any of them.
//!
//! A listing reads, for each directory under `books/` that is named by a UUID,
//! the manifest and the metadata of the pending-save intent, and nothing else:
//! no chapter, no sidecar, no lock and no write (FR-24 to FR-26, AD-07). Every
//! book is classified on its own, so a damaged book is reported in the result
//! and never makes the call fail. Only a failure of `books/` itself does.

use super::book_file::BookFile;
use super::{directory, Library, Manifest};
use crate::{Error, Result};
use std::fs;
use std::io;
use std::path::Path;
use uuid::Uuid;

/// File name of the pending-save intent. The same literal as the journal's own
/// constant, which is private to that module; a test ties the two together.
const INTENT_NAME: &str = ".pending-save.toml";

/// The books of a library: those that can be shown, and those that cannot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibraryListing {
    /// Healthy books, sorted by lowercase title and then by book ID.
    pub books: Vec<ListedBook>,
    /// Books that cannot be listed, sorted by directory ID.
    pub damaged: Vec<DamagedBook>,
}

/// A book whose manifest is valid.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListedBook {
    /// The manifest as read from disk, already validated.
    pub manifest: Manifest,
    /// Whether the book can be opened or first needs recovery.
    pub state: BookState,
}

/// What can be done with a listed book (FR-26).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BookState {
    /// No intent is pending: `Library::load` can open the book.
    Openable,
    /// A pending-save intent exists: `Library::recover_pending` must run before
    /// the book can be opened. This is not damage.
    RecoveryPending,
}

/// A book directory that cannot be listed, named by its directory ID (FR-25).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DamagedBook {
    /// The UUID the directory is named by. It is never a path.
    pub id: Uuid,
    /// Why the book cannot be listed.
    pub reason: DamageReason,
}

/// The cause of a damaged book. Fieldless on purpose: no path, file text or
/// parser message can reach a caller through it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DamageReason {
    /// The book directory or `book.toml` is missing, is not a directory or a
    /// regular file, is a symlink, cannot be read, or is not UTF-8.
    UnreadableManifest,
    /// The manifest is not TOML, does not match the schema, or fails validation
    /// at the supported version, or names a book ID other than its directory.
    InvalidManifest,
    /// `schema_version` is an integer other than the supported one.
    UnsupportedVersion,
    /// The pending-save intent exists but is not a regular file, or its
    /// metadata cannot be read.
    UntrustedJournal,
}

impl Library {
    /// Classifies every book directory of the library (FR-24 to FR-26).
    ///
    /// Only directories named by a canonical (lowercase, hyphenated) UUID are
    /// books; anything else under `books/`, including `.tmp*` staging
    /// directories, is ignored. Each book is classified from its manifest and
    /// the metadata of its pending-save intent alone. The call takes no lock,
    /// writes nothing and never reads a chapter or a sidecar, so it does not
    /// wait for a writer: it sees the manifest from before or after an atomic
    /// rename.
    ///
    /// # Errors
    ///
    /// `InvalidBook` or `Io` only when `books/` itself is missing, is not a
    /// real directory or cannot be enumerated. Damage to one book is reported in
    /// [`LibraryListing::damaged`], never as an error.
    pub fn list(&self) -> Result<LibraryListing> {
        directory(&self.books)?;
        let mut books = Vec::new();
        let mut damaged = Vec::new();
        // Every entry of `books/` is visited once; only UUID-named ones are
        // classified, and each lands in exactly one of the two vectors.
        for entry in fs::read_dir(&self.books)? {
            let entry = entry?;
            let name = entry.file_name();
            let Some(id) = name
                .to_str()
                .and_then(|name| Uuid::parse_str(name).ok())
                .filter(|id| name.to_str() == Some(id.hyphenated().to_string().as_str()))
            else {
                continue;
            };
            match classify(&entry.path(), id) {
                Ok(book) => books.push(book),
                Err(reason) => damaged.push(DamagedBook { id, reason }),
            }
        }
        books.sort_by(|a, b| {
            a.manifest
                .book
                .title
                .to_lowercase()
                .cmp(&b.manifest.book.title.to_lowercase())
                .then_with(|| a.manifest.book.id.cmp(&b.manifest.book.id))
        });
        damaged.sort_by_key(|book| book.id);
        Ok(LibraryListing { books, damaged })
    }
}

/// Classifies one book directory named `id`. The manifest is judged first: a
/// book whose manifest is damaged is reported for that, whatever its intent is.
fn classify(book_dir: &Path, id: Uuid) -> std::result::Result<ListedBook, DamageReason> {
    // The manifest is read through the book directory, so a symlinked or
    // non-directory entry must be refused before anything is read through it.
    match fs::symlink_metadata(book_dir) {
        Ok(metadata) if metadata.file_type().is_dir() => {}
        Ok(_) | Err(_) => return Err(DamageReason::UnreadableManifest),
    }
    let source = BookFile::read_manifest_for_listing(book_dir)
        .map_err(|_| DamageReason::UnreadableManifest)?;
    let manifest = match Manifest::parse(&source) {
        Ok(manifest) => manifest,
        Err(Error::UnsupportedVersion) => return Err(DamageReason::UnsupportedVersion),
        Err(_) => return Err(DamageReason::InvalidManifest),
    };
    // The directory name is the book's identity; a manifest that names another
    // book was copied or edited by hand and cannot be trusted.
    if manifest.book.id != id || manifest.validate().is_err() {
        return Err(DamageReason::InvalidManifest);
    }
    // Only the kind of the intent file is read, never its content: replaying
    // it is the job of `recover_pending`.
    let state = match fs::symlink_metadata(book_dir.join(INTENT_NAME)) {
        Ok(metadata) if metadata.file_type().is_file() => BookState::RecoveryPending,
        Ok(_) => return Err(DamageReason::UntrustedJournal),
        Err(error) if error.kind() == io::ErrorKind::NotFound => BookState::Openable,
        Err(_) => return Err(DamageReason::UntrustedJournal),
    };
    Ok(ListedBook { manifest, state })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::tests::snapshot;
    use std::os::unix::fs::symlink;
    use std::path::PathBuf;

    fn library() -> (tempfile::TempDir, Library) {
        let root = tempfile::tempdir().unwrap();
        let library = Library::open(root.path()).unwrap();
        (root, library)
    }

    fn book_dir(library: &Library, id: Uuid) -> PathBuf {
        library.books.join(id.to_string())
    }

    fn damaged(id: Uuid, reason: DamageReason) -> DamagedBook {
        DamagedBook { id, reason }
    }

    /// Lists a library that holds one book and returns the only damaged entry.
    fn sole_damage(library: &Library, id: Uuid) -> DamagedBook {
        let listing = library.list().unwrap();
        assert!(listing.books.is_empty(), "{listing:?}");
        assert_eq!(listing.damaged.len(), 1, "{listing:?}");
        assert_eq!(listing.damaged[0].id, id);
        listing.damaged[0]
    }

    fn rewrite_version(library: &Library, id: Uuid, version: u32) {
        let path = book_dir(library, id).join("book.toml");
        let source = fs::read_to_string(&path).unwrap();
        let next = source.replacen(
            "schema_version = 2",
            &format!("schema_version = {version}"),
            1,
        );
        fs::write(path, next).unwrap();
    }

    #[test]
    fn unreadable_manifest_in_every_form() {
        let (root, library) = library();
        let outside = root.path().join("outside");
        fs::write(&outside, "x").unwrap();
        let id = library.create("Book", "en").unwrap().manifest.book.id;
        let manifest = book_dir(&library, id).join("book.toml");
        let original = fs::read(&manifest).unwrap();

        fs::remove_file(&manifest).unwrap();
        assert_eq!(
            sole_damage(&library, id).reason,
            DamageReason::UnreadableManifest
        );

        fs::create_dir(&manifest).unwrap();
        assert_eq!(
            sole_damage(&library, id).reason,
            DamageReason::UnreadableManifest
        );
        fs::remove_dir(&manifest).unwrap();

        symlink(&outside, &manifest).unwrap();
        assert_eq!(
            sole_damage(&library, id).reason,
            DamageReason::UnreadableManifest
        );
        fs::remove_file(&manifest).unwrap();

        fs::write(&manifest, [0xff, 0xfe, b'a']).unwrap();
        assert_eq!(
            sole_damage(&library, id).reason,
            DamageReason::UnreadableManifest
        );

        fs::write(&manifest, original).unwrap();
        assert_eq!(library.list().unwrap().books.len(), 1);
    }

    #[test]
    fn book_directory_that_is_not_a_real_directory_is_unreadable() {
        let (root, library) = library();
        let id = library.create("Book", "en").unwrap().manifest.book.id;
        let dir = book_dir(&library, id);
        let moved = root.path().join("moved");
        fs::rename(&dir, &moved).unwrap();

        symlink(&moved, &dir).unwrap();
        assert_eq!(
            sole_damage(&library, id).reason,
            DamageReason::UnreadableManifest
        );
        fs::remove_file(&dir).unwrap();

        fs::write(&dir, "not a directory").unwrap();
        assert_eq!(
            sole_damage(&library, id).reason,
            DamageReason::UnreadableManifest
        );
    }

    #[test]
    fn invalid_manifest_in_every_form() {
        let (_root, library) = library();
        let book = library.create("Book", "en").unwrap();
        let id = book.manifest.book.id;
        let path = book_dir(&library, id).join("book.toml");
        let valid = fs::read_to_string(&path).unwrap();

        let mut mismatched = book.manifest.clone();
        mismatched.book.id = Uuid::new_v4();
        let mut duplicate = book.manifest.clone();
        duplicate.chapters.push(duplicate.chapters[0].clone());
        let mut empty = book.manifest.clone();
        empty.chapters.clear();
        let broken_toml = "schema_version = 2\ntitle = SEGRETO-7f3a [".to_owned();
        let missing_field = "schema_version = 2\n".to_owned();
        let sources = [
            broken_toml,
            missing_field,
            valid.replacen("schema_version = 2", "schema_version = \"2\"", 1),
            valid.replacen("schema_version = 2\n", "", 1),
            valid.replacen("schema_version = 2", "schema_version = -1", 1),
            toml::to_string_pretty(&mismatched).unwrap(),
            toml::to_string_pretty(&duplicate).unwrap(),
            toml::to_string_pretty(&empty).unwrap(),
        ];
        for source in sources {
            fs::write(&path, source).unwrap();
            let damage = sole_damage(&library, id);
            assert_eq!(damage.reason, DamageReason::InvalidManifest);
            assert!(!format!("{damage:?}").contains("SEGRETO-7f3a"));
        }
    }

    #[test]
    fn other_schema_versions_are_unsupported() {
        let (_root, library) = library();
        let id = library.create("Book", "en").unwrap().manifest.book.id;
        for version in [1, 3, 0, 99] {
            rewrite_version(&library, id, version);
            assert_eq!(
                sole_damage(&library, id).reason,
                DamageReason::UnsupportedVersion
            );
        }
    }

    #[test]
    fn intent_that_is_not_a_regular_file_is_untrusted() {
        let (root, library) = library();
        let id = library.create("Book", "en").unwrap().manifest.book.id;
        let intent = book_dir(&library, id).join(INTENT_NAME);
        let outside = root.path().join("outside");
        fs::write(&outside, "x").unwrap();

        fs::create_dir(&intent).unwrap();
        assert_eq!(
            sole_damage(&library, id).reason,
            DamageReason::UntrustedJournal
        );
        fs::remove_dir(&intent).unwrap();

        symlink(&outside, &intent).unwrap();
        assert_eq!(
            sole_damage(&library, id).reason,
            DamageReason::UntrustedJournal
        );
    }

    #[test]
    fn manifest_damage_takes_precedence_over_an_untrusted_intent() {
        let (_root, library) = library();
        let id = library.create("Book", "en").unwrap().manifest.book.id;
        let dir = book_dir(&library, id);
        fs::create_dir(dir.join(INTENT_NAME)).unwrap();
        fs::write(dir.join("book.toml"), "][").unwrap();
        assert_eq!(
            sole_damage(&library, id).reason,
            DamageReason::InvalidManifest
        );
    }

    #[test]
    fn regular_intent_is_recovery_pending_and_agrees_with_the_journal() {
        let (_root, library) = library();
        let book = library.create("Book", "en").unwrap();
        let id = book.manifest.book.id;
        assert!(!library.has_pending_save(id).unwrap());
        assert_eq!(library.list().unwrap().books[0].state, BookState::Openable);

        // The content is irrelevant to the listing: only the file's kind is read.
        fs::write(book_dir(&library, id).join(INTENT_NAME), "not an intent").unwrap();

        assert!(library.has_pending_save(id).unwrap());
        assert_eq!(
            library.list().unwrap(),
            LibraryListing {
                books: vec![ListedBook {
                    manifest: book.manifest,
                    state: BookState::RecoveryPending
                }],
                damaged: vec![],
            }
        );
    }

    #[test]
    fn one_damaged_book_does_not_hide_the_others() {
        let (_root, library) = library();
        let first = library.create("First", "en").unwrap();
        let second = library.create("Second", "en").unwrap();
        let third = library.create("Third", "en").unwrap();
        let broken = second.manifest.book.id;
        fs::remove_file(book_dir(&library, broken).join("book.toml")).unwrap();

        let listing = library.list().unwrap();

        assert_eq!(
            listing.damaged,
            vec![damaged(broken, DamageReason::UnreadableManifest)]
        );
        let ids: Vec<Uuid> = listing.books.iter().map(|b| b.manifest.book.id).collect();
        assert_eq!(ids, vec![first.manifest.book.id, third.manifest.book.id]);
        assert!(library.load(first.manifest.book.id).is_ok());
        assert!(library.load(third.manifest.book.id).is_ok());
    }

    #[test]
    fn a_library_of_only_damaged_books_lists_only_damage() {
        let (_root, library) = library();
        let a = library.create("A", "en").unwrap().manifest.book.id;
        let b = library.create("B", "en").unwrap().manifest.book.id;
        fs::write(book_dir(&library, a).join("book.toml"), "][").unwrap();
        rewrite_version(&library, b, 3);

        let listing = library.list().unwrap();

        assert!(listing.books.is_empty());
        let mut expected = vec![
            damaged(a, DamageReason::InvalidManifest),
            damaged(b, DamageReason::UnsupportedVersion),
        ];
        expected.sort_by_key(|entry| entry.id);
        assert_eq!(listing.damaged, expected);
    }

    #[test]
    fn empty_library_lists_two_empty_vectors() {
        let (_root, library) = library();
        let listing = library.list().unwrap();
        assert!(listing.books.is_empty());
        assert!(listing.damaged.is_empty());
    }

    #[test]
    fn books_sort_by_lowercase_title_then_id_and_damage_by_id() {
        let (_root, library) = library();
        let titles = ["beta", "Alpha", "alpha", "ALPHA", "Zed"];
        let mut books: Vec<Manifest> = titles
            .iter()
            .map(|title| library.create(title, "en").unwrap().manifest)
            .collect();
        books.sort_by(|a, b| {
            a.book
                .title
                .to_lowercase()
                .cmp(&b.book.title.to_lowercase())
                .then_with(|| a.book.id.cmp(&b.book.id))
        });
        let mut ids = Vec::new();
        for _ in 0..4 {
            let id = Uuid::new_v4();
            fs::create_dir(book_dir(&library, id)).unwrap();
            ids.push(id);
        }
        ids.sort();

        let listing = library.list().unwrap();

        let listed: Vec<Manifest> = listing.books.into_iter().map(|b| b.manifest).collect();
        assert_eq!(listed, books);
        let damaged_ids: Vec<Uuid> = listing.damaged.iter().map(|d| d.id).collect();
        assert_eq!(damaged_ids, ids);
    }

    #[test]
    fn entries_that_are_not_canonical_uuid_directories_are_ignored() {
        let (root, library) = library();
        library.create("Book", "en").unwrap();
        let id = library.list().unwrap().books[0].manifest.book.id;
        let expected = library.list().unwrap();
        let outside = root.path().join("outside");
        fs::write(&outside, "x").unwrap();

        let dir = book_dir(&library, id);
        fs::create_dir(dir.join(".tmpStray")).unwrap();
        fs::write(dir.join(".tmpStray").join("junk"), "junk").unwrap();
        symlink(&outside, dir.join(".tmpLink")).unwrap();
        fs::write(dir.join(".tmpFile"), "junk").unwrap();
        fs::create_dir(library.books.join("not-a-book")).unwrap();
        fs::create_dir(library.books.join(".tmpStaging")).unwrap();
        symlink(&outside, library.books.join(".tmpLink")).unwrap();
        fs::write(library.books.join("notes.txt"), "x").unwrap();
        fs::create_dir(library.books.join("6F1C2A9E-3B7D-4C51-9A0E-2D4F8B6C1E35")).unwrap();

        assert_eq!(library.list().unwrap(), expected);
    }

    #[test]
    fn missing_or_misplaced_books_directory_fails_the_call() {
        let (_root, library) = library();
        fs::remove_dir(&library.books).unwrap();
        assert!(matches!(library.list(), Err(Error::Io(_))));

        fs::write(&library.books, "not a directory").unwrap();
        assert!(matches!(library.list(), Err(Error::InvalidBook)));
    }

    #[test]
    fn listing_takes_no_lock_and_modifies_nothing() {
        let (root, library) = library();
        let healthy = library.create("Healthy", "en").unwrap().manifest.book.id;
        let pending = library.create("Pending", "en").unwrap().manifest.book.id;
        let broken = library.create("Broken", "en").unwrap().manifest.book.id;
        fs::write(book_dir(&library, pending).join(INTENT_NAME), "x").unwrap();
        fs::write(book_dir(&library, broken).join("book.toml"), "][").unwrap();
        let before = snapshot(root.path());
        let lock_before: Vec<bool> = [healthy, pending, broken]
            .iter()
            .map(|id| book_dir(&library, *id).join(".write-lock").exists())
            .collect();

        library.list().unwrap();

        assert_eq!(snapshot(root.path()), before);
        let lock_after: Vec<bool> = [healthy, pending, broken]
            .iter()
            .map(|id| book_dir(&library, *id).join(".write-lock").exists())
            .collect();
        assert_eq!(lock_after, lock_before);
        assert_eq!(lock_after, vec![false, false, false]);
    }
}
