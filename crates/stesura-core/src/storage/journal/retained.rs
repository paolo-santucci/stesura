//! Retained copies: the intended bytes of a recovered write whose destination
//! diverged, kept inside the book so nothing Stesura meant to write is lost
//! (FR-21, FR-23).
//!
//! Layout, below the book directory:
//!
//! ~~~text
//! conflicts/<intent-uuid>/record.toml         what was retained and why
//! conflicts/<intent-uuid>/<BookFile path>     the retained bytes, path mirrored
//! ~~~
//!
//! The module owns writing and enumerating that area and nothing else: it does
//! not decide which writes diverged (replay does) and it never deletes, moves
//! or rewrites a retained copy. A copy is published no-clobber; an identical
//! existing copy is reused so an interrupted retention can simply be run again;
//! a different one is an [`Error::ExternalChange`] and is left as found. The record is
//! written after every copy, so a directory without a record is a retention
//! still in progress and is not enumerated.

use super::fault::{self, FaultPoint};
use super::record::{Intent, OperationKind};
use crate::storage::book_file::BookFile;
use crate::storage::manifest::SCHEMA_VERSION;
use crate::storage::{directory, prepared_file, sync_directory, Library};
use crate::{Error, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::path::{Component, Path};
use uuid::Uuid;

/// Name of the reserved area inside a book directory.
const CONFLICTS_DIR: &str = "conflicts";
/// Name of the record inside an intent's retained directory.
const RECORD_NAME: &str = "record.toml";

/// Why the bytes of a write were retained.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum RetentionReason {
    /// The destination held neither the recorded before nor after text.
    Diverged,
    /// The write was still pending and was not applied.
    NotApplied,
    /// The write had already been applied, but follows one that was not: the
    /// unfinished remainder of the intent is retained whole.
    Applied,
}

/// One retained copy, as listed by [`Library::retained_copies`] and read back
/// with [`Library::read_retained`]. The fields are crate-private: a caller
/// holds the copy as a handle and never builds one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RetainedCopy {
    /// The intent whose recovery produced the copy.
    pub(crate) intent: Uuid,
    /// The file whose intended bytes were retained.
    pub(crate) file: BookFile,
    /// Why the bytes were retained.
    pub(crate) reason: RetentionReason,
}

/// The bytes to retain for one file, borrowed from the intent being recovered.
#[derive(Debug, Clone, Copy)]
pub(super) struct RetainedWrite<'a> {
    pub(super) file: BookFile,
    pub(super) reason: RetentionReason,
    pub(super) bytes: &'a str,
}

/// On-disk shape of `record.toml`.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Record {
    schema_version: u32,
    intent: Uuid,
    operation: OperationKind,
    copies: Vec<RecordedCopy>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct RecordedCopy {
    file: BookFile,
    reason: RetentionReason,
}

/// Reads `schema_version` alone so another version is told apart from damage.
#[derive(Deserialize)]
struct VersionProbe {
    schema_version: i64,
}

/// Creates `path` if absent and fsyncs its parent; an existing entry must be a
/// real directory. A symlink or file there is [`Error::CorruptJournal`]: the
/// retained area is Stesura's own, so a foreign entry in its place is damage
/// that recovery must not write around.
fn ensure_directory(path: &Path) -> Result<()> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.file_type().is_dir() => return Ok(()),
        Ok(_) => return Err(Error::CorruptJournal),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(error.into()),
    }
    fs::create_dir(path)?;
    if let Some(parent) = path.parent() {
        sync_directory(parent)?;
    }
    Ok(())
}

/// Publishes `bytes` at `path` without ever replacing an existing entry.
/// An existing regular file with the same bytes is reused; anything else there
/// is [`Error::ExternalChange`] and is left untouched.
fn write_noclobber(path: &Path, bytes: &[u8]) -> Result<()> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.file_type().is_file() => {
            if fs::read(path)? == bytes {
                return Ok(());
            }
            return Err(Error::ExternalChange);
        }
        Ok(_) => return Err(Error::ExternalChange),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(error.into()),
    }
    let Some(parent) = path.parent() else {
        return Err(Error::InvalidBook);
    };
    let file = prepared_file(parent, bytes)?;
    match file.persist_noclobber(path) {
        Ok(_) => {}
        Err(error) if error.error.kind() == io::ErrorKind::AlreadyExists => {
            return Err(Error::ExternalChange);
        }
        Err(error) => return Err(error.error.into()),
    }
    Ok(sync_directory(parent)?)
}

