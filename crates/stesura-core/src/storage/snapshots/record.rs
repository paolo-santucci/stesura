//! The record of a snapshot, `snapshot.toml`: when it was taken, why, and the
//! hash of the text of every chapter (STO-07).
//!
//! The record is written last, so a folder without one is a snapshot that was
//! never finished, or one that a sync tool has not brought whole yet. It is never
//! changed afterwards.

use super::SnapshotKind;
use crate::calendar::{day_text, parse_day, parse_utc, utc_text};
use crate::document::CutDate;
use crate::storage::book_file::parse_canonical_uuid;
use crate::storage::toml_doc::parse_versioned;
use crate::{Error, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fmt::Write as _;
use uuid::Uuid;

/// Schema version of `snapshot.toml`.
const SCHEMA_VERSION: u32 = 1;

/// The SHA-256 of a text, in lowercase hexadecimal.
pub(super) fn hash_of(text: &str) -> String {
    let mut hex = String::with_capacity(64);
    for byte in Sha256::digest(text.as_bytes()) {
        let _ = write!(hex, "{byte:02x}");
    }
    hex
}

/// What a snapshot says about itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Record {
    pub(super) kind: SnapshotKind,
    /// Seconds since the epoch, UTC.
    pub(super) taken: i64,
    /// The writing day the snapshot was taken on.
    pub(super) day: CutDate,
    pub(super) words: usize,
    /// The hash of the copy of `book.toml` in the snapshot.
    pub(super) manifest: String,
    /// The hash of the text of every chapter of the book.
    pub(super) chapters: BTreeMap<Uuid, String>,
}

/// The accepted and written shape of the file.
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct RecordFile {
    schema_version: u32,
    kind: SnapshotKind,
    taken: String,
    day: String,
    words: usize,
    book_sha256: String,
    chapters: Vec<ChapterEntry>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct ChapterEntry {
    id: String,
    sha256: String,
}

impl Record {
    /// Reads the text of a record.
    ///
    /// # Errors
    ///
    /// [`Error::UnsupportedVersion`] for a record of another version;
    /// [`Error::InvalidSnapshot`] for anything else that is not a record.
    pub(super) fn parse(source: &str) -> Result<Self> {
        parse_versioned(source, SCHEMA_VERSION, Error::InvalidSnapshot)?;
        let file: RecordFile = toml::from_str(source).map_err(|_| Error::InvalidSnapshot)?;
        let mut chapters = BTreeMap::new();
        for entry in file.chapters {
            let id = parse_canonical_uuid(&entry.id).ok_or(Error::InvalidSnapshot)?;
            if chapters.insert(id, entry.sha256).is_some() {
                return Err(Error::InvalidSnapshot);
            }
        }
        Ok(Self {
            kind: file.kind,
            taken: parse_utc(&file.taken).ok_or(Error::InvalidSnapshot)?,
            day: parse_day(&file.day).ok_or(Error::InvalidSnapshot)?,
            words: file.words,
            manifest: file.book_sha256,
            chapters,
        })
    }

    /// The text of the record.
    ///
    /// # Errors
    ///
    /// [`Error::Serialization`] when it cannot be written as TOML.
    pub(super) fn to_source(&self) -> Result<String> {
        let file = RecordFile {
            schema_version: SCHEMA_VERSION,
            kind: self.kind,
            taken: utc_text(self.taken),
            day: day_text(self.day),
            words: self.words,
            book_sha256: self.manifest.clone(),
            chapters: self
                .chapters
                .iter()
                .map(|(id, sha256)| ChapterEntry {
                    id: id.to_string(),
                    sha256: sha256.clone(),
                })
                .collect(),
        };
        toml::to_string(&file).map_err(|_| Error::Serialization)
    }

    /// Whether both hold the same book: the same `book.toml` and texts.
    pub(super) fn same_book(&self, other: &Self) -> bool {
        self.manifest == other.manifest && self.chapters == other.chapters
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record() -> Record {
        Record {
            kind: SnapshotKind::BeforeRestore,
            taken: 1_798_308_273,
            day: CutDate::new(2026, 12, 26).unwrap(),
            words: 1234,
            manifest: hash_of("book"),
            chapters: BTreeMap::from([
                (Uuid::from_u128(1), hash_of("one")),
                (Uuid::from_u128(2), hash_of("")),
            ]),
        }
    }

    #[test]
    fn a_record_reads_back() {
        let source = record().to_source().unwrap();
        assert!(source.contains("kind = \"before-restore\""), "{source}");
        assert!(source.contains("taken = \"2026-12-26T18:04:33Z\""));
        assert_eq!(Record::parse(&source).unwrap(), record());
    }

    #[test]
    fn the_hash_is_sha_256() {
        assert_eq!(
            hash_of("abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn a_damaged_record_is_refused() {
        let source = record().to_source().unwrap();
        for (from, to) in [
            ("before-restore", "weekly"),
            ("2026-12-26T18:04:33Z", "yesterday"),
            ("day = \"2026-12-26\"", "day = \"2026-12-32\""),
            ("words = 1234", "words = 1234\nmood = \"good\""),
            (
                "id = \"00000000-0000-0000-0000-000000000001\"",
                "id = \"../../../../etc/passwd\"",
            ),
        ] {
            let damaged = source.replacen(from, to, 1);
            assert_ne!(damaged, source, "{from}");
            assert!(
                matches!(Record::parse(&damaged), Err(Error::InvalidSnapshot)),
                "{to}"
            );
        }
        let newer = source.replacen("schema_version = 1", "schema_version = 2", 1);
        assert!(matches!(
            Record::parse(&newer),
            Err(Error::UnsupportedVersion)
        ));
    }
}
