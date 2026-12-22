//! Local book storage. The UI never constructs a path from a title.
//! Ordered multi-chapter storage. Chapter identity is independent of order and title.

use crate::document::model::{AnchorId, DarlingId, NoteId};
use crate::document::{BookDocument, Darling, DarlingOrigin, Note, NoteTarget};
use crate::markdown::{parse_body, parse_chapter};
use crate::{Error, Result};
use baseline::Baseline;
use book_file::BookFile;
use journal::{build_append_intent, state_after};
use manifest::SCHEMA_VERSION;
use serde::{Deserialize, Serialize};
use sidecar::{parse_darlings_index, parse_notes_index, NoteTargetEntry};
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use uuid::Uuid;

#[cfg(test)]
mod acceptance;
mod baseline;
mod book_file;
mod journal;
mod library_state;
mod listing;
mod manifest;
mod metadata_change;
mod sidecar;
mod structural_command;

pub use journal::{ChapterDeletion, ChapterMerge, ChapterSplit, RecoveryOutcome, RetainedCopy};
pub use library_state::LibraryState;
pub use listing::{BookState, DamageReason, DamagedBook, LibraryListing, ListedBook};
pub use manifest::{Book, BookFormat, Chapter, ChapterKind, Manifest};
pub use metadata_change::ChapterMetadataChange;
pub use structural_command::StructuralCommand;

/// A book as read from disk: its manifest, its parsed document and the exact
/// text of every file the document came from.
///
/// Every mutator refreshes `manifest`, `document` and `baseline` after its
/// write. `markdown` is a transitional mirror of the chapter files that the
/// legacy mutators still read; it is removed with them.
pub struct OpenedBook {
    pub manifest: Manifest,
    markdown: Vec<String>,
    document: BookDocument,
    baseline: Baseline,
}

impl OpenedBook {
    /// The parsed book as loaded. Every file that could be read is present,
    /// including the content the plain-prose accessors refuse.
    #[must_use]
    pub fn document(&self) -> &BookDocument {
        &self.document
    }

    /// Compatibility with the one-chapter UI. Never silently omit other chapters.
    ///
    /// # Errors
    ///
    /// [`Error::MultiChapterUnsupported`] unless the book has one chapter, then
    /// the errors of [`OpenedBook::chapter_prose`].
    pub fn prose(&self) -> Result<String> {
        if self.manifest.chapters.len() != 1 {
            return Err(Error::MultiChapterUnsupported);
        }
        self.chapter_prose(self.manifest.chapters[0].id)
    }

    /// The visible text of a chapter that is plain prose (AD-10).
    ///
    /// Reads the chapter's current `markdown` string, which every mutator keeps
    /// up to date (the deletion, restoration and reattachment paths do not
    /// refresh `document` yet), and parses it. A chapter is plain only when the
    /// document parser reads it as unmarked body paragraphs.
    ///
    /// # Errors
    ///
    /// - [`Error::InvalidLocation`]: no chapter has that id.
    /// - [`Error::ProtectedContent`]: the chapter holds a heading, list, table,
    ///   mark, placeholder, anchor, section break, unknown node or other content
    ///   that a plain string cannot carry back.
    pub fn chapter_prose(&self, id: Uuid) -> Result<String> {
        let body = parse_body(&self.markdown[self.chapter_index(id)?]);
        if !body.is_plain_prose() {
            return Err(Error::ProtectedContent);
        }
        Ok(body.visible_text())
    }

    fn chapter_index(&self, id: Uuid) -> Result<usize> {
        self.manifest
            .chapters
            .iter()
            .position(|chapter| chapter.id == id)
            .ok_or(Error::InvalidLocation)
    }
}

