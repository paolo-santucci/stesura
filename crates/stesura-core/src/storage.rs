//! Local book storage. The UI never constructs a path from a title.
//! Ordered multi-chapter storage. Chapter identity is independent of order and title.

use crate::{Error, Result};
use manifest::SCHEMA_VERSION;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use uuid::Uuid;

#[cfg(test)]
mod acceptance;
mod baseline;
mod book_file;
mod journal;
mod listing;
mod manifest;
mod metadata_change;
mod sidecar;
mod structural_command;

pub use journal::{ChapterDeletion, ChapterMerge, ChapterSplit};
pub use listing::{BookState, DamageReason, DamagedBook, LibraryListing, ListedBook};
pub use manifest::{Book, BookFormat, Chapter, ChapterKind, Manifest};
pub use metadata_change::ChapterMetadataChange;
pub use structural_command::StructuralCommand;

pub struct OpenedBook {
    pub manifest: Manifest,
    markdown: Vec<String>,
}

impl OpenedBook {
    /// Compatibility with the one-chapter UI. Never silently omit other chapters.
    pub fn prose(&self) -> Result<String> {
        if self.manifest.chapters.len() != 1 {
            return Err(Error::MultiChapterUnsupported);
        }
        self.chapter_prose(self.manifest.chapters[0].id)
    }

    pub fn chapter_prose(&self, id: Uuid) -> Result<String> {
        crate::markdown::decode(&self.markdown[self.chapter_index(id)?])
    }

    fn chapter_index(&self, id: Uuid) -> Result<usize> {
        self.manifest
            .chapters
            .iter()
            .position(|chapter| chapter.id == id)
            .ok_or(Error::InvalidLocation)
    }
}

/// Handle to the books below one root directory.
///
/// A clone is an independent handle to the same directory. It holds no lock
/// and no cached disk state: each operation takes the per-book lock it needs
/// and verifies the caller's `OpenedBook` against disk, so a write made
/// through one handle surfaces as a conflict through any other.
#[derive(Clone)]
pub struct Library {
    books: PathBuf,
}

impl Library {
    pub fn open(root: &Path) -> Result<Self> {
        fs::create_dir_all(root)?;
        directory(root)?;
        let books = root.join("books");
        fs::create_dir_all(&books)?;
        directory(&books)?;
        Ok(Self { books })
    }

    pub fn create(&self, title: &str, language: &str) -> Result<OpenedBook> {
        directory(&self.books)?;
        let title = title.trim();
        if title.is_empty() || title.chars().any(char::is_control) {
            return Err(Error::InvalidTitle);
        }
        let book_id = Uuid::new_v4();
        let chapter_id = Uuid::new_v4();
        let manifest = Manifest {
            schema_version: SCHEMA_VERSION,
            book: Book {
                id: book_id,
                title: title.into(),
                language: language.into(),
                format: BookFormat::Novel,
                restart_numbering_by_part: false,
            },
            chapters: vec![Chapter {
                id: chapter_id,
                kind: ChapterKind::Chapter,
                title: None,
                file: chapter_file(chapter_id),
            }],
        };
        let stage = tempfile::tempdir_in(&self.books)?;
        let manuscript = stage.path().join("manuscript");
        fs::create_dir(&manuscript)?;
        durable_create(&stage.path().join(&manifest.chapters[0].file), b"")?;
        let source = toml::to_string_pretty(&manifest).map_err(|_| Error::Serialization)?;
        durable_create(&stage.path().join("book.toml"), source.as_bytes())?;
        sync_directory(&manuscript)?;
        sync_directory(stage.path())?;
        fs::rename(stage.path(), self.books.join(book_id.to_string()))?;
        sync_directory(&self.books)?;
        Ok(OpenedBook {
            manifest,
            markdown: vec![String::new()],
        })
    }

    pub fn load(&self, id: Uuid) -> Result<OpenedBook> {
        let _lock = self.lock_book(id)?;
        self.require_no_pending(id)?;
        let manifest = self.manifest(id)?;
        let mut markdown = Vec::with_capacity(manifest.chapters.len());
        for chapter in &manifest.chapters {
            let source = regular_text(&self.chapter_path(id, chapter.id)?)?;
            crate::markdown::decode(&source)?;
            markdown.push(source);
        }
        Ok(OpenedBook { manifest, markdown })
    }

