//! Classification of storage failures.
//!
//! A failed write is classified by the state of the disk after it, not by the
//! error alone (M5D-07, FR-25): whether an intent is still pending and whether
//! any destination already holds its after text decide how much of the write
//! became visible. The worker runs the classification, then recovery, and marks
//! the result recovered. The types are plain data so they can cross the worker
//! channel and be read many times (`Clone`, causes behind `Arc`).

use super::flush_worker::FlushWorker;
use super::history::History;
use super::{BookSlot, EditingSession};
use crate::storage::RecoveryOutcome;
use crate::{Error, Result};
use std::fmt;
use std::sync::Arc;

/// What a failed flush left on disk, as seen by the worker.
#[derive(Clone, Debug)]
pub enum StorageFailure {
    /// A file changed outside Stesura; nothing of this session was written to it.
    ExternalChange,
    /// No intent is pending and no destination changed (I/O, lock,
    /// serialisation, damaged item).
    NothingWritten {
        /// The error of the failed write, shared between clones.
        cause: Arc<Error>,
    },
    /// An intent was pending with part of it published. `recovered`: the
    /// worker replayed it and reloaded the book.
    PartiallyPublished {
        /// Whether recovery and the reload already ran.
        recovered: bool,
    },
    /// An intent was pending with nothing published yet. `recovered` as above.
    RecoveryRequired {
        /// Whether recovery and the reload already ran.
        recovered: bool,
    },
    /// The book cannot be read or recovery failed; only `retry_recovery`
    /// touches the disk again.
    Unrecoverable {
        /// The error that made the book unreadable, shared between clones.
        cause: Arc<Error>,
    },
}

/// Whether the in-memory text is on disk, and why not when it is not.
#[derive(Clone, Debug)]
pub enum FlushState {
    /// Every edit is durable.
    Clean,
    /// Edits wait for a flush, or one is running.
    Dirty,
    /// The last flush failed with this outcome.
    Failed(StorageFailure),
}

/// The error channel of structural commands, composites, Undo and Redo.
#[derive(Debug)]
pub enum SessionError {
    /// The request was invalid; nothing changed.
    Rejected(Error),
    /// The barrier flush or the structural write failed; memory and history
    /// are as before the call.
    Storage(StorageFailure),
}

impl StorageFailure {
    /// Classifies a failed write from the disk state after it.
    ///
    /// * `cause`: the error of the failed write.
    /// * `probe`: the read-only look at the pending intent, reduced to the
    ///   number of destinations that already hold their after text (`None`:
    ///   no intent pending). An `Err` means the intent could not be read.
    /// * `replay_kept_both`: recovery ran and kept both versions of a diverged
    ///   file.
    ///
    /// The result is never marked recovered; the worker calls
    /// [`mark_recovered`](Self::mark_recovered) after it replays and reloads.
    /// Causes that make the book or its journal untrusted (`CorruptJournal`,
    /// `InvalidBook`, `UnsupportedVersion`) and a failed probe are
    /// `Unrecoverable`; any other error with nothing pending is
    /// `NothingWritten`, so an unnamed variant never panics.
    pub(super) fn classify(
        cause: Error,
        probe: Result<Option<usize>>,
        replay_kept_both: bool,
    ) -> Self {
        if matches!(
            cause,
            Error::CorruptJournal | Error::InvalidBook | Error::UnsupportedVersion
        ) {
            return Self::Unrecoverable {
                cause: Arc::new(cause),
            };
        }
        let applied = match probe {
            Ok(applied) => applied,
            Err(probe_error) => {
                return Self::Unrecoverable {
                    cause: Arc::new(probe_error),
                };
            }
        };
        if replay_kept_both {
            return Self::ExternalChange;
        }
        match applied {
            Some(0) => Self::RecoveryRequired { recovered: false },
            Some(_) => Self::PartiallyPublished { recovered: false },
            None if matches!(cause, Error::ExternalChange) => Self::ExternalChange,
            None => Self::NothingWritten {
                cause: Arc::new(cause),
            },
        }
    }

    /// Records that the worker replayed the pending intent and reloaded the
    /// book. Only the two pending kinds carry the flag; others are unchanged.
    pub(super) fn mark_recovered(self) -> Self {
        match self {
            Self::PartiallyPublished { .. } => Self::PartiallyPublished { recovered: true },
            Self::RecoveryRequired { .. } => Self::RecoveryRequired { recovered: true },
            other => other,
        }
    }

