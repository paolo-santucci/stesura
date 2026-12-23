//! Roll-forward replay of a journal intent: classify each write against the
//! disk, apply the pending ones idempotently, or keep both versions when a
//! destination diverged (FR-13, FR-16, FR-17, FR-21, FR-22, AD-05, AD-06).
//!
//! The module decides and applies; it does not stage or clear the record
//! (that is the recovery entry point's job) and never calls a per-kind
//! validator. Classification reads the disk and writes nothing. Either every
//! pending write is applied, manifest last, or publishing stops at the first
//! divergence and the intended bytes of every write the disk does not hold are
//! retained beside the book, so a diverged destination is never overwritten.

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
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecoveryOutcome {
    /// There was no intent to recover.
    NothingPending,
    /// The intent was rolled forward; every destination now holds its after text.
    Replayed,
    /// A destination diverged: nothing was applied and the intended bytes of
    /// `retained` writes were kept in the book's conflicts area.
    KeptBoth { retained: usize },
}

/// How one destination relates to its write.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum WriteState {
    /// The disk already holds the after text.
    Applied,
    /// The disk holds the before text (or is absent where a before exists).
    Pending,
    /// The disk holds neither.
    Diverged,
}

/// What a destination holds, read without following a link.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Destination {
    /// The file, or its parent directory, does not exist.
    Absent,
    /// A regular file and its bytes (which need not be UTF-8).
    Regular(Vec<u8>),
    /// A symlink, directory, FIFO or other special file, or a parent that is
    /// not a real directory. It is never opened, read or written through.
    Foreign,
}

/// Classifies one write against what its destination holds. Reads nothing and
/// writes nothing.
///
/// The after text wins when both match; an absent destination whose write has
/// a before text is still pending (the file was deleted outside, EC-30), and
/// anything else is diverged: other bytes, bytes that are not UTF-8 and every
/// [`Destination::Foreign`] (FR-52).
pub(super) fn classify(write: &FileWrite, disk: &Destination) -> WriteState {
    let disk = match disk {
        Destination::Foreign => return WriteState::Diverged,
        Destination::Absent => None,
        Destination::Regular(bytes) => Some(bytes.as_slice()),
    };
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

/// Reads what `file` holds below `book_dir`. Never follows a symlink and
/// never opens anything that is not a regular file, so a FIFO cannot block it.
///
/// # Errors
///
/// [`Error::Io`] for an OS failure other than a missing file or directory.
fn read_destination(book_dir: &Path, file: BookFile) -> Result<Destination> {
    let path = book_dir.join(file.relative_path());
    if let Some(parent) = path.parent().filter(|parent| *parent != book_dir) {
        match fs::symlink_metadata(parent) {
            Ok(metadata) if metadata.file_type().is_dir() => {}
            Ok(_) => return Ok(Destination::Foreign),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                return Ok(Destination::Absent)
            }
            Err(error) => return Err(error.into()),
        }
    }
    match fs::symlink_metadata(&path) {
        Ok(metadata) if metadata.file_type().is_file() => {
            Ok(Destination::Regular(fs::read(&path)?))
        }
        Ok(_) => Ok(Destination::Foreign),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Destination::Absent),
        Err(error) => Err(error.into()),
    }
}

/// Classifies every write of `intent` against the disk, in intent order.
///
/// # Errors
///
/// [`Error::Io`] when a destination cannot be inspected.
pub(super) fn classify_all(book_dir: &Path, intent: &Intent) -> Result<Vec<WriteState>> {
    let mut states = Vec::with_capacity(intent.writes.len());
    for write in &intent.writes {
        let disk = read_destination(book_dir, write.file)?;
        states.push(classify(write, &disk));
    }
    Ok(states)
}

/// How publishing one write ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Published {
    /// The destination now holds the after text (or no longer exists).
    Done,
    /// The destination diverged since classification; nothing was published.
    Diverged,
}

