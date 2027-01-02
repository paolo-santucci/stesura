//! Local book storage. The UI never constructs a path from a title.
//! Ordered multi-chapter storage. Chapter identity is independent of order and title.

use crate::document::model::{ChapterDocument, SectionId};
use crate::document::BookDocument;
use crate::manuscript::Manuscript;
use crate::markdown::parse_chapter;
use crate::{Error, Result};
use baseline::Baseline;
use book_file::{BookDir, BookFile};
use journal::{build_append_intent, state_after};
use manifest::SCHEMA_VERSION;
use root::Root;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use uuid::Uuid;

#[cfg(test)]
mod acceptance;
mod backup;
mod baseline;
mod book_copy;
mod book_covers;
mod book_details;
mod book_duplicate;
mod book_file;
mod chapter_files;
mod device_file;
mod disk_check;
mod export_file;
#[cfg(feature = "fixture")]
mod fixture;
mod goals_file;
mod imported_book;
mod interface_file;
mod item_file;
mod item_headers;
mod items;
mod journal;
mod layout_file;
mod library_state;
mod listing;
mod load_report;
mod look_file;
mod manifest;
mod metadata_change;
mod page_file;
mod pen_names;
mod progress;
mod publishing_file;
mod rename_notice_file;
mod root;
mod screenplays;
mod settings_file;
mod settled_features;
mod shelf_zoom;
mod shelves_file;
mod snapshots;
#[cfg(feature = "read-aloud")]
mod speech_file;
mod spelling_file;
mod start_file;
mod structural_command;
mod toml_doc;
mod volumes;

pub use crate::page_kind::ChapterKind;
pub use backup::{BackupOutcome, DeviceId};
pub use book_copy::CopiedBooks;
pub use book_covers::{BookCovers, CoverChoice, CoverFile, MAX_PICTURE_BYTES};
pub use book_details::BookDetails;
pub use disk_check::{BaselineCheck, BookStamp};
pub use export_file::LastExport;
#[cfg(feature = "fixture")]
pub use fixture::stage_pending_text_save;
pub(crate) use imported_book::{ImportedBook, OriginalFile};
#[cfg(test)]
pub(crate) use journal::fault as journal_fault;
/// Arms the thread-local fault plan of the journal; the flush worker tests arm it on the worker thread.
#[cfg(test)]
pub(crate) use journal::fault::fail_at as arm_fault;
pub use journal::{
    ChapterDeletion, ChapterMerge, ChapterReplacement, ChapterRestoration, ChapterSplit,
    RecoveryOutcome, RetainedCopy,
};
pub use library_state::LibraryState;
pub use listing::{BookState, DamageReason, DamagedBook, LibraryListing, ListedBook};
pub use load_report::{
    DamagedItem, ItemDamage, ItemKind, LoadReport, ReportedDuplicate, SectionReassignment,
    TomlSource, UnknownKeys,
};
pub use look_file::DeviceSettings;
pub use manifest::{Book, BookFormat, Chapter, Manifest};
pub use metadata_change::ChapterMetadataChange;
pub use pen_names::{PenName, PenNames, SignedBooks};
pub(crate) use progress::ImportedProgress;
pub use publishing_file::{AuthorPages, BookPublishing, ManuscriptDetails, Publishing};
pub use screenplays::NewScreenplay;
pub use shelf_zoom::ShelfZoom;
pub use shelves_file::{Shelf, ShelfPlace, Shelves};
pub(crate) use snapshots::ImportedSnapshot;
pub use snapshots::{Snapshot, SnapshotId, SnapshotInfo, SnapshotKind, SnapshotList};
#[cfg(feature = "read-aloud")]
pub use speech_file::SpeechSettings;
pub use spelling_file::SpellingSettings;
pub use start_file::{FirstView, StartSettings};
pub use structural_command::StructuralCommand;
pub use volumes::{Volume, VolumeName};

/// A book as read from disk: its manifest, its parsed document and the exact
/// text of every file the document came from.
///
/// Every mutator refreshes `manifest`, `document` and `baseline` after its
/// write. The report is what the load found and does not change afterwards.
pub struct OpenedBook {
    pub manifest: Manifest,
    document: BookDocument,
    baseline: Baseline,
    report: LoadReport,
    reassignments: Vec<SectionReassignment>,
}

