//! The Italian locale check of `--smoke --expect-locale it`.
//!
//! The expectations are literal Italian, independent of the catalog under test,
//! so a missing or broken catalog cannot pass by comparing a lookup with itself.
//! Each one differs from its English msgid, so English can never pass either.

use crate::ui::i18n::I18nError;
use gettextrs::{gettext, ngettext, pgettext};

/// One gettext lookup the application makes and what it must show in Italian.
enum Row {
    Plain {
        msgid: &'static str,
        italian: &'static str,
    },
    Context {
        context: &'static str,
        msgid: &'static str,
        italian: &'static str,
    },
    Plural {
        one: &'static str,
        other: &'static str,
        count: u32,
        italian: &'static str,
    },
}

impl Row {
    fn msgid(&self) -> &'static str {
        match *self {
            Self::Plain { msgid, .. } | Self::Context { msgid, .. } => msgid,
            Self::Plural { one, .. } => one,
        }
    }

    fn italian(&self) -> &'static str {
        match *self {
            Self::Plain { italian, .. }
            | Self::Context { italian, .. }
            | Self::Plural { italian, .. } => italian,
        }
    }

    /// What the bound catalog gives, with `{count}` filled as the views do.
    fn shown(&self) -> String {
        match *self {
            Self::Plain { msgid, .. } => gettext(msgid),
            Self::Context { context, msgid, .. } => pgettext(context, msgid),
            Self::Plural {
                one, other, count, ..
            } => ngettext(one, other, count).replace("{count}", &count.to_string()),
        }
    }
}

const WORD: &str = "{count} word";
const WORDS: &str = "{count} words";
const KEPT_ONE: &str = "The book changed after the interrupted save, so the save was not applied. Your version of {count} file was kept next to the book.";
const KEPT_MANY: &str = "The book changed after the interrupted save, so the save was not applied. Your versions of {count} files were kept next to the book.";

const TABLE: &[Row] = &[
    Row::Plain {
        msgid: "Create your first book.",
        italian: "Crea il tuo primo libro.",
    },
    Row::Context {
        context: "bookshelf",
        msgid: "New book",
        italian: "Nuovo libro",
    },
    Row::Context {
        context: "window title",
        msgid: "Library",
        italian: "Libreria",
    },
    Row::Plural {
        one: WORD,
        other: WORDS,
        count: 0,
        italian: "0 parole",
    },
    Row::Plural {
        one: WORD,
        other: WORDS,
        count: 1,
        italian: "1 parola",
    },
    Row::Plural {
        one: WORD,
        other: WORDS,
        count: 2,
        italian: "2 parole",
    },
    Row::Plural {
        one: KEPT_ONE,
        other: KEPT_MANY,
        count: 1,
        italian: "Il libro è cambiato dopo il salvataggio interrotto, quindi il salvataggio non è stato applicato. La tua versione di 1 file è stata conservata accanto al libro.",
    },
    Row::Plural {
        one: KEPT_ONE,
        other: KEPT_MANY,
        count: 2,
        italian: "Il libro è cambiato dopo il salvataggio interrotto, quindi il salvataggio non è stato applicato. Le tue versioni di 2 file sono state conservate accanto al libro.",
    },
    Row::Plain {
        msgid: "A file of this book changed outside Stesura. Nothing was changed.",
        italian: "Un file di questo libro è stato modificato fuori da Stesura. Non è stato modificato nulla.",
    },
    Row::Plain {
        msgid: "Rename",
        italian: "Rinomina",
    },
    Row::Plain {
        msgid: "Rename chapter",
        italian: "Rinomina capitolo",
    },
    Row::Plain {
        msgid: "New Chapter",
        italian: "Nuovo capitolo",
    },
    Row::Plain {
        msgid: "Move Up",
        italian: "Sposta in su",
    },
    Row::Plain {
        msgid: "Move Down",
        italian: "Sposta in giù",
    },
    Row::Plain {
        msgid: "Split Chapter",
        italian: "Dividi capitolo",
    },
    Row::Plain {
        msgid: "Merge With Previous Chapter",
        italian: "Unisci al capitolo precedente",
    },
    Row::Plain {
        msgid: "Delete Chapter",
        italian: "Elimina capitolo",
    },
    Row::Plain {
        msgid: "Strikethrough",
        italian: "Barrato",
    },
    Row::Plain {
        msgid: "Flush Paragraph",
        italian: "Paragrafo senza rientro",
    },
    Row::Plain {
        msgid: "Poetry",
        italian: "Poesia",
    },
    Row::Plain {
        msgid: "Body Paragraph",
        italian: "Paragrafo di testo",
    },
    Row::Plain {
        msgid: "Preferences",
        italian: "Preferenze",
    },
    Row::Plain {
        msgid: "Optional Features",
        italian: "Funzionalità opzionali",
    },
    Row::Plain {
        msgid: "Page",
        italian: "Pagina",
    },
    Row::Plain {
        msgid: "Format",
        italian: "Formato",
    },
    Row::Context {
        context: "section of the main menu",
        msgid: "Chapter",
        italian: "Capitolo",
    },
    Row::Plain {
        msgid: "Manuscript",
        italian: "Manoscritto",
    },
    Row::Plain {
        msgid: "Main menu",
        italian: "Menu principale",
    },
    Row::Plain {
        msgid: "Show or hide the book pane",
        italian: "Mostra o nascondi il pannello Libro",
    },
    Row::Plain {
        msgid: "Show or hide the margin pane",
        italian: "Mostra o nascondi il pannello Margine",
    },
];