/// Retains the bytes of `copies` for `intent` below `book_dir`, then records them.
///
/// Every copy is published no-clobber at `conflicts/<intent>/<BookFile path>`
/// and followed by the fault point `RetainedWritten(j)`; `record.toml` is
/// published last, followed by `RetainedRecorded`. Running it again after an
/// interruption reuses the identical copies and finishes the rest.
///
/// # Errors
///
/// [`Error::CorruptJournal`] when `conflicts` or a directory below it is a symlink
/// or not a directory (nothing is written); [`Error::ExternalChange`] when a retained path already holds
/// different bytes (it is not modified); [`Error::Serialization`] when the record
/// cannot be encoded; [`Error::Io`] for any OS failure. Copies already written stay.
pub(super) fn retain(book_dir: &Path, intent: &Intent, copies: &[RetainedWrite<'_>]) -> Result<()> {
    let conflicts = book_dir.join(CONFLICTS_DIR);
    ensure_directory(&conflicts)?;
    let retained_dir = conflicts.join(intent.id.hyphenated().to_string());
    ensure_directory(&retained_dir)?;
    for (index, copy) in copies.iter().enumerate() {
        let relative = copy.file.relative_path();
        let mut directory = retained_dir.clone();
        if let Some(parent) = relative.parent() {
            // Walk the mirrored directories one level at a time so each is
            // checked (and created) before anything is written inside it.
            for component in parent.components() {
                if let Component::Normal(name) = component {
                    directory.push(name);
                    ensure_directory(&directory)?;
                }
            }
        }
        write_noclobber(&retained_dir.join(&relative), copy.bytes.as_bytes())?;
        fault::reach(FaultPoint::RetainedWritten(index))?;
    }
    let record = Record {
        schema_version: SCHEMA_VERSION,
        intent: intent.id,
        operation: intent.operation,
        copies: copies
            .iter()
            .map(|copy| RecordedCopy {
                file: copy.file,
                reason: copy.reason,
            })
            .collect(),
    };
    let source = toml::to_string(&record).map_err(|_| Error::Serialization)?;
    write_noclobber(&retained_dir.join(RECORD_NAME), source.as_bytes())?;
    fault::reach(FaultPoint::RetainedRecorded)?;
    Ok(())
}

/// Reads and validates `record.toml` of the retained directory `dir`, which is
/// named `intent`. `Ok(None)` when there is no record yet.
fn read_record(dir: &Path, intent: Uuid) -> Result<Option<Record>> {
    let path = dir.join(RECORD_NAME);
    match fs::symlink_metadata(&path) {
        Ok(metadata) if metadata.file_type().is_file() => {}
        Ok(_) => return Err(Error::CorruptJournal),
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.into()),
    }
    let source = String::from_utf8(fs::read(&path)?).map_err(|_| Error::CorruptJournal)?;
    let probe: VersionProbe = toml::from_str(&source).map_err(|_| Error::CorruptJournal)?;
    if probe.schema_version < 0 {
        return Err(Error::CorruptJournal);
    }
    if probe.schema_version != i64::from(SCHEMA_VERSION) {
        return Err(Error::UnsupportedVersion);
    }
    let record: Record = toml::from_str(&source).map_err(|_| Error::CorruptJournal)?;
    // The record must describe the directory it sits in, once per file.
    let mut files = std::collections::HashSet::new();
    let each_file_once = record.copies.iter().all(|copy| files.insert(copy.file));
    if record.intent != intent || !each_file_once {
        return Err(Error::CorruptJournal);
    }
    Ok(Some(record))
}

