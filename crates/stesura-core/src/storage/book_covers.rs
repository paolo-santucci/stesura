//! The pictures an author chose or had painted for the cover of a book, in `assets/`
//! (COV-02, COV-03).
//!
//! `cover.toml` says which cover the book shows and names the picture files beside it.
//! A picture is kept with the bytes it came with, under a new name each time, so that
//! a replaced one can be put back; nothing here deletes a file. The generated cover is
//! not here: it grows from the manifest.
//!
//! The folder is not part of the text. Loading a book does not read it, so a painting
//! that ends while the book is open is no outside change, and a book without the
//! folder is whole.

use super::toml_doc::parse_versioned;
use super::{prepared_file, settings_file, sync_directory, Library, SCHEMA_VERSION};
use crate::cover::PictureKind;
use crate::{Error, Result};
use std::fs;
use std::io;
use std::path::PathBuf;
use toml_edit::{value, DocumentMut};
use uuid::Uuid;

const FOLDER: &str = "assets";
const FILE: &str = "cover.toml";
const SHOWN: &str = "shown";
const PICTURE: &str = "picture";
const PAINTED: &str = "painted";

/// The largest picture that is taken: far above any cover for a shop.
pub const MAX_PICTURE_BYTES: usize = 32 * 1024 * 1024;

/// One of the covers a book can have.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CoverChoice {
    /// The one that grows from the seed of the book, which every book has.
    #[default]
    Generated,
    /// The author's own picture, as it is.
    Picture,
    /// The one painted from the text, with title and author set on it.
    Painted,
}

impl CoverChoice {
    /// Every cover, in the order they are offered.
    pub const ALL: [Self; 3] = [Self::Generated, Self::Picture, Self::Painted];

    /// The name in the file and in the commands. It never changes.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Generated => "generated",
            Self::Picture => PICTURE,
            Self::Painted => PAINTED,
        }
    }

    /// The cover called `name`.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|choice| choice.name() == name)
    }
}

/// A picture file of a book: `<uuid>.png`, `.jpg` or `.webp` in `assets/`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct CoverFile {
    id: Uuid,
    kind: PictureKind,
}

impl CoverFile {
    fn name(&self) -> String {
        format!("{}.{}", self.id, self.kind.extension())
    }

    /// The file called `name`. Only a name as [`CoverFile::name`] writes it is one, so
    /// no name leads out of the folder.
    fn from_name(name: &str) -> Option<Self> {
        let (id, extension) = name.split_once('.')?;
        let file = Self {
            id: Uuid::try_parse(id).ok()?,
            kind: PictureKind::ALL
                .into_iter()
                .find(|kind| kind.extension() == extension)?,
        };
        (file.name() == name).then_some(file)
    }
}

/// The covers of a book, and the one it shows.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BookCovers {
    /// What the author asked to see. [`BookCovers::shown`] says what there is.
    pub choice: CoverChoice,
    /// The author's own picture.
    pub picture: Option<CoverFile>,
    /// The cover painted last.
    pub painted: Option<CoverFile>,
}

impl BookCovers {
    /// The file of `choice`; `None` when the book has no such cover, and for the
    /// generated one, which has no file.
    #[must_use]
    pub fn file(&self, choice: CoverChoice) -> Option<&CoverFile> {
        match choice {
            CoverChoice::Generated => None,
            CoverChoice::Picture => self.picture.as_ref(),
            CoverChoice::Painted => self.painted.as_ref(),
        }
    }

    /// The cover to show, with its file. The generated one stands in for a cover that
    /// is not there.
    #[must_use]
    pub fn shown(&self) -> Option<(CoverChoice, &CoverFile)> {
        Some((self.choice, self.file(self.choice)?))
    }

    /// The covers the book has, in the order they are offered.
    pub fn available(&self) -> impl Iterator<Item = CoverChoice> + '_ {
        let has = |choice: &CoverChoice| {
            *choice == CoverChoice::Generated || self.file(*choice).is_some()
        };
        CoverChoice::ALL.into_iter().filter(has)
    }

    /// The files of these covers that `after` no longer has.
    pub fn replaced_in<'a>(&'a self, after: &'a Self) -> impl Iterator<Item = &'a CoverFile> {
        let mine = [self.picture.as_ref(), self.painted.as_ref()];
        let kept = [after.picture.as_ref(), after.painted.as_ref()];
        mine.into_iter()
            .flatten()
            .filter(move |file| !kept.contains(&Some(*file)))
    }
}

