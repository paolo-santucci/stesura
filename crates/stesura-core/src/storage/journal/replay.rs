//! Roll-forward replay of a journal intent: classify each write against the
//! disk, apply the pending ones idempotently, or keep both versions when a
//! destination diverged (FR-13, FR-16, FR-17, FR-21, FR-22, AD-05, AD-06).
//!
//! The module decides and applies; it does not stage or clear the record
//! (that is the recovery entry point's job) and never calls a per-kind
//! validator. Classification reads the disk and writes nothing. Either every
//! pending write is applied, manifest last, or nothing is applied and the
//! intended bytes of every write are retained beside the book, so a diverged
//! destination is never overwritten.

use super::fault::{self, FaultPoint};
use super::record::{FileWrite, Intent};
use super::retained::{retain, RetainedWrite, RetentionReason};
use crate::storage::book_file::BookFile;
use crate::storage::{prepared_file, sync_directory};
use crate::{Error, Result};
use std::fs;
use std::io;
use std::path::Path;

/// What recovering a book's journal did.
#[allow(dead_code)] // Used by the recovery entry point added in a later M4 task.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RecoveryOutcome {
    /// There was no intent to recover.
    NothingPending,
    /// The intent was rolled forward; every destination now holds its after text.
    Replayed,
    /// A destination diverged: nothing was applied and the intended bytes of
    /// `retained` writes were kept in the book's conflicts area.
    KeptBoth { retained: usize },
}

/// How one destination relates to its write.
#[allow(dead_code)] // Used by the recovery entry point added in a later M4 task.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum WriteState {
    /// The disk already holds the after text.
    Applied,
    /// The disk holds the before text (or is absent where a before exists).
    Pending,
    /// The disk holds neither.
    Diverged,
}

/// Classifies one write against what the destination holds (`None` when it
/// is absent). Reads nothing and writes nothing.
///
/// The after text wins when both match; an absent destination whose write has
/// a before text is still pending (the file was deleted outside, EC-30), and
/// anything else, including bytes that are not UTF-8, is diverged.
#[allow(dead_code)] // Used by the recovery entry point added in a later M4 task.
pub(super) fn classify(write: &FileWrite, disk: Option<&[u8]>) -> WriteState {
    let after = write.after.as_deref().map(str::as_bytes);
    let before = write.before.as_deref().map(str::as_bytes);
    if disk == after {
        return WriteState::Applied;
    }
    if disk == before || (disk.is_none() && before.is_some()) {
        return WriteState::Pending;
    }
    WriteState::Diverged
}

/// Reads the bytes of `file` below `book_dir`; `Ok(None)` when it (or its
/// parent directory) is absent. Never follows a symlink.
///
/// # Errors
///
/// [`Error::InvalidBook`] when the file or its parent directory is not a
/// regular file or directory (a symlink counts); [`Error::Io`] otherwise.
fn read_destination(book_dir: &Path, file: BookFile) -> Result<Option<Vec<u8>>> {
    let path = book_dir.join(file.relative_path());
    if let Some(parent) = path.parent().filter(|parent| *parent != book_dir) {
        match fs::symlink_metadata(parent) {
            Ok(metadata) if metadata.file_type().is_dir() => {}
            Ok(_) => return Err(Error::InvalidBook),
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error.into()),
        }
    }
    match fs::symlink_metadata(&path) {
        Ok(metadata) if metadata.file_type().is_file() => Ok(Some(fs::read(&path)?)),
        Ok(_) => Err(Error::InvalidBook),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error.into()),
    }
}

/// Publishes one pending write: stage beside the destination, re-check that
/// the destination still holds the before text, rename (or remove) it and
/// fsync the directory. Fault points follow the staging and the publication.
///
/// # Errors
///
/// [`Error::ExternalChange`] when the destination diverged since
/// classification (the write is not applied); [`Error::InvalidBook`] for a
/// non-regular destination; [`Error::Io`] otherwise. A staged temporary file
/// is dropped on any early return.
fn publish(book_dir: &Path, index: usize, write: &FileWrite) -> Result<()> {
    let manifest = write.file == BookFile::Manifest;
    let path = book_dir.join(write.file.relative_path());
    let Some(parent) = path.parent() else {
        return Err(Error::InvalidBook);
    };
    let staged = match &write.after {
        Some(after) => {
            if !parent.exists() {
                fs::create_dir(parent)?;
                sync_directory(book_dir)?;
            }
            Some(prepared_file(parent, after.as_bytes())?)
        }
        None => None,
    };
    fault::reach(if manifest {
        FaultPoint::ManifestStaged
    } else {
        FaultPoint::WriteStaged(index)
    })?;

    let disk = read_destination(book_dir, write.file)?;
    match (classify(write, disk.as_deref()), staged) {
        (WriteState::Diverged, _) => return Err(Error::ExternalChange),
        (WriteState::Pending, Some(staged)) => {
            staged.persist(&path).map_err(|error| error.error)?;
            sync_directory(parent)?;
        }
        (WriteState::Pending, None) => {
            fs::remove_file(&path)?;
            sync_directory(parent)?;
        }
        // Someone else already published the after text; nothing left to do.
        (WriteState::Applied, _) => {}
    }
    fault::reach(if manifest {
        FaultPoint::ManifestPublished
    } else {
        FaultPoint::WritePublished(index)
    })?;
    Ok(())
}

