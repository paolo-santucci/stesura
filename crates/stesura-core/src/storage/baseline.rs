//! The recorded on-disk state of a book at load time, and its verification
//! (FR-19, FR-20, spec 5.1.5 and 5.2.1).

use super::book_file::BookDir;
use super::book_file::BookFile;
use crate::{Error, Result};
use std::collections::{BTreeSet, HashMap};
use std::ffi::OsString;
use std::path::Path;

/// What a book operation saw on disk: for each file it depends on, the exact
/// text read, or `None` when the file was absent.
///
/// The text is kept as read (UTF-8 is a precondition of `BookFile::read_text`,
/// so equal text is equal bytes). Recording absence matters: an item file that
/// did not exist at load and exists later is as much an external change as an
/// edit. The baseline holds no handle and no lock.
///
/// It also records, for each [`BookDir`], the sorted set of entry names, so a
/// file that appears, disappears or is renamed in a folder is an external
/// change even though no recorded file differs (FR-38, MR-11).
#[derive(Clone, Debug, Default)]
pub(crate) struct Baseline {
    files: HashMap<BookFile, Option<String>>,
    folders: HashMap<BookDir, BTreeSet<OsString>>,
}

impl Baseline {
    /// Records the result of reading `file` (`None` for an absent file),
    /// replacing any earlier record of the same file.
    pub(crate) fn record(&mut self, file: BookFile, content: Option<String>) {
        self.files.insert(file, content);
    }

    /// Records the entry names of `dir`, replacing any earlier record.
    pub(crate) fn record_folder(&mut self, dir: BookDir, names: BTreeSet<OsString>) {
        self.folders.insert(dir, names);
    }

    /// Records the entry names of every [`BookDir`] below `book_dir`. The loader
    /// records each folder on its own, because an item folder that is not a
    /// directory is reported instead of refusing the book, so only tests use this.
    ///
    /// Folders are read one by one, so the sets are not a single atomic
    /// snapshot; the book lock held by the caller keeps Stesura itself from
    /// changing them in between.
    ///
    /// # Errors
    ///
    /// The errors of [`BookDir::read_names`]: a folder that is a symlink or a
    /// regular file refuses the book rather than being recorded as empty.
    #[cfg(test)]
    pub(crate) fn record_folders(&mut self, book_dir: &Path) -> Result<()> {
        for dir in BookDir::ALL {
            self.folders.insert(dir, dir.read_names(book_dir)?);
        }
        Ok(())
    }

    /// Records the outcome of a published write: the file's new text (`None`
    /// for a removal) and, when its folder is tracked, the folder's new name
    /// set. A create adds the name, a remove drops it, a rewrite keeps it.
    pub(crate) fn record_write(&mut self, file: BookFile, after: Option<String>) {
        let relative = file.relative_path();
        if let (Some(dir), Some(name)) = (file.directory(), relative.file_name()) {
            if let Some(names) = self.folders.get_mut(&dir) {
                if after.is_some() {
                    names.insert(name.to_owned());
                } else {
                    names.remove(name);
                }
            }
        }
        self.files.insert(file, after);
    }

    /// The text recorded for `file`: `None` when the file was not recorded or
    /// was recorded absent.
    pub(crate) fn text(&self, file: BookFile) -> Option<&str> {
        self.files.get(&file).and_then(|content| content.as_deref())
    }

