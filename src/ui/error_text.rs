//! Translatable wording for every core error.
//!
//! The message is chosen from the variant alone: `Display` and `source()` of an
//! error carry raw OS text and paths, which must never reach a widget. No GTK
//! types are used, so the tests need no display.

use gettextrs::gettext;
use stesura_core::Error;

/// Words `error` in the language of the bound catalog, without reading its
/// text. The match has no wildcard arm, so a new variant cannot be added
/// without its message.
pub(super) fn message(error: &Error) -> String {
    match error {
        Error::Io(_) => gettext("The library files could not be read or written. Check that the disk is available and not full."),
        Error::RecoveryRequired => gettext("This book has an interrupted save. Recover it from the library before editing."),
        Error::ReopenRequired => gettext("Editing stopped after a storage failure. Copy your unsaved text and reopen the book."),
        Error::StaleProjection => gettext("The edit no longer matches the book and was not applied."),
        Error::InvalidLocation => gettext("The edit refers to a position or chapter that does not exist and was not applied."),
        Error::UnsupportedText => gettext("The text contains characters or Markdown that Stesura cannot keep unchanged. Nothing was changed."),
        Error::InvalidTitle => gettext("Enter a nonempty title without control characters."),
        Error::MultiChapterUnsupported => gettext("The current editor only supports one chapter. The book was not changed."),
        Error::InvalidStructuralEdit => gettext("This chapter change is not possible. Nothing was changed."),
        Error::InvalidBook => gettext("This book's files are not in a format Stesura supports. The original files were not changed."),
        Error::CorruptJournal => gettext("The recovery record of this book cannot be read. It has been kept unchanged."),
        Error::Serialization => gettext("The book data could not be prepared for saving. Nothing was changed."),
        Error::ExternalChange => gettext("A file of this book changed outside Stesura. Nothing was changed."),
        Error::ProtectedContent => gettext("This edit would alter content that Stesura protects. Nothing was changed."),
        Error::GeneratedContents => gettext("The Contents are made from the titles of the chapters and cannot be typed. Nothing was changed."),
        Error::InvalidDocument => gettext("The text of this book does not form a valid document. Nothing was changed."),
        Error::DuplicateIdentifier => gettext("Two parts of this book share the same identifier. Nothing was changed."),
        Error::InvalidEncoding => gettext("This book contains text that is not valid UTF-8. Nothing was changed."),
        Error::UnsupportedVersion => gettext("This book was saved in a format version that this Stesura cannot read. Nothing was changed."),
        Error::InvalidItem => gettext("A note, Darling or section file of this book is damaged. It was kept unchanged and nothing was changed."),
        Error::InvalidSnapshot => gettext("This snapshot is incomplete or damaged."),
        Error::InvalidSource => gettext("This folder is not a library of NEO. Choose the folder “NEO Library”. Nothing was changed."),
        Error::InvalidRegistry => gettext("The library settings file is damaged. Stesura is using default settings and will not change the file."),
        Error::InvalidPicture => gettext("This file is not a picture Stesura can use as a cover. Choose a PNG, JPEG or WebP file of up to 32 MB. Nothing was changed."),
        Error::UnknownFeature => gettext("This feature is not part of this version of Stesura. Nothing was changed."),
    }
}

#[cfg(test)]
mod tests {
    use super::message;
    use std::collections::HashSet;
    use std::io;
    use stesura_core::Error;

    const IO_TEXT: &str = "SEGRETO-7f3a /home/x/book.toml 0f8fad5b-d9cb-469f-a165-70867728950e";
    const NOTHING_CHANGED: &str = "nothing was changed.";

    /// The messages of the eight document format errors of M4.
    fn document_format_errors() -> [Error; 8] {
        [
            Error::ExternalChange,
            Error::ProtectedContent,
            Error::GeneratedContents,
            Error::InvalidDocument,
            Error::DuplicateIdentifier,
            Error::InvalidEncoding,
            Error::UnsupportedVersion,
            Error::InvalidItem,
        ]
    }

    fn other_errors() -> [Error; 16] {
        [
            Error::Io(io::Error::other(IO_TEXT)),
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
            Error::InvalidPicture,
            Error::UnknownFeature,
        ]
    }

    #[test]
    fn every_variant_has_its_own_message_without_developer_text() {
        let mut seen = HashSet::new();
        for error in document_format_errors().into_iter().chain(other_errors()) {
            let variant = format!("{error:?}");
            let variant = variant.split('(').next().unwrap_or_default();

            let shown: String = message(&error);

            assert!(!shown.is_empty(), "{variant}");
            // The bare name "Io" could occur in prose; "Io(" covers that variant.
            let name = if variant == "Io" { "Io(" } else { variant };
            for forbidden in ["Io(", name, "{", "/", "\\", ".toml"] {
                assert!(!shown.contains(forbidden), "{variant}: {shown}");
            }
            assert!(seen.insert(shown), "duplicate message for {variant}");
        }
        assert_eq!(seen.len(), 24);
    }

    #[test]
    fn document_format_errors_state_that_nothing_was_changed() {
        for error in document_format_errors() {
            assert!(
                message(&error).to_lowercase().contains(NOTHING_CHANGED),
                "{error:?}"
            );
        }
    }

    #[test]
    fn io_message_never_carries_the_source_text() {
        let shown = message(&Error::Io(io::Error::other(IO_TEXT)));

        for part in IO_TEXT.split(' ') {
            assert!(!shown.contains(part), "{shown}");
        }
    }
}