    /// True only for `Unrecoverable`: the book cannot be read, so only
    /// `retry_recovery` reaches the disk (FR-27).
    pub fn requires_reopen(&self) -> bool {
        matches!(self, Self::Unrecoverable { .. })
    }
}

/// States the outcome only. The cause is left to `Debug` because an OS error
/// can carry a path, and no text of the manuscript is ever included (OQ-M5-31).
impl fmt::Display for StorageFailure {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::ExternalChange => "a file changed outside Stesura; nothing was written to it",
            Self::NothingWritten { .. } => "the save failed and nothing was written",
            Self::PartiallyPublished { recovered: true } => {
                "the save was interrupted after part of it was written; it was recovered"
            }
            Self::PartiallyPublished { recovered: false } => {
                "the save was interrupted after part of it was written"
            }
            Self::RecoveryRequired { recovered: true } => {
                "the save was interrupted before anything was written; it was recovered"
            }
            Self::RecoveryRequired { recovered: false } => {
                "the save was interrupted before anything was written"
            }
            Self::Unrecoverable { .. } => "the book cannot be read; recovery is required",
        };
        formatter.write_str(message)
    }
}

/// States the outcome only, with the same guarantee as [`StorageFailure`].
impl fmt::Display for SessionError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Rejected(_) => formatter.write_str("the request was rejected; nothing changed"),
            Self::Storage(failure) => failure.fmt(formatter),
        }
    }
}

/// The session side of a failure: what a failed flush does to the retry
/// schedule, the explicit recovery, and the end of the session (M5D-08,
/// M5D-18, FR-24, FR-27, FR-28).
///
/// No failure poisons the session: the prose and the history stay as they are
/// and edits, Undo and Redo keep working in every [`FlushState::Failed`] state.
impl EditingSession {
    /// Records a failed flush and arms the schedule for it. The text is ahead
    /// of the disk, so the schedule counts as dirty. After a failure that can
    /// pass on its own (`NothingWritten`, `PartiallyPublished`,
    /// `RecoveryRequired`) one retry is due 800 ms later and again 800 ms after
    /// each further failure, which bounds the attempts to one per interval
    /// (M5D-08, FR-28). After `ExternalChange` or `Unrecoverable` the schedule
    /// is suspended: only the author's choice or an explicit call moves on.
    pub(super) fn fail(&mut self, failure: StorageFailure) {
        let now = self.clock.now();
        if !self.schedule.is_dirty() {
            self.schedule.note_edit(now);
        }
        match failure {
            StorageFailure::ExternalChange | StorageFailure::Unrecoverable { .. } => {
                self.schedule.suspend();
            }
            StorageFailure::NothingWritten { .. }
            | StorageFailure::PartiallyPublished { .. }
            | StorageFailure::RecoveryRequired { .. } => {
                self.schedule.resume();
                self.schedule.record_failure(now);
            }
        }
        self.state = FlushState::Failed(failure);
    }

