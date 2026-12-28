//! Shortcuts dialog built from the shortcut table.
//!
//! The table in `accelerators.rs` is the single source of what is registered,
//! what the clash test checks and what this dialog lists (KEY-06). Building
//! the groups is pure and tested without a display; only `build` touches
//! libadwaita. Installing `win.show-shortcuts` belongs to the window.

use gettextrs::{gettext, pgettext};

use super::accelerators::{Section, ShortcutEntry};
use super::key_caps::{self, KeyGroup};

/// The order of the groups in the dialog; a section without entries is skipped.
const SECTION_ORDER: [Section; 9] = [
    Section::General,
    Section::Library,
    Section::Editing,
    Section::Format,
    Section::Chapters,
    Section::Notes,
    Section::Structure,
    Section::Navigation,
    Section::View,
];

/// One row of the dialog.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct ShortcutItem {
    pub(super) action: &'static str,
    pub(super) label: String,
    /// The accelerators of the table, separated by a space as
    /// `AdwShortcutsItem` expects; empty for an action reached by menu only.
    pub(super) accelerators: String,
}

/// The rows of one section, in table order.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct ShortcutGroup {
    pub(super) section: Section,
    pub(super) items: Vec<ShortcutItem>,
}

/// Why the groups could not be built.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum SectionsFault {
    /// The entry's label is empty, so the dialog would show a blank row.
    MissingLabel(&'static str),
}

/// The translated title of a section.
pub(super) fn section_title(section: Section) -> String {
    match section {
        Section::General => gettext("General"),
        Section::Library => pgettext("shortcuts", "Library"),
        Section::Editing => gettext("Editing"),
        Section::Format => gettext("Format"),
        Section::Chapters => gettext("Chapters"),
        Section::Notes => gettext("Notes"),
        Section::Structure => gettext("Structure"),
        Section::Navigation => gettext("Navigation"),
        Section::View => gettext("View"),
    }
}

/// A row that is not in the table: the accelerator of a feature action the
/// registry offers. It has no action name, so `is_present` never sees it.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct ExtraShortcut {
    pub(super) label: String,
    /// GTK accelerator strings separated by a space, as `AdwShortcutsItem` expects.
    pub(super) accelerator: String,
    pub(super) section: Section,
}

/// Groups the table by section for the dialog, keeping what the window offers.
///
/// A table entry stays when `is_present(entry.action)` holds, so no row lists an
/// action the window lacks. Each extra is appended after the table rows of its
/// section (its `ShortcutItem::action` is empty). A section left with no row is
/// dropped. Entries with no accelerator are kept so that the list of actions
/// equals the table; the dialog itself skips them (see `build`).
///
/// # Errors
///
/// `SectionsFault::MissingLabel` for the first kept entry, in table order, whose
/// label is empty.
pub(super) fn visible_rows(
    table: &[ShortcutEntry],
    extras: &[ExtraShortcut],
    is_present: &dyn Fn(&str) -> bool,
) -> Result<Vec<ShortcutGroup>, SectionsFault> {
    // One pass per section keeps the table order inside each group; the table
    // rows of a section are collected first, then its extras.
    let mut groups = Vec::new();
    for section in SECTION_ORDER {
        let mut items = Vec::new();
        for entry in table
            .iter()
            .filter(|entry| entry.section == section && is_present(entry.action))
        {
            let label = (entry.label)();
            if label.is_empty() {
                return Err(SectionsFault::MissingLabel(entry.action));
            }
            items.push(ShortcutItem {
                action: entry.action,
                label,
                accelerators: entry.accelerators.join(" "),
            });
        }
        for extra in extras.iter().filter(|extra| extra.section == section) {
            items.push(ShortcutItem {
                action: "",
                label: extra.label.clone(),
                accelerators: extra.accelerator.clone(),
            });
        }
        if !items.is_empty() {
            groups.push(ShortcutGroup { section, items });
        }
    }
    Ok(groups)
}

/// Groups the whole table by section, as if every action were present. Tests
/// use it to check the table itself; the dialog goes through `visible_rows`.
///
/// # Errors
///
/// Propagates `visible_rows`.
#[cfg(test)]
pub(super) fn sections(table: &[ShortcutEntry]) -> Result<Vec<ShortcutGroup>, SectionsFault> {
    visible_rows(table, &[], &|_| true)
}

