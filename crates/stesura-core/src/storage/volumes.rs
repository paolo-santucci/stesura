//! The shelves bound into one book, `volumes.toml` at the library root, and the pages
//! that belong to the volume, in `volumes/` (BND-01, BND-02, BND-04).
//!
//! Binding writes nothing in the books of the shelf: a volume is a line that names the
//! shelf, its choices, and a folder with its own pages, title and author. That folder has
//! the format of a book, so everything that opens, saves and recovers a book does the
//! same with it through [`Library::volume_pages`]; it is not in `books/`, so no shelf
//! shows it. Unbinding only turns the line off, and the pages wait for the next time.

use super::imported_book::ImportedBook;
use super::{directory, settings_file, sync_directory, Library};
use super::{Book, BookFormat, Chapter, ChapterKind, Manifest, SCHEMA_VERSION as BOOK_VERSION};
use crate::markdown::parse_chapter;
use crate::volume::{BooksPlace as Place, Numbering};
use crate::{Error, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use uuid::Uuid;

pub(super) const FILE_NAME: &str = "volumes.toml";
/// The folder of the pages of the volumes, one folder of the format of a book for each.
pub(super) const FOLDER: &str = "volumes";
const SCHEMA_VERSION: u32 = 1;

/// The pages a new volume starts with. An export leaves out those still empty.
const FIRST_PAGES: [ChapterKind; 2] = [ChapterKind::Copyright, ChapterKind::AboutTheAuthor];

/// A shelf bound into one book.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Volume {
    /// The identifier of its pages in [`Library::volume_pages`], and of what is exported.
    pub id: Uuid,
    pub shelf: Uuid,
    /// False once the author unbound the shelf: the pages wait.
    pub is_bound: bool,
    pub numbering: Numbering,
    /// Where the books stand among the pages.
    pub books: Place,
}

/// The accepted and written shape of the file. An unknown key is refused, so that
/// nothing a later version wrote is dropped.
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct VolumesFile {
    schema_version: u32,
    #[serde(default)]
    volumes: Vec<VolumeEntry>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct VolumeEntry {
    id: Uuid,
    shelf: Uuid,
    bound: bool,
    /// Each book is a Part.
    parts: bool,
    /// The chapters are numbered through the whole volume.
    continuous: bool,
    /// The page the books stand before, or `last`; missing for the usual place.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    books_before: Option<String>,
}

const LAST: &str = "last";

impl From<&Volume> for VolumeEntry {
    fn from(volume: &Volume) -> Self {
        Self {
            id: volume.id,
            shelf: volume.shelf,
            bound: volume.is_bound,
            parts: volume.numbering.parts,
            continuous: volume.numbering.continuous,
            books_before: match volume.books {
                Place::Usual => None,
                Place::Before(page) => Some(page.to_string()),
                Place::Last => Some(LAST.to_owned()),
            },
        }
    }
}

impl TryFrom<VolumeEntry> for Volume {
    type Error = Error;

    fn try_from(entry: VolumeEntry) -> Result<Self> {
        let books = match entry.books_before.as_deref() {
            None => Place::Usual,
            Some(LAST) => Place::Last,
            Some(page) => Place::Before(Uuid::parse_str(page).map_err(|_| Error::InvalidRegistry)?),
        };
        Ok(Self {
            id: entry.id,
            shelf: entry.shelf,
            is_bound: entry.bound,
            numbering: Numbering {
                parts: entry.parts,
                continuous: entry.continuous,
            },
            books,
        })
    }
}

/// What a new volume is called.
#[derive(Clone, Copy, Debug)]
pub struct VolumeName<'a> {
    pub title: &'a str,
    pub author: Option<&'a str>,
    /// The language of its pages, as a BCP 47 tag.
    pub language: &'a str,
}

