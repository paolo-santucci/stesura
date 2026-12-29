//! Adding a book that another application wrote.
//!
//! The importer hands over the whole book; this module knows where each part goes
//! (docs/FILE-FORMAT.md). The book is written in a staging folder and appears under
//! its own name with one rename, so an interruption leaves no half of it.

use super::book_details::{author_name, book_title};
use super::chapter_files::files_of;
use super::item_headers::{render_darling, render_loose, render_note, render_section};
use super::progress::{imported_files, ImportedProgress};
use super::snapshots::{write_imported, ImportedSnapshot};
use super::{chapter_file, Book, BookFormat, Chapter, Library, Manifest, SCHEMA_VERSION};
use super::{directory, durable_create, item_file, sync_directory};
use crate::document::model::{Body, ChapterDocument};
use crate::document::{Darling, LooseCard, Note, SectionNote};
use crate::manuscript::Manuscript;
use crate::markdown::{parse_body, serialise_body};
use crate::page_kind::ChapterKind;
use crate::{Error, Result};
use std::collections::BTreeSet;
use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use uuid::Uuid;

/// Where a library and a book keep what an importer could not translate.
pub(super) const IMPORTED: &str = "imported";

/// A file kept as it was. The path is relative to the `imported/` folder.
#[derive(Clone, Debug)]
pub(crate) struct OriginalFile {
    pub(crate) path: PathBuf,
    pub(crate) bytes: Vec<u8>,
}

/// A whole book to add.
#[derive(Clone, Debug)]
pub(crate) struct ImportedBook {
    pub(crate) manifest: Manifest,
    /// One body for each chapter of the manifest, in its order.
    pub(crate) chapters: Vec<Body>,
    pub(crate) sections: Vec<SectionNote>,
    pub(crate) notes: Vec<Note>,
    pub(crate) darlings: Vec<Darling>,
    pub(crate) loose: Vec<LooseCard>,
    /// The oldest first.
    pub(crate) snapshots: Vec<ImportedSnapshot>,
    pub(crate) progress: ImportedProgress,
    pub(crate) originals: Vec<OriginalFile>,
}

impl Library {
    /// Whether the library has a folder for book `id`, readable or not.
    #[must_use]
    pub(crate) fn has_book(&self, id: Uuid) -> bool {
        fs::symlink_metadata(self.book_folder(id)).is_ok()
    }

    /// Creates a book with a copy of `pages`, complete or not at all, and returns its
    /// identifier. Their notes and other items are not taken. The book is on no shelf
    /// yet, as after [`Library::create`].
    ///
    /// Writes every file of the book: call it off the main thread.
    ///
    /// # Errors
    /// [`Error::InvalidTitle`] for a `title` or an `author` a book cannot have, and
    /// [`Error::Io`] when a write failed.
    pub fn create_with_pages(
        &self,
        pages: &Manuscript,
        title: &str,
        author: Option<&str>,
        language: &str,
    ) -> Result<Uuid> {
        self.create_of_pages(BookFormat::Novel, pages.chapters(), title, author, language)
    }

    /// Creates a screenplay with the text of `script`, complete or not at all, and returns
    /// its identifier (SCR-01). It is on no shelf yet, as after [`Library::create`].
    ///
    /// # Errors
    /// [`Error::ProtectedContent`] when `script` holds what a screenplay has no place for;
    /// otherwise as [`Library::create_with_pages`].
    pub fn create_screenplay(
        &self,
        script: &Body,
        title: &str,
        author: Option<&str>,
        language: &str,
    ) -> Result<Uuid> {
        let page = ChapterDocument::new(Uuid::new_v4(), None, parse_body(""));
        let page = page
            .of_kind(ChapterKind::Screenplay)
            .with_body(script.clone())?;
        self.create_of_pages(
            BookFormat::Screenplay,
            &[Arc::new(page)],
            title,
            author,
            language,
        )
    }

    fn create_of_pages(
        &self,
        format: BookFormat,
        pages: &[Arc<ChapterDocument>],
        title: &str,
        author: Option<&str>,
        language: &str,
    ) -> Result<Uuid> {
        // New identifiers for the pages too, so that the same pages can make two books.
        let entry = |page: &Arc<ChapterDocument>| {
            let id = Uuid::new_v4();
            Chapter {
                id,
                kind: page.kind(),
                title: page.title().map(str::to_owned),
                file: chapter_file(page.kind(), id),
            }
        };
        let id = Uuid::new_v4();
        self.add_imported_book(&ImportedBook {
            manifest: Manifest {
                schema_version: SCHEMA_VERSION,
                book: Book {
                    id,
                    title: book_title(title)?,
                    language: language.to_owned(),
                    format,
                    restart_numbering_by_part: false,
                    author: author_name(author)?,
                    cover_seed: None,
                    alignment: None,
                },
                chapters: pages.iter().map(entry).collect(),
            },
            chapters: pages.iter().map(|page| page.body().clone()).collect(),
            sections: Vec::new(),
            notes: Vec::new(),
            darlings: Vec::new(),
            loose: Vec::new(),
            snapshots: Vec::new(),
            originals: Vec::new(),
            progress: ImportedProgress::default(),
        })?;
        Ok(id)
    }