impl Library {
    /// The covers of book `id`: the generated one alone without the file. Takes no lock
    /// and creates nothing.
    ///
    /// # Errors
    ///
    /// - [`Error::InvalidItem`]: the folder or the file is not what it should be. It is
    ///   not touched.
    /// - [`Error::UnsupportedVersion`]: a later version wrote the file.
    /// - [`Error::Io`]: the read failed for another reason.
    pub fn book_covers(&self, id: Uuid) -> Result<BookCovers> {
        match self.read_covers(id)? {
            Some(document) => covers_of(&document),
            None => Ok(BookCovers::default()),
        }
    }

    /// Runs `change` on the covers of book `id` as they are on disk, keeps the result
    /// and returns what was there before. Blocks while the book is being saved.
    ///
    /// # Errors
    ///
    /// Those of [`Library::book_covers`]: a file that cannot be trusted is not
    /// replaced. [`Error::Io`] when the book is not there or the write failed; the old
    /// file or the new one is on disk.
    pub fn change_book_covers(
        &self,
        id: Uuid,
        change: impl FnOnce(&mut BookCovers),
    ) -> Result<BookCovers> {
        let _lock = self.lock_book(id)?;
        self.write_covers(id, change)
    }

    /// Keeps `picture`, the bytes of a picture file, as the cover `choice` of book `id`,
    /// shows it and returns the covers from before. The file that it replaces stays.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidPicture`] for bytes that are no picture or too many, and for the
    /// generated cover, which has no picture; then as [`Library::change_book_covers`].
    pub fn add_book_cover(
        &self,
        id: Uuid,
        choice: CoverChoice,
        picture: &[u8],
    ) -> Result<BookCovers> {
        let kind = PictureKind::of(picture).ok_or(Error::InvalidPicture)?;
        if picture.len() > MAX_PICTURE_BYTES || choice == CoverChoice::Generated {
            return Err(Error::InvalidPicture);
        }
        let _lock = self.lock_book(id)?;
        // Before the picture is written: a damaged file refuses it.
        self.book_covers(id)?;
        let folder = self.make_assets_folder(id)?;
        let file = CoverFile {
            id: Uuid::new_v4(),
            kind,
        };
        prepared_file(&folder, picture)?
            .persist_noclobber(folder.join(file.name()))
            .map_err(|error| error.error)?;
        self.write_covers(id, |covers| {
            covers.choice = choice;
            match choice {
                CoverChoice::Painted => covers.painted = Some(file),
                CoverChoice::Picture | CoverChoice::Generated => covers.picture = Some(file),
            }
        })
    }

    /// Where `file` of book `id` is.
    #[must_use]
    pub fn cover_path(&self, id: Uuid, file: &CoverFile) -> PathBuf {
        self.book_folder(id).join(FOLDER).join(file.name())
    }

    /// The bytes of `file` of book `id`.
    ///
    /// # Errors
    ///
    /// - [`Error::InvalidPicture`]: it is not a picture any more, or too large.
    /// - [`Error::InvalidItem`]: it or its folder is a link or anything but a file.
    /// - [`Error::Io`]: it is not there, or the read failed.
    pub fn read_book_cover(&self, id: Uuid, file: &CoverFile) -> Result<Vec<u8>> {
        self.assets_folder(id)?;
        let path = self.cover_path(id, file);
        let entry = fs::symlink_metadata(&path)?;
        if !entry.file_type().is_file() {
            return Err(Error::InvalidItem);
        }
        if entry.len() > MAX_PICTURE_BYTES as u64 {
            return Err(Error::InvalidPicture);
        }
        let bytes = fs::read(&path)?;
        match PictureKind::of(&bytes) {
            Some(_) => Ok(bytes),
            None => Err(Error::InvalidPicture),
        }
    }