impl OpenedBook {
    /// The parsed book as loaded. Every file that could be read is present,
    /// including the content the plain-prose accessors refuse.
    #[must_use]
    pub fn document(&self) -> &BookDocument {
        &self.document
    }

    /// What the load found and kept: unknown TOML keys (counts only), item
    /// files that were found and not read, item folders that are not real
    /// directories, and section files no chapter marks. Empty for a clean book
    /// and for one created in this session. It describes the files as loaded and
    /// is not refreshed by later writes.
    #[must_use]
    pub fn load_report(&self) -> &LoadReport {
        &self.report
    }

    /// The section identifiers that the latest text or document save through
    /// this handle replaced by fresh ones (FR-12). Each entry names the chapter,
    /// the old and the new identifier and whether the section file was copied
    /// under the new one.
    ///
    /// Empty before any save and after a save that reassigned nothing: every
    /// save that writes a file replaces the list, and a save that writes nothing
    /// leaves it. A bare section that only received its first
    /// identifier is not a reassignment and is not listed. Structural writes
    /// (append, split, merge, delete, restore, metadata) assign no identity and
    /// leave the list as it was.
    #[must_use]
    pub fn section_reassignments(&self) -> &[SectionReassignment] {
        &self.reassignments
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

    /// The visible text of a chapter that is plain prose (AD-10), read from the
    /// document, which every mutator keeps up to date. A chapter is plain only
    /// when the document parser reads it as unmarked body paragraphs.
    ///
    /// # Errors
    ///
    /// - [`Error::InvalidLocation`]: no chapter has that id.
    /// - [`Error::ProtectedContent`]: the chapter holds a heading, list, table,
    ///   mark, placeholder, anchor, section break, unknown node or other content
    ///   that a plain string cannot carry back.
    pub fn chapter_prose(&self, id: Uuid) -> Result<String> {
        let chapter = self
            .document
            .chapters()
            .find(|chapter| chapter.id() == id)
            .ok_or(Error::InvalidLocation)?;
        if !chapter.body().is_plain_prose() {
            return Err(Error::ProtectedContent);
        }
        Ok(chapter.body().visible_text())
    }

    pub(crate) fn chapter_index(&self, id: Uuid) -> Result<usize> {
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

// Storage entry points (`lock_book`, `Library::load`) called on this thread.
// Thread-local on purpose: a test asserts zero calls on the recording thread
// while a worker thread counts its own calls separately.
#[cfg(test)]
thread_local! {
    static STORAGE_CALLS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Storage entry points called on the current thread since the last reset.
#[cfg(test)]
pub(crate) fn storage_calls_on_this_thread() -> usize {
    STORAGE_CALLS.with(std::cell::Cell::get)
}

/// Sets the current thread's storage call counter to zero.
#[cfg(test)]
pub(crate) fn reset_storage_calls() {
    STORAGE_CALLS.with(|calls| calls.set(0));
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
    root: Root,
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
            root: Root::new(root),
            books,
        })
    }

    /// Opens the library in `root` without creating anything, for a folder that
    /// was a library before: one that is missing now, because a disk is not
    /// mounted or an access was revoked, must not become an empty library.
    ///
    /// # Errors
    ///
    /// [`Error::Io`] when `root` or its `books` folder is missing or cannot be
    /// read, and [`Error::InvalidBook`] when one of them is not a directory.
    pub fn open_existing(root: &Path) -> Result<Self> {
        directory(root)?;
        let books = root.join("books");
        directory(&books)?;
        fs::read_dir(&books)?;
        Ok(Self {
            root: Root::new(root),
            books,
        })
    }

    /// The folder of the library.
    #[must_use]
    pub fn folder(&self) -> &Path {
        &self.root
    }

    /// The folder that holds everything of book `id`, for the system trash.
    #[must_use]
    pub fn book_folder(&self, id: Uuid) -> PathBuf {
        self.books.join(id.to_string())
    }

    /// The words of book `id`, counted as the open book counts them: only the
    /// pages of the story.
    ///
    /// # Errors
    /// Those of [`Library::load`].
    pub fn book_words(&self, id: Uuid) -> Result<usize> {
        let book = self.load(id)?;
        let pages = Manuscript::from_book(&book)?.outline();
        let story = pages.iter().filter(|page| page.role.kind.tells_story());
        Ok(story.map(|page| page.words).sum())
    }

    /// The same library with a place for its locks on this device, used only when
    /// the file system of the library has no locks (a folder given by the document
    /// portal). Every handle to one library on one device must name the same
    /// `directory`; it is created when it is first needed.
    #[must_use]
    pub fn with_local_locks(mut self, directory: PathBuf) -> Self {
        self.root.set_local_locks(directory);
        self
    }

    pub fn create(&self, title: &str, language: &str) -> Result<OpenedBook> {
        directory(&self.books)?;
        let title = book_details::book_title(title)?;
        let book_id = Uuid::new_v4();
        let chapter_id = Uuid::new_v4();
        let manifest = Manifest {
            schema_version: SCHEMA_VERSION,
            book: Book {
                id: book_id,
                title,
                language: language.into(),
                format: BookFormat::Novel,
                restart_numbering_by_part: false,
                author: None,
                cover_seed: None,
                alignment: None,
            },
            chapters: vec![Chapter {
                id: chapter_id,
                kind: ChapterKind::Chapter,
                title: None,
                file: chapter_file(ChapterKind::Chapter, chapter_id),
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
        let chapter_name = BookFile::Chapter(chapter_id).relative_path();
        baseline.record_folder(
            BookDir::Manuscript,
            BTreeSet::from([chapter_name.file_name().unwrap_or_default().to_owned()]),
        );
        for dir in [
            BookDir::Sections,
            BookDir::Notes,
            BookDir::Darlings,
            BookDir::Loose,
        ] {
            baseline.record_folder(dir, BTreeSet::new());
        }
        let document = BookDocument::new(
            vec![parse_chapter(chapter_id, None, "")],
            Vec::new(),
            Vec::new(),
            Vec::new(),
        )?;
        Ok(OpenedBook {
            manifest,
            document,
            baseline,
            report: LoadReport::default(),
            reassignments: Vec::new(),
        })
    }

    /// Reads a whole book once: the manifest, every chapter and every item file,
    /// parsed into a [`BookDocument`] (spec 4.3).
    ///
    /// Every file is read exactly once and its text is kept in the
    /// [`Baseline`], so the document and the baseline describe the same bytes.
    /// Chapter content never fails the load: whatever the parser does not model
    /// is held verbatim in an unknown node. Neither does an item file: one that
    /// cannot be read is entered in [`OpenedBook::load_report`] and left alone
    /// (MR-10). Nothing on disk is created or changed apart from the lock file.
    ///
    /// # Errors
    ///
    /// - [`Error::RecoveryRequired`]: an intent is pending.
    /// - [`Error::UnsupportedVersion`]: the manifest has another format version.
    /// - [`Error::InvalidBook`]: the manifest, a chapter file or the directory
    ///   layout is not usable.
    /// - [`Error::InvalidEncoding`]: the manifest or a chapter is not UTF-8.
    /// - [`Error::Io`]: an OS failure, including a missing chapter (`NotFound`).
    pub fn load(&self, id: Uuid) -> Result<OpenedBook> {
        #[cfg(test)]
        STORAGE_CALLS.with(|calls| calls.set(calls.get() + 1));
        let _lock = self.lock_book(id)?;
        self.require_no_pending(id)?;
        directory(&self.books)?;
        let book_dir = self.books.join(id.to_string());
        directory(&book_dir)?;
        let mut baseline = Baseline::default();
        let mut report = LoadReport::default();

        let manifest = read_manifest(&book_dir, id, &mut baseline, &mut report)?;
        let chapters = read_chapters(&book_dir, &manifest, &mut baseline, &mut report)?;
        let items = items::read(&book_dir, &mut baseline, &mut report)?;
        let mut document =
            BookDocument::assemble(chapters, items.notes, items.darlings, items.sections)?;
        document.set_loose(items.loose)?;
        let issues = document.section_issues();
        report.duplicate_sections = issues
            .duplicates
            .into_iter()
            .map(|duplicate| ReportedDuplicate {
                section: duplicate.id.uuid(),
                chapter: duplicate.chapter,
                boundary: duplicate.boundary,
            })
            .collect();
        report.orphan_sections = issues.orphans.into_iter().map(SectionId::uuid).collect();
        Ok(OpenedBook {
            manifest,
            document,
            baseline,
            report,
            reassignments: Vec::new(),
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
        (opened.manifest, opened.document) = next;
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
    /// Checks every recorded file and folder, note, Darling and section files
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

/// Reads `book.toml`, checks that it is the manifest of book `id`, records its
/// text and counts its unknown keys (FR-28).
fn read_manifest(
    book_dir: &Path,
    id: Uuid,
    baseline: &mut Baseline,
    report: &mut LoadReport,
) -> Result<Manifest> {
    let source = BookFile::Manifest
        .read_text(book_dir)?
        .ok_or(Error::InvalidBook)?;
    let manifest = Manifest::parse(&source)?;
    if manifest.book.id != id {
        return Err(Error::InvalidBook);
    }
    manifest.validate()?;
    let unknown = Manifest::unknown_key_count(&source)?;
    if unknown > 0 {
        report.unknown_keys.push(UnknownKeys {
            source: TomlSource::Manifest,
            count: unknown,
        });
    }
    baseline.record(BookFile::Manifest, Some(source));
    Ok(manifest)
}

/// Reads every chapter file the manifest lists, in manifest order, and records
/// its text and the name set of `manuscript/`. A chapter file is never damaged
/// by its content: the parser keeps what it does not model.
///
/// A name in `manuscript/` that starts with `<chapter-uuid>.sync-conflict-` is
/// taken for the copy a sync tool leaves when two devices changed the chapter;
/// the chapter is then entered in `report.chapters_with_sync_copy` (FR-13).
/// The pattern is a documented guess (OQ-32), not a format any tool promises.
/// The copy is not a chapter and is never read.
fn read_chapters(
    book_dir: &Path,
    manifest: &Manifest,
    baseline: &mut Baseline,
    report: &mut LoadReport,
) -> Result<Vec<ChapterDocument>> {
    let mut chapters = Vec::with_capacity(manifest.chapters.len());
    for chapter in &manifest.chapters {
        #[cfg(test)]
        CHAPTER_READS.with(|reads| reads.set(reads.get() + 1));
        chapters.push(chapter_files::read(book_dir, chapter, baseline)?);
    }
    let names = BookDir::Manuscript.read_names(book_dir)?;
    for chapter in &manifest.chapters {
        let copy_prefix = format!("{}.sync-conflict-", chapter.id);
        // Names are compared as bytes: a non-UTF-8 name cannot match a UUID prefix.
        let has_copy = names
            .iter()
            .any(|name| name.as_encoded_bytes().starts_with(copy_prefix.as_bytes()));
        if has_copy {
            report.chapters_with_sync_copy.push(chapter.id);
        }
    }
    baseline.record_folder(BookDir::Manuscript, names);
    Ok(chapters)
}

pub(crate) fn chapter_title(title: Option<&str>) -> Result<Option<String>> {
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

/// The file of a chapter as the manifest names it.
pub(crate) fn chapter_file(kind: ChapterKind, id: Uuid) -> String {
    let file = chapter_files::text_file(kind, id).relative_path();
    file.to_string_lossy().into_owned()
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

/// The staging helper exists only under the `fixture` feature: both its module
/// and its re-export sit directly under the feature gate (FR-65).
#[cfg(test)]
mod fixture_gate {
    #[test]
    fn the_staging_helper_is_declared_only_under_the_fixture_feature() {
        let source = include_str!("storage.rs");
        let gate = "#[cfg(feature = \"fixture\")]\n";
        assert!(source.contains(&format!("{gate}mod fixture;")));
        assert!(source.contains(&format!("{gate}pub use fixture::stage_pending_text_save;")));
    }
}
