//! English and Italian wording for the library listing (FR-27).
//!
//! Two jobs live here: naming why a book directory cannot be opened
//! (`DamageReason`) and saying what recovering an interrupted save did
//! (`RecoveryOutcome`). The wording is chosen from the variant alone, so no
//! path, OS text or file name reaches a widget. The pairs are built without
//! GTK types, so the tests need no display; only the two entry points consult
//! the session language.

#![allow(dead_code)] // Consumed by the library listing added in TASK-43.

use stesura_core::storage::{DamageReason, RecoveryOutcome};
use uuid::Uuid;

/// The same sentence in both supported languages; the caller selects one.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Text {
    english: String,
    italian: String,
}

/// Words why the book directory `id` cannot be opened. Only the first eight
/// characters of the UUID are shown: enough to tell directories apart without
/// printing a path. The match has no wildcard arm, so a new reason cannot be
/// added without its wording.
pub(super) fn damage_text(id: Uuid, reason: DamageReason) -> String {
    let text = damage_pair(id, reason);
    if super::italian() {
        text.italian
    } else {
        text.english
    }
}

/// Words what recovering an interrupted save did. `KeptBoth` has a singular
/// and a plural form because it reports a count.
pub(super) fn recovery_text(outcome: RecoveryOutcome) -> String {
    let text = recovery_pair(outcome);
    if super::italian() {
        text.italian
    } else {
        text.english
    }
}

fn damage_pair(id: Uuid, reason: DamageReason) -> Text {
    // A hyphenated UUID is ASCII, so the first eight bytes are eight characters.
    let hyphenated = id.to_string();
    let short = &hyphenated[..8];
    match reason {
        DamageReason::UnreadableManifest => Text {
            english: format!("Book {short} cannot be opened: its manifest cannot be read. Nothing was changed."),
            italian: format!("Il libro {short} non può essere aperto: il suo manifesto non è leggibile. Non è stato modificato nulla."),
        },
        DamageReason::InvalidManifest => Text {
            english: format!("Book {short} cannot be opened: its manifest is not valid. Nothing was changed."),
            italian: format!("Il libro {short} non può essere aperto: il suo manifesto non è valido. Non è stato modificato nulla."),
        },
        DamageReason::UnsupportedVersion => Text {
            english: format!("Book {short} cannot be opened: it was saved in a format this version of Stesura does not support. Nothing was changed."),
            italian: format!("Il libro {short} non può essere aperto: è salvato in un formato che questa versione di Stesura non supporta. Non è stato modificato nulla."),
        },
        DamageReason::UntrustedJournal => Text {
            english: format!("Book {short} cannot be opened: its recovery record cannot be trusted. Nothing was changed."),
            italian: format!("Il libro {short} non può essere aperto: il suo registro di recupero non è affidabile. Non è stato modificato nulla."),
        },
    }
}

fn recovery_pair(outcome: RecoveryOutcome) -> Text {
    match outcome {
        RecoveryOutcome::NothingPending => Text {
            english: "There was no interrupted save to recover. Nothing was changed.".to_owned(),
            italian: "Non c'era alcun salvataggio interrotto da recuperare. Non è stato modificato nulla.".to_owned(),
        },
        RecoveryOutcome::Replayed => Text {
            english: "The interrupted save was completed.".to_owned(),
            italian: "Il salvataggio interrotto è stato completato.".to_owned(),
        },
        RecoveryOutcome::KeptBoth { retained: 1 } => Text {
            english: "The book changed after the interrupted save, so the save was not applied. Your version of 1 file was kept next to the book.".to_owned(),
            italian: "Il libro è cambiato dopo il salvataggio interrotto, quindi il salvataggio non è stato applicato. La tua versione di 1 file è stata conservata accanto al libro.".to_owned(),
        },
        RecoveryOutcome::KeptBoth { retained } => Text {
            english: format!("The book changed after the interrupted save, so the save was not applied. Your versions of {retained} files were kept next to the book."),
            italian: format!("Il libro è cambiato dopo il salvataggio interrotto, quindi il salvataggio non è stato applicato. Le tue versioni di {retained} file sono state conservate accanto al libro."),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "1a2b3c4d-0000-4000-8000-000000000001";
    const REASONS: [DamageReason; 4] = [
        DamageReason::UnreadableManifest,
        DamageReason::InvalidManifest,
        DamageReason::UnsupportedVersion,
        DamageReason::UntrustedJournal,
    ];

    fn all_texts() -> Vec<Text> {
        let id = Uuid::parse_str(ID).unwrap();
        let mut texts: Vec<Text> = REASONS
            .iter()
            .map(|reason| damage_pair(id, *reason))
            .collect();
        for outcome in [
            RecoveryOutcome::NothingPending,
            RecoveryOutcome::Replayed,
            RecoveryOutcome::KeptBoth { retained: 1 },
            RecoveryOutcome::KeptBoth { retained: 2 },
        ] {
            texts.push(recovery_pair(outcome));
        }
        texts
    }

    #[test]
    fn every_text_is_non_empty_and_differs_between_languages() {
        for text in all_texts() {
            assert!(!text.english.is_empty(), "{text:?}");
            assert!(!text.italian.is_empty(), "{text:?}");
            assert_ne!(text.english, text.italian);
        }
    }

    #[test]
    fn damaged_text_names_the_first_eight_characters_of_the_id() {
        let id = Uuid::parse_str(ID).unwrap();
        for reason in REASONS {
            let text = damage_pair(id, reason);
            assert!(text.english.contains("1a2b3c4d"), "{text:?}");
            assert!(text.italian.contains("1a2b3c4d"), "{text:?}");
            assert!(!text.english.contains(ID), "{text:?}");
        }
    }

    #[test]
    fn damaged_texts_differ_per_reason_and_end_with_nothing_was_changed() {
        let id = Uuid::parse_str(ID).unwrap();
        let english: Vec<String> = REASONS
            .iter()
            .map(|reason| damage_pair(id, *reason).english)
            .collect();
        for (index, text) in english.iter().enumerate() {
            assert!(text.ends_with("Nothing was changed."), "{text}");
            assert!(!english[..index].contains(text), "{text}");
        }
    }

    #[test]
    fn kept_both_has_distinct_singular_and_plural_wording() {
        let one = recovery_pair(RecoveryOutcome::KeptBoth { retained: 1 });
        let two = recovery_pair(RecoveryOutcome::KeptBoth { retained: 2 });
        assert_ne!(one.english, two.english);
        assert_ne!(one.italian, two.italian);
        assert!(two.english.contains('2'), "{two:?}");
        assert!(two.italian.contains('2'), "{two:?}");
    }

    #[test]
    fn no_text_exposes_a_path_or_file_name() {
        for text in all_texts() {
            for sentence in [&text.english, &text.italian] {
                for forbidden in ["/", "\\", ".toml"] {
                    assert!(!sentence.contains(forbidden), "{sentence}");
                }
            }
        }
    }
}
