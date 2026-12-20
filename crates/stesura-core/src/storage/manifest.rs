//! Manifest types of `book.toml` and the rules that make a manifest valid.

use super::{chapter_file, chapter_title};
use crate::{Error, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use uuid::Uuid;

pub(super) const SCHEMA_VERSION: u32 = 2;

/// Publication format of a book. Only a novel exists in format version 2.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BookFormat {
    #[serde(rename = "novel")]
    Novel,
}

/// Kind of a manifest chapter entry. Only plain chapters exist in format version 2.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChapterKind {
    #[serde(rename = "chapter")]
    Chapter,
}

/// Reads `schema_version` alone, ignoring every other field, so that a
/// manifest written by another format version can be told apart from a
/// corrupt one before the strict parse.
#[derive(Deserialize)]
struct VersionProbe {
    schema_version: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Book {
    pub id: Uuid,
    pub title: String,
    pub language: String,
    pub format: BookFormat,
    pub restart_numbering_by_part: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Chapter {
    pub id: Uuid,
    pub kind: ChapterKind,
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
    /// Parses the text of a `book.toml`, checking the format version first.
    ///
    /// The version is read as an integer before the strict parse, so a
    /// manifest of another version is reported as unsupported even when its
    /// other fields are unknown to this build. The parser's messages quote
    /// the file and are dropped.
    ///
    /// # Errors
    ///
    /// Returns [`Error::UnsupportedVersion`] for a non-negative integer
    /// version other than the supported one, and [`Error::InvalidBook`] for
    /// text that is not TOML, a missing, negative or non-integer version, or
    /// a version-2 manifest that does not match the strict schema.
    pub fn parse(source: &str) -> Result<Self> {
        let probe: VersionProbe = toml::from_str(source).map_err(|_| Error::InvalidBook)?;
        if probe.schema_version < 0 {
            return Err(Error::InvalidBook);
        }
        if probe.schema_version != i64::from(SCHEMA_VERSION) {
            return Err(Error::UnsupportedVersion);
        }
        toml::from_str(source).map_err(|_| Error::InvalidBook)
    }

    /// Checks every rule a manifest must satisfy on its own, without a disk.
    ///
    /// The rules are: the supported schema version, a
    /// non-empty chapter list, unique chapter IDs, a
    /// file name derived from the ID (`manuscript/<id>.md`) and a stored title
    /// that is already normalised. That the book ID matches its directory
    /// depends on the disk and is checked by the caller that read the file.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidBook`] for the first violated rule.
    pub fn validate(&self) -> Result<()> {
        if self.schema_version != SCHEMA_VERSION || self.chapters.is_empty() {
            return Err(Error::InvalidBook);
        }
        // Each chapter ID must appear once; the set remembers those seen.
        let mut ids = HashSet::new();
        for chapter in &self.chapters {
            if chapter.file != chapter_file(chapter.id)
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

    fn manifest_source(version: &str, extra: &str) -> String {
        let (_root, _library, manifest) = created();
        let source = toml::to_string_pretty(&manifest).unwrap();
        let source = source.replacen(
            "schema_version = 2",
            &format!("schema_version = {version}"),
            1,
        );
        format!("{extra}{source}")
    }

    #[test]
    fn probe_version_1_and_3_with_unknown_fields_is_unsupported() {
        for version in ["1", "3", "0", "99"] {
            let source = manifest_source(version, "future_field = \"x\"\n");
            let source = source.replacen("[book]", "[book]\nmystery = true", 1);
            assert!(
                matches!(Manifest::parse(&source), Err(Error::UnsupportedVersion)),
                "{version}"
            );
        }
    }

    #[test]
    fn probe_version_2_with_unknown_field_is_invalid_book() {
        let top = manifest_source("2", "future_field = \"x\"\n");
        let nested = manifest_source("2", "").replacen("[book]", "[book]\nmystery = true", 1);
        for source in [top, nested] {
            assert!(matches!(Manifest::parse(&source), Err(Error::InvalidBook)));
        }
        assert!(Manifest::parse(&manifest_source("2", "")).is_ok());
    }

    #[test]
    fn probe_missing_negative_string_float_is_invalid_book() {
        let missing = manifest_source("2", "").replacen("schema_version = 2\n", "", 1);
        let sources = [
            missing,
            manifest_source("-1", ""),
            manifest_source("\"2\"", ""),
            manifest_source("2.0", ""),
            manifest_source("true", ""),
            "not toml [".to_string(),
        ];
        for source in sources {
            assert!(
                matches!(Manifest::parse(&source), Err(Error::InvalidBook)),
                "{source}"
            );
        }
    }

    #[test]
    fn format_and_kind_accept_only_their_one_value() {
        let valid = manifest_source("2", "");
        for (from, to) in [
            ("format = \"novel\"", "format = \"essay\""),
            ("kind = \"chapter\"", "kind = \"part\""),
            ("format = \"novel\"", "format = \"Novel\""),
            ("kind = \"chapter\"", "kind = \"\""),
        ] {
            let source = valid.replacen(from, to, 1);
            assert_ne!(source, valid, "{from}");
            assert!(
                matches!(Manifest::parse(&source), Err(Error::InvalidBook)),
                "{to}"
            );
        }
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
