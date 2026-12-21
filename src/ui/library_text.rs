//! Wording for the library listing (FR-27).
//!
//! Two jobs live here: naming why a book directory cannot be opened
//! (`DamageReason`) and saying what recovering an interrupted save did
//! (`RecoveryOutcome`). The wording is chosen from the variant alone, so no
//! path, OS text or file name reaches a widget. Each text is a whole gettext
//! msgid, looked up without GTK types, so the tests need no display.

use gettextrs::{gettext, ngettext};
use stesura_core::storage::{DamageReason, RecoveryOutcome};
use uuid::Uuid;

/// Words why the book directory `id` cannot be opened. Only the first eight
/// characters of the UUID are shown: enough to tell directories apart without
/// printing a path. The match has no wildcard arm, so a new reason cannot be
/// added without its wording.
pub(super) fn damage_text(id: Uuid, reason: DamageReason) -> String {
    let text = match reason {
        DamageReason::UnreadableManifest => gettext("Book {id} cannot be opened: its manifest cannot be read. Nothing was changed."),
        DamageReason::InvalidManifest => gettext("Book {id} cannot be opened: its manifest is not valid. Nothing was changed."),
        DamageReason::UnsupportedVersion => gettext("Book {id} cannot be opened: it was saved in a format this version of Stesura does not support. Nothing was changed."),
        DamageReason::UntrustedJournal => gettext("Book {id} cannot be opened: its recovery record cannot be trusted. Nothing was changed."),
    };
    // A hyphenated UUID is ASCII, so the first eight bytes are eight characters.
    text.replace("{id}", &id.to_string()[..8])
}

/// Words what recovering an interrupted save did. `KeptBoth` takes its plural
/// form from the number of retained files.
pub(super) fn recovery_text(outcome: RecoveryOutcome) -> String {
    match outcome {
        RecoveryOutcome::NothingPending => {
            gettext("There was no interrupted save to recover. Nothing was changed.")
        }
        RecoveryOutcome::Replayed => gettext("The interrupted save was completed."),
        RecoveryOutcome::KeptBoth { retained } => ngettext(
            "The book changed after the interrupted save, so the save was not applied. Your version of {count} file was kept next to the book.",
            "The book changed after the interrupted save, so the save was not applied. Your versions of {count} files were kept next to the book.",
            // Plural rules only need the magnitude, so a count past u32 saturates.
            u32::try_from(retained).unwrap_or(u32::MAX),
        )
        .replace("{count}", &retained.to_string()),
    }
}

#[cfg(test)]
mod tests {
    // No catalog is bound here, so every text is its English msgid.
    use super::*;

    const ID: &str = "1a2b3c4d-0000-4000-8000-000000000001";
    const REASONS: [DamageReason; 4] = [
        DamageReason::UnreadableManifest,
        DamageReason::InvalidManifest,
        DamageReason::UnsupportedVersion,
        DamageReason::UntrustedJournal,
    ];

    fn damaged_texts() -> Vec<String> {
        let id = Uuid::parse_str(ID).unwrap();
        REASONS
            .iter()
            .map(|reason| damage_text(id, *reason))
            .collect()
    }

    fn all_texts() -> Vec<String> {
        let mut texts = damaged_texts();
        for outcome in [
            RecoveryOutcome::NothingPending,
            RecoveryOutcome::Replayed,
            RecoveryOutcome::KeptBoth { retained: 1 },
            RecoveryOutcome::KeptBoth { retained: 2 },
        ] {
            texts.push(recovery_text(outcome));
        }
        texts
    }

    #[test]
    fn every_text_is_non_empty() {
        for text in all_texts() {
            assert!(!text.is_empty());
        }
    }

    #[test]
    fn damaged_text_names_the_first_eight_characters_of_the_id() {
        for text in damaged_texts() {
            assert!(text.contains("1a2b3c4d"), "{text}");
            assert!(!text.contains(ID), "{text}");
        }
    }

    #[test]
    fn damaged_texts_differ_per_reason_and_end_with_nothing_was_changed() {
        let texts = damaged_texts();
        for (index, text) in texts.iter().enumerate() {
            assert!(text.ends_with("Nothing was changed."), "{text}");
            assert!(!texts[..index].contains(text), "{text}");
        }
    }

    #[test]
    fn kept_both_has_distinct_singular_and_plural_wording() {
        let one = recovery_text(RecoveryOutcome::KeptBoth { retained: 1 });
        let two = recovery_text(RecoveryOutcome::KeptBoth { retained: 2 });
        assert_ne!(one, two);
        assert!(two.contains('2'), "{two}");
    }

    #[test]
    fn no_text_exposes_a_path_file_name_or_placeholder() {
        for text in all_texts() {
            for forbidden in ["/", "\\", ".toml", "{id}", "{count}"] {
                assert!(!text.contains(forbidden), "{text}");
            }
        }
    }
}
