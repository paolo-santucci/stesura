//! Adding a book that another application wrote.
//!
//! The importer hands over the whole book; this module knows where each part goes
//! (docs/FILE-FORMAT.md). The book is written in a staging folder and appears under
//! its own name with one rename, so an interruption leaves no half of it.

use super::item_headers::{render_darling, render_note, render_section};
use super::manifest::SCHEMA_VERSION;
use super::progress::{imported_files, ImportedProgress};
use super::snapshots::{write_imported, ImportedSnapshot};
use super::{directory, durable_create, item_file, sync_directory};
use super::{Library, Manifest};
use crate::document::model::Body;
use crate::document::{Darling, Note, SectionNote};
use crate::markdown::serialise_body;
use crate::page_kind::ChapterKind;
use crate::{Error, Result};
use std::collections::BTreeSet;
use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};
use toml_edit::{value, DocumentMut};
use uuid::Uuid;

/// Where a library and a book keep what an importer could not translate.
pub(super) const IMPORTED: &str = "imported";

/// A section or a chapter that waits outside the manuscript.
#[derive(Clone, Debug)]
pub(crate) struct LooseCard {
    pub(crate) id: Uuid,
    /// The kind and title of a chapter; `None` for a section.
    pub(crate) chapter: Option<(ChapterKind, Option<String>)>,
    pub(crate) order: i64,
    pub(crate) body: Body,
}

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
            files.add(Path::new(&chapter.file), serialise_body(body).as_bytes())?;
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
            files.add_item("loose", card.id, &loose_header(card), &card.body)?;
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

    /// How many cards the folder `loose/` of book `id` has.
    ///
    /// # Errors
    /// [`Error::Io`] when the folder is there and cannot be listed.
    pub(crate) fn count_loose_cards(&self, id: Uuid) -> Result<usize> {
        match fs::read_dir(self.book_folder(id).join("loose")) {
            Ok(entries) => Ok(entries.collect::<io::Result<Vec<_>>>()?.len()),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(0),
            Err(error) => Err(error.into()),
        }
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

fn loose_header(card: &LooseCard) -> String {
    let mut document = DocumentMut::new();
    document["schema_version"] = value(i64::from(SCHEMA_VERSION));
    document["kind"] = value(if card.chapter.is_some() {
        "chapter"
    } else {
        "section"
    });
    document["order"] = value(card.order);
    if let Some((kind, title)) = &card.chapter {
        if *kind != ChapterKind::Chapter {
            document["page"] = value(kind.key());
        }
        if let Some(title) = title {
            document["title"] = value(title.as_str());
        }
    }
    document.to_string()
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
