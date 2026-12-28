//! What a book keeps of its writing, in `progress/` (GOA-01, GOA-02).
//!
//! `goal.toml` has the word goal of the book. Every device writes the words of its
//! writing days in a file of its own, `<device>.toml`, and a day is the sum of them:
//! two computers that share the library never write the same file, so a sync tool has
//! nothing to choose between.
//!
//! The folder is not part of the text. Loading a book does not read it, a change in it
//! is not an outside change, and a book without it is whole.

use super::goals_file::{goal_of, set_goal};
use super::toml_doc::parse_versioned;
use super::{prepared_file, settings_file, sync_directory, DeviceId, Library, SCHEMA_VERSION};
use crate::calendar::{day_text, parse_day};
use crate::document::CutDate;
use crate::{Error, Result};
use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use toml_edit::{value, DocumentMut, Item, Table};
use uuid::Uuid;

pub(super) const FOLDER: &str = "progress";
pub(super) const GOAL_FILE: &str = "goal.toml";
const GOAL: &str = "words";
const DAYS: &str = "days";

/// The device whose file has the days an import from NEO brought ("neo" in ASCII).
///
/// Not the device that imports: two that import the same book into a library they share
/// write the same file, and the days are not counted twice.
const NEO: DeviceId = DeviceId::imported(0x6e65_6f00);

/// What another application kept of the writing of a book.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct ImportedProgress {
    pub(crate) goal: Option<u32>,
    /// The words of each day, each day once.
    pub(crate) days: Vec<(CutDate, i64)>,
}

/// The files of `progress` for a book that is being added, by their path in it. None
/// when it has nothing.
pub(super) fn imported_files(progress: &ImportedProgress) -> Vec<(PathBuf, String)> {
    let mut files = Vec::new();
    if progress.goal.is_some() {
        let mut document = new_document();
        set_goal(&mut document, GOAL, progress.goal);
        files.push((Path::new(FOLDER).join(GOAL_FILE), document.to_string()));
    }
    if !progress.days.is_empty() {
        let mut document = new_document();
        let mut table = Table::new();
        for (day, words) in &progress.days {
            table.insert(&day_text(*day), value(*words));
        }
        document[DAYS] = Item::Table(table);
        let name = format!("{NEO}.toml");
        files.push((Path::new(FOLDER).join(name), document.to_string()));
    }
    files
}

impl Library {
    /// The words book `id` should have, if the author set a goal. Takes no lock and
    /// creates nothing.
    ///
    /// # Errors
    ///
    /// - [`Error::InvalidItem`]: the folder or the file is not what it should be. It is
    ///   not touched.
    /// - [`Error::UnsupportedVersion`]: a later version wrote the file.
    /// - [`Error::Io`]: the read failed for another reason.
    pub fn book_goal(&self, id: Uuid) -> Result<Option<u32>> {
        let Some(folder) = self.progress_folder(id)? else {
            return Ok(None);
        };
        match read(&folder, GOAL_FILE)? {
            Some(document) => goal_of(&document, GOAL).ok_or(Error::InvalidItem),
            None => Ok(None),
        }
    }

    /// Sets the word goal of book `id`; `None` and zero take it away. Blocks while the
    /// book is being saved.
    ///
    /// # Errors
    ///
    /// Those of [`Library::book_goal`]: a file that cannot be trusted is not replaced.
    /// [`Error::Io`] when the book is not there or the write failed; the old file or
    /// the new one is on disk.
    pub fn set_book_goal(&self, id: Uuid, words: Option<u32>) -> Result<()> {
        if words.unwrap_or(0) == 0 && self.book_goal(id)?.is_none() {
            return Ok(());
        }
        self.change_progress(id, GOAL_FILE, |document| {
            set_goal(document, GOAL, words);
            Ok(())
        })
    }

    /// The words written on each day in book `id`, on every device: those written less
    /// those cut, so a day can be below zero. Takes no lock and creates nothing.
    ///
    /// Files with another name, such as the copies of a sync tool, are not read.
    ///
    /// # Errors
    /// As [`Library::book_goal`], for the file of any device.
    pub fn day_words(&self, id: Uuid) -> Result<BTreeMap<CutDate, i64>> {
        let mut total = BTreeMap::new();
        let Some(folder) = self.progress_folder(id)? else {
            return Ok(total);
        };
        for entry in fs::read_dir(&folder)? {
            let name = entry?.file_name();
            let Some(name) = name.to_str().filter(|name| is_device_file(name)) else {
                continue;
            };
            let Some(document) = read(&folder, name)? else {
                continue;
            };
            for (day, words) in days_of(&document)? {
                let sum: &mut i64 = total.entry(day).or_default();
                *sum = sum.saturating_add(words);
            }
        }
        Ok(total)
    }

