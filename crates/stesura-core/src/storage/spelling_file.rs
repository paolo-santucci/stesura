//! The spelling settings of a library, `custom-words.toml` at the library root
//! (specification 14.1): the words the author added and the language they chose.
//!
//! It is a file of its own, not a part of `library.toml`: a word is added in the
//! middle of writing, and must not depend on when the feature flags were read.
//! Like that file it is read without a lock and replaced by an atomic rename,
//! under the same library lock.

use super::{prepared_file, sync_directory, Library};
use crate::spelling::{Language, Speller};
use crate::{Error, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::fs::{self, OpenOptions};
use std::io;

const FILE_NAME: &str = "custom-words.toml";
const LOCK_NAME: &str = ".library-lock";
const SCHEMA_VERSION: u32 = 1;

/// The spelling settings of a library. The default is that of a library
/// without the file: no language chosen and no word added.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SpellingSettings {
    /// The stored tag, kept as it is even when this build has no such language.
    language: Option<String>,
    personal_words: BTreeSet<String>,
}

impl SpellingSettings {
    /// The language the author chose; `None` when they chose none, or one this
    /// build has no dictionary for.
    #[must_use]
    pub fn language(&self) -> Option<Language> {
        self.language.as_deref().and_then(Language::from_tag)
    }

    /// Chooses a language, or with `None` goes back to that of each book.
    pub fn set_language(&mut self, language: Option<Language>) {
        self.language = language.map(|language| language.tag().to_owned());
    }

    /// The words the author added, in alphabetical order.
    #[must_use]
    pub fn personal_words(&self) -> &BTreeSet<String> {
        &self.personal_words
    }

    /// Adds `word`; `false` when it was there already or holds nothing.
    pub fn add_personal_word(&mut self, word: &str) -> bool {
        let form = Speller::personal_form(word);
        !form.is_empty() && self.personal_words.insert(form)
    }

    /// Takes `word` away; `false` when it was not there.
    pub fn remove_personal_word(&mut self, word: &str) -> bool {
        self.personal_words.remove(&Speller::personal_form(word))
    }
}

/// The accepted and written shape of the file. An unknown key is refused, so
/// that nothing a later version wrote is dropped.
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct SpellingFile {
    schema_version: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    language: Option<String>,
    #[serde(default)]
    personal_words: BTreeSet<String>,
}

impl Library {
    /// Reads `custom-words.toml`. Takes no lock and creates nothing. A missing file
    /// gives [`SpellingSettings::default`].
    ///
    /// # Errors
    ///
    /// - [`Error::InvalidRegistry`]: the entry is not a regular file, or its
    ///   content is not UTF-8, not valid TOML, of another version or has an
    ///   unknown key. The file is not touched.
    /// - [`Error::Io`]: the read failed for another reason.
    pub fn spelling_settings(&self) -> Result<SpellingSettings> {
        let path = self.root.join(FILE_NAME);
        // Checked before opening: a symlink must not be followed and opening a
        // FIFO would block.
        match fs::symlink_metadata(&path) {
            Ok(metadata) if metadata.file_type().is_file() => {}
            Ok(_) => return Err(Error::InvalidRegistry),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                return Ok(SpellingSettings::default());
            }
            Err(error) => return Err(error.into()),
        }
        let source = String::from_utf8(fs::read(&path)?).map_err(|_| Error::InvalidRegistry)?;
        let file: SpellingFile = toml::from_str(&source).map_err(|_| Error::InvalidRegistry)?;
        if file.schema_version != SCHEMA_VERSION {
            return Err(Error::InvalidRegistry);
        }
        Ok(SpellingSettings {
            language: file.language,
            personal_words: file.personal_words,
        })
    }

    /// Reads the settings under the library lock, lets `change` edit them and
    /// writes them atomically and durably; returns what is on disk afterwards.
    /// A change that changes nothing writes nothing.
    ///
    /// The settings are read again each time, so a word that another window or
    /// device added is kept. Blocks while another handle holds the lock.
    ///
    /// # Errors
    ///
    /// Those of [`Library::spelling_settings`], [`Error::InvalidRegistry`] when
    /// `.library-lock` is not a regular file, [`Error::Serialization`], and
    /// [`Error::Io`] when the write failed. The old file or the complete new
    /// one is on disk.
    pub fn change_spelling_settings(
        &self,
        change: impl FnOnce(&mut SpellingSettings),
    ) -> Result<SpellingSettings> {
        let lock_path = self.root.join(LOCK_NAME);
        match fs::symlink_metadata(&lock_path) {
            Ok(metadata) if !metadata.file_type().is_file() => {
                return Err(Error::InvalidRegistry);
            }
            Ok(_) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }
        // Held until the end of this function.
        let lock = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(lock_path)?;
        lock.lock()?;

        let before = self.spelling_settings()?;
        let mut settings = before.clone();
        change(&mut settings);
        if settings == before {
            return Ok(settings);
        }
        let file = SpellingFile {
            schema_version: SCHEMA_VERSION,
            language: settings.language.clone(),
            personal_words: settings.personal_words.clone(),
        };
        let source = toml::to_string_pretty(&file).map_err(|_| Error::Serialization)?;
        prepared_file(&self.root, source.as_bytes())?
            .persist(self.root.join(FILE_NAME))
            .map_err(|error| error.error)?;
        sync_directory(&self.root)?;
        Ok(settings)
    }
}