impl Library {
    /// Lists the retained copies of book `id`, ordered by intent identifier and
    /// then by the order in which the copies were written.
    ///
    /// Entries of `conflicts` that are not directories named by a UUID are
    /// not Stesura's and are ignored. A directory without `record.toml` is a
    /// retention whose recovery is still pending and is skipped. A book with no
    /// `conflicts` directory has no copies.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidBook`] when the book directory is not a directory or
    /// `conflicts` is a symlink or file; [`Error::CorruptJournal`] for a malformed or
    /// non-regular record; [`Error::UnsupportedVersion`] for a record of another
    /// version; [`Error::Io`] for OS failures.
    pub fn retained_copies(&self, id: Uuid) -> Result<Vec<RetainedCopy>> {
        let book_dir = self.books.join(id.to_string());
        directory(&book_dir)?;
        let conflicts = book_dir.join(CONFLICTS_DIR);
        match fs::symlink_metadata(&conflicts) {
            Ok(metadata) if metadata.file_type().is_dir() => {}
            Ok(_) => return Err(Error::InvalidBook),
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(error) => return Err(error.into()),
        }
        // Collect the intent directories first: directory order is arbitrary
        // and the listing order is part of the contract.
        let mut intents = Vec::new();
        for entry in fs::read_dir(&conflicts)? {
            let entry = entry?;
            let Some(intent) = entry
                .file_name()
                .to_str()
                .and_then(|n| Uuid::parse_str(n).ok())
            else {
                continue;
            };
            if entry.file_type()?.is_dir() {
                intents.push(intent);
            }
        }
        intents.sort_unstable();
        let mut copies = Vec::new();
        for intent in intents {
            let dir = conflicts.join(intent.hyphenated().to_string());
            let Some(record) = read_record(&dir, intent)? else {
                continue;
            };
            copies.extend(record.copies.into_iter().map(|recorded| RetainedCopy {
                intent,
                file: recorded.file,
                reason: recorded.reason,
            }));
        }
        Ok(copies)
    }

    /// Reads the retained bytes of `copy` of book `id` as text.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidLocation`] when `copy` is not one of the book's retained
    /// copies; [`Error::InvalidEncoding`] when the bytes are not UTF-8;
    /// [`Error::CorruptJournal`] when the copy is not a regular file; every error of
    /// [`Library::retained_copies`]; [`Error::Io`] for OS failures.
    pub fn read_retained(&self, id: Uuid, copy: &RetainedCopy) -> Result<String> {
        if !self.retained_copies(id)?.contains(copy) {
            return Err(Error::InvalidLocation);
        }
        let path = self
            .books
            .join(id.to_string())
            .join(CONFLICTS_DIR)
            .join(copy.intent.hyphenated().to_string())
            .join(copy.file.relative_path());
        if !fs::symlink_metadata(&path)?.file_type().is_file() {
            return Err(Error::CorruptJournal);
        }
        String::from_utf8(fs::read(&path)?).map_err(|_| Error::InvalidEncoding)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::journal::record::FileWrite;
    use std::os::unix::fs::symlink;

    fn library() -> (tempfile::TempDir, Library, Uuid, std::path::PathBuf) {
        let root = tempfile::tempdir().unwrap();
        let library = Library::open(root.path()).unwrap();
        let id = library
            .create("Retained", "it-IT")
            .unwrap()
            .manifest
            .book
            .id;
        let dir = root.path().join("books").join(id.to_string());
        (root, library, id, dir)
    }

    fn intent_with_id(id: u128) -> Intent {
        let mut intent = Intent::new(
            OperationKind::Text,
            vec![FileWrite {
                file: BookFile::Manifest,
                before: Some("a".into()),
                after: Some("b".into()),
            }],
        );
        intent.id = Uuid::from_u128(id);
        intent
    }

    fn copy(file: BookFile, reason: RetentionReason, bytes: &str) -> RetainedWrite<'_> {
        RetainedWrite {
            file,
            reason,
            bytes,
        }
    }

    fn retained_dir(book: &Path, intent: &Intent) -> std::path::PathBuf {
        book.join("conflicts").join(intent.id.to_string())
    }

    #[test]
    fn copy_path_mirrors_the_book_file_path() {
        let (_root, _library, _id, book) = library();
        let intent = intent_with_id(1);
        let chapter = Uuid::new_v4();
        let note = Uuid::new_v4();
        retain(
            &book,
            &intent,
            &[
                copy(
                    BookFile::Chapter(chapter),
                    RetentionReason::Diverged,
                    "caffè\n",
                ),
                copy(BookFile::Note(note), RetentionReason::NotApplied, "nota"),
                copy(BookFile::Manifest, RetentionReason::Applied, "m"),
            ],
        )
        .unwrap();
        let dir = retained_dir(&book, &intent);
        assert_eq!(
            fs::read_to_string(dir.join(format!("manuscript/{chapter}.md"))).unwrap(),
            "caffè\n"
        );
        assert_eq!(
            fs::read_to_string(dir.join(format!("notes/{note}.md"))).unwrap(),
            "nota"
        );
        assert_eq!(fs::read_to_string(dir.join("book.toml")).unwrap(), "m");
        assert!(dir.join("record.toml").is_file());
    }

