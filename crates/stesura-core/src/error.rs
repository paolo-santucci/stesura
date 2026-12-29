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
/// file that no longer matches the caller's baseline is an
/// [`Error::ExternalChange`].
#[derive(Debug)]
pub enum Error {
    /// The OS failed a filesystem operation. The source is kept.
    Io(io::Error),
    /// A durable intent is pending; `Library::recover_pending` must run first.
    RecoveryRequired,
    /// The session saw a storage failure and may have published part of a
    /// write; every further edit, undo or redo returned this until reopened.
    ///
    /// `EditingSession` no longer produces it: a storage failure is reported as
    /// a `StorageFailure` and the session keeps accepting edits (M5D-12). The
    /// variant stays only so that callers that still match it keep compiling;
    /// removing it is left to the milestone that changes the GTK shell.
    ReopenRequired,
    /// The caller's projection or projected group no longer matches the
    /// session, or the group was invalidated by an earlier rejected edit.
    StaleProjection,
    /// An offset, selection, split point, destination index or chapter ID
    /// does not exist in the book or manuscript (includes reversed selection).
    InvalidLocation,
    /// An edit holds a reserved character (CR, NUL or U+FFFC, and a line feed
    /// where the model forbids one). Stored content is never refused with this
    /// variant; the edit is rejected and nothing is written.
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
    /// A file changed on disk after the caller's baseline was read.
    ExternalChange,
    /// An edit would alter content the document model protects.
    ProtectedContent,
    /// An edit would write in the Contents, which are made from the titles.
    GeneratedContents,
    /// A document or manuscript does not satisfy the document model.
    InvalidDocument,
    /// Two records claim the same stable identifier.
    DuplicateIdentifier,
    /// Stored bytes are not valid UTF-8 text.
    InvalidEncoding,
    /// The stored format version is not one this build can read.
    UnsupportedVersion,
    /// An item file (note, Darling or section note) cannot be trusted, or a
    /// write would target a damaged one.
    InvalidItem,
    /// The library settings file is damaged, of an unsupported version or not
    /// a regular file. It is left on disk.
    InvalidRegistry,
    /// A snapshot is incomplete or damaged, or the history of the book is not a
    /// folder.
    InvalidSnapshot,
    /// The folder to import from is not a library of the application it is taken
    /// for. Nothing was written.
    InvalidSource,
    /// A cover is not a PNG, JPEG or WebP picture, or is too large. Nothing was
    /// written.
    InvalidPicture,
    /// The feature is not compiled into this build.
    UnknownFeature,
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
            Self::RecoveryRequired => "an interrupted save must be recovered",
            Self::ReopenRequired => "the session must be reopened after a storage failure",
            Self::StaleProjection => "the projection is stale",
            Self::InvalidLocation => "the location does not exist",
            Self::UnsupportedText => "the text holds a reserved character",
            Self::InvalidTitle => "the title is not valid",
            Self::MultiChapterUnsupported => "the book has more than one chapter",
            Self::InvalidStructuralEdit => "the structural edit is not allowed",
            Self::InvalidBook => "the book is not a readable book",
            Self::CorruptJournal => "the pending journal or lock file cannot be trusted",
            Self::Serialization => "the data could not be serialised",
            Self::ExternalChange => "a file changed outside Stesura",
            Self::ProtectedContent => "the edit would change protected content",
            Self::GeneratedContents => "the contents are generated and take no text",
            Self::InvalidDocument => "the document is not valid",
            Self::DuplicateIdentifier => "an identifier is used more than once",
            Self::InvalidEncoding => "the stored text is not valid UTF-8",
            Self::UnsupportedVersion => "the format version is not supported",
            Self::InvalidItem => "an item file of the book cannot be trusted",
            Self::InvalidRegistry => "the library settings file cannot be trusted",
            Self::InvalidSnapshot => "a snapshot of the book cannot be trusted",
            Self::InvalidSource => "the folder is not a library that can be imported",
            Self::InvalidPicture => "the file is not a picture that can be a cover",
            Self::UnknownFeature => "the feature is not part of this build",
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
            Error::InvalidRegistry,
            Error::InvalidSnapshot,
            Error::InvalidSource,
            Error::InvalidPicture,
            Error::UnknownFeature,
        ];

        for error in errors {
            let message = error.to_string();
            assert!(!message.is_empty(), "{error:?}");
            assert!(!message.contains('/'), "{error:?}: {message}");
            assert!(error.source().is_none(), "{error:?}");
        }
    }

    /// Exhaustive on purpose: adding a variant fails to compile until it is
    /// classified here and given a message above.
    fn kind(error: &Error) -> &'static str {
        match error {
            Error::Io(_) => "io",
            Error::RecoveryRequired => "recovery-required",
            Error::ReopenRequired => "reopen-required",
            Error::StaleProjection => "stale-projection",
            Error::InvalidLocation => "invalid-location",
            Error::UnsupportedText => "unsupported-text",
            Error::InvalidTitle => "invalid-title",
            Error::MultiChapterUnsupported => "multi-chapter-unsupported",
            Error::InvalidStructuralEdit => "invalid-structural-edit",
            Error::InvalidBook => "invalid-book",
            Error::CorruptJournal => "corrupt-journal",
            Error::Serialization => "serialization",
            Error::ExternalChange => "external-change",
            Error::ProtectedContent => "protected-content",
            Error::GeneratedContents => "generated-contents",
            Error::InvalidDocument => "invalid-document",
            Error::DuplicateIdentifier => "duplicate-identifier",
            Error::InvalidEncoding => "invalid-encoding",
            Error::UnsupportedVersion => "unsupported-version",
            Error::InvalidItem => "invalid-item",
            Error::InvalidRegistry => "invalid-registry",
            Error::InvalidSnapshot => "invalid-snapshot",
            Error::InvalidSource => "invalid-source",
            Error::InvalidPicture => "invalid-picture",
            Error::UnknownFeature => "unknown-feature",
        }
    }

    #[test]
    fn new_variants_are_fieldless_and_path_free() {
        let errors = [
            Error::ExternalChange,
            Error::ProtectedContent,
            Error::GeneratedContents,
            Error::InvalidDocument,
            Error::DuplicateIdentifier,
            Error::InvalidEncoding,
            Error::UnsupportedVersion,
            Error::InvalidItem,
            Error::InvalidRegistry,
            Error::InvalidSnapshot,
            Error::InvalidSource,
            Error::InvalidPicture,
            Error::UnknownFeature,
        ];

        for error in errors {
            let message = error.to_string();
            assert!(!kind(&error).is_empty());
            assert!(!message.is_empty(), "{error:?}");
            for forbidden in ["/", "\\", ".toml"] {
                assert!(!message.contains(forbidden), "{error:?}: {message}");
            }
            assert!(error.source().is_none(), "{error:?}");
        }
    }

    /// FR-41, NFR-09, MR-17: no text of any variant carries a path separator,
    /// a file extension or parser wording, and none names the retired "version 1"
    /// or "sidecar" vocabulary.
    #[test]
    fn every_display_text_is_free_of_paths_and_parser_text() {
        let errors = [
            Error::Io(io::Error::from(io::ErrorKind::NotFound)),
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
            Error::ExternalChange,
            Error::ProtectedContent,
            Error::GeneratedContents,
            Error::InvalidDocument,
            Error::DuplicateIdentifier,
            Error::InvalidEncoding,
            Error::UnsupportedVersion,
            Error::InvalidItem,
            Error::InvalidRegistry,
            Error::InvalidSnapshot,
            Error::InvalidSource,
            Error::InvalidPicture,
            Error::UnknownFeature,
        ];

        for error in errors {
            let message = error.to_string().to_lowercase();
            assert!(!message.is_empty(), "{error:?}");
            for forbidden in [
                "/",
                "\\",
                "toml",
                "expected",
                "line ",
                "column",
                "version 1",
                "sidecar",
            ] {
                assert!(!message.contains(forbidden), "{error:?}: {message}");
            }
        }
    }

    #[test]
    fn registry_errors_have_fixed_texts() {
        assert_eq!(
            Error::InvalidRegistry.to_string(),
            "the library settings file cannot be trusted"
        );
        assert_eq!(
            Error::UnknownFeature.to_string(),
            "the feature is not part of this build"
        );
    }

    #[test]
    fn unsupported_text_names_reserved_characters_only() {
        // Stored content is never "unsupported": only an edit holding a reserved
        // character is refused with this variant (FR-06).
        let message = Error::UnsupportedText.to_string();

        assert!(message.contains("reserved character"), "{message}");
        assert!(!message.contains("Markdown"), "{message}");
    }

    #[test]
    fn errors_can_cross_threads_and_be_boxed() {
        fn assert_bounds<T: Send + Sync + 'static>() {}
        assert_bounds::<Error>();
        assert_bounds::<Result<()>>();
    }
}
