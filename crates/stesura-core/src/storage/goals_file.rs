//! The daily goal of a library, `goals.toml` at the library root (GOA-01).
//!
//! It is the author's, whatever book is open, so it belongs to no book.

use super::toml_doc::parse_versioned;
use super::{settings_file, Library};
use crate::{Error, Result};
use toml_edit::{value, DocumentMut};

const FILE_NAME: &str = "goals.toml";
const SCHEMA_VERSION: u32 = 1;
const DAILY: &str = "words_a_day";

impl Library {
    /// The words the author wants to write on a day, if they set a goal. Takes no lock
    /// and creates nothing.
    ///
    /// # Errors
    ///
    /// - [`Error::InvalidRegistry`]: the entry is not a regular file, or its content
    ///   is not a goals file. It is not touched.
    /// - [`Error::UnsupportedVersion`]: a later version wrote it.
    /// - [`Error::Io`]: the read failed for another reason.
    pub fn daily_goal(&self) -> Result<Option<u32>> {
        let Some(source) = settings_file::read(&self.root, FILE_NAME)? else {
            return Ok(None);
        };
        let document = parse_versioned(&source, SCHEMA_VERSION, Error::InvalidRegistry)?;
        goal_of(&document, DAILY).ok_or(Error::InvalidRegistry)
    }

    /// Sets the daily goal; `None` and zero take it away. Keys of a later version stay.
    /// Blocks while another handle holds the library lock.
    ///
    /// # Errors
    ///
    /// Those of [`Library::daily_goal`]: a file that cannot be trusted is not replaced.
    /// [`Error::Io`] when the write failed; the old file or the new one is on disk.
    pub fn set_daily_goal(&self, words: Option<u32>) -> Result<()> {
        settings_file::replace(&self.root, FILE_NAME, || {
            let source = settings_file::read(&self.root, FILE_NAME)?;
            if source.is_none() && words.unwrap_or(0) == 0 {
                return Ok(None);
            }
            let source = source.unwrap_or_else(|| format!("schema_version = {SCHEMA_VERSION}\n"));
            let mut document = parse_versioned(&source, SCHEMA_VERSION, Error::InvalidRegistry)?;
            set_goal(&mut document, DAILY, words);
            Ok(Some(document.to_string()))
        })
    }
}

/// The goal `key` holds: `Some(None)` without one, and `None` for a value that is no
/// number of words.
pub(super) fn goal_of(document: &DocumentMut, key: &str) -> Option<Option<u32>> {
    let Some(item) = document.get(key) else {
        return Some(None);
    };
    let words = u32::try_from(item.as_integer()?).ok()?;
    Some((words > 0).then_some(words))
}

/// Writes the goal `key`, or takes it away for `None` and zero.
pub(super) fn set_goal(document: &mut DocumentMut, key: &str, words: Option<u32>) {
    match words.filter(|words| *words > 0) {
        Some(words) => document[key] = value(i64::from(words)),
        None => {
            document.remove(key);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::os::unix::fs::symlink;

    fn library() -> (tempfile::TempDir, Library) {
        let root = tempfile::tempdir().unwrap();
        let library = Library::open(root.path()).unwrap();
        (root, library)
    }

    #[test]
    fn the_goal_is_read_back_and_taken_away() {
        let (root, library) = library();
        assert_eq!(library.daily_goal().unwrap(), None);
        library.set_daily_goal(None).unwrap();
        assert!(!root.path().join(FILE_NAME).exists());
        library.set_daily_goal(Some(2_000)).unwrap();
        assert_eq!(library.daily_goal().unwrap(), Some(2_000));
        assert_eq!(
            fs::read_to_string(root.path().join(FILE_NAME)).unwrap(),
            "schema_version = 1\nwords_a_day = 2000\n"
        );
        library.set_daily_goal(Some(0)).unwrap();
        assert_eq!(library.daily_goal().unwrap(), None);
    }

    #[test]
    fn a_key_of_a_later_version_stays() {
        let (root, library) = library();
        let path = root.path().join(FILE_NAME);
        fs::write(
            &path,
            "schema_version = 1\nwords_a_day = 5\npages_a_day = 3\n",
        )
        .unwrap();
        library.set_daily_goal(Some(6)).unwrap();
        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            "schema_version = 1\nwords_a_day = 6\npages_a_day = 3\n"
        );
    }

    #[test]
    fn a_file_that_cannot_be_trusted_is_left_as_it_was() {
        let damaged: [&[u8]; 5] = [
            b"",
            b"schema_version = 2\n",
            b"schema_version = 1\nwords_a_day = -4\n",
            b"schema_version = 1\nwords_a_day = \"many\"\n",
            &[0xff, 0xfe],
        ];
        for bytes in damaged {
            let (root, library) = library();
            let path = root.path().join(FILE_NAME);
            fs::write(&path, bytes).unwrap();
            assert!(library.daily_goal().is_err(), "{bytes:?}");
        }
        let (root, library) = library();
        let path = root.path().join(FILE_NAME);
        fs::write(&path, "schema_version = 9\n").unwrap();
        assert!(library.set_daily_goal(Some(1)).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), "schema_version = 9\n");
        fs::remove_file(&path).unwrap();
        symlink("elsewhere", &path).unwrap();
        assert!(matches!(library.daily_goal(), Err(Error::InvalidRegistry)));
        assert!(library.set_daily_goal(Some(1)).is_err());
    }
}