    /// The old single-chapter editor is fail-closed for multi-chapter books.
    pub fn save(&self, opened: &mut OpenedBook, prose: &str) -> Result<()> {
        if opened.manifest.chapters.len() != 1 {
            return Err(Error::MultiChapterUnsupported);
        }
        let id = opened.manifest.chapters[0].id;
        self.save_chapter(opened, id, prose)
    }

    /// Persist only the changed chapter, preserving the other files' mtimes.
    pub fn save_chapter(&self, opened: &mut OpenedBook, id: Uuid, prose: &str) -> Result<()> {
        let _lock = self.lock_book(opened.manifest.book.id)?;
        let next = crate::markdown::encode(prose)?;
        let index = opened.chapter_index(id)?;
        self.verify(opened)?;
        let path = self.chapter_path(opened.manifest.book.id, id)?;
        let parent = path.parent().ok_or(Error::InvalidBook)?;
        if next == opened.markdown[index] {
            return Ok(sync_directory(parent)?);
        }
        let temp = prepared_file(parent, next.as_bytes())?;
        self.verify(opened)?;
        temp.persist(&path).map_err(|error| error.error)?;
        // Retain the new comparison baseline even if directory fsync fails.
        opened.markdown[index] = next;
        Ok(sync_directory(parent)?)
    }

    /// Append through a recoverable journal without rewriting existing chapters.
    pub fn append_chapter(
        &self,
        opened: &mut OpenedBook,
        title: Option<&str>,
        prose: &str,
    ) -> Result<Uuid> {
        let _lock = self.lock_book(opened.manifest.book.id)?;
        let title = chapter_title(title)?;
        let source = crate::markdown::encode(prose)?;
        self.append_with_journal(opened, title, source)
    }

    pub fn set_chapter_title(
        &self,
        opened: &mut OpenedBook,
        id: Uuid,
        title: Option<&str>,
    ) -> Result<()> {
        ChapterMetadataChange::rename(opened, id, title)?.apply(self, opened)
    }

    /// Reorder by stable ID; no chapter file is renamed or rewritten.
    pub fn move_chapter(
        &self,
        opened: &mut OpenedBook,
        id: Uuid,
        destination: usize,
    ) -> Result<()> {
        ChapterMetadataChange::reorder(opened, id, destination)?.apply(self, opened)
    }

    /// A comparison protocol, not a distributed lock: external applications
    /// can still race the final rename. Full conflict recovery remains a gate.
    fn verify(&self, opened: &OpenedBook) -> Result<()> {
        self.require_no_pending(opened.manifest.book.id)?;
        if self.manifest(opened.manifest.book.id)? != opened.manifest
            || opened.markdown.len() != opened.manifest.chapters.len()
        {
            return Err(Error::Conflict);
        }
        for (chapter, source) in opened.manifest.chapters.iter().zip(&opened.markdown) {
            let path = self.chapter_path(opened.manifest.book.id, chapter.id)?;
            if regular_text(&path)? != *source {
                return Err(Error::Conflict);
            }
        }
        Ok(())
    }

    fn commit_manifest(
        &self,
        opened: &mut OpenedBook,
        next: Manifest,
        markdown: Vec<String>,
    ) -> Result<()> {
        self.verify(opened)?;
        let parent = self.books.join(opened.manifest.book.id.to_string());
        if next == opened.manifest {
            return Ok(sync_directory(&parent)?);
        }
        let source = toml::to_string_pretty(&next).map_err(|_| Error::Serialization)?;
        let temp = prepared_file(&parent, source.as_bytes())?;
        self.verify(opened)?;
        temp.persist(parent.join("book.toml"))
            .map_err(|error| error.error)?;
        // Update both parts of the snapshot once the manifest is visible.
        opened.manifest = next;
        opened.markdown = markdown;
        Ok(sync_directory(&parent)?)
    }

    fn manifest(&self, id: Uuid) -> Result<Manifest> {
        directory(&self.books)?;
        let book_dir = self.books.join(id.to_string());
        directory(&book_dir)?;
        let manifest = Manifest::parse(&regular_text(&book_dir.join("book.toml"))?)?;
        if manifest.book.id != id {
            return Err(Error::InvalidBook);
        }
        manifest.validate()?;
        Ok(manifest)
    }

    fn chapter_path(&self, book_id: Uuid, chapter_id: Uuid) -> Result<PathBuf> {
        let book = self.books.join(book_id.to_string());
        directory(&book)?;
        let dir = book.join("manuscript");
        directory(&dir)?;
        Ok(dir.join(format!("{chapter_id}.md")))
    }
}