/// Compares every row of the table with the catalog bound at start-up and
/// prints the number of rows that matched. `binding` is the outcome of
/// `i18n::init`.
///
/// # Errors
/// The start-up binding failure, named by its variant (for example
/// `LocaleUnavailable`), or the msgid of the first row whose shown text is not
/// the expected Italian.
pub(crate) fn run(binding: Result<(), I18nError>) -> Result<(), Box<dyn std::error::Error>> {
    if let Err(error) = binding {
        return Err(format!("Locale smoke: it, {error:?}: {error}").into());
    }
    // Table order, so the reported msgid is the first mismatching one.
    for row in TABLE {
        let shown = row.shown();
        if shown != row.italian() {
            return Err(format!(
                "Locale smoke: it, msgid {:?} shows {shown:?}, expected {:?}",
                row.msgid(),
                row.italian()
            )
            .into());
        }
    }
    println!(
        "Locale smoke: it, {} strings and plural forms match",
        TABLE.len()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    // No catalog is bound here, so every lookup gives its English msgid.
    use super::*;
    use crate::ui::{error_text, library_text};
    use stesura_core::storage::RecoveryOutcome;

    #[test]
    fn every_expected_italian_differs_from_its_english_and_is_complete() {
        for row in TABLE {
            assert_ne!(row.italian(), row.msgid());
            assert_ne!(row.italian(), row.shown());
            assert!(!row.italian().contains(['{', '}']), "{}", row.italian());
        }
    }

    #[test]
    fn table_covers_plain_the_library_context_and_the_plural_counts() {
        assert!(TABLE.iter().any(|row| matches!(row, Row::Plain { .. })));
        let wanted = ("window title", "Library");
        assert!(
            TABLE.iter().any(|row| matches!(
                row,
                Row::Context { context, msgid, .. } if (*context, *msgid) == wanted
            )),
            "{wanted:?}"
        );
        for (msgid, wanted) in [(WORD, &[0, 1, 2][..]), (KEPT_ONE, &[1, 2][..])] {
            let counts: Vec<u32> = TABLE
                .iter()
                .filter_map(|row| match row {
                    Row::Plural { one, count, .. } if *one == msgid => Some(*count),
                    _ => None,
                })
                .collect();
            assert_eq!(counts, wanted, "{msgid}");
        }
    }

    /// A msgid that drifts from production would only surface under the
    /// Italian locale, which CI alone has.
    #[test]
    fn kept_both_and_error_rows_look_up_the_production_msgids() {
        let shown: Vec<String> = TABLE.iter().map(Row::shown).collect();
        for expected in [
            library_text::recovery_text(RecoveryOutcome::KeptBoth { retained: 1 }),
            library_text::recovery_text(RecoveryOutcome::KeptBoth { retained: 2 }),
            error_text::message(&stesura_core::Error::ExternalChange),
        ] {
            assert!(shown.contains(&expected), "{expected}");
        }
    }
}