impl Library {
    /// The volumes, bound or not, whose pages are on disk; at most one for a shelf. Takes
    /// no lock and creates nothing.
    ///
    /// # Errors
    ///
    /// - [`Error::InvalidRegistry`]: `volumes.toml` is not a regular file, or its content
    ///   is not a file of this version. It is not touched.
    /// - [`Error::Io`]: the read failed for another reason.
    pub fn volumes(&self) -> Result<Vec<Volume>> {
        let mut volumes = self.stored_volumes()?;
        let pages = self.volume_pages();
        volumes.retain(|volume| pages.has_book(volume.id));
        let mut shelves = std::collections::HashSet::new();
        volumes.retain(|volume| shelves.insert(volume.shelf));
        Ok(volumes)
    }

    fn stored_volumes(&self) -> Result<Vec<Volume>> {
        let Some(source) = settings_file::read(&self.root, FILE_NAME)? else {
            return Ok(Vec::new());
        };
        let file: VolumesFile = toml::from_str(&source).map_err(|_| Error::InvalidRegistry)?;
        if file.schema_version != SCHEMA_VERSION {
            return Err(Error::InvalidRegistry);
        }
        file.volumes.into_iter().map(Volume::try_from).collect()
    }

    fn change_volumes(&self, change: impl FnOnce(&mut Vec<Volume>) -> Result<()>) -> Result<()> {
        settings_file::replace(&self.root, FILE_NAME, || {
            let mut volumes = self.stored_volumes()?;
            change(&mut volumes)?;
            let file = VolumesFile {
                schema_version: SCHEMA_VERSION,
                volumes: volumes.iter().map(VolumeEntry::from).collect(),
            };
            let source = toml::to_string_pretty(&file).map_err(|_| Error::Serialization)?;
            Ok(Some(source))
        })
    }

    /// The pages of the volumes as a library of their own: each is a book there, under
    /// the identifier of its volume. The settings are those of this library.
    #[must_use]
    pub fn volume_pages(&self) -> Library {
        Library {
            root: self.root.clone(),
            books: self.root.join(FOLDER),
        }
    }