    /// Replays a pending intent and reads the book again, after a failure that
    /// left the session unable to read it (FR-27). It is the only call that
    /// touches the disk after `Unrecoverable`.
    ///
    /// It acts only in `Failed(Unrecoverable)`; in any other state it returns
    /// `Ok(())` and touches nothing, because retrying after an external change
    /// would silently re-baseline over the other writer (use
    /// [`EditingSession::reconcile`]) and the other failures retry by
    /// themselves. A job still in flight is waited for first. If the flush
    /// worker is gone (it panicked), a new one is started and the old thread is
    /// joined without resuming its panic, which the default panic hook already
    /// reported.
    ///
    /// On success the book is at home again and the state is
    /// [`FlushState::Dirty`], so the next flush writes whatever the disk
    /// lacks; the prose and the history are not touched.
    ///
    /// # Errors
    /// The classified [`StorageFailure`] of the recovery or the reload:
    /// `Unrecoverable` while the book is still unreadable, `ExternalChange` when
    /// the replay kept both versions of a file (the book is then reloaded and
    /// the state follows), or another failure; the state becomes
    /// [`FlushState::Failed`] with it.
    pub fn retry_recovery(&mut self) -> std::result::Result<(), StorageFailure> {
        if self.worker.in_flight.is_some() {
            match self.worker.wait_reply() {
                Ok(reply) => self.receive_reply(reply),
                Err(failure) => self.lose_book(failure),
            }
        }
        if !self.requires_reopen() {
            return Ok(());
        }
        if matches!(self.book, BookSlot::Lost) {
            let fresh = FlushWorker::spawn().map_err(|error| StorageFailure::Unrecoverable {
                cause: Arc::new(error),
            })?;
            let mut stopped = std::mem::replace(&mut self.worker, fresh);
            // A panic of the old worker was reported when it happened; its
            // payload is of no further use.
            let _ = stopped.stop();
        }
        let id = self.manifest.book.id;
        let outcome = match self.library.recover_pending(id) {
            Ok(outcome) => outcome,
            Err(error) => {
                // The session is already unrecoverable; a recovery that fails
                // again leaves it so, and only another `retry_recovery` helps.
                let failure = StorageFailure::Unrecoverable {
                    cause: Arc::new(error),
                };
                self.fail(failure.clone());
                return Err(failure);
            }
        };
        // Likewise a book that cannot be read after a recovery, as on the
        // worker.
        let book = match self.library.load(id) {
            Ok(book) => book,
            Err(error) => {
                let failure = StorageFailure::Unrecoverable {
                    cause: Arc::new(error),
                };
                self.fail(failure.clone());
                return Err(failure);
            }
        };
        self.manifest = book.manifest.clone();
        self.book = BookSlot::Home(Box::new(book));
        if matches!(outcome, RecoveryOutcome::KeptBoth { .. }) {
            self.fail(StorageFailure::ExternalChange);
            return Err(StorageFailure::ExternalChange);
        }
        self.schedule.clear();
        self.schedule.resume();
        self.schedule.note_edit(self.clock.now());
        self.state = FlushState::Dirty;
        Ok(())
    }

    /// Ends the session: closes the open group, makes every edit durable and
    /// stops the flush worker. The history is dropped (FR-09).
    ///
    /// This is the only path that writes the last edits: a destructor cannot
    /// report a failure, so dropping a dirty session loses its unflushed edits
    /// from disk (M5D-18, EC-46). A caller must call `close`.
    ///
    /// # Errors
    /// The session itself is handed back with the [`StorageFailure`] of the
    /// flush, so no prose is dropped and the author can reconcile, retry or
    /// copy the text out.
    pub fn close(mut self) -> std::result::Result<(), Box<(Self, StorageFailure)>> {
        self.close_group();
        match self.flush_and_wait() {
            Ok(()) => {
                self.history = History::default();
                // `self` drops here and the drop joins the worker.
                Ok(())
            }
            Err(failure) => Err(Box::new((self, failure))),
        }
    }
}

/// Dropping a session waits for the flush job in flight, so its write is not
/// cut off, and starts no write of its own. It never panics: a panic of the
/// worker was already reported and is not resumed here (M5D-18, EC-46). Edits
/// that were never flushed are not written; call
/// [`EditingSession::close`] to make them durable.
impl Drop for EditingSession {
    fn drop(&mut self) {
        let _ = self.worker.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io;

    fn io_error() -> Error {
        Error::Io(io::Error::other("disk full"))
    }

    fn kind(failure: &StorageFailure) -> &'static str {
        // Exhaustive on purpose: a new variant breaks the test build (M5D-12).
        match failure {
            StorageFailure::ExternalChange => "external",
            StorageFailure::NothingWritten { .. } => "nothing",
            StorageFailure::PartiallyPublished { .. } => "partial",
            StorageFailure::RecoveryRequired { .. } => "required",
            StorageFailure::Unrecoverable { .. } => "unrecoverable",
        }
    }

    fn classify(cause: Error, probe: Result<Option<usize>>) -> StorageFailure {
        StorageFailure::classify(cause, probe, false)
    }

    #[test]
    fn external_change_with_nothing_pending_is_external_change() {
        let failure = classify(Error::ExternalChange, Ok(None));
        assert_eq!(kind(&failure), "external");
    }

    #[test]
    fn io_with_nothing_pending_is_nothing_written_and_keeps_the_cause() {
        let failure = classify(io_error(), Ok(None));
        let StorageFailure::NothingWritten { cause } = failure else {
            panic!("expected NothingWritten, got {failure:?}");
        };
        assert!(matches!(&*cause, Error::Io(_)));
    }

    #[test]
    fn unnamed_error_with_nothing_pending_is_nothing_written() {
        let failure = classify(Error::Serialization, Ok(None));
        assert_eq!(kind(&failure), "nothing");
    }

