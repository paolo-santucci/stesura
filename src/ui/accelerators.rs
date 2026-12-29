//! Shortcut table: the single list of the window actions, their accelerators
//! and scopes (spec 5.1.11), and the clash validation that keeps it consistent.
//!
//! The table only describes. Installing the controllers and the actions that
//! realise it belongs to the window composition; the shortcuts dialog is built
//! from this same table, so a listed shortcut is a bound shortcut.

use gettextrs::gettext;

/// Where an accelerator is caught, which decides what it may clash with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Scope {
    /// An application accelerator on the window.
    Window,
    /// Active only while the BOOK pane has focus; the page keeps its own meaning.
    BookPane,
    /// Window accelerator that also wins over the text view on the page.
    PageCaptureAndWindow,
}

/// The group of the shortcuts dialog an entry is listed under.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Section {
    General,
    /// The keys of the bookshelf, which its `keys` lists.
    Library,
    Editing,
    Format,
    Chapters,
    Notes,
    /// The keys of the structure view, which `structure_keys` lists.
    Structure,
    Navigation,
    View,
}

/// One action of the window with its keyboard binding.
pub(super) struct ShortcutEntry {
    /// The full action name, such as "win.undo".
    pub(super) action: &'static str,
    /// GTK accelerator strings; empty when the action lives in a menu only.
    pub(super) accelerators: &'static [&'static str],
    pub(super) scope: Scope,
    /// The translated label. A function so that each msgid is a literal
    /// gettext call the catalog tools can see.
    pub(super) label: fn() -> String,
    pub(super) section: Section,
    /// True when the accelerator knowingly replaces a binding of the text view
    /// and a test shows the action wins.
    pub(super) overrides_text_view: bool,
}

