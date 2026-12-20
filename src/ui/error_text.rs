//! English and Italian wording for every core error.
//!
//! The pair is chosen from the variant alone: `Display` and `source()` of an
//! error carry raw OS text and paths, which must never reach a widget. No GTK
//! types are used, so the tests need no display.

use stesura_core::Error;

/// One user-visible message in both supported languages; the caller selects one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Message {
    pub english: &'static str,
    pub italian: &'static str,
}

/// Words `error` without reading its text. The match has no wildcard arm, so a
/// new variant cannot be added without its message.
pub(super) fn message(error: &Error) -> Message {
    match error {
        Error::Io(_) => Message {
            english: "The library files could not be read or written. Check that the disk is available and not full.",
            italian: "Impossibile leggere o scrivere i file della libreria. Verifica che il disco sia disponibile e non pieno.",
        },
        Error::Conflict => Message {
            english: "Book changed externally. Save stopped; copy your unsaved text before leaving.",
            italian: "Il libro è stato modificato esternamente. Salvataggio interrotto: copia il testo non salvato prima di uscire.",
        },
        Error::RecoveryRequired => Message {
            english: "This book has an interrupted save. Recover it from the library before editing.",
            italian: "Questo libro ha un salvataggio interrotto. Recuperalo dalla libreria prima di modificarlo.",
        },
        Error::ReopenRequired => Message {
            english: "Editing stopped after a storage failure. Copy your unsaved text and reopen the book.",
            italian: "Modifica interrotta dopo un errore di archiviazione. Copia il testo non salvato e riapri il libro.",
        },
        Error::StaleProjection => Message {
            english: "The edit no longer matches the book and was not applied.",
            italian: "La modifica non corrisponde più al libro e non è stata applicata.",
        },
        Error::InvalidLocation => Message {
            english: "The edit refers to a position or chapter that does not exist and was not applied.",
            italian: "La modifica si riferisce a una posizione o a un capitolo inesistente e non è stata applicata.",
        },
        Error::UnsupportedText => Message {
            english: "The text contains characters or Markdown that Stesura cannot keep unchanged. Nothing was changed.",
            italian: "Il testo contiene caratteri o Markdown che Stesura non può conservare invariati. Non è stato modificato nulla.",
        },
        Error::InvalidTitle => Message {
            english: "Enter a nonempty title without control characters.",
            italian: "Inserisci un titolo non vuoto e senza caratteri di controllo.",
        },
        Error::MultiChapterUnsupported => Message {
            english: "The current editor only supports one chapter. The book was not changed.",
            italian: "L'editor attuale supporta un solo capitolo. Il libro non è stato modificato.",
        },
        Error::InvalidStructuralEdit => Message {
            english: "This chapter change is not possible. Nothing was changed.",
            italian: "Questa modifica ai capitoli non è possibile. Non è stato modificato nulla.",
        },
        Error::InvalidBook => Message {
            english: "This book's files are not in a format Stesura supports. The original files were not changed.",
            italian: "I file di questo libro non sono in un formato supportato da Stesura. I file originali non sono stati modificati.",
        },
        Error::CorruptJournal => Message {
            english: "The recovery record of this book cannot be read. It has been kept unchanged.",
            italian: "Il registro di recupero di questo libro non è leggibile. È stato conservato senza modifiche.",
        },
        Error::Serialization => Message {
            english: "The book data could not be prepared for saving. Nothing was changed.",
            italian: "Impossibile preparare i dati del libro per il salvataggio. Non è stato modificato nulla.",
        },
    }
}

#[cfg(test)]
mod tests {
    use super::{message, Message};
    use std::collections::HashSet;
    use std::io;
    use stesura_core::Error;