    /// Re-reads every recorded file and folder below `book_dir` and compares
    /// them with the record. Read-only: nothing is created, locked or repaired.
    ///
    /// A file that is absent, replaced by a symlink or non-regular file, or no
    /// longer UTF-8 counts as a difference, as does a different text. A
    /// recorded folder counts as different when its set of entry names differs
    /// (an absent folder and an empty one are the same empty set) or when it
    /// has become a symlink or a regular file. The files not recorded are not
    /// examined.
    ///
    /// # Errors
    ///
    /// [`Error::ExternalChange`] for the first difference found. An OS failure
    /// that is not "not found" is returned as [`Error::Io`].
    pub(crate) fn verify(&self, book_dir: &Path) -> Result<()> {
        for (file, recorded) in &self.files {
            match file.read_text(book_dir) {
                Ok(current) if current == *recorded => {}
                Ok(_) => return Err(Error::ExternalChange),
                Err(Error::InvalidBook | Error::InvalidEncoding) => {
                    return Err(Error::ExternalChange);
                }
                // A required file that was recorded absent (a deleted-chapter
                // archive after a restore) is unchanged while it stays absent.
                Err(Error::Io(error))
                    if error.kind() == std::io::ErrorKind::NotFound && recorded.is_none() => {}
                Err(Error::Io(error)) if error.kind() == std::io::ErrorKind::NotFound => {
                    return Err(Error::ExternalChange);
                }
                Err(error) => return Err(error),
            }
        }
        for (dir, recorded) in &self.folders {
            match dir.read_names(book_dir) {
                Ok(current) if current == *recorded => {}
                Ok(_) | Err(Error::InvalidBook) => return Err(Error::ExternalChange),
                Err(error) => return Err(error),
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;
    use std::fs;
    use std::path::PathBuf;
    use uuid::Uuid;

    const CHAPTER_TEXT: &str = "Prima riga.\n";
    /// The Darling file the fixture holds, and the note file it does not.
    const DARLING: BookFile = BookFile::Darling(Uuid::from_u128(1));
    const NOTE: BookFile = BookFile::Note(Uuid::from_u128(2));

    struct Fixture {
        dir: tempfile::TempDir,
        chapter: BookFile,
        baseline: Baseline,
    }

    fn write(dir: &Path, file: BookFile, text: &str) {
        let path = dir.join(file.relative_path());
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    /// A book with a manifest, one chapter and a Darling file; the note file
    /// stays absent. The baseline records all four.
    fn fixture() -> Fixture {
        let dir = tempfile::tempdir().unwrap();
        let chapter = BookFile::Chapter(Uuid::new_v4());
        write(dir.path(), BookFile::Manifest, "manifest = 1\n");
        write(dir.path(), chapter, CHAPTER_TEXT);
        write(dir.path(), DARLING, "darlings = 1\n");
        let mut baseline = Baseline::default();
        for file in [BookFile::Manifest, chapter, DARLING] {
            baseline.record(file, file.read_text(dir.path()).unwrap());
        }
        baseline.record(NOTE, None);
        Fixture {
            dir,
            chapter,
            baseline,
        }
    }

    /// Relative path and exact bytes of every file below `root`.
    fn snapshot(root: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
        let mut files = BTreeMap::new();
        let mut pending = vec![root.to_path_buf()];
        while let Some(dir) = pending.pop() {
            for entry in fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    pending.push(path);
                } else {
                    let relative = path.strip_prefix(root).unwrap().to_path_buf();
                    files.insert(relative, fs::read(&path).unwrap());
                }
            }
        }
        files
    }

    use std::os::unix::fs::symlink;

    /// A book recorded with every folder name set, as `Library::load` does.
    fn with_folders(fixture: &mut Fixture) {
        fixture.baseline.record_folders(fixture.dir.path()).unwrap();
    }

    fn external_change(f: &Fixture) {
        assert!(matches!(
            f.baseline.verify(f.dir.path()),
            Err(Error::ExternalChange)
        ));
    }

    fn put_item(f: &Fixture, file: BookFile) {
        write(f.dir.path(), file, "item = 1\n");
    }

    #[test]
    fn absent_folders_are_empty_sets_and_stay_equal() {
        let mut f = fixture();
        with_folders(&mut f);
        // Only `manuscript/` and `darlings/` exist; `sections/` and `notes/` do not.
        f.baseline.verify(f.dir.path()).unwrap();
        // An empty folder created later is the same empty set.
        fs::create_dir(f.dir.path().join("sections")).unwrap();
        fs::create_dir(f.dir.path().join("notes")).unwrap();
        f.baseline.verify(f.dir.path()).unwrap();
    }

    #[test]
    fn an_empty_folder_removed_by_sync_still_verifies() {
        let mut f = fixture();
        fs::create_dir(f.dir.path().join("sections")).unwrap();
        with_folders(&mut f);
        fs::remove_dir(f.dir.path().join("sections")).unwrap();
        f.baseline.verify(f.dir.path()).unwrap();
    }

    #[test]
    fn an_item_file_added_to_each_folder_is_external_change() {
        for file in [
            BookFile::Section(Uuid::new_v4()),
            BookFile::Note(Uuid::new_v4()),
            BookFile::Darling(Uuid::new_v4()),
            BookFile::Loose(Uuid::new_v4()),
        ] {
            let mut f = fixture();
            with_folders(&mut f);
            put_item(&f, file);
            external_change(&f);
        }
    }

    #[test]
    fn a_file_added_to_the_manuscript_folder_is_external_change() {
        let mut f = fixture();
        with_folders(&mut f);
        put_item(&f, BookFile::Chapter(Uuid::new_v4()));
        external_change(&f);
    }

    #[test]
    fn an_item_file_removed_is_external_change() {
        let note = BookFile::Note(Uuid::new_v4());
        let mut f = fixture();
        put_item(&f, note);
        with_folders(&mut f);
        f.baseline.verify(f.dir.path()).unwrap();
        fs::remove_file(f.dir.path().join(note.relative_path())).unwrap();
        external_change(&f);
    }

    #[test]
    fn a_renamed_item_with_the_same_size_of_name_set_is_external_change() {
        let note = BookFile::Note(Uuid::new_v4());
        let mut f = fixture();
        put_item(&f, note);
        with_folders(&mut f);
        fs::remove_file(f.dir.path().join(note.relative_path())).unwrap();
        put_item(&f, BookFile::Note(Uuid::new_v4()));
        external_change(&f);
    }

    #[test]
    fn a_changed_byte_in_a_recorded_item_is_external_change() {
        let darling = BookFile::Darling(Uuid::new_v4());
        let mut f = fixture();
        put_item(&f, darling);
        f.baseline
            .record(darling, darling.read_text(f.dir.path()).unwrap());
        with_folders(&mut f);
        f.baseline.verify(f.dir.path()).unwrap();
        write(f.dir.path(), darling, "item = 2\n");
        external_change(&f);
    }

    #[test]
    fn a_recorded_item_replaced_by_a_symlink_or_non_utf8_is_external_change() {
        let section = BookFile::Section(Uuid::new_v4());
        let mut f = fixture();
        put_item(&f, section);
        f.baseline
            .record(section, section.read_text(f.dir.path()).unwrap());
        with_folders(&mut f);
        let path = f.dir.path().join(section.relative_path());
        fs::write(&path, [0xff, 0xfe]).unwrap();
        external_change(&f);
        fs::remove_file(&path).unwrap();
        symlink(f.dir.path().join("book.toml"), &path).unwrap();
        external_change(&f);
    }

    #[test]
    fn a_folder_replaced_by_a_regular_file_or_symlink_is_external_change() {
        for existing in [false, true] {
            let mut f = fixture();
            if existing {
                fs::create_dir(f.dir.path().join("notes")).unwrap();
            }
            with_folders(&mut f);
            let path = f.dir.path().join("notes");
            if existing {
                fs::remove_dir(&path).unwrap();
            }
            fs::write(&path, "not a folder").unwrap();
            external_change(&f);
            fs::remove_file(&path).unwrap();
            let outside = tempfile::tempdir().unwrap();
            symlink(outside.path(), &path).unwrap();
            external_change(&f);
        }
    }

    #[test]
    fn temporary_entries_never_count_as_a_change() {
        let mut f = fixture();
        fs::create_dir(f.dir.path().join("notes")).unwrap();
        fs::write(f.dir.path().join("notes/.tmpBefore"), "x").unwrap();
        with_folders(&mut f);
        for folder in ["manuscript", "sections", "notes", "darlings", "loose"] {
            let dir = f.dir.path().join(folder);
            fs::create_dir_all(&dir).unwrap();
            fs::write(dir.join(".tmpFile"), "x").unwrap();
            fs::create_dir(dir.join(".tmpDir")).unwrap();
            symlink(f.dir.path().join("nowhere"), dir.join(".tmpLink")).unwrap();
        }
        fs::remove_file(f.dir.path().join("notes/.tmpBefore")).unwrap();
        f.baseline.verify(f.dir.path()).unwrap();
    }

    #[test]
    fn a_published_write_updates_the_name_sets_from_creates_and_removes() {
        let note = BookFile::Note(Uuid::new_v4());
        let section = BookFile::Section(Uuid::new_v4());
        let mut f = fixture();
        with_folders(&mut f);

        // Create: the folders did not exist, the write makes them.
        put_item(&f, note);
        put_item(&f, section);
        f.baseline.record_write(note, Some("item = 1\n".into()));
        f.baseline.record_write(section, Some("item = 1\n".into()));
        f.baseline.verify(f.dir.path()).unwrap();
        assert_eq!(f.baseline.text(note), Some("item = 1\n"));

        // Remove.
        fs::remove_file(f.dir.path().join(note.relative_path())).unwrap();
        f.baseline.record_write(note, None);
        f.baseline.verify(f.dir.path()).unwrap();
        assert_eq!(f.baseline.text(note), None);
    }

    #[test]
    fn a_write_into_a_folder_the_baseline_does_not_track_records_the_file_only() {
        let mut f = fixture();
        let note = BookFile::Note(Uuid::new_v4());
        f.baseline.record_write(note, Some("x".into()));
        assert_eq!(f.baseline.text(note), Some("x"));
    }

    #[test]
    fn a_recorded_absent_archive_verifies_while_it_stays_absent() {
        let mut f = fixture();
        let archive = BookFile::DeletedChapter(Uuid::new_v4());
        f.baseline.record(archive, None);
        f.baseline.verify(f.dir.path()).unwrap();

        write(f.dir.path(), archive, "archive = 1\n");
        assert!(matches!(
            f.baseline.verify(f.dir.path()),
            Err(Error::ExternalChange)
        ));
    }

    #[test]
    fn unchanged_book_verifies_and_an_absent_item_stays_absent() {
        let f = fixture();
        f.baseline.verify(f.dir.path()).unwrap();
    }

    #[test]
    fn verify_does_not_modify_the_directory() {
        let f = fixture();
        let before = snapshot(f.dir.path());
        f.baseline.verify(f.dir.path()).unwrap();
        fs::write(f.dir.path().join("book.toml"), "changed").unwrap();
        assert!(f.baseline.verify(f.dir.path()).is_err());
        let mut expected = before;
        expected.insert(PathBuf::from("book.toml"), b"changed".to_vec());
        assert_eq!(snapshot(f.dir.path()), expected);
    }

    #[test]
    fn external_edit_of_each_recorded_file_is_external_change() {
        for file in [BookFile::Manifest, DARLING] {
            let f = fixture();
            write(f.dir.path(), file, "edited outside\n");
            assert!(matches!(
                f.baseline.verify(f.dir.path()),
                Err(Error::ExternalChange)
            ));
        }
        let f = fixture();
        write(f.dir.path(), f.chapter, "Altro testo.\n");
        assert!(matches!(
            f.baseline.verify(f.dir.path()),
            Err(Error::ExternalChange)
        ));
    }

    #[test]
    fn one_byte_difference_is_external_change() {
        let f = fixture();
        write(f.dir.path(), f.chapter, "Prima riga.\r\n");
        assert!(matches!(
            f.baseline.verify(f.dir.path()),
            Err(Error::ExternalChange)
        ));
    }

    #[test]
    fn created_item_is_external_change() {
        let f = fixture();
        write(f.dir.path(), NOTE, "notes = 1\n");
        assert!(matches!(
            f.baseline.verify(f.dir.path()),
            Err(Error::ExternalChange)
        ));
    }

    #[test]
    fn deleted_item_is_external_change() {
        let f = fixture();
        fs::remove_file(f.dir.path().join(DARLING.relative_path())).unwrap();
        assert!(matches!(
            f.baseline.verify(f.dir.path()),
            Err(Error::ExternalChange)
        ));
    }

    #[test]
    fn deleted_chapter_is_external_change() {
        let f = fixture();
        fs::remove_file(f.dir.path().join(f.chapter.relative_path())).unwrap();
        assert!(matches!(
            f.baseline.verify(f.dir.path()),
            Err(Error::ExternalChange)
        ));
    }

    #[test]
    fn replaced_by_non_utf8_or_symlink_is_external_change() {
        let f = fixture();
        fs::write(f.dir.path().join(f.chapter.relative_path()), [0xff, 0xfe]).unwrap();
        assert!(matches!(
            f.baseline.verify(f.dir.path()),
            Err(Error::ExternalChange)
        ));
        let f = fixture();
        let path = f.dir.path().join(BookFile::Manifest.relative_path());
        fs::remove_file(&path).unwrap();
        std::os::unix::fs::symlink(f.dir.path().join(f.chapter.relative_path()), &path).unwrap();
        assert!(matches!(
            f.baseline.verify(f.dir.path()),
            Err(Error::ExternalChange)
        ));
    }
}