fn chapter_title(title: Option<&str>) -> Result<Option<String>> {
    match title.map(str::trim).filter(|title| !title.is_empty()) {
        Some(title) if title.chars().any(char::is_control) => Err(Error::InvalidTitle),
        Some(title) => Ok(Some(title.to_owned())),
        None => Ok(None),
    }
}

fn prepared_file(parent: &Path, data: &[u8]) -> io::Result<tempfile::NamedTempFile> {
    let mut temp = tempfile::NamedTempFile::new_in(parent)?;
    temp.write_all(data)?;
    temp.as_file().sync_all()?;
    Ok(temp)
}

fn chapter_file(id: Uuid) -> String {
    format!("manuscript/{id}.md")
}

fn directory(path: &Path) -> Result<()> {
    if !fs::symlink_metadata(path)?.file_type().is_dir() {
        return Err(Error::InvalidBook);
    }
    Ok(())
}

fn regular_text(path: &Path) -> Result<String> {
    if !fs::symlink_metadata(path)?.file_type().is_file() {
        return Err(Error::InvalidBook);
    }
    Ok(fs::read_to_string(path)?)
}

fn durable_create(path: &Path, data: &[u8]) -> io::Result<()> {
    let mut file = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(path)?;
    file.write_all(data)?;
    file.sync_all()
}