    /// The folder, or `None` when the book has none.
    fn assets_folder(&self, id: Uuid) -> Result<Option<PathBuf>> {
        let folder = self.book_folder(id).join(FOLDER);
        match fs::symlink_metadata(&folder) {
            Ok(entry) if entry.file_type().is_dir() => Ok(Some(folder)),
            Ok(_) => Err(Error::InvalidItem),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error.into()),
        }
    }

    fn make_assets_folder(&self, id: Uuid) -> Result<PathBuf> {
        if let Some(folder) = self.assets_folder(id)? {
            return Ok(folder);
        }
        let book = self.book_folder(id);
        let folder = book.join(FOLDER);
        fs::create_dir(&folder)?;
        sync_directory(&book)?;
        Ok(folder)
    }

    fn read_covers(&self, id: Uuid) -> Result<Option<DocumentMut>> {
        let Some(folder) = self.assets_folder(id)? else {
            return Ok(None);
        };
        let source = match settings_file::read(&folder, FILE) {
            Err(Error::InvalidRegistry) => return Err(Error::InvalidItem),
            source => source?,
        };
        source
            .map(|source| parse_versioned(&source, SCHEMA_VERSION, Error::InvalidItem))
            .transpose()
    }

    /// Replaces the file atomically and durably, with what it holds beside the covers
    /// left as it is. The caller holds the lock of the book.
    fn write_covers(&self, id: Uuid, change: impl FnOnce(&mut BookCovers)) -> Result<BookCovers> {
        let mut document = self.read_covers(id)?.unwrap_or_else(|| {
            let mut document = DocumentMut::new();
            document["schema_version"] = value(i64::from(SCHEMA_VERSION));
            document
        });
        let before = covers_of(&document)?;
        let mut after = before.clone();
        change(&mut after);
        if after == before {
            return Ok(before);
        }
        document[SHOWN] = value(after.choice.name());
        for (key, file) in [(PICTURE, &after.picture), (PAINTED, &after.painted)] {
            match file {
                Some(file) => document[key] = value(file.name()),
                None => drop(document.remove(key)),
            }
        }
        let folder = self.make_assets_folder(id)?;
        prepared_file(&folder, document.to_string().as_bytes())?
            .persist(folder.join(FILE))
            .map_err(|error| error.error)?;
        sync_directory(&folder)?;
        Ok(before)
    }
}

