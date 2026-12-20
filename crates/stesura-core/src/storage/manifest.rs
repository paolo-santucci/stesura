//! Manifest types of `book.toml` and the rules that make a manifest valid.

use super::{chapter_file, chapter_title};
use crate::{Error, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use uuid::Uuid;

pub(super) const SCHEMA_VERSION: u32 = 1;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Book {
    pub id: Uuid,
    pub title: String,
    pub language: String,
    pub format: String,
    pub restart_numbering_by_part: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Chapter {
    pub id: Uuid,
    pub kind: String,
    pub title: Option<String>,
    pub file: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub schema_version: u32,
    pub book: Book,
    pub chapters: Vec<Chapter>,
}

impl Manifest {
    /// Checks every rule a manifest must satisfy on its own, without a disk.
    ///
    /// The rules are: the supported schema version, the `novel` format, a
    /// non-empty chapter list, chapter kind `chapter`, unique chapter IDs, a
    /// file name derived from the ID (`manuscript/<id>.md`) and a stored title
    /// that is already normalised. That the book ID matches its directory
    /// depends on the disk and is checked by the caller that read the file.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidBook`] for the first violated rule.
    pub fn validate(&self) -> Result<()> {
        if self.schema_version != SCHEMA_VERSION
            || self.book.format != "novel"
            || self.chapters.is_empty()
        {
            return Err(Error::InvalidBook);
        }
        // Each chapter ID must appear once; the set remembers those seen.
        let mut ids = HashSet::new();
        for chapter in &self.chapters {
            if chapter.kind != "chapter"
                || chapter.file != chapter_file(chapter.id)
                || !ids.insert(chapter.id)
                // A stored title that is rejected or not normalised makes the
                // book invalid; it is not a title the caller typed.
                || !matches!(
                    chapter_title(chapter.title.as_deref()),
                    Ok(title) if title == chapter.title
                )
            {
                return Err(Error::InvalidBook);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::Library;

    fn created() -> (tempfile::TempDir, Library, Manifest) {
        let root = tempfile::tempdir().unwrap();
        let library = Library::open(root.path()).unwrap();
        let manifest = library.create("Book", "en").unwrap().manifest;
        (root, library, manifest)
    }

    #[test]
    fn validate_accepts_created_book() {
        let (_root, _library, manifest) = created();
        assert!(manifest.validate().is_ok());
    }

    #[test]
    fn validate_rejects_duplicate_chapter_ids() {
        let (_root, _library, mut manifest) = created();
        manifest.chapters.push(manifest.chapters[0].clone());
        assert!(matches!(manifest.validate(), Err(Error::InvalidBook)));
    }

    #[test]
    fn validate_rejects_file_not_derived_from_id() {
        let (_root, _library, mut manifest) = created();
        manifest.chapters[0].file = "manuscript/other.md".into();
        assert!(matches!(manifest.validate(), Err(Error::InvalidBook)));
    }

    #[test]
    fn validate_rejects_empty_chapter_list() {
        let (_root, _library, mut manifest) = created();
        manifest.chapters.clear();
        assert!(matches!(manifest.validate(), Err(Error::InvalidBook)));
    }

    #[test]
    fn load_and_validate_agree() {
        let (_root, library, mut manifest) = created();
        let id = manifest.book.id;
        manifest.chapters.push(manifest.chapters[0].clone());
        let path = library.books.join(id.to_string()).join("book.toml");
        std::fs::write(&path, toml::to_string_pretty(&manifest).unwrap()).unwrap();
        assert!(matches!(manifest.validate(), Err(Error::InvalidBook)));
        assert!(matches!(library.load(id), Err(Error::InvalidBook)));
    }
}