/// Publishes one pending write: check the destination, stage beside it,
/// re-check that it still holds the before text, rename (or remove) it and
/// fsync the directory. Fault points follow the staging and the publication.
///
/// The first check comes before staging so that nothing is staged inside a
/// parent that became a symlink; the second covers the time spent staging.
///
/// # Errors
///
/// [`Error::Io`] for OS failures. A staged temporary file is dropped on any
/// early return, and a divergence is [`Published::Diverged`], not an error.
fn publish(book_dir: &Path, index: usize, write: &FileWrite) -> Result<Published> {
    let manifest = write.file == BookFile::Manifest;
    let path = book_dir.join(write.file.relative_path());
    let Some(parent) = path.parent() else {
        return Err(Error::InvalidBook);
    };
    let disk = read_destination(book_dir, write.file)?;
    if classify(write, &disk) == WriteState::Diverged {
        return Ok(Published::Diverged);
    }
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
    match (classify(write, &disk), staged) {
        (WriteState::Diverged, _) => return Ok(Published::Diverged),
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
    Ok(Published::Done)
}

/// Keeps both versions: leaves every file on disk as found and retains the
/// intended bytes of the unfinished remainder of the intent.
///
/// Every write is classified afresh, so the writes published before the
/// divergence read as applied. Those form a prefix of the intent whose bytes
/// are already on disk, so they are not retained; every write from the first
/// one that is not applied on is retained, whatever its own state, so the
/// remainder survives whole. A removal has no bytes to keep: a diverged
/// removal retains nothing and leaves its file (OQ-31, an explicit exception
/// to FR-51). Rerunning after an interruption classifies the same disk and
/// retains the same copies.
///
/// # Errors
///
/// The retention errors of [`retain`] ([`Error::CorruptJournal`] when
/// `conflicts` is not a real directory, [`Error::ExternalChange`] when a
/// retained copy differs); [`Error::Io`] for OS failures.
fn keep_both(book_dir: &Path, intent: &Intent) -> Result<RecoveryOutcome> {
    let states = classify_all(book_dir, intent)?;
    let published = states
        .iter()
        .take_while(|state| **state == WriteState::Applied)
        .count();
    let mut copies = Vec::new();
    for (write, state) in intent.writes.iter().zip(&states).skip(published) {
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

/// Resolves `intent` given the `states` its writes were classified in: with
/// no divergence the pending writes are published in intent order (the
/// manifest, last in the intent, is the commit point); a divergence found
/// before, or while, publishing stops publishing and keeps both versions.
///
/// `states` is a parameter, not read here, so that a test can hand over a
/// classification that went stale before publishing (FR-53).
///
/// # Errors
///
/// The errors of [`keep_both`]; [`Error::Io`] for OS failures.
fn resolve(book_dir: &Path, intent: &Intent, states: &[WriteState]) -> Result<RecoveryOutcome> {
    if states.contains(&WriteState::Diverged) {
        return keep_both(book_dir, intent);
    }
    for (index, (write, state)) in intent.writes.iter().zip(states).enumerate() {
        if *state != WriteState::Pending {
            continue;
        }
        if publish(book_dir, index, write)? == Published::Diverged {
            return keep_both(book_dir, intent);
        }
    }
    Ok(RecoveryOutcome::Replayed)
}

/// Replays `intent` in `book_dir` and leaves the intent record in place.
///
/// Every destination is classified first; a symlink (file or parent),
/// directory, FIFO or non-UTF-8 file is diverged and never read through. With
/// no divergence the pending writes are published in intent order, and
/// replaying again, or after an interruption at any fault point, converges to
/// the same bytes. With a divergence, found at any time, publishing stops and
/// both versions are kept (see [`keep_both`]); rerunning that is also safe.
///
/// # Errors
///
/// [`Error::CorruptJournal`] when `conflicts` is not a real directory (the
/// caller keeps the intent); [`Error::ExternalChange`] when a retained copy
/// differs; the other retention errors of [`retain`]; [`Error::Io`] for OS
/// failures.
pub(super) fn apply(book_dir: &Path, intent: &Intent) -> Result<RecoveryOutcome> {
    let states = classify_all(book_dir, intent)?;
    resolve(book_dir, intent, &states)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::journal::record::OperationKind;
    use std::os::unix::fs::{symlink, FileTypeExt};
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
        let regular = |bytes: &[u8]| Destination::Regular(bytes.to_vec());
        assert_eq!(classify(&write, &regular(b"new")), WriteState::Applied);
        assert_eq!(classify(&write, &regular(b"old")), WriteState::Pending);
        assert_eq!(classify(&write, &Destination::Absent), WriteState::Pending);
        assert_eq!(classify(&write, &regular(b"other")), WriteState::Diverged);
        assert_eq!(
            classify(&write, &regular(&[0xff, 0xfe])),
            WriteState::Diverged
        );
        assert_eq!(
            classify(&write, &Destination::Foreign),
            WriteState::Diverged
        );
        let creation = FileWrite {
            before: None,
            ..write.clone()
        };
        assert_eq!(
            classify(&creation, &Destination::Absent),
            WriteState::Pending
        );
        assert_eq!(classify(&creation, &regular(b"old")), WriteState::Diverged);
        let removal = FileWrite {
            after: None,
            ..write
        };
        assert_eq!(
            classify(&removal, &Destination::Absent),
            WriteState::Applied
        );
        assert_eq!(classify(&removal, &regular(b"old")), WriteState::Pending);
        assert_eq!(
            classify(&removal, &Destination::Foreign),
            WriteState::Diverged
        );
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

    /// Recovers the fixture intent after `damage` replaced the first
    /// chapter's destination, and checks the keep-both contract that holds for
    /// every kind of damage: nothing is published, the other destinations keep
    /// their before text and every intended text is retained (FR-51, FR-52).
    fn recover_damaged(damage: impl FnOnce(&Fixture, &Path)) -> Fixture {
        let fx = fixture();
        let intent = fx.intent();
        fx.put_all(&intent, |w| &w.before);
        damage(&fx, &fx.path(BookFile::Chapter(fx.chapters[0])));
        let outcome = apply(&fx.book, &intent).unwrap();
        assert_eq!(outcome, RecoveryOutcome::KeptBoth { retained: 3 });
        let kept = fx
            .book
            .join("conflicts")
            .join(intent.id.hyphenated().to_string())
            .join(BookFile::Chapter(fx.chapters[0]).relative_path());
        assert_eq!(fs::read_to_string(kept).unwrap(), "new-0");
        assert_eq!(
            fs::read_to_string(fx.path(BookFile::Chapter(fx.chapters[1]))).unwrap(),
            "old-1"
        );
        assert_eq!(
            fs::read_to_string(fx.path(BookFile::Manifest)).unwrap(),
            "old-2"
        );
        fx
    }

    #[test]
    fn symlinked_destination_is_kept_both_and_never_read_through() {
        let outside = tempfile::tempdir().unwrap();
        let target = outside.path().join("target.md");
        // The target holds the before text: reading through the link would
        // classify the write as pending and publish through it.
        fs::write(&target, "old-0").unwrap();
        let fx = recover_damaged(|_, first| {
            fs::remove_file(first).unwrap();
            symlink(&target, first).unwrap();
        });
        let first = fx.path(BookFile::Chapter(fx.chapters[0]));
        assert!(fs::symlink_metadata(&first)
            .unwrap()
            .file_type()
            .is_symlink());
        assert_eq!(fs::read_link(&first).unwrap(), target);
        assert_eq!(fs::read_to_string(&target).unwrap(), "old-0");
        assert_eq!(fs::read_dir(outside.path()).unwrap().count(), 1);
    }

    #[test]
    fn symlinked_parent_directory_is_kept_both_and_nothing_is_written_through_it() {
        let outside = tempfile::tempdir().unwrap();
        let fx = recover_damaged(|fx, _| {
            let manuscript = fx.book.join("manuscript");
            for entry in fs::read_dir(&manuscript).unwrap() {
                let entry = entry.unwrap();
                fs::rename(entry.path(), outside.path().join(entry.file_name())).unwrap();
            }
            fs::remove_dir(&manuscript).unwrap();
            symlink(outside.path(), &manuscript).unwrap();
        });
        assert!(fs::symlink_metadata(fx.book.join("manuscript"))
            .unwrap()
            .file_type()
            .is_symlink());
        assert_eq!(fs::read_dir(outside.path()).unwrap().count(), 2);
    }

    #[test]
    fn directory_destination_is_kept_both() {
        let fx = recover_damaged(|_, first| {
            fs::remove_file(first).unwrap();
            fs::create_dir(first).unwrap();
        });
        let first = fx.path(BookFile::Chapter(fx.chapters[0]));
        assert!(fs::symlink_metadata(first).unwrap().file_type().is_dir());
    }

    #[test]
    fn fifo_destination_is_kept_both_without_blocking() {
        let fx = recover_damaged(|_, first| {
            fs::remove_file(first).unwrap();
            let status = std::process::Command::new("mkfifo")
                .arg(first)
                .status()
                .unwrap();
            assert!(status.success());
        });
        let first = fx.path(BookFile::Chapter(fx.chapters[0]));
        assert!(fs::symlink_metadata(first).unwrap().file_type().is_fifo());
    }

    #[test]
    fn non_utf8_destination_is_kept_both_and_left_as_found() {
        let fx = recover_damaged(|_, first| fs::write(first, [0xff, 0xfe, 0x00]).unwrap());
        let first = fx.path(BookFile::Chapter(fx.chapters[0]));
        assert_eq!(fs::read(first).unwrap(), [0xff, 0xfe, 0x00]);
    }

    /// OQ-31: a diverged removal retains nothing and leaves the file, an
    /// explicit exception to FR-51; the other writes still follow keep-both.
    #[test]
    fn diverged_removal_retains_nothing_and_leaves_the_file() {
        let fx = fixture();
        fs::create_dir(fx.book.join("notes")).unwrap();
        let note = BookFile::Note(Uuid::new_v4());
        let chapter = BookFile::Chapter(fx.chapters[0]);
        let intent = Intent::new(
            OperationKind::Document,
            vec![
                FileWrite {
                    file: chapter,
                    before: Some("old-0".into()),
                    after: Some("new-0".into()),
                },
                FileWrite {
                    file: note,
                    before: Some("old-note".into()),
                    after: None,
                },
            ],
        );
        fs::write(fx.path(chapter), "old-0").unwrap();
        fs::write(fx.path(note), "edited outside").unwrap();
        let outcome = apply(&fx.book, &intent).unwrap();
        assert_eq!(outcome, RecoveryOutcome::KeptBoth { retained: 1 });
        assert_eq!(fs::read_to_string(fx.path(note)).unwrap(), "edited outside");
        let dir = fx
            .book
            .join("conflicts")
            .join(intent.id.hyphenated().to_string());
        assert_eq!(
            fs::read_to_string(dir.join(chapter.relative_path())).unwrap(),
            "new-0"
        );
        assert!(!dir.join(note.relative_path()).exists());
    }

    /// Four chapter writes, "old-N" to "new-N", whose files hold the old text.
    fn four_writes(fx: &Fixture) -> (Intent, [BookFile; 4]) {
        let files = [(); 4].map(|()| BookFile::Chapter(Uuid::new_v4()));
        let writes = files
            .iter()
            .enumerate()
            .map(|(n, file)| FileWrite {
                file: *file,
                before: Some(format!("old-{n}")),
                after: Some(format!("new-{n}")),
            })
            .collect();
        for (n, file) in files.iter().enumerate() {
            fs::write(fx.path(*file), format!("old-{n}")).unwrap();
        }
        (Intent::new(OperationKind::Text, writes), files)
    }

    /// FR-53, EC-49: write 3 diverges after the classification, so writes 1 and
    /// 2 are published, publishing stops, and only the writes the disk does
    /// not hold (3 and 4) are retained.
    #[test]
    fn divergence_found_while_publishing_stops_and_keeps_both() {
        let fx = fixture();
        let (intent, files) = four_writes(&fx);
        let stale = classify_all(&fx.book, &intent).unwrap();
        assert_eq!(stale, [WriteState::Pending; 4]);
        fs::write(fx.path(files[2]), "edited outside").unwrap();

        let outcome = resolve(&fx.book, &intent, &stale).unwrap();
        assert_eq!(outcome, RecoveryOutcome::KeptBoth { retained: 2 });
        let disk = |n: usize| fs::read_to_string(fx.path(files[n])).unwrap();
        assert_eq!(
            [disk(0), disk(1), disk(2), disk(3)],
            ["new-0", "new-1", "edited outside", "old-3"]
        );
        let dir = fx
            .book
            .join("conflicts")
            .join(intent.id.hyphenated().to_string());
        let kept = |n: usize| fs::read_to_string(dir.join(files[n].relative_path())).ok();
        assert_eq!(
            [kept(0), kept(1), kept(2), kept(3)],
            [None, None, Some("new-2".into()), Some("new-3".into())]
        );
        // No temporary file is left behind by the write that diverged.
        let leftovers = fs::read_dir(fx.book.join("manuscript")).unwrap().count();
        assert_eq!(leftovers, 4);
    }

    #[test]
    fn interrupted_retention_after_a_mid_publish_stop_converges_on_rerun() {
        let fx = fixture();
        let (intent, files) = four_writes(&fx);
        let stale = classify_all(&fx.book, &intent).unwrap();
        fs::write(fx.path(files[2]), "edited outside").unwrap();

        // Reaches: 4 for the two published writes (the third is found
        // diverged before it is staged), then the two copies and the record.
        fault::fail_at(6);
        let result = resolve(&fx.book, &intent, &stale);
        assert!(matches!(result, Err(Error::Io(_))), "{result:?}");
        let dir = fx
            .book
            .join("conflicts")
            .join(intent.id.hyphenated().to_string());
        assert!(dir.join(files[2].relative_path()).is_file());
        assert!(!dir.join("record.toml").exists());

        fault::fail_at(usize::MAX);
        let outcome = apply(&fx.book, &intent).unwrap();
        assert_eq!(outcome, RecoveryOutcome::KeptBoth { retained: 2 });
        assert!(dir.join("record.toml").is_file());
        assert_eq!(apply(&fx.book, &intent).unwrap(), outcome);
        assert_eq!(fs::read_to_string(fx.path(files[0])).unwrap(), "new-0");
        assert_eq!(fs::read_to_string(fx.path(files[3])).unwrap(), "old-3");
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
