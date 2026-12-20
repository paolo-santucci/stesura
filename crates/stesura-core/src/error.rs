//! The typed error every public core operation reports.
//!
//! A variant is chosen where the condition is detected, never derived from an
//! [`std::io::ErrorKind`] or a message. Only [`Error::Io`] carries data, so text
//! from a parser or a journal cannot reach a user through any other variant.

use std::{fmt, io};

/// Every failure of a public core operation. Variants distinguish causes that
/// the interface words differently; callers match on the variant, never on text.
///
/// Deliberately not `#[non_exhaustive]`: the application must fail to compile
/// when a variant is added without a message.
///
/// A check on a caller's structural request, before a journal intent exists,
/// reports [`Error::InvalidStructuralEdit`] or [`Error::InvalidLocation`]. A
/// check on the content of an intent reports [`Error::CorruptJournal`]. A
/// destination or manifest that does not match the disk is an [`Error::Conflict`].
#[derive(Debug)]
pub enum Error {
    /// The OS failed a filesystem operation. The source is kept.
    Io(io::Error),
    /// Disk no longer matches the caller's `OpenedBook` baseline, or a journal
    /// destination holds neither its recorded old nor new text. Nothing was
    /// overwritten; a pending journal and all external text are retained.
    Conflict,
    /// A durable intent is pending; `Library::recover_pending` must run first.
    RecoveryRequired,
    /// The session saw a storage failure and may have published part of a
    /// write. Every further edit, undo or redo returns this until reopened.
    ReopenRequired,
    /// The caller's projection or projected group no longer matches the
    /// session, or the group was invalidated by an earlier rejected edit.
    StaleProjection,
    /// An offset, selection, split point, destination index or chapter ID
    /// does not exist in the book or manuscript (includes reversed selection).
    InvalidLocation,
    /// Prose or stored Markdown cannot round-trip through the plain-prose
    /// codec (e.g. CR, NUL, unsupported syntax). Source is never rewritten.
    UnsupportedText,
    /// A book or chapter title is empty (books only) or has control characters.
    InvalidTitle,
    /// The single-chapter save path was called for a multi-chapter book.
    MultiChapterUnsupported,
    /// A structural request is not allowed: deleting the last chapter, a
    /// structural change inside a text transaction, or merge or split
    /// preparation on a non-adjacent or foreign chapter.
    InvalidStructuralEdit,
    /// `book.toml` or the book directory is unreadable as a v1 book: TOML
    /// parse failure, schema, format or ID mismatch, invalid chapter entry,
    /// symlink or non-regular file where a real one is required.
    InvalidBook,
    /// The pending journal or lock file cannot be trusted: TOML parse failure,
    /// unknown version, manifest mismatch, malformed sections, non-regular
    /// `.pending-save.toml` or `.write-lock`. It is left on disk.
    CorruptJournal,
    /// Stesura could not serialise its own manifest or journal before writing.
    /// Nothing was written.
    Serialization,
}

/// The result of a public core operation.
pub type Result<T> = std::result::Result<T, Error>;

impl From<io::Error> for Error {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

/// Short English text for developers and logs; the application words its own
/// messages from the variant.
impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::Io(source) => return source.fmt(formatter),
            Self::Conflict => "the book changed on disk",
            Self::RecoveryRequired => "an interrupted save must be recovered",
            Self::ReopenRequired => "the session must be reopened after a storage failure",
            Self::StaleProjection => "the projection is stale",
            Self::InvalidLocation => "the location does not exist",
            Self::UnsupportedText => "the text is not supported Markdown prose",
            Self::InvalidTitle => "the title is not valid",
            Self::MultiChapterUnsupported => "the book has more than one chapter",
            Self::InvalidStructuralEdit => "the structural edit is not allowed",
            Self::InvalidBook => "the book is not a readable version 1 book",
            Self::CorruptJournal => "the pending journal or lock file cannot be trusted",
            Self::Serialization => "the data could not be serialised",
        };
        formatter.write_str(message)
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(source) => Some(source),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Error, Result};
    use std::error::Error as _;
    use std::io;

    #[test]
    fn io_errors_convert_and_keep_their_source() {
        let error = Error::from(io::Error::new(io::ErrorKind::PermissionDenied, "x"));

        assert!(matches!(error, Error::Io(_)));
        assert_eq!(error.to_string(), "x");
        let source = error
            .source()
            .and_then(|source| source.downcast_ref::<io::Error>());
        assert_eq!(
            source.map(io::Error::kind),
            Some(io::ErrorKind::PermissionDenied)
        );
    }

    #[test]
    fn other_errors_have_a_message_without_paths_and_no_source() {
        let errors = [
            Error::Conflict,
            Error::RecoveryRequired,
            Error::ReopenRequired,
            Error::StaleProjection,
            Error::InvalidLocation,
            Error::UnsupportedText,
            Error::InvalidTitle,
            Error::MultiChapterUnsupported,
            Error::InvalidStructuralEdit,
            Error::InvalidBook,
            Error::CorruptJournal,
            Error::Serialization,
        ];

        for error in errors {
            let message = error.to_string();
            assert!(!message.is_empty(), "{error:?}");
            assert!(!message.contains('/'), "{error:?}: {message}");
            assert!(error.source().is_none(), "{error:?}");
        }
    }

    #[test]
    fn errors_can_cross_threads_and_be_boxed() {
        fn assert_bounds<T: Send + Sync + 'static>() {}
        assert_bounds::<Error>();
        assert_bounds::<Result<()>>();
    }
}