/// Builds the dialog from `table` and `extras`, listing only the actions
/// `is_present` accepts, and after them the `keys` that are no shortcuts. Rows without an accelerator are left out: a shortcuts
/// window lists keys, and those actions live in the primary menu.
///
/// # Errors
///
/// Propagates `visible_rows`.
pub(super) fn build(
    table: &[ShortcutEntry],
    extras: &[ExtraShortcut],
    keys: Vec<KeyGroup>,
    is_present: &dyn Fn(&str) -> bool,
) -> Result<adw::ShortcutsDialog, SectionsFault> {
    let dialog = adw::ShortcutsDialog::new();
    for group in visible_rows(table, extras, is_present)? {
        let section = adw::ShortcutsSection::new(Some(&section_title(group.section)));
        for item in group
            .items
            .iter()
            .filter(|item| !item.accelerators.is_empty())
        {
            section.add(adw::ShortcutsItem::new(&item.label, &item.accelerators));
        }
        dialog.add(section);
    }
    key_caps::add_to(&dialog, keys);
    Ok(dialog)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::accelerators::{Scope, SHORTCUTS};

    fn bare(action: &'static str, label: fn() -> String, section: Section) -> ShortcutEntry {
        ShortcutEntry {
            action,
            accelerators: &["F1"],
            scope: Scope::Window,
            label,
            section,
            overrides_text_view: false,
        }
    }

    #[test]
    fn every_action_of_the_table_is_listed_once() {
        let groups = sections(SHORTCUTS).expect("the shipped table has a label everywhere");
        let mut listed: Vec<&str> = groups
            .iter()
            .flat_map(|group| group.items.iter().map(|item| item.action))
            .collect();
        let mut expected: Vec<&str> = SHORTCUTS.iter().map(|entry| entry.action).collect();
        listed.sort_unstable();
        expected.sort_unstable();

        assert_eq!(listed, expected);
    }

    #[test]
    fn items_are_grouped_by_the_section_of_their_entry() {
        let groups = sections(SHORTCUTS).expect("labels");

        for group in &groups {
            for item in &group.items {
                let entry = SHORTCUTS
                    .iter()
                    .find(|entry| entry.action == item.action)
                    .expect("listed action is in the table");
                assert_eq!(entry.section, group.section, "{}", item.action);
            }
        }
    }

    #[test]
    fn accelerators_are_the_table_strings_separated_by_a_space() {
        let groups = sections(SHORTCUTS).expect("labels");
        let accelerators_of = |action: &str| -> String {
            groups
                .iter()
                .flat_map(|group| group.items.iter())
                .find(|item| item.action == action)
                .unwrap_or_else(|| panic!("{action} is not listed"))
                .accelerators
                .clone()
        };

        assert_eq!(
            accelerators_of("win.zoom-in"),
            "<Primary>plus <Primary>equal"
        );
        assert_eq!(accelerators_of("win.show-shortcuts"), "<Primary>question");
        assert_eq!(accelerators_of("win.strike"), "");
    }

    #[test]
    fn sections_follow_the_dialog_order_and_empty_ones_are_skipped() {
        let table = [
            bare("win.a", || "A".into(), Section::View),
            bare("win.b", || "B".into(), Section::General),
        ];

        let groups = sections(&table).expect("labels");

        let order: Vec<Section> = groups.iter().map(|group| group.section).collect();
        assert_eq!(order, [Section::General, Section::View]);
    }

    /// Four entries over three sections; `win.d` is alone in its section.
    fn fixture_table() -> [ShortcutEntry; 4] {
        [
            bare("win.preferences", || "Preferences".into(), Section::General),
            bare("win.undo", || "Undo".into(), Section::Editing),
            bare("win.redo", || "Redo".into(), Section::Editing),
            bare("win.d", || "D".into(), Section::View),
        ]
    }

    fn actions_of(groups: &[ShortcutGroup], section: Section) -> Vec<&'static str> {
        groups
            .iter()
            .filter(|group| group.section == section)
            .flat_map(|group| group.items.iter().map(|item| item.action))
            .collect()
    }

    #[test]
    fn an_absent_action_gets_no_row() {
        let table = fixture_table();

        let groups = visible_rows(&table, &[], &|name| name != "win.preferences").expect("labels");

        assert!(actions_of(&groups, Section::General).is_empty());
        assert!(groups.iter().all(|group| group.section != Section::General));
    }

    #[test]
    fn a_present_action_keeps_its_row_in_its_section() {
        let table = fixture_table();

        let groups = visible_rows(&table, &[], &|_| true).expect("labels");

        assert_eq!(actions_of(&groups, Section::General), ["win.preferences"]);
    }

    #[test]
    fn an_extra_follows_the_table_rows_of_its_section() {
        let table = fixture_table();
        let extras = [ExtraShortcut {
            label: "Extra".into(),
            accelerator: "<Primary>e".into(),
            section: Section::Editing,
        }];

        let groups = visible_rows(&table, &extras, &|_| true).expect("labels");

        let editing = groups
            .iter()
            .find(|group| group.section == Section::Editing)
            .expect("editing group");
        let labels: Vec<&str> = editing
            .items
            .iter()
            .map(|item| item.label.as_str())
            .collect();
        assert_eq!(labels, ["Undo", "Redo", "Extra"]);
        assert_eq!(editing.items[2].accelerators, "<Primary>e");
    }

    #[test]
    fn a_section_with_every_entry_absent_and_no_extra_is_dropped() {
        let table = fixture_table();

        let groups = visible_rows(&table, &[], &|name| name != "win.d").expect("labels");

        assert!(groups.iter().all(|group| group.section != Section::View));
    }

    #[test]
    fn an_extra_keeps_a_section_whose_entries_are_all_absent() {
        let table = fixture_table();
        let extras = [ExtraShortcut {
            label: "Extra".into(),
            accelerator: "<Primary>e".into(),
            section: Section::View,
        }];

        let groups = visible_rows(&table, &extras, &|name| name != "win.d").expect("labels");

        let view = groups
            .iter()
            .find(|group| group.section == Section::View)
            .expect("view group");
        assert_eq!(view.items.len(), 1);
    }

    #[test]
    fn no_extras_and_everything_present_equals_the_shipped_sections() {
        let all = visible_rows(SHORTCUTS, &[], &|_| true).expect("labels");

        assert_eq!(all, sections(SHORTCUTS).expect("labels"));
        assert_eq!(
            all.iter().map(|group| group.items.len()).sum::<usize>(),
            SHORTCUTS.len()
        );
    }

    #[test]
    fn an_action_without_a_label_is_refused() {
        let table = [
            bare("win.a", || "A".into(), Section::Editing),
            bare("win.unnamed", String::new, Section::Editing),
        ];

        assert_eq!(
            sections(&table).err(),
            Some(SectionsFault::MissingLabel("win.unnamed"))
        );
    }
}