    #[test]
    fn pending_with_a_published_destination_is_partially_published() {
        let failure = classify(io_error(), Ok(Some(1)));
        assert!(matches!(
            failure,
            StorageFailure::PartiallyPublished { recovered: false }
        ));
    }

    #[test]
    fn pending_with_nothing_published_is_recovery_required() {
        let failure = classify(Error::RecoveryRequired, Ok(Some(0)));
        assert!(matches!(
            failure,
            StorageFailure::RecoveryRequired { recovered: false }
        ));
    }

    #[test]
    fn external_change_with_a_pending_intent_follows_the_disk() {
        let failure = classify(Error::ExternalChange, Ok(Some(1)));
        assert_eq!(kind(&failure), "partial");
    }

    #[test]
    fn untrusted_journal_or_book_is_unrecoverable() {
        for cause in [
            Error::CorruptJournal,
            Error::InvalidBook,
            Error::UnsupportedVersion,
        ] {
            let failure = classify(cause, Ok(Some(1)));
            assert_eq!(kind(&failure), "unrecoverable");
        }
    }

    #[test]
    fn failed_probe_is_unrecoverable_with_the_probe_error_as_cause() {
        let failure = classify(io_error(), Err(Error::CorruptJournal));
        let StorageFailure::Unrecoverable { cause } = failure else {
            panic!("expected Unrecoverable, got {failure:?}");
        };
        assert!(matches!(&*cause, Error::CorruptJournal));
    }

    #[test]
    fn replay_that_kept_both_versions_is_external_change() {
        let failure = StorageFailure::classify(io_error(), Ok(Some(1)), true);
        assert_eq!(kind(&failure), "external");
    }

    #[test]
    fn mark_recovered_sets_the_flag_of_pending_kinds_only() {
        let partial = classify(io_error(), Ok(Some(1))).mark_recovered();
        let required = classify(io_error(), Ok(Some(0))).mark_recovered();
        let nothing = classify(io_error(), Ok(None)).mark_recovered();
        assert!(matches!(
            partial,
            StorageFailure::PartiallyPublished { recovered: true }
        ));
        assert!(matches!(
            required,
            StorageFailure::RecoveryRequired { recovered: true }
        ));
        assert_eq!(kind(&nothing), "nothing");
    }

    #[test]
    fn clone_shares_the_cause() {
        let failure = classify(io_error(), Ok(None));
        let copy = failure.clone();
        let (
            StorageFailure::NothingWritten { cause: a },
            StorageFailure::NothingWritten { cause: b },
        ) = (&failure, &copy)
        else {
            panic!("expected NothingWritten twice");
        };
        assert!(Arc::ptr_eq(a, b));
    }

    #[test]
    fn requires_reopen_is_true_only_for_unrecoverable() {
        let cases = [
            (StorageFailure::ExternalChange, false),
            (classify(io_error(), Ok(None)), false),
            (classify(io_error(), Ok(Some(1))), false),
            (classify(io_error(), Ok(Some(0))), false),
            (classify(Error::CorruptJournal, Ok(None)), true),
        ];
        for (failure, expected) in cases {
            assert_eq!(failure.requires_reopen(), expected, "{failure:?}");
        }
    }

    #[test]
    fn display_names_the_outcome_without_paths_or_prose() {
        let secret = std::env::temp_dir().join("manuscript/chapter.md");
        let leaky = || Error::Io(io::Error::other(secret.display().to_string()));
        let texts = [
            StorageFailure::ExternalChange,
            classify(leaky(), Ok(None)),
            classify(leaky(), Ok(Some(1))),
            classify(leaky(), Ok(Some(0))),
            classify(leaky(), Ok(Some(1))).mark_recovered(),
            StorageFailure::Unrecoverable {
                cause: Arc::new(leaky()),
            },
        ]
        .map(|failure| failure.to_string());
        let session = [
            SessionError::Rejected(leaky()).to_string(),
            SessionError::Storage(StorageFailure::ExternalChange).to_string(),
        ];
        for text in texts.iter().chain(session.iter()) {
            assert!(!text.is_empty());
            assert!(!text.contains("manuscript/"), "{text}");
            assert!(
                !text.contains(&*std::env::temp_dir().to_string_lossy()),
                "{text}"
            );
        }
    }

    #[test]
    fn debug_keeps_the_full_cause() {
        let failure = classify(io_error(), Ok(None));
        assert!(format!("{failure:?}").contains("disk full"));
    }
}