    #[test]
    fn identical_second_write_is_reused() {
        let (_root, _library, _id, book) = library();
        let intent = intent_with_id(1);
        let copies = [copy(BookFile::Manifest, RetentionReason::Diverged, "same")];
        retain(&book, &intent, &copies).unwrap();
        retain(&book, &intent, &copies).unwrap();
        let dir = retained_dir(&book, &intent);
        assert_eq!(fs::read_to_string(dir.join("book.toml")).unwrap(), "same");
    }

    #[test]
    fn different_bytes_are_an_external_change_and_stay_untouched() {
        let (_root, _library, _id, book) = library();
        let intent = intent_with_id(1);
        retain(
            &book,
            &intent,
            &[copy(BookFile::Manifest, RetentionReason::Diverged, "first")],
        )
        .unwrap();
        let result = retain(
            &book,
            &intent,
            &[copy(BookFile::Manifest, RetentionReason::Diverged, "other")],
        );
        assert!(matches!(result, Err(Error::ExternalChange)), "{result:?}");
        let dir = retained_dir(&book, &intent);
        assert_eq!(fs::read_to_string(dir.join("book.toml")).unwrap(), "first");
    }

    #[test]
    fn record_is_written_last_and_a_rerun_finishes() {
        let (_root, library, id, book) = library();
        let intent = intent_with_id(1);
        let chapter = Uuid::new_v4();
        let copies = [
            copy(BookFile::Chapter(chapter), RetentionReason::Diverged, "x"),
            copy(BookFile::Manifest, RetentionReason::NotApplied, "y"),
        ];
        fault::fail_at(1);
        let result = retain(&book, &intent, &copies);
        assert!(matches!(result, Err(Error::Io(_))), "{result:?}");
        let dir = retained_dir(&book, &intent);
        assert!(dir.join(format!("manuscript/{chapter}.md")).is_file());
        assert!(!dir.join("record.toml").exists());
        assert!(library.retained_copies(id).unwrap().is_empty());

        retain(&book, &intent, &copies).unwrap();
        assert!(dir.join("record.toml").is_file());
        assert_eq!(library.retained_copies(id).unwrap().len(), 2);
    }

    #[test]
    fn failure_after_the_record_is_rerun_safely() {
        let (_root, library, id, book) = library();
        let intent = intent_with_id(1);
        let copies = [copy(BookFile::Manifest, RetentionReason::Diverged, "y")];
        fault::fail_at(2);
        assert!(matches!(retain(&book, &intent, &copies), Err(Error::Io(_))));
        assert_eq!(fault::points(), 2);
        retain(&book, &intent, &copies).unwrap();
        assert_eq!(library.retained_copies(id).unwrap().len(), 1);
    }

    #[test]
    fn copies_are_ordered_by_intent_then_write_order_and_half_written_is_skipped() {
        let (_root, library, id, book) = library();
        let (low, high, half) = (intent_with_id(1), intent_with_id(2), intent_with_id(3));
        let chapter = Uuid::new_v4();
        // Retain the higher id first: listing order must not be creation order.
        retain(
            &book,
            &high,
            &[copy(BookFile::Manifest, RetentionReason::Diverged, "h")],
        )
        .unwrap();
        retain(
            &book,
            &low,
            &[
                copy(BookFile::Chapter(chapter), RetentionReason::Applied, "c"),
                copy(BookFile::Manifest, RetentionReason::NotApplied, "m"),
            ],
        )
        .unwrap();
        fs::create_dir_all(retained_dir(&book, &half)).unwrap();
        fs::create_dir(book.join("conflicts").join("not-a-uuid")).unwrap();

        let listed = library.retained_copies(id).unwrap();
        assert_eq!(
            listed,
            vec![
                RetainedCopy {
                    intent: low.id,
                    file: BookFile::Chapter(chapter),
                    reason: RetentionReason::Applied
                },
                RetainedCopy {
                    intent: low.id,
                    file: BookFile::Manifest,
                    reason: RetentionReason::NotApplied
                },
                RetainedCopy {
                    intent: high.id,
                    file: BookFile::Manifest,
                    reason: RetentionReason::Diverged
                },
            ]
        );
    }

    #[test]
    fn book_without_conflicts_has_no_copies() {
        let (_root, library, id, _book) = library();
        assert!(library.retained_copies(id).unwrap().is_empty());
    }

