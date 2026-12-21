//! Local book storage. The UI never constructs a path from a title.
//! Ordered multi-chapter storage. Chapter identity is independent of order and title.

use crate::document::model::{AnchorId, DarlingId, NoteId, PlaceholderId};
use crate::document::{BookDocument, Darling, DarlingOrigin, Note, NoteTarget, PlaceholderRecord};
use crate::markdown::{parse_body, parse_chapter};
use crate::{Error, Result};
use baseline::Baseline;
use book_file::BookFile;
use journal::{build_append_intent, state_after};
use manifest::SCHEMA_VERSION;
use serde::{Deserialize, Serialize};
use sidecar::{parse_annotations, parse_darlings_index, parse_notes_index, NoteTargetEntry};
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

/// A book as read from disk: its manifest, its parsed document and the exact
/// text of every file the document came from.
///
/// Every mutator refreshes `manifest`, `document` and `baseline` after its
/// write. `markdown` is a transitional mirror of the chapter files that the
/// remaining legacy journal paths still read; it is removed with them.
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
    ///   mark, placeholder, anchor, scene break, unknown node or other content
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
        let mut baseline = Baseline::default();
        baseline.record(BookFile::Manifest, Some(source));
        baseline.record(BookFile::Chapter(chapter_id), Some(String::new()));
        baseline.record(BookFile::Annotations, None);
        baseline.record(BookFile::NotesIndex, None);
        baseline.record(BookFile::DarlingsIndex, None);
        let document = BookDocument::new(
            vec![parse_chapter(chapter_id, None, "")],
            Vec::new(),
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

        let placeholders = read_placeholders(&book_dir, &mut baseline)?;
        let notes = read_notes(&book_dir, &mut baseline)?;
        let darlings = read_darlings(&book_dir, &mut baseline)?;
        let document = BookDocument::assemble(chapters, placeholders, notes, darlings)?;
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

    /// Compares the files recorded at load with the disk (FR-19, FR-20).
    ///
    /// Unlike the legacy `verify`, which compares `markdown` and the manifest
    /// and reports `Conflict`, this checks every recorded file, sidecars and
    /// note and Darling bodies included, and reports `ExternalChange`. The legacy
    /// mutators do not refresh the baseline, so only the document-based
    /// mutators (TASK-35 on) may rely on it after a write.
    ///
    /// # Errors
    ///
    /// [`Error::RecoveryRequired`] when an intent is pending,
    /// [`Error::ExternalChange`] for the first recorded file that differs, and
    /// [`Error::Io`] for an OS failure.
    pub(crate) fn verify_baseline(&self, opened: &OpenedBook) -> Result<()> {
        let id = opened.manifest.book.id;
        self.require_no_pending(id)?;
        let book_dir = self.books.join(id.to_string());
        directory(&book_dir)?;
        opened.baseline.verify(&book_dir)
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

/// Reads `annotations.toml` if it exists and records it, or its absence, in
/// `baseline`.
fn read_placeholders(book_dir: &Path, baseline: &mut Baseline) -> Result<Vec<PlaceholderRecord>> {
    let source = BookFile::Annotations.read_text(book_dir)?;
    let mut records = Vec::new();
    if let Some(text) = &source {
        for entry in parse_annotations(text)? {
            // A record the document refuses (CR or NUL in its text) cannot be
            // written back, so the sidecar is not trustworthy.
            let record = PlaceholderRecord::new(
                PlaceholderId::from_uuid(entry.id),
                entry.text,
                entry.resolved,
            )
            .map_err(|_| Error::InvalidSidecar)?;
            records.push(record);
        }
    }
    baseline.record(BookFile::Annotations, source);
    Ok(records)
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
            assert!(matches!(result, Err(Error::ExternalChange)));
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
            Err(Error::ExternalChange)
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

    /// Replaces the whole-book rejection: such a chapter now loads typed, its
    /// prose is protected and the legacy save refuses to flatten it.
    #[test]
    fn heading_chapter_loads_is_saved_unchanged_and_refuses_prose_writing() {
        let (_root, library) = library();
        let mut book = library.create("Book", "en").unwrap();
        let id = book.manifest.book.id;
        let chapter = book.manifest.chapters[0].id;
        let path = library.chapter_path(id, chapter).unwrap();
        let source = "# Titolo\n\n*existing formatting*";
        fs::write(&path, source).unwrap();
        book = library.load(id).unwrap();
        assert!(matches!(book.prose(), Err(Error::ProtectedContent)));
        let before = snapshot(path.parent().unwrap());

        // Saving the loaded document as it is writes nothing.
        let same = book.document().clone();
        library.save_document(&mut book, &same).unwrap();
        assert_eq!(snapshot(path.parent().unwrap()), before);

        for result in [
            library.save(&mut book, "flattened"),
            library.save_chapter(&mut book, chapter, source),
        ] {
            assert!(matches!(result, Err(Error::ProtectedContent)));
        }
        assert_eq!(snapshot(path.parent().unwrap()), before);
        assert_eq!(fs::read_to_string(path).unwrap(), source);
    }

    #[test]
    fn equal_prose_writes_nothing_and_changed_prose_writes_only_that_chapter() {
        let (_root, library) = library();
        let mut book = library.create("Book", "en").unwrap();
        let id = book.manifest.book.id;
        let chapter = book.manifest.chapters[0].id;
        let dir = library.books.join(id.to_string());
        library.save(&mut book, "uno\ndue").unwrap();
        let before = snapshot(&dir);

        library.save(&mut book, "uno\ndue").unwrap();
        assert_eq!(snapshot(&dir), before);

        library.save(&mut book, "uno\ntre").unwrap();
        let after = snapshot(&dir);
        let changed: Vec<_> = before
            .iter()
            .zip(&after)
            .filter(|(old, new)| old != new)
            .collect();
        assert_eq!(changed.len(), 1);
        assert!(changed[0].0 .0.ends_with(format!("{chapter}.md")));
        assert_eq!(library.load(id).unwrap().prose().unwrap(), "uno\ntre");
    }

    #[test]
    fn external_edit_then_title_change_is_an_external_change() {
        let (_root, library) = library();
        let mut book = library.create("Book", "en").unwrap();
        let id = book.manifest.book.id;
        let chapter = book.manifest.chapters[0].id;
        let path = library.chapter_path(id, chapter).unwrap();
        fs::write(&path, "outside").unwrap();
        let before = snapshot(&library.books.join(id.to_string()));

        let result = library.set_chapter_title(&mut book, chapter, Some("Nuovo"));

        assert!(matches!(result, Err(Error::ExternalChange)));
        assert_eq!(snapshot(&library.books.join(id.to_string())), before);
        assert_eq!(book.manifest.chapters[0].title, None);
    }

    #[test]
    fn append_and_metadata_changes_keep_the_handle_usable() {
        let (_root, library) = library();
        let mut book = library.create("Book", "en").unwrap();
        let first = book.manifest.chapters[0].id;
        let second = library
            .append_chapter(&mut book, Some(" Due "), "due\ntre")
            .unwrap();
        library
            .set_chapter_title(&mut book, first, Some("Uno"))
            .unwrap();
        library.move_chapter(&mut book, second, 0).unwrap();
        library.save_chapter(&mut book, first, "uno").unwrap();

        let saved = library.load(book.manifest.book.id).unwrap();
        assert_eq!(saved.manifest, book.manifest);
        assert_eq!(saved.manifest.chapters[0].id, second);
        assert_eq!(saved.manifest.chapters[0].title.as_deref(), Some("Due"));
        assert_eq!(saved.manifest.chapters[1].title.as_deref(), Some("Uno"));
        assert_eq!(saved.chapter_prose(second).unwrap(), "due\ntre");
        assert_eq!(saved.chapter_prose(first).unwrap(), "uno");
        assert_eq!(book.chapter_prose(second).unwrap(), "due\ntre");
        assert_eq!(book.document(), saved.document());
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
            Err(Error::ExternalChange)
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
            Err(Error::ExternalChange)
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
        for prose in ["a\r\nb", "a\0b", "a\u{FFFC}b"] {
            let result = library.save(&mut book, prose);
            assert!(matches!(result, Err(Error::UnsupportedText)), "{prose:?}");
        }
        assert_eq!(snapshot(&dir), before);

        let path = library
            .chapter_path(id, book.manifest.chapters[0].id)
            .unwrap();
        fs::remove_file(&path).unwrap();
        let error = library.save(&mut book, "local").unwrap_err();
        assert!(matches!(error, Error::ExternalChange), "{error:?}");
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

    fn book_dir(library: &Library, id: Uuid) -> PathBuf {
        library.books.join(id.to_string())
    }

    /// A book of `count` chapters: an empty first one, then chapters holding `"x"`.
    fn book_with(library: &Library, count: usize) -> OpenedBook {
        let mut book = library.create("Book", "en").unwrap();
        for _ in 1..count {
            library.append_chapter(&mut book, None, "x").unwrap();
        }
        book
    }

    fn put(dir: &Path, relative: &str, bytes: &[u8]) {
        let path = dir.join(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
    }

    /// Loads a book that must be refused, checks the files stayed byte for byte
    /// as they were, and returns the error.
    fn refused(library: &Library, id: Uuid) -> Error {
        let before = snapshot(&book_dir(library, id));
        let error = library.load(id).err().expect("load must fail");
        assert_eq!(snapshot(&book_dir(library, id)), before, "{error:?}");
        error
    }

    #[test]
    fn golden_sources_load_typed_and_serialise_back_unchanged() {
        for source in [
            "# Titolo",
            "- uno\n- due",
            "| a | b |\n|---|---|\n| 1 | 2 |",
            "[x](https://example.org)",
            "riga\r\nriga",
            "*enfasi*",
        ] {
            let (_root, library) = library();
            let book = library.create("Book", "en").unwrap();
            let id = book.manifest.book.id;
            let chapter = book.manifest.chapters[0].id;
            put(
                &book_dir(&library, id),
                &chapter_file(chapter),
                source.as_bytes(),
            );

            let loaded = library.load(id).unwrap();

            let typed = loaded.document().chapters().next().unwrap();
            assert_eq!(crate::markdown::serialise_chapter(typed), source);
            assert!(
                matches!(loaded.prose(), Err(Error::ProtectedContent)),
                "{source:?}"
            );
            assert!(matches!(
                loaded.chapter_prose(chapter),
                Err(Error::ProtectedContent)
            ));
        }
    }

    #[test]
    fn mixed_book_loads_with_only_the_structured_chapter_protected() {
        let (_root, library) = library();
        let book = book_with(&library, 3);
        let id = book.manifest.book.id;
        let ids: Vec<Uuid> = book.manifest.chapters.iter().map(|c| c.id).collect();
        let source = "# Titolo\n\n| a | b |\n|---|---|\n| 1 | 2 |";
        put(
            &book_dir(&library, id),
            &chapter_file(ids[1]),
            source.as_bytes(),
        );

        let loaded = library.load(id).unwrap();

        assert_eq!(loaded.document().chapters().count(), 3);
        assert_eq!(loaded.chapter_prose(ids[0]).unwrap(), "");
        assert!(matches!(
            loaded.chapter_prose(ids[1]),
            Err(Error::ProtectedContent)
        ));
        assert_eq!(loaded.chapter_prose(ids[2]).unwrap(), "x");
        let middle = loaded.document().chapters().nth(1).unwrap();
        assert_eq!(crate::markdown::serialise_chapter(middle), source);
    }

    #[test]
    fn non_utf8_files_are_invalid_encoding_and_change_nothing() {
        let notes_index = |note: Uuid| {
            format!(
                "schema_version = 2\n[[notes]]\nid = \"{note}\"\ntarget = {{ kind = \"book\" }}\n"
            )
        };
        for case in ["chapter", "note body", "sidecar"] {
            let (_root, library) = library();
            let book = library.create("Book", "en").unwrap();
            let id = book.manifest.book.id;
            let dir = book_dir(&library, id);
            let note = Uuid::new_v4();
            match case {
                "chapter" => put(
                    &dir,
                    &chapter_file(book.manifest.chapters[0].id),
                    &[0xff, 0xfe],
                ),
                "note body" => {
                    put(&dir, "notes/index.toml", notes_index(note).as_bytes());
                    put(&dir, &format!("notes/{note}.md"), &[0xc3, 0x28]);
                }
                _ => put(&dir, "annotations.toml", &[0xff]),
            }
            assert!(
                matches!(refused(&library, id), Error::InvalidEncoding),
                "{case}"
            );
        }
    }

    #[test]
    fn missing_chapter_and_missing_listed_body_are_not_found() {
        let (_root, library) = library();
        let book = book_with(&library, 2);
        let id = book.manifest.book.id;
        let dir = book_dir(&library, id);
        fs::remove_file(dir.join(chapter_file(book.manifest.chapters[1].id))).unwrap();
        let error = refused(&library, id);
        assert!(
            matches!(&error, Error::Io(source) if source.kind() == io::ErrorKind::NotFound),
            "{error:?}"
        );

        let (_other_root, other) = super::tests::library();
        let book = other.create("Book", "en").unwrap();
        let id = book.manifest.book.id;
        let darling = Uuid::new_v4();
        let index = format!("schema_version = 2\n[[darlings]]\nid = \"{darling}\"\n");
        put(
            &book_dir(&other, id),
            "darlings/index.toml",
            index.as_bytes(),
        );
        let error = refused(&other, id);
        assert!(
            matches!(&error, Error::Io(source) if source.kind() == io::ErrorKind::NotFound),
            "{error:?}"
        );
    }

    #[test]
    fn sidecar_of_another_version_is_unsupported_and_change_nothing() {
        for file in [
            "annotations.toml",
            "notes/index.toml",
            "darlings/index.toml",
        ] {
            let (_root, library) = library();
            let book = library.create("Book", "en").unwrap();
            let id = book.manifest.book.id;
            put(
                &book_dir(&library, id),
                file,
                b"schema_version = 3\nfuture = true\n",
            );
            assert!(
                matches!(refused(&library, id), Error::UnsupportedVersion),
                "{file}"
            );
        }
    }

    #[test]
    fn malformed_or_duplicate_sidecars_are_invalid_sidecar() {
        let twice = |table: &str, entry: &str| {
            format!("schema_version = 2\n[[{table}]]\n{entry}\n[[{table}]]\n{entry}\n")
        };
        let id = Uuid::new_v4();
        let cases = [
            ("annotations.toml", "not toml [".to_owned()),
            ("annotations.toml", String::new()),
            (
                "annotations.toml",
                twice(
                    "placeholders",
                    &format!("id = \"{id}\"\ntext = \"a\"\nresolved = false"),
                ),
            ),
            (
                "notes/index.toml",
                twice(
                    "notes",
                    &format!("id = \"{id}\"\ntarget = {{ kind = \"book\" }}"),
                ),
            ),
            (
                "darlings/index.toml",
                twice("darlings", &format!("id = \"{id}\"")),
            ),
        ];
        for (file, text) in cases {
            let (_root, library) = library();
            let book = library.create("Book", "en").unwrap();
            let book_id = book.manifest.book.id;
            put(&book_dir(&library, book_id), file, text.as_bytes());
            assert!(
                matches!(refused(&library, book_id), Error::InvalidSidecar),
                "{file}: {text}"
            );
        }
    }

    #[test]
    fn pending_intent_is_recovery_required_and_change_nothing() {
        let (_root, library) = library();
        let book = library.create("Book", "en").unwrap();
        let id = book.manifest.book.id;
        put(
            &book_dir(&library, id),
            ".pending-save.toml",
            b"version = 1\n",
        );
        assert!(matches!(refused(&library, id), Error::RecoveryRequired));
    }

    #[test]
    fn sidecars_and_listed_bodies_load_and_unlisted_bodies_are_ignored() {
        let (_root, library) = library();
        let book = library.create("Book", "en").unwrap();
        let id = book.manifest.book.id;
        let chapter = book.manifest.chapters[0].id;
        let dir = book_dir(&library, id);
        let (placeholder, note, darling, stray) = (
            Uuid::new_v4(),
            Uuid::new_v4(),
            Uuid::new_v4(),
            Uuid::new_v4(),
        );
        put(
            &dir,
            "annotations.toml",
            format!(
                "schema_version = 2\n[[placeholders]]\nid = \"{placeholder}\"\ntext = \"da fare\"\nresolved = true\n"
            )
            .as_bytes(),
        );
        put(
            &dir,
            "notes/index.toml",
            format!(
                "schema_version = 2\n[[notes]]\nid = \"{note}\"\ntarget = {{ kind = \"chapter\", id = \"{chapter}\" }}\n"
            )
            .as_bytes(),
        );
        put(&dir, &format!("notes/{note}.md"), b"# Nota");
        put(
            &dir,
            "darlings/index.toml",
            format!("schema_version = 2\n[[darlings]]\nid = \"{darling}\"\n").as_bytes(),
        );
        put(&dir, &format!("darlings/{darling}.md"), "È 🌱".as_bytes());
        put(&dir, &format!("notes/{stray}.md"), &[0xff]);
        let before = snapshot(&dir);

        let loaded = library.load(id).unwrap();

        let document = loaded.document();
        assert_eq!(document.placeholders().len(), 1);
        assert_eq!(document.placeholders()[0].text(), "da fare");
        assert!(document.placeholders()[0].resolved());
        assert_eq!(document.notes().len(), 1);
        assert_eq!(document.notes()[0].id.uuid(), note);
        assert_eq!(
            crate::markdown::serialise_body(&document.notes()[0].body),
            "# Nota"
        );
        assert_eq!(document.darlings().len(), 1);
        assert_eq!(document.darlings()[0].body.visible_text(), "È 🌱");
        assert_eq!(snapshot(&dir), before);
        library.verify_baseline(&loaded).unwrap();
    }

    #[test]
    fn baseline_reports_external_change_to_any_recorded_file() {
        let (_root, library) = library();
        let book = library.create("Book", "en").unwrap();
        let id = book.manifest.book.id;
        let dir = book_dir(&library, id);
        let loaded = library.load(id).unwrap();
        library.verify_baseline(&loaded).unwrap();

        // The sidecar was absent at load; creating it is a change.
        put(&dir, "annotations.toml", b"schema_version = 2\n");
        assert!(matches!(
            library.verify_baseline(&loaded),
            Err(Error::ExternalChange)
        ));
        fs::remove_file(dir.join("annotations.toml")).unwrap();
        library.verify_baseline(&loaded).unwrap();

        put(
            &dir,
            &chapter_file(loaded.manifest.chapters[0].id),
            b"outside",
        );
        assert!(matches!(
            library.verify_baseline(&loaded),
            Err(Error::ExternalChange)
        ));
        put(&dir, ".pending-save.toml", b"version = 1\n");
        assert!(matches!(
            library.verify_baseline(&loaded),
            Err(Error::RecoveryRequired)
        ));
    }

    #[test]
    fn load_reads_each_chapter_exactly_once() {
        let (_root, library) = library();
        let book = book_with(&library, 3);
        CHAPTER_READS.with(|reads| reads.set(0));

        library.load(book.manifest.book.id).unwrap();

        assert_eq!(CHAPTER_READS.with(std::cell::Cell::get), 3);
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