    fn expected() -> [(Error, &'static str, &'static str); 13] {
        [
            (
                Error::Io(io::Error::other("x")),
                "The library files could not be read or written. Check that the disk is available and not full.",
                "Impossibile leggere o scrivere i file della libreria. Verifica che il disco sia disponibile e non pieno.",
            ),
            (
                Error::Conflict,
                "Book changed externally. Save stopped; copy your unsaved text before leaving.",
                "Il libro è stato modificato esternamente. Salvataggio interrotto: copia il testo non salvato prima di uscire.",
            ),
            (
                Error::RecoveryRequired,
                "This book has an interrupted save. Recover it from the library before editing.",
                "Questo libro ha un salvataggio interrotto. Recuperalo dalla libreria prima di modificarlo.",
            ),
            (
                Error::ReopenRequired,
                "Editing stopped after a storage failure. Copy your unsaved text and reopen the book.",
                "Modifica interrotta dopo un errore di archiviazione. Copia il testo non salvato e riapri il libro.",
            ),
            (
                Error::StaleProjection,
                "The edit no longer matches the book and was not applied.",
                "La modifica non corrisponde più al libro e non è stata applicata.",
            ),
            (
                Error::InvalidLocation,
                "The edit refers to a position or chapter that does not exist and was not applied.",
                "La modifica si riferisce a una posizione o a un capitolo inesistente e non è stata applicata.",
            ),
            (
                Error::UnsupportedText,
                "The text contains characters or Markdown that Stesura cannot keep unchanged. Nothing was changed.",
                "Il testo contiene caratteri o Markdown che Stesura non può conservare invariati. Non è stato modificato nulla.",
            ),
            (
                Error::InvalidTitle,
                "Enter a nonempty title without control characters.",
                "Inserisci un titolo non vuoto e senza caratteri di controllo.",
            ),
            (
                Error::MultiChapterUnsupported,
                "The current editor only supports one chapter. The book was not changed.",
                "L'editor attuale supporta un solo capitolo. Il libro non è stato modificato.",
            ),
            (
                Error::InvalidStructuralEdit,
                "This chapter change is not possible. Nothing was changed.",
                "Questa modifica ai capitoli non è possibile. Non è stato modificato nulla.",
            ),
            (
                Error::InvalidBook,
                "This book's files are not in a format Stesura supports. The original files were not changed.",
                "I file di questo libro non sono in un formato supportato da Stesura. I file originali non sono stati modificati.",
            ),
            (
                Error::CorruptJournal,
                "The recovery record of this book cannot be read. It has been kept unchanged.",
                "Il registro di recupero di questo libro non è leggibile. È stato conservato senza modifiche.",
            ),
            (
                Error::Serialization,
                "The book data could not be prepared for saving. Nothing was changed.",
                "Impossibile preparare i dati del libro per il salvataggio. Non è stato modificato nulla.",
            ),
        ]
    }

    #[test]
    fn every_variant_has_its_own_english_and_italian_message() {
        let mut seen = HashSet::new();
        for (error, english, italian) in expected() {
            let Message {
                english: actual_english,
                italian: actual_italian,
            } = message(&error);

            assert_eq!(actual_english, english, "{error:?}");
            assert_eq!(actual_italian, italian, "{error:?}");
            assert!(!english.is_empty() && !italian.is_empty(), "{error:?}");
            assert_ne!(actual_english, actual_italian, "{error:?}");
            assert!(seen.insert(actual_english), "duplicate for {error:?}");
        }
    }

    #[test]
    fn conflict_advises_copying_unsaved_text() {
        let conflict = message(&Error::Conflict);

        assert!(conflict.english.contains("copy your unsaved text"));
        assert!(conflict.italian.contains("copia il testo non salvato"));
    }

    #[test]
    fn io_message_never_carries_the_source_text() {
        let source = io::Error::other("SEGRETO-7f3a /home/x/book.toml");

        let shown = message(&Error::Io(source));

        for text in [shown.english, shown.italian] {
            assert!(!text.contains("SEGRETO-7f3a"), "{text}");
            assert!(!text.contains("/home/x/book.toml"), "{text}");
        }
    }
}