#[cfg(test)]
mod tests {
    use super::{Library, SpellingSettings};
    use crate::spelling::Language;
    use crate::Error;
    use std::fs;
    use std::os::unix::fs::symlink;

    fn library() -> (tempfile::TempDir, Library) {
        let root = tempfile::tempdir().unwrap();
        let library = Library::open(root.path()).unwrap();
        (root, library)
    }

    #[test]
    fn a_library_without_the_file_has_no_choice_and_no_word() {
        let (root, library) = library();
        let settings = library.spelling_settings().unwrap();
        assert_eq!(settings, SpellingSettings::default());
        assert_eq!(settings.language(), None);
        assert!(!root.path().join("custom-words.toml").exists());
        library.change_spelling_settings(|_| {}).unwrap();
        assert!(!root.path().join("custom-words.toml").exists());
    }

    #[test]
    fn the_language_and_the_words_are_read_back() {
        let (root, library) = library();
        let written = library
            .change_spelling_settings(|settings| {
                settings.set_language(Some(Language::Italian));
                assert!(settings.add_personal_word("Zefirolda"));
                assert!(settings.add_personal_word("d’Ange\u{300}"));
                assert!(!settings.add_personal_word("d'Angè"));
                assert!(!settings.add_personal_word(""));
            })
            .unwrap();
        assert_eq!(library.spelling_settings().unwrap(), written);
        assert_eq!(written.language(), Some(Language::Italian));
        let words: Vec<_> = written.personal_words().iter().collect();
        assert_eq!(words, ["Zefirolda", "d'Angè"]);
        let source = fs::read_to_string(root.path().join("custom-words.toml")).unwrap();
        assert!(source.contains("language = \"it-IT\""), "{source}");

        let written = library
            .change_spelling_settings(|settings| {
                assert!(!settings.remove_personal_word("Angè"));
                assert!(settings.remove_personal_word("d’Angè"));
                settings.set_language(None);
            })
            .unwrap();
        assert_eq!(written.language(), None);
        assert_eq!(written.personal_words().len(), 1);
    }

    #[test]
    fn a_change_keeps_what_another_handle_wrote() {
        let (_root, library) = library();
        let other = library.clone();
        let add = |library: &Library, word: &str| {
            let changed = library.change_spelling_settings(|settings| {
                settings.add_personal_word(word);
            });
            changed.unwrap();
        };
        add(&library, "uno");
        add(&other, "due");
        add(&library, "tre");
        let settings = library.spelling_settings().unwrap();
        assert_eq!(settings.personal_words().len(), 3);
    }

    #[test]
    fn a_language_this_build_does_not_have_is_kept() {
        let (root, library) = library();
        let path = root.path().join("custom-words.toml");
        fs::write(&path, "schema_version = 1\nlanguage = \"fr-FR\"\n").unwrap();
        assert_eq!(library.spelling_settings().unwrap().language(), None);
        library
            .change_spelling_settings(|settings| {
                settings.add_personal_word("mot");
            })
            .unwrap();
        assert!(fs::read_to_string(&path).unwrap().contains("fr-FR"));
    }

    #[test]
    fn a_file_that_cannot_be_trusted_is_refused_and_left_as_it_was() {
        let damaged: [&[u8]; 5] = [
            b"",
            b"schema_version = 2\n",
            b"schema_version = 1\nautocorrect = true\n",
            b"schema_version = 1\npersonal_words = \"uno\"\n",
            &[0xff, 0xfe],
        ];
        for bytes in damaged {
            let (root, library) = library();
            let path = root.path().join("custom-words.toml");
            fs::write(&path, bytes).unwrap();
            let read = library.spelling_settings();
            assert!(matches!(read, Err(Error::InvalidRegistry)), "{bytes:?}");
            let changed = library.change_spelling_settings(|settings| {
                settings.add_personal_word("uno");
            });
            assert!(matches!(changed, Err(Error::InvalidRegistry)), "{bytes:?}");
            assert_eq!(fs::read(&path).unwrap(), bytes);
        }
        let (root, library) = library();
        symlink("elsewhere", root.path().join("custom-words.toml")).unwrap();
        let read = library.spelling_settings();
        assert!(matches!(read, Err(Error::InvalidRegistry)));
    }
}
