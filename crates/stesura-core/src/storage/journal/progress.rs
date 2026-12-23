//! Read-only classification of a pending intent's progress.
//!
//! A pending intent is the durable record of a multi-file write that did not
//! finish. Before deciding what to do with it, a caller can ask how far it got:
//! how many destinations already hold their after text, how many still hold
//! their before text and how many hold something else. The answer is computed
//! with the destination states replay uses, so the two never disagree, and
//! nothing is written, replayed, retained or cleared (FR-25, FR-27, EC-30,
//! EC-31, EC-35).

use super::record::Intent;
use super::replay::{classify_all, WriteState};
use super::validate_operation;
use crate::storage::Library;
use crate::Result;
use uuid::Uuid;

/// How far a pending intent got, counted per destination file.
///
/// The three counts add up to the number of writes in the intent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(
    dead_code,
    reason = "the editing session is the first consumer, in a later task"
)]
pub(crate) struct PendingProgress {
    /// Destinations that already hold their after text.
    pub(crate) applied: usize,
    /// Destinations that still hold their before text, or are absent where a
    /// before text exists (the file was deleted outside, EC-30).
    pub(crate) pending: usize,
    /// Destinations that hold anything else, including a symlink, a directory
    /// or bytes that are not UTF-8.
    pub(crate) diverged: usize,
}

impl Library {
    /// Classifies the intent pending for book `id`, if any, without touching it.
    ///
    /// Under the book lock the intent is read, checked as untrusted input, and
    /// each destination is read once without following links. The record, the
    /// destinations and the retained copies are left exactly as found, so the
    /// call can be repeated and gives the same answer until something else
    /// changes the book.
    ///
    /// Returns `None` when no intent is pending.
    ///
    /// # Errors
    ///
    /// [`Error::CorruptJournal`](crate::Error::CorruptJournal) for an untrusted
    /// record (it is kept);
    /// [`Error::UnsupportedVersion`](crate::Error::UnsupportedVersion) for a
    /// record of another schema version (kept);
    /// [`Error::Io`](crate::Error::Io) for other OS failures.
    #[allow(
        dead_code,
        reason = "the editing session is the first consumer, in a later task"
    )]
    pub(crate) fn pending_progress(&self, id: Uuid) -> Result<Option<PendingProgress>> {
        let _lock = self.lock_book(id)?;
        let book_dir = self.books.join(id.to_string());
        let Some(intent) = Intent::read(&book_dir)? else {
            return Ok(None);
        };
        validate_operation(&intent)?;
        let states = classify_all(&book_dir, &intent)?;
        let mut progress = PendingProgress {
            applied: 0,
            pending: 0,
            diverged: 0,
        };
        // One pass over the per-destination states, counting each state once.
        for state in states {
            match state {
                WriteState::Applied => progress.applied += 1,
                WriteState::Pending => progress.pending += 1,
                WriteState::Diverged => progress.diverged += 1,
            }
        }
        Ok(Some(progress))
    }
}

#[cfg(test)]
mod tests {
    use super::super::fault;
    use super::super::tests::{fixture, intent};
    use super::super::JOURNAL_NAME;
    use super::*;
    use crate::storage::baseline::Baseline;
    use crate::storage::book_file::BookFile;
    use crate::storage::tests::snapshot;
    use crate::Error;
    use std::fs;

    struct Staged {
        _root: tempfile::TempDir,
        library: Library,
        id: Uuid,
        files: [std::path::PathBuf; 2],
        journal: std::path::PathBuf,
    }

    /// A book whose two-chapter text intent was interrupted at the `k`-th
    /// fault point (1 = staged, 2 = first write staged, 3 = first published).
    fn interrupted_at(k: usize) -> Staged {
        let (root, library, book) = fixture();
        let id = book.manifest.book.id;
        let dir = library.books.join(id.to_string());
        let files = [0, 1].map(|index| {
            dir.join(BookFile::Chapter(book.manifest.chapters[index].id).relative_path())
        });
        let pending = intent(&book);
        let mut baseline = Baseline::default();
        for file in [BookFile::Manifest]
            .into_iter()
            .chain(pending.writes.iter().map(|write| write.file))
        {
            baseline.record(file, file.read_text(&dir).unwrap());
        }
        fault::fail_at(k);
        assert!(library.apply_intent(id, &mut baseline, &pending).is_err());
        Staged {
            _root: root,
            library,
            id,
            files,
            journal: dir.join(JOURNAL_NAME),
        }
    }

    fn progress(applied: usize, pending: usize, diverged: usize) -> PendingProgress {
        PendingProgress {
            applied,
            pending,
            diverged,
        }
    }

    #[test]
    fn a_clean_book_has_no_progress() {
        let (_root, library, book) = fixture();
        let id = book.manifest.book.id;
        assert_eq!(library.pending_progress(id).unwrap(), None);
    }

    #[test]
    fn a_fault_before_any_publish_leaves_everything_pending() {
        let s = interrupted_at(1);
        assert_eq!(
            s.library.pending_progress(s.id).unwrap(),
            Some(progress(0, 2, 0))
        );
    }

    #[test]
    fn a_fault_after_the_first_publish_counts_one_applied() {
        let s = interrupted_at(3);
        assert_eq!(
            s.library.pending_progress(s.id).unwrap(),
            Some(progress(1, 1, 0))
        );
    }

    #[test]
    fn a_destination_changed_to_a_third_text_is_diverged() {
        let s = interrupted_at(1);
        fs::write(&s.files[1], "something else").unwrap();
        assert_eq!(
            s.library.pending_progress(s.id).unwrap(),
            Some(progress(0, 1, 1))
        );
    }

    #[test]
    fn a_corrupt_intent_is_refused_and_left_byte_identical() {
        let s = interrupted_at(1);
        fs::write(&s.journal, "not an intent").unwrap();
        let before = snapshot(s.journal.parent().unwrap());
        let result = s.library.pending_progress(s.id);
        assert!(matches!(result, Err(Error::CorruptJournal)));
        assert_eq!(snapshot(s.journal.parent().unwrap()), before);
    }

    #[test]
    fn asking_twice_gives_the_same_answer_and_changes_nothing() {
        let s = interrupted_at(3);
        let dir = s.journal.parent().unwrap();
        let before = snapshot(dir);
        let first = s.library.pending_progress(s.id).unwrap();
        let second = s.library.pending_progress(s.id).unwrap();
        assert_eq!(first, second);
        assert!(s.library.has_pending_save(s.id).unwrap());
        assert_eq!(snapshot(dir), before);
    }
}
