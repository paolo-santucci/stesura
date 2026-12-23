//! Shortcut table: the single list of the window actions, their accelerators
//! and scopes (spec 5.1.11), and the clash validation that keeps it consistent.
//!
//! The table only describes. Installing the controllers and the actions that
//! realise it belongs to the window composition; the shortcuts dialog is built
//! from this same table, so a listed shortcut is a bound shortcut.

// Consumers arrive with the window and controller tasks of this milestone.
#![allow(dead_code)]

use gettextrs::gettext;

/// Where an accelerator is caught, which decides what it may clash with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Scope {
    /// An application accelerator on the window.
    Window,
    /// Caught in the capture phase of the page, before the text view.
    PageCapture,
    /// Active only while the BOOK pane has focus; the page keeps its own meaning.
    BookPane,
    /// Window accelerator that also wins over the text view on the page.
    PageCaptureAndWindow,
}

/// The group of the shortcuts dialog an entry is listed under.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Section {
    General,
    Editing,
    Format,
    Chapters,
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
const RESERVED: &[&str] = &["<Primary><Shift>u", "<Primary>period", "<Primary>semicolon"];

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
];

/// Every accelerator of the table, which no feature action may reuse. Kept
/// equal to the table by a test, because a constant cannot be derived from it.
pub(super) const SHELL_ACCELERATORS: &[&str] = &[
    "<Primary>z",
    "<Primary><Shift>z",
    "<Primary>b",
    "<Primary>i",
    "<Primary>u",
    "F2",
    "<Primary><Shift>n",
    "<Primary><Shift>Up",
    "<Primary><Shift>Down",
    "F9",
    "<Shift>F9",
    "F6",
    "<Shift>F6",
    "<Primary>Page_Up",
    "<Primary>Page_Down",
    "<Primary>l",
    "<Primary>plus",
    "<Primary>equal",
    "<Primary>minus",
    "<Primary>0",
    "<Primary>question",
    "<Alt>Left",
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
        label: || gettext("Flush paragraph"),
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
        label: || gettext("Body paragraph"),
        section: Section::Format,
        overrides_text_view: false,
    },
    ShortcutEntry {
        action: "win.rename-chapter",
        accelerators: &["F2"],
        scope: Scope::Window,
        label: || gettext("Rename chapter"),
        section: Section::Chapters,
        overrides_text_view: false,
    },
    ShortcutEntry {
        action: "win.new-chapter",
        accelerators: &["<Primary><Shift>n"],
        scope: Scope::Window,
        label: || gettext("New chapter"),
        section: Section::Chapters,
        overrides_text_view: false,
    },
    ShortcutEntry {
        action: "win.move-chapter-up",
        accelerators: &["<Primary><Shift>Up"],
        scope: Scope::BookPane,
        label: || gettext("Move chapter up"),
        section: Section::Chapters,
        overrides_text_view: false,
    },
    ShortcutEntry {
        action: "win.move-chapter-down",
        accelerators: &["<Primary><Shift>Down"],
        scope: Scope::BookPane,
        label: || gettext("Move chapter down"),
        section: Section::Chapters,
        overrides_text_view: false,
    },
    ShortcutEntry {
        action: "win.split-chapter",
        accelerators: &[],
        scope: Scope::Window,
        label: || gettext("Split chapter"),
        section: Section::Chapters,
        overrides_text_view: false,
    },
    ShortcutEntry {
        action: "win.merge-previous",
        accelerators: &[],
        scope: Scope::Window,
        label: || gettext("Merge with previous chapter"),
        section: Section::Chapters,
        overrides_text_view: false,
    },
    ShortcutEntry {
        action: "win.delete-chapter",
        accelerators: &[],
        scope: Scope::Window,
        label: || gettext("Delete chapter"),
        section: Section::Chapters,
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
        action: "win.show-shortcuts",
        accelerators: &["<Primary>question"],
        scope: Scope::Window,
        label: || gettext("Keyboard shortcuts"),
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
];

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
        const CASES: [&[&str]; 3] = [
            &["<Primary><Shift>u"],
            &["<Primary>period"],
            &["<Primary>semicolon"],
        ];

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
            "win.bold",
            "win.italic",
            "win.underline",
            "win.strike",
            "win.flush",
            "win.poetry",
            "win.body-paragraph",
            "win.rename-chapter",
            "win.new-chapter",
            "win.move-chapter-up",
            "win.move-chapter-down",
            "win.split-chapter",
            "win.merge-previous",
            "win.delete-chapter",
            "win.toggle-book-pane",
            "win.toggle-margin-pane",
            "win.next-region",
            "win.previous-region",
            "win.previous-chapter",
            "win.next-chapter",
            "win.go-to",
            "win.zoom-in",
            "win.zoom-out",
            "win.zoom-reset",
            "win.show-shortcuts",
            "win.library",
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
    fn the_library_action_keeps_alt_left() {
        assert_eq!(entry_of("win.library").accelerators, ["<Alt>Left"]);
        assert!(SHELL_ACCELERATORS.contains(&"<Alt>Left"));
    }

    #[test]
    fn the_undo_and_chapter_navigation_overrides_are_flagged() {
        for action in [
            "win.undo",
            "win.redo",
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
    fn shell_accelerators_are_exactly_the_accelerators_of_the_table() {
        let mut from_table: Vec<&str> = SHORTCUTS
            .iter()
            .flat_map(|entry| entry.accelerators.iter().copied())
            .collect();
        let mut declared = SHELL_ACCELERATORS.to_vec();
        from_table.sort_unstable();
        declared.sort_unstable();

        assert_eq!(declared, from_table);
    }

    #[test]
    fn every_action_has_a_label_and_an_accelerator_or_a_menu_entry() {
        for entry in SHORTCUTS {
            assert!(!(entry.label)().is_empty(), "{}", entry.action);
            assert!(entry.action.starts_with("win."), "{}", entry.action);
        }
        let menu_only = [
            "win.strike",
            "win.flush",
            "win.poetry",
            "win.body-paragraph",
            "win.split-chapter",
            "win.merge-previous",
            "win.delete-chapter",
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