/// Replays `intent` in `book_dir` and leaves the intent record in place.
///
/// Every destination is classified first. With no divergence the pending
/// writes are published in intent order (the manifest, last in the intent, is
/// the commit point); replaying again, or after an interruption at any fault
/// point, converges to the same bytes. With any divergence nothing is applied
/// and the after text of every write that has one is retained, so both
/// versions survive; rerunning that is also safe.
///
/// # Errors
///
/// [`Error::InvalidBook`] when a destination is not a regular file;
/// [`Error::ExternalChange`] when a destination diverges between
/// classification and publication, or a retained copy differs; the retention
/// errors of [`retain`]; [`Error::Io`] for OS failures.
#[allow(dead_code)] // Used by the recovery entry point added in a later M4 task.
pub(super) fn apply(book_dir: &Path, intent: &Intent) -> Result<RecoveryOutcome> {
    let mut states = Vec::with_capacity(intent.writes.len());
    for write in &intent.writes {
        let disk = read_destination(book_dir, write.file)?;
        states.push(classify(write, disk.as_deref()));
    }

    if !states.contains(&WriteState::Diverged) {
        for (index, (write, state)) in intent.writes.iter().zip(&states).enumerate() {
            if *state == WriteState::Pending {
                publish(book_dir, index, write)?;
            }
        }
        return Ok(RecoveryOutcome::Replayed);
    }

    let mut copies = Vec::new();
    for (write, state) in intent.writes.iter().zip(&states) {
        let Some(bytes) = write.after.as_deref() else {
            continue;
        };
        let reason = match state {
            WriteState::Applied => RetentionReason::Applied,
            WriteState::Pending => RetentionReason::NotApplied,
            WriteState::Diverged => RetentionReason::Diverged,
        };
        copies.push(RetainedWrite {
            file: write.file,
            reason,
            bytes,
        });
    }
    retain(book_dir, intent, &copies)?;
    Ok(RecoveryOutcome::KeptBoth {
        retained: copies.len(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::journal::record::OperationKind;
    use uuid::Uuid;

    struct Fixture {
        _root: tempfile::TempDir,
        book: std::path::PathBuf,
        chapters: [Uuid; 2],
    }

    fn fixture() -> Fixture {
        let root = tempfile::tempdir().unwrap();
        let book = root.path().join("book");
        fs::create_dir_all(book.join("manuscript")).unwrap();
        Fixture {
            _root: root,
            book,
            chapters: [Uuid::new_v4(), Uuid::new_v4()],
        }
    }

    impl Fixture {
        fn path(&self, file: BookFile) -> std::path::PathBuf {
            self.book.join(file.relative_path())
        }

        /// Two chapter writes and the manifest, each "old-N" to "new-N".
        fn intent(&self) -> Intent {
            let write = |file, n: usize| FileWrite {
                file,
                before: Some(format!("old-{n}")),
                after: Some(format!("new-{n}")),
            };
            Intent::new(
                OperationKind::Text,
                vec![
                    write(BookFile::Chapter(self.chapters[0]), 0),
                    write(BookFile::Chapter(self.chapters[1]), 1),
                    write(BookFile::Manifest, 2),
                ],
            )
        }

        fn files(&self, intent: &Intent) -> Vec<BookFile> {
            intent.writes.iter().map(|w| w.file).collect()
        }

        fn put_all(&self, intent: &Intent, text: impl Fn(&FileWrite) -> &Option<String>) {
            for write in &intent.writes {
                fs::write(self.path(write.file), text(write).as_deref().unwrap()).unwrap();
            }
        }

        fn snapshot(&self, intent: &Intent) -> Vec<Option<String>> {
            self.files(intent)
                .into_iter()
                .map(|file| fs::read_to_string(self.path(file)).ok())
                .collect()
        }
    }

    fn afters(intent: &Intent) -> Vec<Option<String>> {
        intent.writes.iter().map(|w| w.after.clone()).collect()
    }

    #[test]
    fn classify_covers_every_relation() {
        let write = FileWrite {
            file: BookFile::Manifest,
            before: Some("old".into()),
            after: Some("new".into()),
        };
        assert_eq!(classify(&write, Some(b"new")), WriteState::Applied);
        assert_eq!(classify(&write, Some(b"old")), WriteState::Pending);
        assert_eq!(classify(&write, None), WriteState::Pending);
        assert_eq!(classify(&write, Some(b"other")), WriteState::Diverged);
        assert_eq!(classify(&write, Some(&[0xff, 0xfe])), WriteState::Diverged);
        let creation = FileWrite {
            before: None,
            ..write.clone()
        };
        assert_eq!(classify(&creation, None), WriteState::Pending);
        assert_eq!(classify(&creation, Some(b"old")), WriteState::Diverged);
        let removal = FileWrite {
            after: None,
            ..write
        };
        assert_eq!(classify(&removal, None), WriteState::Applied);
        assert_eq!(classify(&removal, Some(b"old")), WriteState::Pending);
    }

    #[test]
    fn pending_intent_is_replayed_and_replay_is_idempotent() {
        let fx = fixture();
        let intent = fx.intent();
        fx.put_all(&intent, |w| &w.before);
        for _ in 0..3 {
            assert_eq!(apply(&fx.book, &intent).unwrap(), RecoveryOutcome::Replayed);
            assert_eq!(fx.snapshot(&intent), afters(&intent));
        }
    }

    #[test]
    fn already_applied_intent_writes_nothing() {
        let fx = fixture();
        let intent = fx.intent();
        fx.put_all(&intent, |w| &w.after);
        fault::fail_at(usize::MAX);
        assert_eq!(apply(&fx.book, &intent).unwrap(), RecoveryOutcome::Replayed);
        assert_eq!(fault::points(), 0);
        assert_eq!(fx.snapshot(&intent), afters(&intent));
    }

    #[test]
    fn deleted_destination_is_recreated() {
        let fx = fixture();
        let intent = fx.intent();
        fx.put_all(&intent, |w| &w.before);
        fs::remove_file(fx.path(BookFile::Chapter(fx.chapters[0]))).unwrap();
        assert_eq!(apply(&fx.book, &intent).unwrap(), RecoveryOutcome::Replayed);
        assert_eq!(fx.snapshot(&intent), afters(&intent));
    }

    #[test]
    fn diverged_chapter_keeps_both_versions_and_applies_nothing() {
        let fx = fixture();
        let intent = fx.intent();
        fx.put_all(&intent, |w| &w.before);
        fs::write(fx.path(BookFile::Chapter(fx.chapters[0])), "edited outside").unwrap();
        let before = fx.snapshot(&intent);
        let outcome = apply(&fx.book, &intent).unwrap();
        assert_eq!(outcome, RecoveryOutcome::KeptBoth { retained: 3 });
        assert_eq!(fx.snapshot(&intent), before);
        let dir = fx
            .book
            .join("conflicts")
            .join(intent.id.hyphenated().to_string());
        for write in &intent.writes {
            let kept = fs::read_to_string(dir.join(write.file.relative_path())).unwrap();
            assert_eq!(Some(kept), write.after);
        }
        // A second run reaches the same outcome from the same state.
        assert_eq!(apply(&fx.book, &intent).unwrap(), outcome);
    }

    #[test]
    fn directory_destination_is_an_invalid_book() {
        let fx = fixture();
        let intent = fx.intent();
        fx.put_all(&intent, |w| &w.before);
        let chapter = fx.path(BookFile::Chapter(fx.chapters[1]));
        fs::remove_file(&chapter).unwrap();
        fs::create_dir(&chapter).unwrap();
        let result = apply(&fx.book, &intent);
        assert!(matches!(result, Err(Error::InvalidBook)), "{result:?}");
    }

    #[test]
    fn reach_count_is_two_per_chapter_plus_two_for_the_manifest() {
        let fx = fixture();
        let intent = fx.intent();
        fx.put_all(&intent, |w| &w.before);
        fault::fail_at(usize::MAX);
        apply(&fx.book, &intent).unwrap();
        assert_eq!(fault::points(), 2 * 2 + 2);
    }

    #[test]
    fn interruption_at_every_reach_converges_to_the_uninterrupted_state() {
        let fx = fixture();
        let intent = fx.intent();
        fx.put_all(&intent, |w| &w.before);
        let total = {
            fault::fail_at(usize::MAX);
            apply(&fx.book, &intent).unwrap();
            fault::points()
        };
        let expected = fx.snapshot(&intent);
        assert_eq!(expected, afters(&intent));
        for k in 1..=total {
            fx.put_all(&intent, |w| &w.before);
            fault::fail_at(k);
            let result = apply(&fx.book, &intent);
            assert!(matches!(result, Err(Error::Io(_))), "k={k}: {result:?}");
            fault::fail_at(usize::MAX);
            assert_eq!(
                apply(&fx.book, &intent).unwrap(),
                RecoveryOutcome::Replayed,
                "k={k}"
            );
            assert_eq!(fx.snapshot(&intent), expected, "k={k}");
            let leftovers = fs::read_dir(fx.book.join("manuscript")).unwrap().count();
            assert_eq!(leftovers, 2, "k={k}: temp file left behind");
        }
    }
}