/// Why a table was rejected; each variant carries the offending accelerator.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum ShortcutFault {
    /// Two entries (or one entry twice) use the accelerator.
    Duplicate(&'static str),
    /// The accelerator is a text view binding and the entry is not an override.
    TextViewClash(&'static str),
    /// The accelerator belongs to the input method or the emoji chooser.
    Reserved(&'static str),
}

/// Accelerators the platform owns: the IBus Unicode entry and the emoji chooser.
/// The other key of that chooser, Ctrl+;, belongs to the spell check (LNG-03).
const RESERVED: &[&str] = &["<Primary><Shift>u", "<Primary>period"];

/// The default bindings of the GTK 4 text view that a window action could
/// shadow. Kept by hand: GTK offers no list of them.
const TEXT_VIEW_BINDINGS: &[&str] = &[
    "<Primary>z",
    "<Primary><Shift>z",
    "<Primary>y",
    "<Primary>c",
    "<Primary>x",
    "<Primary>v",
    "<Primary>a",
    "<Primary><Shift>a",
    "<Primary>Insert",
    "<Shift>Insert",
    "<Shift>Delete",
    "<Primary>Left",
    "<Primary>Right",
    "<Primary>Up",
    "<Primary>Down",
    "<Primary><Shift>Left",
    "<Primary><Shift>Right",
    "<Primary><Shift>Up",
    "<Primary><Shift>Down",
    "<Primary>Home",
    "<Primary>End",
    "<Primary>Page_Up",
    "<Primary>Page_Down",
    "<Primary>Delete",
    "<Primary>BackSpace",
    "<Primary>semicolon",
    "F7",
];

/// The table of spec 5.1.11. The order is the order of the shortcuts dialog.
pub(super) const SHORTCUTS: &[ShortcutEntry] = &[
    ShortcutEntry {
        action: "win.undo",
        accelerators: &["<Primary>z"],
        scope: Scope::PageCaptureAndWindow,
        label: || gettext("Undo"),
        section: Section::Editing,
        overrides_text_view: true,
    },
    ShortcutEntry {
        action: "win.redo",
        accelerators: &["<Primary><Shift>z"],
        scope: Scope::PageCaptureAndWindow,
        label: || gettext("Redo"),
        section: Section::Editing,
        overrides_text_view: true,
    },
    ShortcutEntry {
        action: "win.find-replace",
        accelerators: &["<Primary>h"],
        scope: Scope::Window,
        label: || gettext("Find and Replace"),
        section: Section::Editing,
        overrides_text_view: false,
    },
    // The module Poetry adds the action; without it the key does nothing (EDT-03).
    ShortcutEntry {
        action: "win.poetry-paragraph",
        accelerators: &["<Primary><Shift>Return", "<Primary><Shift>KP_Enter"],
        scope: Scope::Window,
        label: || gettext("New Poetry Paragraph"),
        section: Section::Editing,
        overrides_text_view: false,
    },
    ShortcutEntry {
        action: "win.check-spelling",
        // F7 beside the key of LNG-03: on many layouts, the Italian one among
        // them, the semicolon needs Shift.
        accelerators: &["<Primary>semicolon", "F7"],
        scope: Scope::PageCaptureAndWindow,
        label: || gettext("Check Spelling"),
        section: Section::Editing,
        overrides_text_view: true,
    },
    ShortcutEntry {
        action: "win.bold",
        accelerators: &["<Primary>b"],
        scope: Scope::Window,
        label: || gettext("Bold"),
        section: Section::Format,
        overrides_text_view: false,
    },
    ShortcutEntry {
        action: "win.italic",
        accelerators: &["<Primary>i"],
        scope: Scope::Window,
        label: || gettext("Italic"),
        section: Section::Format,
        overrides_text_view: false,
    },
    ShortcutEntry {
        action: "win.underline",
        accelerators: &["<Primary>u"],
        scope: Scope::Window,
        label: || gettext("Underline"),
        section: Section::Format,
        overrides_text_view: false,
    },
    ShortcutEntry {
        action: "win.strike",
        accelerators: &[],
        scope: Scope::Window,
        label: || gettext("Strikethrough"),
        section: Section::Format,
        overrides_text_view: false,
    },
    ShortcutEntry {
        action: "win.flush",
        accelerators: &[],
        scope: Scope::Window,
        label: || gettext("Flush Paragraph"),
        section: Section::Format,
        overrides_text_view: false,
    },
    ShortcutEntry {
        action: "win.poetry",
        accelerators: &[],
        scope: Scope::Window,
        label: || gettext("Poetry"),
        section: Section::Format,
        overrides_text_view: false,
    },
    ShortcutEntry {
        action: "win.body-paragraph",
        accelerators: &[],
        scope: Scope::Window,
        label: || gettext("Body Paragraph"),
        section: Section::Format,
        overrides_text_view: false,
    },
    ShortcutEntry {
        action: "win.rename-chapter",
        accelerators: &["F2"],
        scope: Scope::Window,
        label: || gettext("Rename"),
        section: Section::Chapters,
        overrides_text_view: false,
    },
    ShortcutEntry {
        action: "win.page-kind",
        accelerators: &[],
        scope: Scope::Window,
        label: || gettext("Page Kind…"),
        section: Section::Chapters,
        overrides_text_view: false,
    },
    ShortcutEntry {
        action: "win.export-chapter",
        accelerators: &[],
        scope: Scope::Window,
        label: || gettext("Export Chapter…"),
        section: Section::Chapters,
        overrides_text_view: false,
    },
    ShortcutEntry {
        action: "win.number-by-part",
        accelerators: &[],
        scope: Scope::Window,
        label: || gettext("Restart Chapter Numbers in Each Part"),
        section: Section::Chapters,
        overrides_text_view: false,
    },
    ShortcutEntry {
        action: "win.new-chapter",
        accelerators: &["<Primary><Shift>t"],
        scope: Scope::Window,
        label: || gettext("New Chapter"),
        section: Section::Chapters,
        overrides_text_view: false,
    },
    ShortcutEntry {
        action: "win.move-chapter-up",
        accelerators: &["<Primary><Shift>Up"],
        scope: Scope::BookPane,
        label: || gettext("Move Up"),
        section: Section::Chapters,
        overrides_text_view: false,
    },
    ShortcutEntry {
        action: "win.move-chapter-down",
        accelerators: &["<Primary><Shift>Down"],
        scope: Scope::BookPane,
        label: || gettext("Move Down"),
        section: Section::Chapters,
        overrides_text_view: false,
    },
    ShortcutEntry {
        action: "win.split-chapter",
        accelerators: &[],
        scope: Scope::Window,
        label: || gettext("Split Chapter"),
        section: Section::Chapters,
        overrides_text_view: false,
    },
    ShortcutEntry {
        action: "win.merge-previous",
        accelerators: &[],
        scope: Scope::Window,
        label: || gettext("Merge With Previous Chapter"),
        section: Section::Chapters,
        overrides_text_view: false,
    },
    ShortcutEntry {
        action: "win.delete-chapter",
        accelerators: &[],
        scope: Scope::Window,
        label: || gettext("Delete Chapter"),
        section: Section::Chapters,
        overrides_text_view: false,
    },
    ShortcutEntry {
        action: "win.placeholder",
        accelerators: &["<Primary><Shift>x"],
        scope: Scope::Window,
        label: || gettext("Placeholder at the caret"),
        section: Section::Notes,
        overrides_text_view: false,
    },
    ShortcutEntry {
        action: "win.move-to-darlings",
        accelerators: &["<Primary><Shift>d"],
        scope: Scope::Window,
        label: || gettext("Send the selection to Darlings"),
        section: Section::Notes,
        overrides_text_view: false,
    },
    ShortcutEntry {
        action: "win.dismiss-sketch",
        accelerators: &["<Primary><Shift>k"],
        scope: Scope::Window,
        label: || gettext("Dismiss the sketch on the page"),
        section: Section::Notes,
        overrides_text_view: false,
    },
    ShortcutEntry {
        action: "win.toggle-book-pane",
        accelerators: &["F9"],
        scope: Scope::Window,
        label: || gettext("Show or hide the book pane"),
        section: Section::View,
        overrides_text_view: false,
    },
    ShortcutEntry {
        action: "win.toggle-margin-pane",
        accelerators: &["<Shift>F9"],
        scope: Scope::Window,
        label: || gettext("Show or hide the margin pane"),
        section: Section::View,
        overrides_text_view: false,
    },
    ShortcutEntry {
        action: "win.next-region",
        accelerators: &["F6"],
        scope: Scope::Window,
        label: || gettext("Next region"),
        section: Section::Navigation,
        overrides_text_view: false,
    },
    ShortcutEntry {
        action: "win.previous-region",
        accelerators: &["<Shift>F6"],
        scope: Scope::Window,
        label: || gettext("Previous region"),
        section: Section::Navigation,
        overrides_text_view: false,
    },
    ShortcutEntry {
        action: "win.find",
        accelerators: &["<Primary>f"],
        scope: Scope::Window,
        label: || gettext("Find"),
        section: Section::Navigation,
        overrides_text_view: false,
    },
    ShortcutEntry {
        action: "win.find-next",
        accelerators: &["<Primary>g"],
        scope: Scope::Window,
        label: || gettext("Find next"),
        section: Section::Navigation,
        overrides_text_view: false,
    },
    ShortcutEntry {
        action: "win.find-previous",
        accelerators: &["<Primary><Shift>g"],
        scope: Scope::Window,
        label: || gettext("Find previous"),
        section: Section::Navigation,
        overrides_text_view: false,
    },
    ShortcutEntry {
        action: "win.previous-chapter",
        accelerators: &["<Primary>Page_Up"],
        scope: Scope::PageCaptureAndWindow,
        label: || gettext("Previous chapter"),
        section: Section::Navigation,
        overrides_text_view: true,
    },
    ShortcutEntry {
        action: "win.next-chapter",
        accelerators: &["<Primary>Page_Down"],
        scope: Scope::PageCaptureAndWindow,
        label: || gettext("Next chapter"),
        section: Section::Navigation,
        overrides_text_view: true,
    },
    ShortcutEntry {
        action: "win.next-placeholder",
        accelerators: &["<Primary>j"],
        scope: Scope::Window,
        label: || gettext("Next open placeholder"),
        section: Section::Navigation,
        overrides_text_view: false,
    },
    ShortcutEntry {
        action: "win.previous-placeholder",
        accelerators: &["<Primary><Shift>j"],
        scope: Scope::Window,
        label: || gettext("Previous open placeholder"),
        section: Section::Navigation,
        overrides_text_view: false,
    },
    ShortcutEntry {
        action: "win.go-to",
        accelerators: &["<Primary>l"],
        scope: Scope::Window,
        label: || gettext("Go to"),
        section: Section::Navigation,
        overrides_text_view: false,
    },
    ShortcutEntry {
        action: "win.zoom-in",
        accelerators: &["<Primary>plus", "<Primary>equal"],
        scope: Scope::Window,
        label: || gettext("Zoom in"),
        section: Section::View,
        overrides_text_view: false,
    },
    ShortcutEntry {
        action: "win.zoom-out",
        accelerators: &["<Primary>minus"],
        scope: Scope::Window,
        label: || gettext("Zoom out"),
        section: Section::View,
        overrides_text_view: false,
    },
    ShortcutEntry {
        action: "win.zoom-reset",
        accelerators: &["<Primary>0"],
        scope: Scope::Window,
        label: || gettext("Reset zoom"),
        section: Section::View,
        overrides_text_view: false,
    },
    ShortcutEntry {
        action: "win.take-snapshot",
        accelerators: &["<Primary>s"],
        scope: Scope::Window,
        label: || gettext("Take Snapshot"),
        section: Section::General,
        overrides_text_view: false,
    },
    ShortcutEntry {
        action: "win.snapshots",
        accelerators: &[],
        scope: Scope::Window,
        label: || gettext("Snapshots…"),
        section: Section::General,
        overrides_text_view: false,
    },
    // Focus Mode and typewriter scrolling: the window has the actions while the module
    // is on.
    ShortcutEntry {
        action: "win.focus-mode",
        accelerators: &["<Primary><Shift>f"],
        scope: Scope::Window,
        label: || gettext("Focus Mode"),
        section: Section::View,
        overrides_text_view: false,
    },
    ShortcutEntry {
        action: "win.typewriter-scrolling",
        accelerators: &[],
        scope: Scope::Window,
        label: || gettext("Typewriter Scrolling"),
        section: Section::View,
        overrides_text_view: false,
    },
    ShortcutEntry {
        action: "win.fullscreen",
        accelerators: &["F11"],
        scope: Scope::Window,
        label: || gettext("Fullscreen"),
        section: Section::View,
        overrides_text_view: false,
    },
    ShortcutEntry {
        action: "win.preview",
        accelerators: &["<Primary><Shift>p"],
        scope: Scope::Window,
        label: || gettext("Preview"),
        section: Section::General,
        overrides_text_view: false,
    },
    ShortcutEntry {
        action: "win.export",
        accelerators: &["<Primary><Shift>e"],
        scope: Scope::Window,
        label: || gettext("Export…"),
        section: Section::General,
        overrides_text_view: false,
    },
    ShortcutEntry {
        action: "win.email-draft",
        accelerators: &["<Primary>e"],
        scope: Scope::Window,
        label: || gettext("Email Draft to Myself"),
        section: Section::General,
        overrides_text_view: false,
    },
    ShortcutEntry {
        action: "win.preferences",
        accelerators: &["<Primary>comma"],
        scope: Scope::Window,
        label: || gettext("Preferences"),
        section: Section::General,
        overrides_text_view: false,
    },
    ShortcutEntry {
        action: "win.show-shortcuts",
        accelerators: &["<Primary>question"],
        scope: Scope::Window,
        label: || gettext("Keyboard Shortcuts"),
        section: Section::General,
        overrides_text_view: false,
    },
    ShortcutEntry {
        action: "win.about",
        accelerators: &[],
        scope: Scope::Window,
        label: || gettext("About Stesura"),
        section: Section::General,
        overrides_text_view: false,
    },
    ShortcutEntry {
        action: "win.library",
        accelerators: &["<Alt>Left"],
        scope: Scope::Window,
        label: || gettext("Back to the library"),
        section: Section::General,
        overrides_text_view: false,
    },
    ShortcutEntry {
        action: super::closing::CLOSE_WINDOW,
        accelerators: &["<Primary>w"],
        scope: Scope::Window,
        label: || gettext("Close Window"),
        section: Section::General,
        overrides_text_view: false,
    },
    ShortcutEntry {
        action: super::closing::QUIT,
        accelerators: &["<Primary>q"],
        scope: Scope::Window,
        label: || gettext("Quit"),
        section: Section::General,
        overrides_text_view: false,
    },
];

/// The translated label of the table entry of `action`, the one source of
/// the label of an action in the menus, the row menu, the add row of the BOOK
/// pane, the pane toggle tooltips and the shortcuts window.
///
/// # Panics
///
/// When `action` is not in [`SHORTCUTS`]: a programmer error that every debug
/// run and the tests catch, never an input failure.
pub(super) fn label_of(action: &str) -> String {
    let Some(entry) = SHORTCUTS.iter().find(|entry| entry.action == action) else {
        panic!("{action} is not an action of the shortcut table");
    };
    (entry.label)()
}

/// The shortcuts of the table entry of `action` for the capture phase of the
/// page, one per accelerator: what a [`Scope::PageCaptureAndWindow`] entry needs
/// to run ahead of the text view's own binding.
pub(super) fn page_shortcuts(action: &str) -> Vec<gtk::Shortcut> {
    let entry = SHORTCUTS.iter().find(|entry| entry.action == action);
    let accelerators = entry.map_or(&[][..], |entry| entry.accelerators);
    accelerators
        .iter()
        .filter_map(|accelerator| gtk::ShortcutTrigger::parse_string(accelerator))
        .map(|trigger| gtk::Shortcut::new(Some(trigger), Some(gtk::NamedAction::new(action))))
        .collect()
}

/// Checks the table against the clash rule of spec 5.1.11 (FR-59).
///
/// Order of the checks: a reserved accelerator is rejected first, whatever its
/// flag says; then an accelerator used twice; then a text view binding that no
/// entry has marked as an intentional override. Entries scoped to the BOOK
/// pane are exempt from the last check because the page never sees them.
/// Accelerators are compared as the strings GTK parses, without normalising.
///
/// # Errors
///
/// The first fault found, in table order within each check.
pub(super) fn validate(table: &[ShortcutEntry]) -> Result<(), ShortcutFault> {
    for entry in table {
        for accelerator in entry.accelerators {
            if RESERVED.contains(accelerator) {
                return Err(ShortcutFault::Reserved(accelerator));
            }
        }
    }

    // Walks every accelerator once, remembering those already seen, to find
    // the first that appears a second time.
    let mut seen: Vec<&str> = Vec::new();
    for entry in table {
        for accelerator in entry.accelerators {
            if seen.contains(accelerator) {
                return Err(ShortcutFault::Duplicate(accelerator));
            }
            seen.push(accelerator);
        }
    }

    for entry in table {
        if entry.overrides_text_view || entry.scope == Scope::BookPane {
            continue;
        }
        for accelerator in entry.accelerators {
            if TEXT_VIEW_BINDINGS.contains(accelerator) {
                return Err(ShortcutFault::TextViewClash(accelerator));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::closing::{CLOSE_WINDOW, QUIT};
    use super::*;

    fn entry(
        action: &'static str,
        accelerators: &'static [&'static str],
        scope: Scope,
        overrides_text_view: bool,
    ) -> ShortcutEntry {
        ShortcutEntry {
            action,
            accelerators,
            scope,
            label: String::new,
            section: Section::Editing,
            overrides_text_view,
        }
    }

    /// Lower-case words a header-capitalised label may keep inside it: the
    /// articles, conjunctions and prepositions of up to three letters.
    const SMALL_WORDS: &[&str] = &[
        "a", "an", "and", "as", "at", "by", "for", "in", "of", "on", "or", "per", "the", "to",
        "via",
    ];

    /// Whether `label` follows header capitalisation (GNOME HIG): every word
    /// starts upper case, except a small word that is neither first nor last.
    fn header_capitalisation(label: &str) -> bool {
        let words: Vec<&str> = label.split_whitespace().collect();
        let Some(last) = words.len().checked_sub(1) else {
            return false;
        };
        words.iter().enumerate().all(|(index, word)| {
            let upper = word.chars().next().is_some_and(char::is_uppercase);
            upper || (index != 0 && index != last && SMALL_WORDS.contains(word))
        })
    }

    #[test]
    fn header_capitalisation_accepts_title_case_labels() {
        for label in [
            "New Chapter",
            "Move Up",
            "Move Down",
            "Merge With Previous Chapter",
            "Delete Chapter",
            "Split Chapter",
            "Preferences",
            "Move to Darlings",
        ] {
            assert!(header_capitalisation(label), "{label}");
        }
    }

    #[test]
    fn header_capitalisation_rejects_sentence_case_and_lower_case_labels() {
        for label in [
            "New chapter",
            "Move up",
            "Merge with previous chapter",
            "undo",
            "to Move",
            "Move to",
            "",
        ] {
            assert!(!header_capitalisation(label), "{label:?}");
        }
    }

    #[test]
    fn format_and_chapters_entries_and_preferences_use_header_capitalisation() {
        for entry in SHORTCUTS {
            let listed = matches!(entry.section, Section::Format | Section::Chapters)
                || entry.action == "win.preferences";
            if listed {
                let label = (entry.label)();
                assert!(header_capitalisation(&label), "{}: {label}", entry.action);
            }
        }
    }

    #[test]
    fn the_chapter_labels_are_the_mockup_labels() {
        for (action, label) in [
            ("win.rename-chapter", "Rename"),
            ("win.page-kind", "Page Kind…"),
            ("win.export-chapter", "Export Chapter…"),
            ("win.new-chapter", "New Chapter"),
            ("win.move-chapter-up", "Move Up"),
            ("win.move-chapter-down", "Move Down"),
            ("win.split-chapter", "Split Chapter"),
            ("win.merge-previous", "Merge With Previous Chapter"),
            ("win.delete-chapter", "Delete Chapter"),
            ("win.strike", "Strikethrough"),
            ("win.flush", "Flush Paragraph"),
            ("win.poetry", "Poetry"),
            ("win.body-paragraph", "Body Paragraph"),
            ("win.snapshots", "Snapshots…"),
            ("win.export", "Export…"),
            ("win.email-draft", "Email Draft to Myself"),
            ("win.preferences", "Preferences"),
        ] {
            assert_eq!((entry_of(action).label)(), label, "{action}");
        }
    }

    #[test]
    fn label_of_reads_the_table_entry() {
        assert_eq!(
            label_of("win.toggle-book-pane"),
            (entry_of("win.toggle-book-pane").label)()
        );
        assert_eq!(label_of("win.new-chapter"), "New Chapter");
    }

    fn entry_of(action: &str) -> &'static ShortcutEntry {
        SHORTCUTS
            .iter()
            .find(|entry| entry.action == action)
            .unwrap_or_else(|| panic!("{action} is missing from the table"))
    }

    #[test]
    fn the_shipped_table_is_valid() {
        assert_eq!(validate(SHORTCUTS), Ok(()));
    }

    #[test]
    fn the_same_accelerator_on_two_actions_is_a_duplicate() {
        let table = [
            entry("win.a", &["<Primary>z"], Scope::Window, true),
            entry("win.b", &["<Primary>z"], Scope::Window, true),
        ];

        assert_eq!(
            validate(&table),
            Err(ShortcutFault::Duplicate("<Primary>z"))
        );
    }

    #[test]
    fn a_text_view_binding_without_the_override_flag_is_a_clash() {
        let table = [entry("win.a", &["<Primary>c"], Scope::Window, false)];

        assert_eq!(
            validate(&table),
            Err(ShortcutFault::TextViewClash("<Primary>c"))
        );
    }

    #[test]
    fn a_marked_override_of_a_text_view_binding_passes() {
        let table = [entry(
            "win.undo",
            &["<Primary>z"],
            Scope::PageCaptureAndWindow,
            true,
        )];

        assert_eq!(validate(&table), Ok(()));
    }

    #[test]
    fn a_book_pane_accelerator_does_not_clash_with_the_page_bindings() {
        let table = [entry(
            "win.up",
            &["<Primary><Shift>Up"],
            Scope::BookPane,
            false,
        )];

        assert_eq!(validate(&table), Ok(()));
    }

    #[test]
    fn reserved_accelerators_are_rejected_even_when_marked_as_override() {
        const CASES: [&[&str]; 2] = [&["<Primary><Shift>u"], &["<Primary>period"]];

        for accelerators in CASES {
            let table = [ShortcutEntry {
                accelerators,
                ..entry("win.a", &[], Scope::Window, true)
            }];

            assert_eq!(
                validate(&table),
                Err(ShortcutFault::Reserved(accelerators[0]))
            );
        }
    }

    #[test]
    fn every_action_of_the_specification_is_present() {
        const NAMES: &[&str] = &[
            "win.undo",
            "win.redo",
            "win.check-spelling",
            "win.bold",
            "win.italic",
            "win.underline",
            "win.strike",
            "win.flush",
            "win.poetry",
            "win.body-paragraph",
            "win.rename-chapter",
            "win.page-kind",
            "win.export-chapter",
            "win.number-by-part",
            "win.new-chapter",
            "win.move-chapter-up",
            "win.move-chapter-down",
            "win.split-chapter",
            "win.merge-previous",
            "win.delete-chapter",
            "win.poetry-paragraph",
            "win.toggle-book-pane",
            "win.toggle-margin-pane",
            "win.placeholder",
            "win.next-placeholder",
            "win.previous-placeholder",
            "win.move-to-darlings",
            "win.dismiss-sketch",
            "win.next-region",
            "win.previous-region",
            "win.previous-chapter",
            "win.next-chapter",
            "win.go-to",
            "win.find",
            "win.find-replace",
            "win.find-next",
            "win.find-previous",
            "win.zoom-in",
            "win.zoom-out",
            "win.zoom-reset",
            "win.take-snapshot",
            "win.snapshots",
            "win.preview",
            "win.export",
            "win.email-draft",
            "win.preferences",
            "win.show-shortcuts",
            "win.about",
            "win.focus-mode",
            "win.typewriter-scrolling",
            "win.fullscreen",
            "win.library",
            "window.close",
            "app.quit",
        ];

        for name in NAMES {
            assert!(
                SHORTCUTS.iter().any(|entry| entry.action == *name),
                "{name}"
            );
        }
        assert_eq!(SHORTCUTS.len(), NAMES.len());
    }

    #[test]
    fn chapter_moves_are_scoped_to_the_book_pane() {
        assert_eq!(entry_of("win.move-chapter-up").scope, Scope::BookPane);
        assert_eq!(entry_of("win.move-chapter-down").scope, Scope::BookPane);
        assert_eq!(
            entry_of("win.move-chapter-up").accelerators,
            ["<Primary><Shift>Up"]
        );
        assert_eq!(
            entry_of("win.move-chapter-down").accelerators,
            ["<Primary><Shift>Down"]
        );
    }

    #[test]
    fn preferences_is_ctrl_comma_in_the_window_scope_and_general_section() {
        let all: Vec<_> = SHORTCUTS
            .iter()
            .filter(|entry| entry.action == "win.preferences")
            .collect();
        assert_eq!(all.len(), 1, "one entry");
        assert_eq!(all[0].accelerators, ["<Primary>comma"]);
        assert_eq!(all[0].scope, Scope::Window);
        assert_eq!(all[0].section, Section::General);
        assert_eq!((all[0].label)(), "Preferences");
        assert!(!all[0].overrides_text_view);
    }

    #[test]
    fn no_entry_uses_ctrl_1_to_9() {
        for entry in SHORTCUTS {
            for accelerator in entry.accelerators {
                let digit = accelerator
                    .strip_prefix("<Primary>")
                    .is_some_and(|key| matches!(key.as_bytes(), [b'1'..=b'9']));
                assert!(!digit, "{} uses {accelerator}", entry.action);
            }
        }
    }

    #[test]
    fn closing_and_quitting_have_the_standard_keys() {
        assert_eq!(entry_of(CLOSE_WINDOW).accelerators, ["<Primary>w"]);
        assert_eq!(entry_of(QUIT).accelerators, ["<Primary>q"]);
    }

    #[test]
    fn the_library_action_keeps_alt_left() {
        assert_eq!(entry_of("win.library").accelerators, ["<Alt>Left"]);
    }

    #[test]
    fn the_undo_spelling_and_chapter_navigation_overrides_are_flagged() {
        for action in [
            "win.undo",
            "win.redo",
            "win.check-spelling",
            "win.previous-chapter",
            "win.next-chapter",
        ] {
            assert!(entry_of(action).overrides_text_view, "{action}");
            assert!(
                matches!(entry_of(action).scope, Scope::PageCaptureAndWindow),
                "{action}"
            );
        }
    }

    #[test]
    fn every_action_has_a_label_and_an_accelerator_or_a_menu_entry() {
        for entry in SHORTCUTS {
            assert!(!(entry.label)().is_empty(), "{}", entry.action);
            let of_the_window = entry.action.starts_with("win.");
            let closes = [CLOSE_WINDOW, QUIT].contains(&entry.action);
            assert!(of_the_window || closes, "{}", entry.action);
        }
        let menu_only = [
            "win.strike",
            "win.flush",
            "win.poetry",
            "win.body-paragraph",
            "win.page-kind",
            "win.export-chapter",
            "win.number-by-part",
            "win.split-chapter",
            "win.merge-previous",
            "win.delete-chapter",
            // Take Snapshot has the key.
            "win.snapshots",
            "win.about",
            "win.typewriter-scrolling",
        ];
        for entry in SHORTCUTS {
            assert_eq!(
                entry.accelerators.is_empty(),
                menu_only.contains(&entry.action),
                "{}",
                entry.action
            );
        }
    }
}
