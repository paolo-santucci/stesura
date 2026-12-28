//! The generalised journal intent (schema version 2): one operation, an
//! ordered list of whole-file writes, each with its expected before and after
//! text (FR-13, spec 5.2.5).
//!
//! The record holds the old and new text of every file the operation touches,
//! not another canonical document format. This module owns the wire shape, its
//! structural validation, and the durable lifecycle of the record file: read,
//! stage (no-clobber) and clear. It does not know how to replay an intent or
//! how a given operation builds its writes; per-kind validators and replay
//! belong to their own modules. A record of another schema version, including
//! the retired version 1, is never migrated (D-08).

use super::JOURNAL_NAME;
use crate::storage::book_file::BookFile;
use crate::storage::manifest::Manifest;
use crate::storage::{prepared_file, sync_directory};
use crate::{Error, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::Path;
use uuid::Uuid;

/// Schema version of the intent record written by this build.
const INTENT_SCHEMA_VERSION: u32 = 2;

/// Reads `schema_version` alone, ignoring every other field, so an intent of
/// another version is told apart from a corrupt one before the strict parse.
#[derive(Deserialize)]
struct VersionProbe {
    schema_version: i64,
}

/// The operation an intent records. Per-kind rules are checked by the module
/// that builds and replays that kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(in crate::storage) enum OperationKind {
    Text,
    Document,
    Append,
    Split,
    Merge,
    Delete,
    Restore,
    Metadata,
    /// The chapters of the book replaced by those of a snapshot.
    Replace,
}

/// One whole-file write: the file, the text it must hold before (`None` when
/// absent) and the text it holds after (`None` when the write removes it).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::storage) struct FileWrite {
    pub(in crate::storage) file: BookFile,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(in crate::storage) before: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(in crate::storage) after: Option<String>,
}

/// A durable intent: the operation and its writes, in application order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::storage) struct Intent {
    pub(in crate::storage) schema_version: u32,
    pub(in crate::storage) id: Uuid,
    pub(in crate::storage) operation: OperationKind,
    pub(in crate::storage) writes: Vec<FileWrite>,
}

impl Intent {
    /// Creates an intent of the current schema version with a fresh identifier.
    pub(in crate::storage) fn new(operation: OperationKind, writes: Vec<FileWrite>) -> Self {
        Self {
            schema_version: INTENT_SCHEMA_VERSION,
            id: Uuid::new_v4(),
            operation,
            writes,
        }
    }

    /// Checks the rules every intent must satisfy whatever its operation.
    ///
    /// The rules are: at least one write, at most one write per file, no write
    /// whose before and after are equal, no write that removes the file of a chapter,
    /// a manifest write only as the last write, and a manifest after-text that
    /// parses and passes [`Manifest::validate`].
    ///
    /// # Errors
    ///
    /// [`Error::CorruptJournal`] for the first violated rule.
    pub(in crate::storage) fn validate(&self) -> Result<()> {
        if self.writes.is_empty() {
            return Err(Error::CorruptJournal);
        }
        // Each file may appear once; the set remembers the files seen.
        let mut files = HashSet::new();
        let last = self.writes.len() - 1;
        for (index, write) in self.writes.iter().enumerate() {
            if !files.insert(write.file) || write.before == write.after {
                return Err(Error::CorruptJournal);
            }
            match (write.file, &write.after) {
                (BookFile::Chapter(_) | BookFile::Script(_) | BookFile::ScriptIndex, None) => {
                    return Err(Error::CorruptJournal)
                }
                (BookFile::Manifest, after) => {
                    // The manifest is the commit point: it is written last.
                    let Some(after) = after else {
                        return Err(Error::CorruptJournal);
                    };
                    if index != last {
                        return Err(Error::CorruptJournal);
                    }
                    Manifest::parse(after)
                        .and_then(|manifest| manifest.validate())
                        .map_err(|_| Error::CorruptJournal)?;
                }
                _ => {}
            }
        }
        Ok(())
    }