// Chapter files read by `Library::load` on this thread, for the read-once test.
#[cfg(test)]
thread_local! {
    static CHAPTER_READS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Handle to the books below one root directory.
///
/// A clone is an independent handle to the same directory. It holds no lock
/// and no cached disk state: each operation takes the per-book lock it needs
/// and verifies the caller's `OpenedBook` against disk, so a write made
/// through one handle surfaces as a conflict through any other.
#[derive(Clone)]
pub struct Library {
    /// The directory given to [`Library::open`]; library-level files live here.
    root: PathBuf,
    books: PathBuf,
}

impl Library {
    pub fn open(root: &Path) -> Result<Self> {
        fs::create_dir_all(root)?;
        directory(root)?;
        let books = root.join("books");
        fs::create_dir_all(&books)?;
        directory(&books)?;
        Ok(Self {
            root: root.to_path_buf(),
            books,
        })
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
        let mut baseline = Baseline::default();
        baseline.record(BookFile::Manifest, Some(source));
        baseline.record(BookFile::Chapter(chapter_id), Some(String::new()));
        baseline.record(BookFile::NotesIndex, None);
        baseline.record(BookFile::DarlingsIndex, None);
        let document = BookDocument::new(
            vec![parse_chapter(chapter_id, None, "")],
            Vec::new(),
            Vec::new(),
        )?;
        Ok(OpenedBook {
            manifest,
            markdown: vec![String::new()],
            document,
            baseline,
        })
    }

    /// Reads a whole book once: the manifest, every chapter, the sidecars and
    /// the bodies they list, parsed into a [`BookDocument`] (spec 4.3).
    ///
    /// Every file is read exactly once and its text is kept in the
    /// [`Baseline`], so the document and the baseline describe the same bytes.
    /// Chapter content never fails the load: whatever the parser does not model
    /// is held verbatim in an unknown node. Nothing on disk is created or
    /// changed apart from the lock file.
    ///
    /// # Errors
    ///
    /// - [`Error::RecoveryRequired`]: an intent is pending.
    /// - [`Error::UnsupportedVersion`]: the manifest or a sidecar has another
    ///   format version.
    /// - [`Error::InvalidBook`]: the manifest, a chapter file or the directory
    ///   layout is not usable.
    /// - [`Error::InvalidSidecar`]: a sidecar is malformed, repeats an id or is
    ///   not a regular file.
    /// - [`Error::InvalidEncoding`]: a file is not UTF-8.
    /// - [`Error::Io`]: an OS failure, including a missing chapter or a missing
    ///   body that an index lists (`NotFound`).
    pub fn load(&self, id: Uuid) -> Result<OpenedBook> {
        let _lock = self.lock_book(id)?;
        self.require_no_pending(id)?;
        directory(&self.books)?;
        let book_dir = self.books.join(id.to_string());
        directory(&book_dir)?;
        let mut baseline = Baseline::default();

        let manifest_source = BookFile::Manifest
            .read_text(&book_dir)?
            .ok_or(Error::InvalidBook)?;
        let manifest = Manifest::parse(&manifest_source)?;
        if manifest.book.id != id {
            return Err(Error::InvalidBook);
        }
        manifest.validate()?;
        baseline.record(BookFile::Manifest, Some(manifest_source));

        let mut markdown = Vec::with_capacity(manifest.chapters.len());
        let mut chapters = Vec::with_capacity(manifest.chapters.len());
        for chapter in &manifest.chapters {
            let file = BookFile::Chapter(chapter.id);
            #[cfg(test)]
            CHAPTER_READS.with(|reads| reads.set(reads.get() + 1));
            let source = file.read_text(&book_dir)?.ok_or(Error::InvalidBook)?;
            chapters.push(parse_chapter(chapter.id, chapter.title.clone(), &source));
            // The legacy mutators compare against this copy until TASK-35.
            markdown.push(source.clone());
            baseline.record(file, Some(source));
        }

        let notes = read_notes(&book_dir, &mut baseline)?;
        let darlings = read_darlings(&book_dir, &mut baseline)?;
        let document = BookDocument::assemble(chapters, notes, darlings)?;
        Ok(OpenedBook {
            manifest,
            markdown,
            document,
            baseline,
        })
    }

    /// The old single-chapter editor is fail-closed for multi-chapter books.
    pub fn save(&self, opened: &mut OpenedBook, prose: &str) -> Result<()> {
        if opened.manifest.chapters.len() != 1 {
            return Err(Error::MultiChapterUnsupported);
        }
        let id = opened.manifest.chapters[0].id;
        self.save_chapter(opened, id, prose)
    }

    /// Replaces the text of one plain-prose chapter and writes only that file.
    ///
    /// The prose replaces the whole visible text of the chapter in a copy of
    /// the loaded document; an `\n` starts a new paragraph. The change goes
    /// through [`Library::save_document`], so a file whose new bytes equal the
    /// ones read at load is not written (FR-09) and `opened` is refreshed only
    /// after the record is cleared.
    ///
    /// # Errors
    ///
    /// - [`Error::InvalidLocation`]: no chapter has that id.
    /// - [`Error::ProtectedContent`]: the chapter is not plain prose; nothing
    ///   is written.
    /// - [`Error::UnsupportedText`]: `prose` holds `\r`, NUL or U+FFFC.
    /// - Those of [`Library::save_document`], among them
    ///   [`Error::ExternalChange`] and [`Error::RecoveryRequired`].
    pub fn save_chapter(&self, opened: &mut OpenedBook, id: Uuid, prose: &str) -> Result<()> {
        let mut next = opened.document.clone();
        let chapter = next.chapter_mut(id).ok_or(Error::InvalidLocation)?;
        if !chapter.body().is_plain_prose() {
            return Err(Error::ProtectedContent);
        }
        if chapter.body().visible_text() == prose {
            return Ok(());
        }
        let end = chapter.body().offsets().len();
        chapter.replace(0..end, prose)?;
        self.save_document(opened, &next)
    }

    /// Appends a chapter holding `prose` after the last one, through the
    /// recoverable journal, without rewriting any existing chapter. Returns the
    /// new chapter's id.
    ///
    /// # Errors
    ///
    /// - [`Error::InvalidTitle`]: the title holds a control character.
    /// - [`Error::UnsupportedText`]: `prose` holds `\r`, NUL or U+FFFC.
    /// - [`Error::DuplicateIdentifier`], [`Error::InvalidBook`],
    ///   [`Error::Serialization`]: the book cannot take the chapter.
    /// - [`Error::ExternalChange`], [`Error::RecoveryRequired`],
    ///   [`Error::CorruptJournal`] and I/O errors from the journal.
    pub fn append_chapter(
        &self,
        opened: &mut OpenedBook,
        title: Option<&str>,
        prose: &str,
    ) -> Result<Uuid> {
        let mut chapter = parse_chapter(Uuid::new_v4(), chapter_title(title)?, "");
        chapter.replace(0..0, prose)?;
        let intent = build_append_intent(opened, &chapter)?;
        let next = state_after(opened, &intent)?;
        self.apply_intent(opened.manifest.book.id, &mut opened.baseline, &intent)?;
        (opened.manifest, opened.markdown, opened.document) = next;
        Ok(chapter.id())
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

    /// Compares the files recorded at load with the disk (FR-19, FR-20).
    ///
    /// Checks every recorded file, sidecars and note and Darling bodies
    /// included, and reports `ExternalChange`. Production mutators verify the
    /// baseline inside `apply_intent`; this entry point serves the tests.
    ///
    /// # Errors
    ///
    /// [`Error::RecoveryRequired`] when an intent is pending,
    /// [`Error::ExternalChange`] for the first recorded file that differs, and
    /// [`Error::Io`] for an OS failure.
    #[cfg(test)]
    pub(crate) fn verify_baseline(&self, opened: &OpenedBook) -> Result<()> {
        let id = opened.manifest.book.id;
        self.require_no_pending(id)?;
        let book_dir = self.books.join(id.to_string());
        directory(&book_dir)?;
        opened.baseline.verify(&book_dir)
    }

    #[cfg(test)]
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

    #[cfg(test)]
    fn chapter_path(&self, book_id: Uuid, chapter_id: Uuid) -> Result<PathBuf> {
        let book = self.books.join(book_id.to_string());
        directory(&book)?;
        let dir = book.join("manuscript");
        directory(&dir)?;
        Ok(dir.join(format!("{chapter_id}.md")))
    }
}

/// Reads `notes/index.toml` and the body of every note it lists. Each file read,
/// and the absence of the index, is recorded in `baseline`. A body no entry
/// lists is never opened.
fn read_notes(book_dir: &Path, baseline: &mut Baseline) -> Result<Vec<Note>> {
    let index = BookFile::NotesIndex.read_text(book_dir)?;
    let mut notes = Vec::new();
    if let Some(text) = &index {
        for entry in parse_notes_index(text)? {
            let file = BookFile::Note(entry.id);
            let source = file.read_text(book_dir)?.ok_or(Error::InvalidBook)?;
            let target = match entry.target {
                NoteTargetEntry::Book {} => NoteTarget::Book,
                NoteTargetEntry::Chapter { id } => NoteTarget::Chapter(id),
                NoteTargetEntry::Anchor { id } => NoteTarget::Anchor(AnchorId::from_uuid(id)),
            };
            notes.push(Note {
                id: NoteId::from_uuid(entry.id),
                target,
                body: parse_body(&source),
            });
            baseline.record(file, Some(source));
        }
    }
    baseline.record(BookFile::NotesIndex, index);
    Ok(notes)
}

/// Reads `darlings/index.toml` and the body of every Darling it lists, like
/// [`read_notes`].
fn read_darlings(book_dir: &Path, baseline: &mut Baseline) -> Result<Vec<Darling>> {
    let index = BookFile::DarlingsIndex.read_text(book_dir)?;
    let mut darlings = Vec::new();
    if let Some(text) = &index {
        for entry in parse_darlings_index(text)? {
            let file = BookFile::Darling(entry.id);
            let source = file.read_text(book_dir)?.ok_or(Error::InvalidBook)?;
            darlings.push(Darling {
                id: DarlingId::from_uuid(entry.id),
                origin: entry.origin.map(|origin| DarlingOrigin {
                    chapter: origin.chapter,
                    anchor: origin.anchor.map(AnchorId::from_uuid),
                }),
                body: parse_body(&source),
            });
            baseline.record(file, Some(source));
        }
    }
    baseline.record(BookFile::DarlingsIndex, index);
    Ok(darlings)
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

#[cfg(test)]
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
#[cfg(test)]
mod tests;
