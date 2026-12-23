//! Wording for session outcomes.
//!
//! Every text is chosen from the variant alone, never from `Display`, `source()`
//! or a payload: an error can carry an OS message with a path, and no text of
//! the manuscript is ever shown here (NFR-09, FR-66). Each `match` has no
//! wildcard arm, so adding a variant to a core type breaks this build until its
//! words exist (M6D-24). No GTK types are used, so the tests need no display.

// The banner and the dialogs of the continuous editor arrive in later tasks;
// until then only the tests call these functions.
#![allow(dead_code)]

use super::error_text;
use gettextrs::{gettext, ngettext, pgettext};
use stesura_core::editing_session::{
    BoundaryRefusal, FlushState, Reconciled, SessionError, StorageFailure,
};
use stesura_core::Error;

/// The one-sentence outcome of a failed flush.
pub(super) fn storage_failure(failure: &StorageFailure) -> String {
    match failure {
        StorageFailure::ExternalChange => gettext(
            "A file of this book changed outside Stesura. Nothing of your text was written to it.",
        ),
        StorageFailure::NothingWritten { .. } => {
            gettext("Your changes could not be saved. Nothing was written to the book.")
        }
        StorageFailure::PartiallyPublished { recovered: true } => {
            gettext("Saving was interrupted after part of it was written. The book was recovered.")
        }
        StorageFailure::PartiallyPublished { recovered: false } => {
            gettext("Saving was interrupted after part of it was written.")
        }
        StorageFailure::RecoveryRequired { recovered: true } => {
            gettext("Saving was interrupted before anything was written. The book was recovered.")
        }
        StorageFailure::RecoveryRequired { recovered: false } => {
            gettext("Saving was interrupted before anything was written.")
        }
        StorageFailure::Unrecoverable { .. } => {
            gettext("The book cannot be read. It must be recovered before saving.")
        }
    }
}

/// The title of the banner shown for a failed flush.
pub(super) fn banner_title(failure: &StorageFailure) -> String {
    match failure {
        StorageFailure::ExternalChange => pgettext("save banner title", "Book changed elsewhere"),
        StorageFailure::NothingWritten { .. } => pgettext("save banner title", "Changes not saved"),
        StorageFailure::PartiallyPublished { .. } => {
            pgettext("save banner title", "Saving was interrupted")
        }
        StorageFailure::RecoveryRequired { .. } => {
            pgettext("save banner title", "Saving was interrupted")
        }
        StorageFailure::Unrecoverable { .. } => pgettext("save banner title", "Book not readable"),
    }
}

/// The label of the banner button that answers the failure.
pub(super) fn banner_action_label(failure: &StorageFailure) -> String {
    match failure {
        StorageFailure::ExternalChange => pgettext("save banner action", "Choose What to Keep"),
        StorageFailure::NothingWritten { .. } => pgettext("save banner action", "Try Again"),
        StorageFailure::PartiallyPublished { .. } => pgettext("save banner action", "Try Again"),
        StorageFailure::RecoveryRequired { .. } => pgettext("save banner action", "Try Again"),
        StorageFailure::Unrecoverable { .. } => pgettext("save banner action", "Recover Book"),
    }
}

/// The longer explanation behind the banner, one text per failure class.
pub(super) fn failure_details(failure: &StorageFailure) -> String {
    match failure {
        StorageFailure::ExternalChange => gettext(
            "Another program changed this book while you were writing. Your text is still here. Choose whether to keep your version as a separate copy or to reload the book and reapply your changes.",
        ),
        StorageFailure::NothingWritten { .. } => gettext(
            "Your text is still here and Stesura will try again. Check that the disk is available and not full.",
        ),
        StorageFailure::PartiallyPublished { .. } => gettext(
            "Part of your last changes reached the book before saving stopped. Your text is still here and Stesura will save it again.",
        ),
        StorageFailure::RecoveryRequired { .. } => gettext(
            "Saving stopped before it changed the book. Your text is still here and Stesura will save it again.",
        ),
        StorageFailure::Unrecoverable { .. } => gettext(
            "Stesura cannot read this book any more, so it cannot save. Your text is still here: copy it somewhere safe, then recover the book.",
        ),
    }
}

/// The words for the save indicator: whether the text is on disk.
pub(super) fn flush_state(state: &FlushState) -> String {
    match state {
        FlushState::Clean => gettext("All changes are saved."),
        FlushState::Dirty => gettext("Saving changes."),
        FlushState::Failed(failure) => storage_failure(failure),
    }
}

/// The words for a failed structural command, Undo or Redo. The inner error is
/// worded by [`error_text::message`].
pub(super) fn session_error(error: &SessionError) -> String {
    match error {
        SessionError::Rejected(inner) => rejected(inner),
        SessionError::Storage(failure) => storage_failure(failure),
    }
}

fn rejected(error: &Error) -> String {
    error_text::message(error)
}