/// The covers that `document` names.
fn covers_of(document: &DocumentMut) -> Result<BookCovers> {
    let text = |key: &str| match document.get(key) {
        Some(item) => item.as_str().map(Some).ok_or(Error::InvalidItem),
        None => Ok(None),
    };
    let file = |key: &str| {
        text(key)?
            .map(|name| CoverFile::from_name(name).ok_or(Error::InvalidItem))
            .transpose()
    };
    let choice = text(SHOWN)?
        .map(|name| CoverChoice::from_name(name).ok_or(Error::InvalidItem))
        .transpose()?;
    Ok(BookCovers {
        choice: choice.unwrap_or_default(),
        picture: file(PICTURE)?,
        painted: file(PAINTED)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::CutDate;
    use crate::storage::{BackupOutcome, DeviceId};
    use std::os::unix::fs::symlink;

    const PNG: &[u8] = b"\x89PNG\r\n\x1a\nsynthetic";
    const JPEG: &[u8] = b"\xff\xd8\xff\xe0synthetic";

    fn book() -> (tempfile::TempDir, Library, Uuid) {
        let root = tempfile::tempdir().unwrap();
        let library = Library::open(root.path()).unwrap();
        let mut book = library.create("Il ponte", "it-IT").unwrap();
        library.save(&mut book, "Elisa arrivò. 🌱").unwrap();
        let id = book.manifest.book.id;
        (root, library, id)
    }

    fn file_of(library: &Library, id: Uuid) -> PathBuf {
        library.book_folder(id).join(FOLDER).join(FILE)
    }

    #[test]
    fn a_book_without_the_folder_shows_the_generated_cover() {
        let (_root, library, id) = book();
        let covers = library.book_covers(id).unwrap();
        assert_eq!(covers.shown(), None);
        let available: Vec<_> = covers.available().collect();
        assert_eq!(available, [CoverChoice::Generated]);
        library
            .change_book_covers(id, |covers| covers.choice = CoverChoice::Generated)
            .unwrap();
        assert!(!library.book_folder(id).join(FOLDER).exists());
    }

    #[test]
    fn a_picture_keeps_its_bytes_and_is_shown() {
        let (_root, library, id) = book();
        let before = library
            .add_book_cover(id, CoverChoice::Picture, PNG)
            .unwrap();
        assert_eq!(before, BookCovers::default());
        let covers = library.book_covers(id).unwrap();
        let (choice, file) = covers.shown().unwrap();
        assert_eq!(choice, CoverChoice::Picture);
        assert_eq!(library.read_book_cover(id, file).unwrap(), PNG);
        assert_eq!(
            fs::read_to_string(file_of(&library, id)).unwrap(),
            format!(
                "schema_version = 2\nshown = \"picture\"\npicture = \"{}\"\n",
                file.name()
            )
        );
    }

    #[test]
    fn the_covers_change_between_them_without_loss() {
        let (_root, library, id) = book();
        library
            .add_book_cover(id, CoverChoice::Picture, PNG)
            .unwrap();
        library
            .add_book_cover(id, CoverChoice::Painted, JPEG)
            .unwrap();
        for choice in CoverChoice::ALL {
            library
                .change_book_covers(id, |covers| covers.choice = choice)
                .unwrap();
            let covers = library.book_covers(id).unwrap();
            assert_eq!(covers.available().count(), 3);
            assert_eq!(covers.shown().map(|shown| shown.0), {
                (choice != CoverChoice::Generated).then_some(choice)
            });
        }
    }

    #[test]
    fn a_replaced_picture_stays_and_can_be_put_back() {
        let (_root, library, id) = book();
        library
            .add_book_cover(id, CoverChoice::Painted, PNG)
            .unwrap();
        let first = library
            .add_book_cover(id, CoverChoice::Painted, JPEG)
            .unwrap();
        let second = library.book_covers(id).unwrap();
        let replaced: Vec<_> = first.replaced_in(&second).collect();
        assert_eq!(replaced, [first.painted.as_ref().unwrap()]);
        let restored = first.clone();
        library
            .change_book_covers(id, |covers| *covers = restored)
            .unwrap();
        let shown = library.book_covers(id).unwrap();
        assert_eq!(shown, first);
        assert_eq!(
            library
                .read_book_cover(id, shown.shown().unwrap().1)
                .unwrap(),
            PNG
        );
    }

    #[test]
    fn what_is_no_picture_is_refused_and_nothing_is_written() {
        let (_root, library, id) = book();
        let too_large = [PNG, &vec![0; MAX_PICTURE_BYTES]].concat();
        for (choice, bytes) in [
            (CoverChoice::Picture, &b"<svg/>"[..]),
            (CoverChoice::Picture, &too_large),
            (CoverChoice::Generated, PNG),
        ] {
            let refused = library.add_book_cover(id, choice, bytes);
            assert!(matches!(refused, Err(Error::InvalidPicture)));
        }
        assert!(!library.book_folder(id).join(FOLDER).exists());
    }

    #[test]
    fn a_file_that_cannot_be_trusted_is_refused_and_kept() {
        let (_root, library, id) = book();
        library
            .add_book_cover(id, CoverChoice::Picture, PNG)
            .unwrap();
        let path = file_of(&library, id);
        for damaged in [
            "not toml",
            "schema_version = 2\nshown = \"stolen\"\n",
            "schema_version = 2\npicture = 7\n",
            "schema_version = 2\npicture = \"../../book.toml\"\n",
            "schema_version = 2\npicture = \"0B9F3A4E-6C1D-4A52-9D7E-3F8A1C2B4D5E.png\"\n",
            "schema_version = 2\npicture = \"0b9f3a4e-6c1d-4a52-9d7e-3f8a1c2b4d5e.exe\"\n",
        ] {
            fs::write(&path, damaged).unwrap();
            let read = library.book_covers(id);
            assert!(matches!(read, Err(Error::InvalidItem)), "{damaged}");
            let added = library.add_book_cover(id, CoverChoice::Painted, JPEG);
            assert!(matches!(added, Err(Error::InvalidItem)), "{damaged}");
            assert_eq!(fs::read_to_string(&path).unwrap(), damaged);
        }
        fs::write(&path, "schema_version = 99\n").unwrap();
        assert!(matches!(
            library.book_covers(id),
            Err(Error::UnsupportedVersion)
        ));
        // The refused paintings left no file behind: the picture and `cover.toml`.
        let folder = library.book_folder(id).join(FOLDER);
        assert_eq!(fs::read_dir(folder).unwrap().count(), 2);
    }

    #[test]
    fn links_are_not_followed() {
        let (_root, library, id) = book();
        let outside = tempfile::tempdir().unwrap();
        let folder = library.book_folder(id).join(FOLDER);
        symlink(outside.path(), &folder).unwrap();
        assert!(matches!(library.book_covers(id), Err(Error::InvalidItem)));
        let added = library.add_book_cover(id, CoverChoice::Picture, PNG);
        assert!(matches!(added, Err(Error::InvalidItem)));
        assert_eq!(fs::read_dir(outside.path()).unwrap().count(), 0);

        fs::remove_file(&folder).unwrap();
        library
            .add_book_cover(id, CoverChoice::Picture, PNG)
            .unwrap();
        let file = library.book_covers(id).unwrap().picture.unwrap();
        let path = library.cover_path(id, &file);
        fs::rename(&path, outside.path().join("other")).unwrap();
        symlink(outside.path().join("other"), &path).unwrap();
        let read = library.read_book_cover(id, &file);
        assert!(matches!(read, Err(Error::InvalidItem)));
    }

    #[test]
    fn what_a_later_version_adds_stays_in_the_file() {
        let (_root, library, id) = book();
        library
            .add_book_cover(id, CoverChoice::Picture, PNG)
            .unwrap();
        let path = file_of(&library, id);
        let text = fs::read_to_string(&path).unwrap() + "credit = \"Anna\"\n";
        fs::write(&path, text).unwrap();
        library
            .change_book_covers(id, |covers| covers.choice = CoverChoice::Generated)
            .unwrap();
        let kept = fs::read_to_string(&path).unwrap();
        assert!(kept.contains("shown = \"generated\""), "{kept}");
        assert!(kept.contains("credit = \"Anna\""), "{kept}");
    }

    #[test]
    fn the_text_of_the_book_does_not_notice_the_folder() {
        let (_root, library, id) = book();
        let opened = library.load(id).unwrap();
        let (check, stamp) = (opened.disk_check(&library), library.book_stamp(id).unwrap());
        library
            .add_book_cover(id, CoverChoice::Painted, JPEG)
            .unwrap();
        assert!(!check.finds_another_version());
        assert_eq!(library.book_stamp(id).unwrap(), stamp);
        assert_eq!(
            library.load(id).unwrap().load_report(),
            opened.load_report()
        );
    }

    #[test]
    fn copies_and_backups_have_the_covers() {
        let (_root, library, id) = book();
        library
            .add_book_cover(id, CoverChoice::Painted, JPEG)
            .unwrap();
        let covers = library.book_covers(id).unwrap();
        let root = tempfile::tempdir().unwrap();
        let copy = Library::open(root.path()).unwrap();
        copy.copy_books_from(&library).unwrap();
        assert_eq!(copy.book_covers(id).unwrap(), covers);
        let file = covers.painted.unwrap();
        assert_eq!(copy.read_book_cover(id, &file).unwrap(), JPEG);

        let day = CutDate::new(2026, 12, 28).unwrap();
        let device = DeviceId::parse("0000000a").unwrap();
        let outcome = library.back_up(None, device, day).unwrap();
        let BackupOutcome::Written { archive, .. } = outcome else {
            panic!("{outcome:?}");
        };
        let archive = zip::ZipArchive::new(fs::File::open(archive).unwrap()).unwrap();
        for name in [FILE.to_owned(), file.name()] {
            let path = format!("books/{id}/{FOLDER}/{name}");
            assert!(archive.index_for_name(&path).is_some(), "{path}");
        }
    }
}