    /// Whether the library has the folder of the volumes.
    ///
    /// # Errors
    /// [`Error::InvalidBook`] when something else has its name.
    pub(super) fn has_volume_folder(&self) -> Result<bool> {
        let folder = self.root.join(FOLDER);
        match fs::symlink_metadata(&folder) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
            Err(error) => Err(error.into()),
            Ok(_) => directory(&folder).map(|()| true),
        }
    }

    pub(super) fn make_volume_folder(&self) -> Result<()> {
        if !self.has_volume_folder()? {
            fs::create_dir(self.root.join(FOLDER))?;
            sync_directory(&self.root)?;
        }
        Ok(())
    }

    /// Binds `shelf` into one book. A shelf that was bound before has its pages, its
    /// title and its choices again; a new volume is called `name`. No book is touched.
    ///
    /// # Errors
    /// Those of [`Library::volumes`] and [`Error::InvalidTitle`] for a `name` that a book
    /// cannot have. When writing fails half way, the pages of the new volume can be left
    /// in `volumes/` with nothing that names them.
    pub fn bind_shelf(&self, shelf: Uuid, name: VolumeName) -> Result<Volume> {
        let known = self.volumes()?;
        if let Some(volume) = known.into_iter().find(|volume| volume.shelf == shelf) {
            return self.change_volume(volume.id, |volume| volume.is_bound = true);
        }
        let volume = Volume {
            id: Uuid::new_v4(),
            shelf,
            is_bound: true,
            numbering: Numbering {
                parts: true,
                continuous: false,
            },
            books: Place::Usual,
        };
        let page = |kind| {
            let id = Uuid::new_v4();
            Chapter {
                id,
                kind,
                title: None,
                file: super::chapter_file(kind, id),
            }
        };
        let empty = parse_chapter(volume.id, None, "");
        self.make_volume_folder()?;
        self.volume_pages().add_imported_book(&ImportedBook {
            manifest: Manifest {
                schema_version: BOOK_VERSION,
                book: Book {
                    id: volume.id,
                    title: super::book_details::book_title(name.title)?,
                    language: name.language.to_owned(),
                    format: BookFormat::Novel,
                    restart_numbering_by_part: false,
                    author: super::book_details::author_name(name.author)?,
                    cover_seed: None,
                    alignment: None,
                },
                chapters: FIRST_PAGES.map(page).to_vec(),
            },
            chapters: FIRST_PAGES.map(|_| empty.body().clone()).to_vec(),
            sections: Vec::new(),
            notes: Vec::new(),
            darlings: Vec::new(),
            loose: Vec::new(),
            snapshots: Vec::new(),
            originals: Vec::new(),
            progress: super::ImportedProgress::default(),
        })?;
        self.change_volumes(|volumes| {
            // A line whose pages are gone, or one written meanwhile.
            volumes.retain(|other| other.shelf != shelf);
            volumes.push(volume);
            Ok(())
        })?;
        Ok(volume)
    }

    /// Lets `change` edit the choices of volume `id`, and returns it as it is on disk.
    /// Its identifier and its shelf stay.
    ///
    /// # Errors
    /// Those of [`Library::volumes`], and [`Error::InvalidLocation`] for a volume that is
    /// not there.
    pub fn change_volume(&self, id: Uuid, change: impl FnOnce(&mut Volume)) -> Result<Volume> {
        let mut changed = None;
        self.change_volumes(|volumes| {
            let volume = volumes.iter_mut().find(|volume| volume.id == id);
            let volume = volume.ok_or(Error::InvalidLocation)?;
            let mut next = *volume;
            change(&mut next);
            *volume = Volume {
                id: volume.id,
                shelf: volume.shelf,
                ..next
            };
            changed = Some(*volume);
            Ok(())
        })?;
        changed.ok_or(Error::InvalidLocation)
    }

    /// Lets go of the volume of `shelf`, which is about to be removed. Pages with words
    /// become a book of the library, whose identifier is returned; those of a volume
    /// nobody wrote in are left in `volumes/`.
    ///
    /// # Errors
    /// Those of [`Library::volumes`] and of [`Library::load`]. The volume is as it was
    /// then, or its pages are already a book.
    pub fn release_volume(&self, shelf: Uuid) -> Result<Option<Uuid>> {
        let known = self.volumes()?;
        let Some(volume) = known.into_iter().find(|volume| volume.shelf == shelf) else {
            return Ok(None);
        };
        let pages = self.volume_pages();
        let has_words = {
            let book = pages.load(volume.id)?;
            let mut chapters = book.document().chapters();
            let is_written = chapters.any(|page| page.body().offsets().len() > 0);
            is_written || !book.document().notes().is_empty()
        };
        if has_words {
            // The folder has the format of a book, so it only changes its place.
            let _lock = pages.lock_book(volume.id)?;
            fs::rename(pages.book_folder(volume.id), self.book_folder(volume.id))?;
            sync_directory(&self.books)?;
            sync_directory(&pages.books)?;
        }
        self.change_volumes(|volumes| {
            volumes.retain(|other| other.id != volume.id);
            Ok(())
        })?;
        Ok(has_words.then_some(volume.id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::tests::snapshot;

    const NAME: VolumeName = VolumeName {
        title: "La trilogia",
        author: Some("E. Marini"),
        language: "it-IT",
    };

    fn library() -> (tempfile::TempDir, Library, Uuid) {
        let root = tempfile::tempdir().unwrap();
        let library = Library::open(root.path()).unwrap();
        let mut book = library.create("Il ponte", "it-IT").unwrap();
        library.save(&mut book, "Elisa arrivò. 🌱").unwrap();
        let shelf = library.shelves().unwrap().all()[0].id;
        (root, library, shelf)
    }

    fn write_first_page(library: &Library, volume: Uuid) {
        let pages = library.volume_pages();
        let mut book = pages.load(volume).unwrap();
        let first = book.manifest.chapters[0].id;
        pages
            .save_chapter(&mut book, first, "© 2026 Elisa")
            .unwrap();
    }

    #[test]
    fn binding_and_unbinding_never_touch_the_books_and_keep_the_pages() {
        let (_root, library, shelf) = library();
        let before = snapshot(&library.books);

        let volume = library.bind_shelf(shelf, NAME).unwrap();
        write_first_page(&library, volume.id);
        let volume = library
            .change_volume(volume.id, |volume| {
                volume.numbering.continuous = true;
                volume.books = Place::Last;
                volume.shelf = Uuid::from_u128(7);
            })
            .unwrap();
        assert_eq!(volume.shelf, shelf);
        assert_eq!(library.volumes().unwrap(), [volume]);
        library
            .change_volume(volume.id, |volume| volume.is_bound = false)
            .unwrap();
        assert!(!library.volumes().unwrap()[0].is_bound);

        let again = library.bind_shelf(shelf, NAME).unwrap();

        assert_eq!(again, volume);
        let pages = library.volume_pages().load(volume.id).unwrap();
        let first = pages.manifest.chapters[0].id;
        assert_eq!(pages.chapter_prose(first).unwrap(), "© 2026 Elisa");
        assert_eq!(pages.manifest.book.author.as_deref(), Some("E. Marini"));
        assert_eq!(snapshot(&library.books), before);
        assert_eq!(library.list().unwrap().books.len(), 1);
    }

    #[test]
    fn every_place_of_the_books_is_read_back() {
        let (_root, library, shelf) = library();
        let volume = library.bind_shelf(shelf, NAME).unwrap();
        for place in [Place::Before(Uuid::from_u128(9)), Place::Last, Place::Usual] {
            library
                .change_volume(volume.id, |volume| volume.books = place)
                .unwrap();
            assert_eq!(library.volumes().unwrap()[0].books, place);
        }
    }

    #[test]
    fn the_written_pages_of_a_shelf_that_goes_become_a_book() {
        let (_root, library, shelf) = library();
        let volume = library.bind_shelf(shelf, NAME).unwrap();
        assert_eq!(library.release_volume(shelf).unwrap(), None);
        assert_eq!(library.list().unwrap().books.len(), 1);
        assert!(library.volume_pages().has_book(volume.id));

        let volume = library.bind_shelf(shelf, NAME).unwrap();
        write_first_page(&library, volume.id);
        assert_eq!(library.release_volume(shelf).unwrap(), Some(volume.id));

        let book = library.load(volume.id).unwrap();
        assert_eq!(book.manifest.book.title, "La trilogia");
        assert!(library.volumes().unwrap().is_empty());
        assert_eq!(library.release_volume(shelf).unwrap(), None);
    }

    #[test]
    fn another_folder_gets_the_volumes_and_the_pen_names_too() {
        let (_root, library, shelf) = library();
        let volume = library.bind_shelf(shelf, NAME).unwrap();
        library.add_pen_name("Livia Corsi").unwrap();
        let target = tempfile::tempdir().unwrap();
        let target = Library::open(target.path()).unwrap();

        target.copy_books_from(&library).unwrap();

        assert_eq!(target.volumes().unwrap(), [volume]);
        assert!(target.volume_pages().load(volume.id).is_ok());
        let shelves = target.shelves().unwrap();
        assert_eq!(target.pen_names(&shelves).unwrap().all().len(), 2);
    }

    #[test]
    fn a_file_that_cannot_be_trusted_is_refused_and_left_as_it_was() {
        for source in [
            "",
            "schema_version = 2\n",
            "schema_version = 1\nx = 1\n",
            "schema_version = 1\n[[volumes]]\nid = \"x\"\n",
        ] {
            let (root, library, shelf) = library();
            let path = root.path().join(FILE_NAME);
            fs::write(&path, source).unwrap();
            assert!(library.volumes().is_err(), "{source:?}");
            assert!(library.bind_shelf(shelf, NAME).is_err());
            assert_eq!(fs::read_to_string(&path).unwrap(), source);
        }
    }
}
