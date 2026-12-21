//! The recorded on-disk state of a book at load time, and its verification
//! (FR-19, FR-20, spec 5.1.5 and 5.2.1).

use super::book_file::BookFile;
use crate::{Error, Result};
use std::collections::HashMap;
use std::path::Path;

/// What a book operation saw on disk: for each file it depends on, the exact
/// text read, or `None` when the file was absent.
///
/// The text is kept as read (UTF-8 is a precondition of `BookFile::read_text`,
/// so equal text is equal bytes). Recording absence matters: a sidecar that
/// did not exist at load and exists later is as much an external change as an
/// edit. The baseline holds no handle and no lock.
#[derive(Debug, Default)]
pub(crate) struct Baseline {
    files: HashMap<BookFile, Option<String>>,
}

impl Baseline {
    /// Records the result of reading `file` (`None` for an absent file),
    /// replacing any earlier record of the same file.
    pub(crate) fn record(&mut self, file: BookFile, content: Option<String>) {
        self.files.insert(file, content);
    }

    /// The text recorded for `file`: `None` when the file was not recorded or
    /// was recorded absent.
    pub(crate) fn text(&self, file: BookFile) -> Option<&str> {
        self.files.get(&file).and_then(|content| content.as_deref())
    }

    /// Re-reads every recorded file below `book_dir` and compares it with the
    /// record. Read-only: nothing is created, locked or repaired.
    ///
    /// A file that is absent, replaced by a symlink or non-regular file, or no
    /// longer UTF-8 counts as a difference, as does a different text. The
    /// files not recorded are not examined.
    ///
    /// # Errors
    ///
    /// [`Error::ExternalChange`] for the first difference found. An OS failure
    /// that is not "not found" is returned as [`Error::Io`]. Never
    /// [`Error::Conflict`], which is reserved for journal destinations.
    pub(crate) fn verify(&self, book_dir: &Path) -> Result<()> {
        for (file, recorded) in &self.files {
            match file.read_text(book_dir) {
                Ok(current) if current == *recorded => {}
                Ok(_) => return Err(Error::ExternalChange),
                Err(Error::InvalidBook | Error::InvalidSidecar | Error::InvalidEncoding) => {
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

    /// A book with a manifest, one chapter and an annotations sidecar; the
    /// notes index stays absent. The baseline records all four.
    fn fixture() -> Fixture {
        let dir = tempfile::tempdir().unwrap();
        let chapter = BookFile::Chapter(Uuid::new_v4());
        write(dir.path(), BookFile::Manifest, "manifest = 1\n");
        write(dir.path(), chapter, CHAPTER_TEXT);
        write(dir.path(), BookFile::Annotations, "annotations = 1\n");
        let mut baseline = Baseline::default();
        for file in [
            BookFile::Manifest,
            chapter,
            BookFile::Annotations,
            BookFile::NotesIndex,
        ] {
            baseline.record(file, file.read_text(dir.path()).unwrap());
        }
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
    fn unchanged_book_verifies_and_absent_sidecar_stays_absent() {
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
        for file in [BookFile::Manifest, BookFile::Annotations] {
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
    fn created_sidecar_is_external_change() {
        let f = fixture();
        write(f.dir.path(), BookFile::NotesIndex, "notes = 1\n");
        assert!(matches!(
            f.baseline.verify(f.dir.path()),
            Err(Error::ExternalChange)
        ));
    }

    #[test]
    fn deleted_sidecar_is_external_change() {
        let f = fixture();
        fs::remove_file(f.dir.path().join(BookFile::Annotations.relative_path())).unwrap();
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