    #[test]
    fn malformed_and_other_version_records_are_typed() {
        let (_root, library, id, book) = library();
        let intent = intent_with_id(1);
        let dir = retained_dir(&book, &intent);
        fs::create_dir_all(&dir).unwrap();
        let record = dir.join("record.toml");
        for malformed in [
            "not toml [",
            "schema_version = 2\n",
            "schema_version = -1\n",
        ] {
            fs::write(&record, malformed).unwrap();
            let result = library.retained_copies(id);
            assert!(
                matches!(result, Err(Error::CorruptJournal)),
                "{malformed}: {result:?}"
            );
        }
        fs::write(&record, [0xff, 0xfe]).unwrap();
        assert!(matches!(
            library.retained_copies(id),
            Err(Error::CorruptJournal)
        ));
        fs::write(
            &record,
            format!(
                "schema_version = 3\nintent = \"{}\"\noperation = \"text\"\ncopies = []\n",
                intent.id
            ),
        )
        .unwrap();
        assert!(matches!(
            library.retained_copies(id),
            Err(Error::UnsupportedVersion)
        ));
        // A record that names another intent than its directory is not trusted.
        fs::write(
            &record,
            format!(
                "schema_version = 2\nintent = \"{}\"\noperation = \"text\"\ncopies = []\n",
                Uuid::from_u128(9)
            ),
        )
        .unwrap();
        assert!(matches!(
            library.retained_copies(id),
            Err(Error::CorruptJournal)
        ));
    }

    #[test]
    fn read_retained_returns_exact_bytes_and_typed_failures() {
        let (_root, library, id, book) = library();
        let intent = intent_with_id(1);
        retain(
            &book,
            &intent,
            &[copy(
                BookFile::Manifest,
                RetentionReason::Diverged,
                "caffè \u{1F600}\n",
            )],
        )
        .unwrap();
        let known = library.retained_copies(id).unwrap().remove(0);
        assert_eq!(
            library.read_retained(id, &known).unwrap(),
            "caffè \u{1F600}\n"
        );

        let unknown = RetainedCopy {
            file: BookFile::Note(Uuid::from_u128(9)),
            ..known
        };
        assert!(matches!(
            library.read_retained(id, &unknown),
            Err(Error::InvalidLocation)
        ));

        fs::write(retained_dir(&book, &intent).join("book.toml"), [0xff, 0xfe]).unwrap();
        assert!(matches!(
            library.read_retained(id, &known),
            Err(Error::InvalidEncoding)
        ));
    }

    #[test]
    fn symlinked_conflicts_directory_is_refused() {
        let (root, library, id, book) = library();
        let outside = root.path().join("outside");
        fs::create_dir(&outside).unwrap();
        symlink(&outside, book.join("conflicts")).unwrap();
        let result = retain(
            &book,
            &intent_with_id(1),
            &[copy(BookFile::Manifest, RetentionReason::Diverged, "x")],
        );
        assert!(matches!(result, Err(Error::CorruptJournal)), "{result:?}");
        assert!(matches!(
            library.retained_copies(id),
            Err(Error::InvalidBook)
        ));
        assert_eq!(fs::read_dir(&outside).unwrap().count(), 0);
    }

    #[test]
    fn no_storage_code_removes_or_renames_a_retained_path() {
        let storage = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/storage");
        let mut pending = vec![storage];
        let mut scanned = 0;
        // Walk every source file below storage/, one directory at a time.
        while let Some(dir) = pending.pop() {
            for entry in fs::read_dir(&dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    pending.push(path);
                    continue;
                }
                let text = fs::read_to_string(&path).unwrap();
                // Only production code: tests may clean up their own fixtures.
                let production = text.split("#[cfg(test)]").next().unwrap();
                scanned += 1;
                for line in production.lines() {
                    let mutates = ["remove_file(", "remove_dir", "rename("]
                        .iter()
                        .any(|call| line.contains(call));
                    let retained = [
                        "conflicts",
                        "CONFLICTS",
                        "retain",
                        "record.toml",
                        "RECORD_NAME",
                    ]
                    .iter()
                    .any(|word| line.contains(word));
                    assert!(!(mutates && retained), "{path:?}: {line}");
                }
            }
        }
        assert!(scanned > 5);
        let own = fs::read_to_string(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("src/storage/journal/retained.rs"),
        )
        .unwrap();
        let production = own.split("#[cfg(test)]").next().unwrap();
        for call in ["remove_file(", "remove_dir", "rename("] {
            assert!(!production.contains(call), "retained.rs uses {call}");
        }
    }
}