    /// Adds `days` to the words `device` wrote in book `id`. Blocks while the book is
    /// being saved.
    ///
    /// # Errors
    /// As [`Library::set_book_goal`], for the file of the device.
    pub fn add_day_words(&self, id: Uuid, device: DeviceId, days: &[(CutDate, i64)]) -> Result<()> {
        if days.is_empty() {
            return Ok(());
        }
        self.change_progress(id, &format!("{device}.toml"), |document| {
            let mut known = days_of(document)?;
            for (day, words) in days {
                let sum = known.entry(*day).or_default();
                *sum = sum.saturating_add(*words);
            }
            let table = document
                .entry(DAYS)
                .or_insert(Item::Table(Table::new()))
                .as_table_like_mut()
                .ok_or(Error::InvalidItem)?;
            for (day, _) in days {
                table.insert(&day_text(*day), value(known[day]));
            }
            Ok(())
        })
    }

    /// The folder, or `None` when the book has none.
    fn progress_folder(&self, id: Uuid) -> Result<Option<PathBuf>> {
        let folder = self.book_folder(id).join(FOLDER);
        match fs::symlink_metadata(&folder) {
            Ok(entry) if entry.file_type().is_dir() => Ok(Some(folder)),
            Ok(_) => Err(Error::InvalidItem),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error.into()),
        }
    }

    /// Runs `change` on the file `name` as it is on disk, or on an empty one, and
    /// replaces it atomically and durably, with the lock of the book held throughout.
    fn change_progress(
        &self,
        id: Uuid,
        name: &str,
        change: impl FnOnce(&mut DocumentMut) -> Result<()>,
    ) -> Result<()> {
        let _lock = self.lock_book(id)?;
        let folder = match self.progress_folder(id)? {
            Some(folder) => folder,
            None => {
                let book = self.book_folder(id);
                fs::create_dir(book.join(FOLDER))?;
                sync_directory(&book)?;
                book.join(FOLDER)
            }
        };
        let mut document = match read(&folder, name)? {
            Some(document) => document,
            None => new_document(),
        };
        change(&mut document)?;
        prepared_file(&folder, document.to_string().as_bytes())?
            .persist(folder.join(name))
            .map_err(|error| error.error)?;
        sync_directory(&folder)?;
        Ok(())
    }
}

/// A file of this folder with nothing in it yet.
fn new_document() -> DocumentMut {
    let mut document = DocumentMut::new();
    document["schema_version"] = value(i64::from(SCHEMA_VERSION));
    document
}

fn read(folder: &Path, name: &str) -> Result<Option<DocumentMut>> {
    let source = match settings_file::read(folder, name) {
        Err(Error::InvalidRegistry) => return Err(Error::InvalidItem),
        source => source?,
    };
    source
        .map(|source| parse_versioned(&source, SCHEMA_VERSION, Error::InvalidItem))
        .transpose()
}

fn is_device_file(name: &str) -> bool {
    let stem = name.strip_suffix(".toml");
    stem.is_some_and(|stem| DeviceId::parse(stem).is_some())
}

