//! Shortcuts dialog built from the shortcut table.
//!
//! The table in `accelerators.rs` is the single source of what is registered,
//! what the clash test checks and what this dialog lists (KEY-06). Building
//! the groups is pure and tested without a display; only `build` touches
//! libadwaita. Installing `win.show-shortcuts` belongs to the window.

// Consumers arrive with the window and smoke tasks of this milestone.
#![allow(dead_code)]

use adw::prelude::*;
use gettextrs::gettext;
use gtk::glib;

use super::accelerators::{Section, ShortcutEntry};

/// The order of the groups in the dialog; a section without entries is skipped.
const SECTION_ORDER: [Section; 6] = [
    Section::General,
    Section::Editing,
    Section::Format,
    Section::Chapters,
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
fn section_title(section: Section) -> String {
    match section {
        Section::General => gettext("General"),
        Section::Editing => gettext("Editing"),
        Section::Format => gettext("Format"),
        Section::Chapters => gettext("Chapters"),
        Section::Navigation => gettext("Navigation"),
        Section::View => gettext("View"),
    }
}

/// Groups the table by section for the dialog.
///
/// Every entry is listed, including those with no accelerator, so that the
/// list of actions equals the table; the dialog itself skips the rows without
/// an accelerator (see `build`).
///
/// # Errors
///
/// `SectionsFault::MissingLabel` for the first entry, in table order, whose
/// label is empty.
pub(super) fn sections(table: &[ShortcutEntry]) -> Result<Vec<ShortcutGroup>, SectionsFault> {
    let mut items: Vec<(Section, ShortcutItem)> = Vec::with_capacity(table.len());
    for entry in table {
        let label = (entry.label)();
        if label.is_empty() {
            return Err(SectionsFault::MissingLabel(entry.action));
        }
        items.push((
            entry.section,
            ShortcutItem {
                action: entry.action,
                label,
                accelerators: entry.accelerators.join(" "),
            },
        ));
    }

    // One pass per section keeps the table order inside each group.
    let mut groups = Vec::new();
    for section in SECTION_ORDER {
        let rows: Vec<ShortcutItem> = items
            .iter()
            .filter(|(owner, _)| *owner == section)
            .map(|(_, item)| ShortcutItem {
                action: item.action,
                label: item.label.clone(),
                accelerators: item.accelerators.clone(),
            })
            .collect();
        if !rows.is_empty() {
            groups.push(ShortcutGroup {
                section,
                items: rows,
            });
        }
    }
    Ok(groups)
}

/// Builds the dialog from `table`. Rows without an accelerator are left out:
/// a shortcuts window lists keys, and those actions live in the primary menu.
///
/// # Errors
///
/// Propagates `sections`.
pub(super) fn build(table: &[ShortcutEntry]) -> Result<adw::ShortcutsDialog, SectionsFault> {
    let dialog = adw::ShortcutsDialog::new();
    for group in sections(table)? {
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
    Ok(dialog)
}

/// Registers a widget type with GObject and returns it.
type TypeRegistration = fn() -> glib::Type;

/// Names of the libadwaita types the shell relies on (NFR-13), with the
/// registration function of each.
const REQUIRED_WIDGETS: [(&str, TypeRegistration); 5] = [
    ("AdwBanner", adw::Banner::static_type),
    ("AdwOverlaySplitView", adw::OverlaySplitView::static_type),
    ("AdwBreakpoint", adw::Breakpoint::static_type),
    ("AdwAlertDialog", adw::AlertDialog::static_type),
    ("AdwShortcutsDialog", adw::ShortcutsDialog::static_type),
];

/// The widget types of NFR-13 that the running libadwaita does not provide:
/// empty on a supported runtime. The smoke calls it at startup.
pub(super) fn runtime_widgets_available() -> Vec<&'static str> {
    REQUIRED_WIDGETS
        .iter()
        .filter(|(_, register)| !register().is_a(glib::Type::OBJECT))
        .map(|(name, _)| *name)
        .collect()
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

    #[test]
    fn the_runtime_provides_every_widget_the_shell_uses() {
        assert_eq!(runtime_widgets_available(), Vec::<&str>::new());
    }
}