    /// Adds `book`, complete or not at all.
    ///
    /// # Errors
    ///
    /// - [`Error::InvalidBook`]: the parts do not make a valid book.
    /// - [`Error::Io`]: a write failed, or the library has a book with that
    ///   identifier (`AlreadyExists`). It is not touched.
    /// - [`Error::Serialization`]: a TOML text could not be written.
    pub(crate) fn add_imported_book(&self, book: &ImportedBook) -> Result<()> {
        directory(&self.books)?;
        book.manifest.validate()?;
        if book.chapters.len() != book.manifest.chapters.len() {
            return Err(Error::InvalidBook);
        }
        let id = book.manifest.book.id;
        if self.has_book(id) {
            return Err(io::Error::from(io::ErrorKind::AlreadyExists).into());
        }
        let stage = tempfile::tempdir_in(&self.books)?;
        let mut files = Files::new(stage.path());
        for (chapter, body) in book.manifest.chapters.iter().zip(&book.chapters) {
            let page = ChapterDocument::new(chapter.id, chapter.title.clone(), body.clone());
            for (file, text) in files_of(&page.of_kind(chapter.kind))? {
                files.add(&file.relative_path(), text.as_bytes())?;
            }
        }
        for section in &book.sections {
            let header = render_section(section, None);
            files.add_item("sections", section.id.uuid(), &header, &section.card)?;
        }
        for note in &book.notes {
            files.add_item(
                "notes",
                note.id.uuid(),
                &render_note(note, None),
                &note.body,
            )?;
        }
        for darling in &book.darlings {
            let header = render_darling(darling, None);
            files.add_item("darlings", darling.id.uuid(), &header, &darling.body)?;
        }
        for card in &book.loose {
            files.add_item("loose", card.id, &render_loose(card, None), &card.body)?;
        }
        for (path, text) in imported_files(&book.progress) {
            files.add(&path, text.as_bytes())?;
        }
        for original in &book.originals {
            files.add(&inside(IMPORTED, &original.path)?, &original.bytes)?;
        }
        let manifest = toml::to_string_pretty(&book.manifest).map_err(|_| Error::Serialization)?;
        files.add(Path::new("book.toml"), manifest.as_bytes())?;
        files.sync()?;
        write_imported(stage.path(), &book.snapshots)?;
        fs::rename(stage.path(), self.book_folder(id))?;
        sync_directory(&self.books)?;
        Ok(())
    }

    /// Keeps `files` in the folder `name` of the `imported/` folder of the library,
    /// all or none. `false` when that folder is there already: it is not touched.
    ///
    /// # Errors
    /// [`Error::Io`]; [`Error::InvalidBook`] when `imported/` is not a folder or a
    /// path leads out of it.
    pub(crate) fn keep_originals(&self, name: &str, files: &[OriginalFile]) -> Result<bool> {
        let folder = self.root.join(IMPORTED);
        let target = self.root.join(inside(IMPORTED, Path::new(name))?);
        if fs::symlink_metadata(&target).is_ok() {
            return Ok(false);
        }
        match fs::create_dir(&folder) {
            Ok(()) => sync_directory(&self.root)?,
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => directory(&folder)?,
            Err(error) => return Err(error.into()),
        }
        let stage = tempfile::tempdir_in(&folder)?;
        let mut writer = Files::new(stage.path());
        for file in files {
            writer.add(&inside("", &file.path)?, &file.bytes)?;
        }
        writer.sync()?;
        fs::rename(stage.path(), target)?;
        sync_directory(&folder)?;
        Ok(true)
    }
}

/// `path` below `folder`, when it stays there.
///
/// # Errors
/// [`Error::InvalidBook`] for an empty or absolute path or one with `..`.
fn inside(folder: &str, path: &Path) -> Result<PathBuf> {
    let is_name = |part: Component| matches!(part, Component::Normal(_));
    if path.as_os_str().is_empty() || !path.components().all(is_name) {
        return Err(Error::InvalidBook);
    }
    Ok(Path::new(folder).join(path))
}

/// The files of a staging folder, and the folders made for them.
struct Files<'a> {
    root: &'a Path,
    folders: BTreeSet<PathBuf>,
}

impl<'a> Files<'a> {
    fn new(root: &'a Path) -> Self {
        Self {
            root,
            folders: BTreeSet::from([root.to_path_buf()]),
        }
    }

    fn add(&mut self, path: &Path, bytes: &[u8]) -> Result<()> {
        let path = self.root.join(path);
        // Every folder between the file and the root, to be synced at the end.
        for folder in path.ancestors().skip(1) {
            if !self.folders.insert(folder.to_path_buf()) {
                break;
            }
            fs::create_dir_all(folder)?;
        }
        Ok(durable_create(&path, bytes)?)
    }

    fn add_item(&mut self, folder: &str, id: Uuid, header: &str, body: &Body) -> Result<()> {
        let text = item_file::join(header, &serialise_body(body));
        self.add(&Path::new(folder).join(format!("{id}.md")), text.as_bytes())
    }

    /// Makes the names of the files durable, the deepest folders first.
    fn sync(&self) -> io::Result<()> {
        self.folders
            .iter()
            .rev()
            .try_for_each(|f| sync_directory(f))
    }
}