fn days_of(document: &DocumentMut) -> Result<BTreeMap<CutDate, i64>> {
    let Some(item) = document.get(DAYS) else {
        return Ok(BTreeMap::new());
    };
    let table = item.as_table_like().ok_or(Error::InvalidItem)?;
    let day = |(key, item): (&str, &Item)| Some((parse_day(key)?, item.as_integer()?));
    let days = table.iter().map(day).collect::<Option<_>>();
    days.ok_or(Error::InvalidItem)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;

    fn book() -> (tempfile::TempDir, Library, Uuid) {
        let root = tempfile::tempdir().unwrap();
        let library = Library::open(root.path()).unwrap();
        let mut book = library.create("Il ponte", "it-IT").unwrap();
        library.save(&mut book, "Elisa arrivò. 🌱").unwrap();
        let id = book.manifest.book.id;
        (root, library, id)
    }

    fn day(day: u8) -> CutDate {
        CutDate::new(2026, 12, day).unwrap()
    }

    fn device(text: &str) -> DeviceId {
        DeviceId::parse(text).unwrap()
    }

    #[test]
    fn a_book_without_the_folder_has_no_goal_and_no_days() {
        let (_root, library, id) = book();
        assert_eq!(library.book_goal(id).unwrap(), None);
        assert!(library.day_words(id).unwrap().is_empty());
        library.set_book_goal(id, None).unwrap();
        library.add_day_words(id, device("0000000a"), &[]).unwrap();
        assert!(!library.book_folder(id).join(FOLDER).exists());
    }

    #[test]
    fn the_goal_is_read_back_and_taken_away() {
        let (_root, library, id) = book();
        library.set_book_goal(id, Some(80_000)).unwrap();
        assert_eq!(library.book_goal(id).unwrap(), Some(80_000));
        let path = library.book_folder(id).join(FOLDER).join(GOAL_FILE);
        assert_eq!(
            fs::read_to_string(path).unwrap(),
            "schema_version = 2\nwords = 80000\n"
        );
        library.set_book_goal(id, Some(0)).unwrap();
        assert_eq!(library.book_goal(id).unwrap(), None);
    }

    #[test]
    fn a_day_is_the_sum_of_the_devices() {
        let (_root, library, id) = book();
        let (desk, laptop) = (device("0000000a"), device("ffffffff"));
        library
            .add_day_words(id, desk, &[(day(25), 700), (day(26), 30)])
            .unwrap();
        library
            .add_day_words(id, laptop, &[(day(26), -50)])
            .unwrap();
        library.add_day_words(id, desk, &[(day(26), 12)]).unwrap();
        assert_eq!(
            library.day_words(id).unwrap(),
            BTreeMap::from([(day(25), 700), (day(26), -8)])
        );
        let folder = library.book_folder(id).join(FOLDER);
        assert_eq!(
            fs::read_to_string(folder.join("0000000a.toml")).unwrap(),
            "schema_version = 2\n\n[days]\n2026-12-25 = 700\n2026-12-26 = 42\n"
        );
        // The copy of a sync tool would count the same words twice.
        let copy = folder.join("0000000a.sync-conflict-20261226-101010-ABCDEFG.toml");
        fs::copy(folder.join("0000000a.toml"), copy).unwrap();
        assert_eq!(library.day_words(id).unwrap()[&day(25)], 700);
    }

    #[test]
    fn the_text_of_the_book_does_not_notice_the_folder() {
        let (_root, library, id) = book();
        let opened = library.load(id).unwrap();
        let (check, stamp) = (opened.disk_check(&library), library.book_stamp(id).unwrap());
        library.set_book_goal(id, Some(10)).unwrap();
        library
            .add_day_words(id, device("0000000a"), &[(day(26), 1)])
            .unwrap();
        assert!(!check.finds_another_version());
        assert_eq!(library.book_stamp(id).unwrap(), stamp);
        assert_eq!(
            library.load(id).unwrap().load_report(),
            opened.load_report()
        );
    }

    #[test]
    fn a_copied_library_keeps_goals_and_days() {
        let (_root, library, id) = book();
        library.set_daily_goal(Some(500)).unwrap();
        library.set_book_goal(id, Some(10)).unwrap();
        library
            .add_day_words(id, device("0000000a"), &[(day(26), 1)])
            .unwrap();
        let root = tempfile::tempdir().unwrap();
        let copy = Library::open(root.path()).unwrap();
        copy.copy_books_from(&library).unwrap();
        assert_eq!(copy.daily_goal().unwrap(), Some(500));
        assert_eq!(copy.book_goal(id).unwrap(), Some(10));
        assert_eq!(copy.day_words(id).unwrap()[&day(26)], 1);
    }

    #[test]
    fn unknown_keys_stay_and_damaged_files_are_not_touched() {
        let (_root, library, id) = book();
        let desk = device("0000000a");
        library.add_day_words(id, desk, &[(day(26), 1)]).unwrap();
        let folder = library.book_folder(id).join(FOLDER);
        let path = folder.join("0000000a.toml");
        fs::write(&path, "schema_version = 2\nname = \"desk\"\n[days]\n").unwrap();
        library.add_day_words(id, desk, &[(day(26), 1)]).unwrap();
        assert!(fs::read_to_string(&path)
            .unwrap()
            .contains("name = \"desk\""));
        for damaged in [
            "",
            "schema_version = 3\n",
            "schema_version = 2\ndays = 4\n",
            "schema_version = 2\n[days]\n2026-02-30 = 4\n",
            "schema_version = 2\n[days]\n2026-12-26 = \"x\"\n",
        ] {
            fs::write(&path, damaged).unwrap();
            assert!(library.day_words(id).is_err(), "{damaged}");
            assert!(library.add_day_words(id, desk, &[(day(26), 1)]).is_err());
            assert_eq!(fs::read_to_string(&path).unwrap(), damaged);
        }
        fs::remove_file(&path).unwrap();
        symlink("elsewhere", &path).unwrap();
        assert!(matches!(library.day_words(id), Err(Error::InvalidItem)));
        fs::remove_dir_all(&folder).unwrap();
        symlink("/tmp", &folder).unwrap();
        assert!(matches!(library.book_goal(id), Err(Error::InvalidItem)));
        assert!(library.set_book_goal(id, Some(1)).is_err());
    }

    #[test]
    fn a_book_that_is_gone_does_not_come_back() {
        let (_root, library, id) = book();
        fs::remove_dir_all(library.book_folder(id)).unwrap();
        assert!(library.set_book_goal(id, Some(1)).is_err());
        assert!(library
            .add_day_words(id, device("0000000a"), &[(day(26), 1)])
            .is_err());
        assert!(!library.book_folder(id).exists());
    }
}