/// Why Backspace or Delete at a chapter boundary did not join the chapters.
pub(super) fn boundary_refusal(refusal: &BoundaryRefusal) -> String {
    match refusal {
        BoundaryRefusal::TitledChapter => {
            gettext("This chapter has a title, so it cannot be joined to the one before it.")
        }
        BoundaryRefusal::MarkedSection => gettext(
            "This chapter starts with a marked section, so it cannot be joined to the one before it.",
        ),
    }
}

/// The note for a chapter changed both here and on disk. The core type holds
/// only identifiers, so the wording needs nothing from it.
pub(super) fn chapter_conflict() -> String {
    gettext("This chapter changed here and in the book. The book's text was kept and yours was saved as a separate copy.")
}

/// What a reconciliation did, counted in chapters.
pub(super) fn reconciled(outcome: &Reconciled) -> String {
    match outcome {
        Reconciled::KeptMine { retained } => {
            let count = retained.len();
            ngettext(
                "Your text of %d chapter was kept as a separate copy. The book was reloaded.",
                "Your text of %d chapters was kept as separate copies. The book was reloaded.",
                count as u32,
            )
            .replace("%d", &count.to_string())
        }
        Reconciled::Reapplied { conflicts } => {
            let count = conflicts.len();
            ngettext(
                "Your changes were reapplied. %d chapter changed in both places; the book's text was kept and yours was saved as a separate copy.",
                "Your changes were reapplied. %d chapters changed in both places; the book's text was kept and yours was saved as separate copies.",
                count as u32,
            )
            .replace("%d", &count.to_string())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io;
    use std::sync::Arc;

    /// Manuscript-like text, a path and OS wording, carried inside the payload
    /// of the failure that must not show any of it.
    const PROBE: &str = "È🌱漢é";
    const FORBIDDEN: [&str; 4] = ["/", "\\", "os error", "Permission denied"];

    fn leaky() -> Error {
        Error::Io(io::Error::other(format!(
            "{PROBE} /home/x/manuscript/c.md os error 13 Permission denied"
        )))
    }

    fn failures() -> Vec<StorageFailure> {
        vec![
            StorageFailure::ExternalChange,
            StorageFailure::NothingWritten {
                cause: Arc::new(leaky()),
            },
            StorageFailure::PartiallyPublished { recovered: false },
            StorageFailure::PartiallyPublished { recovered: true },
            StorageFailure::RecoveryRequired { recovered: false },
            StorageFailure::RecoveryRequired { recovered: true },
            StorageFailure::Unrecoverable {
                cause: Arc::new(leaky()),
            },
        ]
    }

    fn assert_clean(text: &str) {
        assert!(!text.is_empty());
        for forbidden in FORBIDDEN {
            assert!(!text.contains(forbidden), "{forbidden:?} in {text:?}");
        }
        for probe_char in PROBE.chars() {
            assert!(!text.contains(probe_char), "{probe_char:?} in {text:?}");
        }
    }

    #[test]
    fn storage_failure_texts_are_clean_for_every_variant() {
        for failure in failures() {
            assert_clean(&storage_failure(&failure));
            assert_clean(&banner_title(&failure));
            assert_clean(&banner_action_label(&failure));
            assert_clean(&failure_details(&failure));
        }
    }

    #[test]
    fn flush_state_and_session_error_texts_are_clean() {
        assert_clean(&flush_state(&FlushState::Clean));
        assert_clean(&flush_state(&FlushState::Dirty));
        for failure in failures() {
            assert_clean(&flush_state(&FlushState::Failed(failure.clone())));
            assert_clean(&session_error(&SessionError::Storage(failure)));
        }
        assert_clean(&session_error(&SessionError::Rejected(leaky())));
    }

    #[test]
    fn boundary_refusals_and_reconciliations_are_clean() {
        assert_clean(&boundary_refusal(&BoundaryRefusal::TitledChapter));
        assert_clean(&boundary_refusal(&BoundaryRefusal::MarkedSection));
        assert_clean(&chapter_conflict());
        let kept = Reconciled::KeptMine { retained: vec![] };
        let reapplied = Reconciled::Reapplied { conflicts: vec![] };
        assert_clean(&reconciled(&kept));
        assert_clean(&reconciled(&reapplied));
    }

    #[test]
    fn details_of_external_change_differ_from_unrecoverable() {
        let external = failure_details(&StorageFailure::ExternalChange);
        let unrecoverable = failure_details(&StorageFailure::Unrecoverable {
            cause: Arc::new(leaky()),
        });
        assert_ne!(external, unrecoverable);
    }

    #[test]
    fn refusals_have_distinct_texts() {
        assert_ne!(
            boundary_refusal(&BoundaryRefusal::TitledChapter),
            boundary_refusal(&BoundaryRefusal::MarkedSection)
        );
    }
}