    /// Reads and validates the intent in `book_dir`; `Ok(None)` when there is
    /// none.
    ///
    /// The record must be a regular file (a symlink or directory is corrupt)
    /// and is never followed. The schema version is probed before the strict
    /// parse. Parser messages quote the record and are dropped.
    ///
    /// # Errors
    ///
    /// [`Error::UnsupportedVersion`] for a non-negative version other than 2;
    /// [`Error::CorruptJournal`] for a non-regular file, non-UTF-8 or non-TOML
    /// text, a negative or missing version, a strict-parse failure or a
    /// structural violation; [`Error::Io`] for other OS failures.
    pub(super) fn read(book_dir: &Path) -> Result<Option<Self>> {
        let path = book_dir.join(JOURNAL_NAME);
        match fs::symlink_metadata(&path) {
            Ok(metadata) if metadata.file_type().is_file() => {}
            Ok(_) => return Err(Error::CorruptJournal),
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error.into()),
        }
        let bytes = fs::read(&path)?;
        let source = String::from_utf8(bytes).map_err(|_| Error::CorruptJournal)?;
        let probe: VersionProbe = toml::from_str(&source).map_err(|_| Error::CorruptJournal)?;
        if probe.schema_version < 0 {
            return Err(Error::CorruptJournal);
        }
        if probe.schema_version != i64::from(INTENT_SCHEMA_VERSION) {
            return Err(Error::UnsupportedVersion);
        }
        let intent: Self = toml::from_str(&source).map_err(|_| Error::CorruptJournal)?;
        intent.validate()?;
        Ok(Some(intent))
    }

    /// Validates the intent and publishes it durably in `book_dir`, never
    /// replacing an existing record.
    ///
    /// The record is written to a temporary file in the same directory, fsynced,
    /// linked into place without clobbering, and the directory is fsynced.
    ///
    /// # Errors
    ///
    /// [`Error::CorruptJournal`] for a structural violation;
    /// [`Error::RecoveryRequired`] when a record already exists (it is left
    /// intact); [`Error::Serialization`] when encoding fails; [`Error::Io`]
    /// for other OS failures.
    pub(super) fn stage(&self, book_dir: &Path) -> Result<()> {
        self.validate()?;
        let source = toml::to_string(self).map_err(|_| Error::Serialization)?;
        let file = prepared_file(book_dir, source.as_bytes())?;
        match file.persist_noclobber(book_dir.join(JOURNAL_NAME)) {
            Ok(_) => {}
            Err(error) if error.error.kind() == io::ErrorKind::AlreadyExists => {
                return Err(Error::RecoveryRequired);
            }
            Err(error) => return Err(error.error.into()),
        }
        Ok(sync_directory(book_dir)?)
    }

    /// Removes the record in `book_dir` and fsyncs the directory. A record
    /// that is already absent is not an error, so a replay can be retried.
    ///
    /// # Errors
    ///
    /// [`Error::Io`] for an OS failure other than absence.
    pub(super) fn clear(book_dir: &Path) -> Result<()> {
        match fs::remove_file(book_dir.join(JOURNAL_NAME)) {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }
        Ok(sync_directory(book_dir)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;

    fn manifest_text(chapter: Uuid) -> String {
        format!(
            "schema_version = 2\n\n[book]\nid = \"{}\"\ntitle = \"T\"\nlanguage = \"en\"\nformat = \"novel\"\nrestart_numbering_by_part = false\n\n[[chapters]]\nid = \"{chapter}\"\nkind = \"chapter\"\nfile = \"manuscript/{chapter}.md\"\n",
            Uuid::new_v4()
        )
    }

    fn text(chapter: Uuid, before: &str, after: &str) -> FileWrite {
        FileWrite {
            file: BookFile::Chapter(chapter),
            before: Some(before.into()),
            after: Some(after.into()),
        }
    }

    fn manifest_write(after: String) -> FileWrite {
        FileWrite {
            file: BookFile::Manifest,
            before: Some("old".into()),
            after: Some(after),
        }
    }

    fn three_writes() -> Intent {
        let chapter = Uuid::new_v4();
        Intent::new(
            OperationKind::Append,
            vec![
                text(Uuid::new_v4(), "a", "b"),
                FileWrite {
                    file: BookFile::Chapter(chapter),
                    before: None,
                    after: Some("caffè\n".into()),
                },
                manifest_write(manifest_text(chapter)),
            ],
        )
    }

    fn corrupt(intent: &Intent) {
        assert!(
            matches!(intent.validate(), Err(Error::CorruptJournal)),
            "{intent:?}"
        );
    }

    #[test]
    fn three_write_intent_round_trips_through_disk() {
        let dir = tempfile::tempdir().unwrap();
        let intent = three_writes();
        intent.stage(dir.path()).unwrap();
        assert_eq!(Intent::read(dir.path()).unwrap(), Some(intent));
    }

    #[test]
    fn stage_twice_is_refused_and_first_is_intact() {
        let dir = tempfile::tempdir().unwrap();
        let first = three_writes();
        first.stage(dir.path()).unwrap();
        let before = fs::read(dir.path().join(JOURNAL_NAME)).unwrap();
        let second = Intent::new(OperationKind::Text, vec![text(Uuid::new_v4(), "x", "y")]);
        assert!(matches!(
            second.stage(dir.path()),
            Err(Error::RecoveryRequired)
        ));
        assert_eq!(fs::read(dir.path().join(JOURNAL_NAME)).unwrap(), before);
        assert_eq!(Intent::read(dir.path()).unwrap(), Some(first));
    }

    #[test]
    fn clear_removes_and_directory_has_no_intent() {
        let dir = tempfile::tempdir().unwrap();
        three_writes().stage(dir.path()).unwrap();
        Intent::clear(dir.path()).unwrap();
        assert_eq!(Intent::read(dir.path()).unwrap(), None);
        assert!(!dir.path().join(JOURNAL_NAME).exists());
        Intent::clear(dir.path()).unwrap();
    }

    #[test]
    fn two_writes_to_one_file_are_corrupt() {
        let chapter = Uuid::new_v4();
        let intent = Intent::new(
            OperationKind::Text,
            vec![text(chapter, "a", "b"), text(chapter, "b", "c")],
        );
        corrupt(&intent);
    }

    #[test]
    fn equal_before_and_after_is_corrupt() {
        corrupt(&Intent::new(
            OperationKind::Text,
            vec![text(Uuid::new_v4(), "same", "same")],
        ));
        corrupt(&Intent::new(
            OperationKind::Text,
            vec![FileWrite {
                file: BookFile::Note(Uuid::new_v4()),
                before: None,
                after: None,
            }],
        ));
    }

    #[test]
    fn manifest_write_not_last_is_corrupt() {
        let chapter = Uuid::new_v4();
        corrupt(&Intent::new(
            OperationKind::Text,
            vec![
                manifest_write(manifest_text(chapter)),
                text(chapter, "a", "b"),
            ],
        ));
    }

    #[test]
    fn invalid_after_manifest_is_corrupt() {
        let chapter = Uuid::new_v4();
        corrupt(&Intent::new(
            OperationKind::Metadata,
            vec![manifest_write("not a manifest".into())],
        ));
        let no_chapters = manifest_text(chapter).replace("[[chapters]]", "[[other]]");
        corrupt(&Intent::new(
            OperationKind::Metadata,
            vec![manifest_write(no_chapters)],
        ));
    }

    #[test]
    fn write_removing_a_chapter_is_corrupt() {
        corrupt(&Intent::new(
            OperationKind::Delete,
            vec![FileWrite {
                file: BookFile::Chapter(Uuid::new_v4()),
                before: Some("a".into()),
                after: None,
            }],
        ));
    }

    #[test]
    fn empty_write_list_is_corrupt() {
        corrupt(&Intent::new(OperationKind::Text, Vec::new()));
    }

    #[test]
    fn stage_refuses_a_structurally_invalid_intent() {
        let dir = tempfile::tempdir().unwrap();
        let intent = Intent::new(
            OperationKind::Text,
            vec![text(Uuid::new_v4(), "same", "same")],
        );
        assert!(matches!(
            intent.stage(dir.path()),
            Err(Error::CorruptJournal)
        ));
        assert_eq!(Intent::read(dir.path()).unwrap(), None);
    }

    #[test]
    fn read_rejects_an_invalid_record_on_disk() {
        let dir = tempfile::tempdir().unwrap();
        let mut intent = three_writes();
        intent.writes.reverse();
        let source = toml::to_string(&intent).unwrap();
        fs::write(dir.path().join(JOURNAL_NAME), source).unwrap();
        assert!(matches!(
            Intent::read(dir.path()),
            Err(Error::CorruptJournal)
        ));
    }

    #[test]
    fn other_schema_version_is_unsupported_even_with_unknown_fields() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(JOURNAL_NAME);
        fs::write(
            &path,
            "schema_version = 3\nfuture = \"field\"\n[[novel]]\nx = 1\n",
        )
        .unwrap();
        assert!(matches!(
            Intent::read(dir.path()),
            Err(Error::UnsupportedVersion)
        ));
        for corrupt_text in ["schema_version = -1\n", "no version = \n", "id = \"x\"\n"] {
            fs::write(&path, corrupt_text).unwrap();
            assert!(matches!(
                Intent::read(dir.path()),
                Err(Error::CorruptJournal)
            ));
        }
    }

    #[test]
    fn version_two_with_unknown_field_is_corrupt() {
        let dir = tempfile::tempdir().unwrap();
        let mut source = toml::to_string(&three_writes()).unwrap();
        source.insert_str(0, "extra = 1\n");
        fs::write(dir.path().join(JOURNAL_NAME), source).unwrap();
        assert!(matches!(
            Intent::read(dir.path()),
            Err(Error::CorruptJournal)
        ));
    }

    /// The record text of a `document` intent that creates one note, and the
    /// identifier of that note, as the base of the hostile-record table.
    fn note_creating_record() -> (String, Uuid) {
        let note = Uuid::new_v4();
        let intent = Intent::new(
            OperationKind::Document,
            vec![FileWrite {
                file: BookFile::Note(note),
                before: None,
                after: Some(
                    "+++\nschema_version = 2\norder = 0\ntarget = { kind = \"book\" }\n+++\n\nx\n"
                        .into(),
                ),
            }],
        );
        (toml::to_string(&intent).unwrap(), note)
    }

    #[test]
    fn a_record_naming_a_removed_kind_or_a_hostile_id_is_corrupt_and_untouched() {
        let (source, note) = note_creating_record();
        assert!(source.contains("kind = \"note\""), "{source}");
        let upper = note.to_string().to_uppercase();
        let hostile = [
            source.replace("kind = \"note\"", "kind = \"annotations\""),
            source.replace("kind = \"note\"", "kind = \"notes-index\""),
            source.replace("kind = \"note\"", "kind = \"darlings-index\""),
            source.replace(&note.to_string(), "../x"),
            source.replace(&note.to_string(), &upper),
            source.replace(&note.to_string(), &note.simple().to_string()),
            source.replace("operation = \"document\"", "operation = \"index\""),
            format!("extra = 1\n{source}"),
        ];
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(JOURNAL_NAME);
        for record in hostile {
            fs::write(&path, &record).unwrap();
            assert!(
                matches!(Intent::read(dir.path()), Err(Error::CorruptJournal)),
                "{record}"
            );
            // The record is read, never rewritten or removed, by a refusal.
            assert_eq!(fs::read_to_string(&path).unwrap(), record);
        }
    }

    #[test]
    fn a_path_in_a_write_is_corrupt_because_paths_come_from_the_layout() {
        let (source, _) = note_creating_record();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(JOURNAL_NAME);
        // A `path` in the write may not be read, so an intent cannot claim a
        // location the layout does not give. (A `path` inside the `file` table
        // is still ignored by `BookFile`'s tagged shape; see the task report.)
        let record = source.replace("[[writes]]\n", "[[writes]]\npath = \"../x.md\"\n");
        fs::write(&path, &record).unwrap();
        assert!(
            matches!(Intent::read(dir.path()), Err(Error::CorruptJournal)),
            "{record}"
        );
    }

    #[test]
    fn a_legal_document_record_round_trips_and_other_versions_are_unsupported() {
        let (source, _) = note_creating_record();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(JOURNAL_NAME);
        fs::write(&path, &source).unwrap();
        assert!(Intent::read(dir.path()).unwrap().is_some());
        for version in [1, 3] {
            let other =
                source.replace("schema_version = 2", &format!("schema_version = {version}"));
            fs::write(&path, other).unwrap();
            assert!(matches!(
                Intent::read(dir.path()),
                Err(Error::UnsupportedVersion)
            ));
        }
    }

    #[test]
    fn symlink_or_directory_at_the_intent_path_is_corrupt() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(JOURNAL_NAME);
        let target = dir.path().join("target");
        fs::write(&target, "schema_version = 2\n").unwrap();
        symlink(&target, &path).unwrap();
        assert!(matches!(
            Intent::read(dir.path()),
            Err(Error::CorruptJournal)
        ));
        assert!(three_writes().stage(dir.path()).is_err());
        fs::remove_file(&path).unwrap();

        fs::create_dir(&path).unwrap();
        assert!(matches!(
            Intent::read(dir.path()),
            Err(Error::CorruptJournal)
        ));
    }
}