fn sync_directory(path: &Path) -> io::Result<()> {
    File::open(path)?.sync_all()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Error;

    fn library() -> (tempfile::TempDir, Library) {
        let root = tempfile::tempdir().unwrap();
        let library = Library::open(root.path()).unwrap();
        (root, library)
    }

    #[test]
    fn create_save_reopen_and_identical_save() {
        let (root, library) = library();
        let mut book = library.create("Il ponte", "it-IT").unwrap();
        let id = book.manifest.book.id;
        let prose = "Elisa arrivò.\n«Sono qui». 🌱\n";
        library.save(&mut book, prose).unwrap();
        let path = library
            .chapter_path(book.manifest.book.id, book.manifest.chapters[0].id)
            .unwrap();
        let before = fs::metadata(&path).unwrap().modified().unwrap();
        library.save(&mut book, prose).unwrap();
        assert_eq!(fs::metadata(&path).unwrap().modified().unwrap(), before);
        let reopened = Library::open(root.path()).unwrap().load(id).unwrap();
        assert_eq!(reopened.prose().unwrap(), prose);
        assert_eq!(reopened.manifest, book.manifest);
        let listing = library.list().unwrap();
        assert_eq!(
            listing,
            LibraryListing {
                books: vec![ListedBook {
                    manifest: book.manifest,
                    state: BookState::Openable
                }],
                damaged: vec![],
            }
        );
    }

    #[test]
    fn detected_external_change_is_not_overwritten() {
        let (_root, library) = library();
        let mut book = library.create("Book", "en").unwrap();
        let path = library
            .chapter_path(book.manifest.book.id, book.manifest.chapters[0].id)
            .unwrap();
        fs::write(&path, "outside").unwrap();
        for _ in 0..2 {
            let result = library.save(&mut book, "local");
            assert!(matches!(result, Err(Error::Conflict)));
            assert_eq!(fs::read_to_string(&path).unwrap(), "outside");
        }
    }

    #[test]
    fn symlink_chapter_is_rejected() {
        let (root, library) = library();
        let mut book = library.create("Book", "en").unwrap();
        let path = library
            .chapter_path(book.manifest.book.id, book.manifest.chapters[0].id)
            .unwrap();
        let outside = root.path().join("outside");
        fs::write(&outside, "untouched").unwrap();
        fs::remove_file(&path).unwrap();
        std::os::unix::fs::symlink(&outside, &path).unwrap();
        assert!(matches!(
            library.load(book.manifest.book.id),
            Err(Error::InvalidBook)
        ));
        assert!(matches!(
            library.save(&mut book, "local"),
            Err(Error::InvalidBook)
        ));
        assert_eq!(fs::read_to_string(outside).unwrap(), "untouched");
    }

    #[test]
    fn title_is_never_used_as_path() {
        let (_root, library) = library();
        let first = library.create("../same", "it-IT").unwrap();
        let second = library.create("../same", "it-IT").unwrap();
        assert_ne!(first.manifest.book.id, second.manifest.book.id);
        let listing = library.list().unwrap();
        assert_eq!(listing.books.len(), 2);
        assert!(listing.damaged.is_empty());
    }

    #[test]
    fn unknown_markdown_is_not_opened_for_writing() {
        let (_root, library) = library();
        let book = library.create("Book", "en").unwrap();
        let path = library
            .chapter_path(book.manifest.book.id, book.manifest.chapters[0].id)
            .unwrap();
        fs::write(&path, "*existing formatting*").unwrap();
        assert!(matches!(
            library.load(book.manifest.book.id),
            Err(Error::UnsupportedText)
        ));
        assert_eq!(fs::read_to_string(path).unwrap(), "*existing formatting*");
    }

    #[test]
    fn chapters_reopen_in_order_and_keep_ids_and_file_names() {
        let (root, library) = library();
        let mut book = library.create("Il ponte", "it-IT").unwrap();
        let id = book.manifest.book.id;
        let first = book.manifest.chapters[0].id;
        library
            .save_chapter(&mut book, first, "Prima scena.")
            .unwrap();
        let second = library
            .append_chapter(&mut book, Some("Il ritorno"), "È l’alba. 🌱\n")
            .unwrap();
        let first_path = library.chapter_path(id, first).unwrap();
        let second_path = library.chapter_path(id, second).unwrap();
        let first_time = fs::metadata(&first_path).unwrap().modified().unwrap();
        let second_time = fs::metadata(&second_path).unwrap().modified().unwrap();
        library
            .set_chapter_title(&mut book, first, Some("Il ponte"))
            .unwrap();
        library.move_chapter(&mut book, second, 0).unwrap();
        assert_eq!(
            fs::metadata(&first_path).unwrap().modified().unwrap(),
            first_time
        );
        assert_eq!(
            fs::metadata(&second_path).unwrap().modified().unwrap(),
            second_time
        );
        let reopened = Library::open(root.path()).unwrap().load(id).unwrap();
        assert_eq!(reopened.manifest.chapters[0].id, second);
        assert_eq!(reopened.manifest.chapters[1].id, first);
        assert_eq!(
            reopened.manifest.chapters[1].title.as_deref(),
            Some("Il ponte")
        );
        assert_eq!(reopened.chapter_prose(first).unwrap(), "Prima scena.");
        assert_eq!(reopened.chapter_prose(second).unwrap(), "È l’alba. 🌱\n");
        assert!(matches!(
            reopened.prose(),
            Err(Error::MultiChapterUnsupported)
        ));
    }

    #[test]
    fn chapter_save_does_not_rewrite_other_chapters_or_manifest() {
        let (_root, library) = library();
        let mut book = library.create("Book", "en").unwrap();
        let first = book.manifest.chapters[0].id;
        let second = library.append_chapter(&mut book, None, "Two").unwrap();
        let first_path = library.chapter_path(book.manifest.book.id, first).unwrap();
        let manifest_path = library
            .books
            .join(book.manifest.book.id.to_string())
            .join("book.toml");
        let first_time = fs::metadata(&first_path).unwrap().modified().unwrap();
        let manifest_time = fs::metadata(&manifest_path).unwrap().modified().unwrap();
        assert!(matches!(
            library.save(&mut book, "unsafe single-chapter save"),
            Err(Error::MultiChapterUnsupported)
        ));
        library.save_chapter(&mut book, second, "Updated").unwrap();
        assert_eq!(
            fs::metadata(&first_path).unwrap().modified().unwrap(),
            first_time
        );
        assert_eq!(
            fs::metadata(&manifest_path).unwrap().modified().unwrap(),
            manifest_time
        );
        assert_eq!(
            library
                .load(book.manifest.book.id)
                .unwrap()
                .chapter_prose(second)
                .unwrap(),
            "Updated"
        );
    }

    #[test]
    fn external_change_in_another_chapter_blocks_mutations() {
        let (_root, library) = library();
        let mut book = library.create("Book", "en").unwrap();
        let first = book.manifest.chapters[0].id;
        let second = library.append_chapter(&mut book, None, "Two").unwrap();
        let path = library.chapter_path(book.manifest.book.id, second).unwrap();
        fs::write(&path, "outside").unwrap();
        assert!(matches!(
            library.save_chapter(&mut book, first, "local"),
            Err(Error::Conflict)
        ));
        assert!(library.move_chapter(&mut book, first, 1).is_err());
        assert!(library.append_chapter(&mut book, None, "Three").is_err());
        assert_eq!(fs::read_to_string(path).unwrap(), "outside");
        assert_eq!(book.chapter_prose(first).unwrap(), "");
    }

    #[test]
    fn missing_chapter_and_duplicate_manifest_id_are_rejected() {
        let (_root, library) = library();
        let mut book = library.create("Book", "en").unwrap();
        let id = book.manifest.book.id;
        let second = library.append_chapter(&mut book, None, "Two").unwrap();
        fs::remove_file(library.chapter_path(id, second).unwrap()).unwrap();
        assert!(matches!(library.load(id), Err(Error::Io(_))));
        assert!(matches!(
            library.set_chapter_title(&mut book, second, Some("new")),
            Err(Error::Io(_))
        ));
        let mut duplicate = book.manifest.clone();
        duplicate.chapters.push(duplicate.chapters[0].clone());
        fs::write(
            library.books.join(id.to_string()).join("book.toml"),
            toml::to_string_pretty(&duplicate).unwrap(),
        )
        .unwrap();
        assert!(matches!(library.manifest(id), Err(Error::InvalidBook)));
    }

    /// Every file below `dir` with its bytes, except the lock that readers create.
    pub(super) fn snapshot(dir: &Path) -> Vec<(PathBuf, Vec<u8>)> {
        let mut files = Vec::new();
        let mut pending = vec![dir.to_path_buf()];
        // Depth-first walk; the result is sorted so that two snapshots compare.
        while let Some(current) = pending.pop() {
            for entry in fs::read_dir(current).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    pending.push(path);
                } else if !path.ends_with(".write-lock") {
                    files.push((path.clone(), fs::read(path).unwrap()));
                }
            }
        }
        files.sort();
        files
    }

    #[test]
    fn broken_manifest_is_invalid_and_its_text_is_not_reported() {
        let (_root, library) = library();
        let id = library.create("Book", "en").unwrap().manifest.book.id;
        let dir = library.books.join(id.to_string());
        fs::write(dir.join("book.toml"), "title = SEGRETO-7f3a [").unwrap();
        let before = snapshot(&dir);
        let listing = library.list().unwrap();
        assert!(listing.books.is_empty());
        assert_eq!(
            listing.damaged,
            vec![DamagedBook {
                id,
                reason: DamageReason::InvalidManifest
            }]
        );
        assert!(!format!("{listing:?}").contains("SEGRETO-7f3a"));
        let error = library.load(id).err().unwrap();
        assert!(matches!(error, Error::InvalidBook), "{error:?}");
        assert!(!format!("{error} {error:?}").contains("SEGRETO-7f3a"));
        assert_eq!(snapshot(&dir), before);
    }

    #[test]
    fn unreadable_books_are_classified_and_left_unchanged() {
        let (_root, library) = library();
        let book = library.create("Book", "en").unwrap();
        let id = book.manifest.book.id;
        let dir = library.books.join(id.to_string());

        let mut mismatched = book.manifest.clone();
        mismatched.book.id = Uuid::new_v4();
        let mut duplicate = book.manifest.clone();
        duplicate.chapters.push(duplicate.chapters[0].clone());
        let mut control = book.manifest.clone();
        control.chapters[0].title = Some("a\u{7}b".into());
        for manifest in [mismatched, duplicate, control] {
            let source = toml::to_string_pretty(&manifest).unwrap();
            fs::write(dir.join("book.toml"), source).unwrap();
            let before = snapshot(&dir);
            assert!(matches!(library.load(id), Err(Error::InvalidBook)));
            assert_eq!(
                library.list().unwrap(),
                LibraryListing {
                    books: vec![],
                    damaged: vec![DamagedBook {
                        id,
                        reason: DamageReason::InvalidManifest
                    }],
                }
            );
            assert_eq!(snapshot(&dir), before);
        }
    }

    #[test]
    fn created_book_has_schema_version_2() {
        let (_root, library) = library();
        let book = library.create("Book", "en").unwrap();
        let dir = library.books.join(book.manifest.book.id.to_string());
        assert_eq!(book.manifest.schema_version, 2);
        let source = fs::read_to_string(dir.join("book.toml")).unwrap();
        assert!(source.starts_with("schema_version = 2\n"), "{source}");
    }

    /// Replaces the stored golden (version 1) assertion: such a book is now
    /// refused as unsupported and left byte for byte as it was (D-08, NFR-06).
    #[test]
    fn load_refuses_version_1_without_modifying_files() {
        let (_root, library) = library();
        let book = library.create("Book", "en").unwrap();
        let id = book.manifest.book.id;
        let dir = library.books.join(id.to_string());
        let path = dir.join("book.toml");
        let source = fs::read_to_string(&path).unwrap();
        fs::write(
            &path,
            source.replacen("schema_version = 2", "schema_version = 1", 1),
        )
        .unwrap();
        let before = snapshot(&dir);

        assert!(matches!(library.load(id), Err(Error::UnsupportedVersion)));
        assert_eq!(
            library.list().unwrap(),
            LibraryListing {
                books: vec![],
                damaged: vec![DamagedBook {
                    id,
                    reason: DamageReason::UnsupportedVersion
                }],
            }
        );
        assert_eq!(snapshot(&dir), before);
    }

    #[test]
    fn rejected_titles_create_nothing() {
        let (_root, library) = library();
        for title in ["", "   ", "a\u{7}b"] {
            let result = library.create(title, "en");
            assert!(matches!(result, Err(Error::InvalidTitle)), "{title:?}");
        }
        assert_eq!(fs::read_dir(&library.books).unwrap().count(), 0);
        assert_eq!(
            library.list().unwrap(),
            LibraryListing {
                books: vec![],
                damaged: vec![],
            }
        );
    }

    #[test]
    fn refused_saves_report_their_cause_and_write_nothing() {
        let (_root, library) = library();
        let mut book = library.create("Book", "en").unwrap();
        let id = book.manifest.book.id;
        let dir = library.books.join(id.to_string());
        let before = snapshot(&dir);
        for prose in ["a\r\nb", "a\0b"] {
            let result = library.save(&mut book, prose);
            assert!(matches!(result, Err(Error::UnsupportedText)), "{prose:?}");
        }
        assert_eq!(snapshot(&dir), before);

        let path = library
            .chapter_path(id, book.manifest.chapters[0].id)
            .unwrap();
        fs::remove_file(&path).unwrap();
        let error = library.save(&mut book, "local").unwrap_err();
        assert!(
            matches!(&error, Error::Io(source) if source.kind() == io::ErrorKind::NotFound),
            "{error:?}"
        );
        assert!(!path.exists());
    }

    #[test]
    fn root_that_is_not_a_directory_is_refused() {
        let root = tempfile::tempdir().unwrap();
        let file = root.path().join("file");
        fs::write(&file, "").unwrap();
        assert!(matches!(Library::open(&file), Err(Error::Io(_))));

        let target = root.path().join("target");
        fs::create_dir(&target).unwrap();
        let linked = root.path().join("linked");
        fs::create_dir(&linked).unwrap();
        std::os::unix::fs::symlink(&target, linked.join("books")).unwrap();
        assert!(matches!(Library::open(&linked), Err(Error::InvalidBook)));
    }

    #[test]
    fn version_2_book_loads_without_rewriting_any_byte() {
        let (_root, library) = library();
        let id = "6f1c2a9e-3b7d-4c51-9a0e-2d4f8b6c1e35";
        let first = "0b9d7e42-5a18-4f63-8c2b-71a4e3d905f8";
        let second = "c4e8a1f7-92d6-4b0a-bd35-6e1f70c2a984";
        let dir = library.books.join(id);
        fs::create_dir_all(dir.join("manuscript")).unwrap();
        let manifest = format!(
            "schema_version = 2\n\n[book]\nid = \"{id}\"\ntitle = \"Il ponte\"\n\
             language = \"it-IT\"\nformat = \"novel\"\nrestart_numbering_by_part = false\n\n\
             [[chapters]]\nid = \"{first}\"\nkind = \"chapter\"\n\
             file = \"manuscript/{first}.md\"\n\n\
             [[chapters]]\nid = \"{second}\"\nkind = \"chapter\"\ntitle = \"Il ritorno\"\n\
             file = \"manuscript/{second}.md\"\n"
        );
        fs::write(dir.join("book.toml"), manifest).unwrap();
        fs::write(dir.join(format!("manuscript/{first}.md")), "È l’alba\\. 🌱").unwrap();
        fs::write(dir.join(format!("manuscript/{second}.md")), "漢字\n\n«Sì»").unwrap();
        let before = snapshot(&dir);

        let book = library.load(Uuid::parse_str(id).unwrap()).unwrap();

        let second = Uuid::parse_str(second).unwrap();
        assert_eq!(book.chapter_prose(second).unwrap(), "漢字\n«Sì»");
        assert!(matches!(book.prose(), Err(Error::MultiChapterUnsupported)));
        assert!(matches!(
            book.chapter_prose(Uuid::new_v4()),
            Err(Error::InvalidLocation)
        ));
        assert_eq!(snapshot(&dir), before);
    }
}
