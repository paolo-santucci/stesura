//! The menu host: the ordered sections of the main menu and of the row menu.
//!
//! A host owns one root `gio::Menu`. Each slot of its table is a section
//! menu (or a submenu) that is linked into the root, at the slot's position, only while it
//! holds an entry: an empty section leaves no gap and no separator. The host
//! needs no display, so every rule here is tested without one.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gtk::gio;
use gtk::prelude::*;

use super::ordered::{Keyed, Ordered};
use super::slots::Slot;
use super::{Books, HostError, Owner};
use crate::ui::accelerators::ShortcutEntry;

/// The `hidden-when` value that hides a menu item whose action is disabled.
const HIDDEN_WHEN_ACTION_DISABLED: &str = "action-disabled";

/// One item of a menu section.
pub(in crate::ui) struct MenuEntry {
    /// The id, unique inside its section.
    pub(in crate::ui) id: &'static str,
    /// Who registered the entry.
    pub(in crate::ui) owner: Owner,
    /// The order inside the section; lower comes first.
    pub(in crate::ui) order: u32,
    /// The translated label, a function so each msgid is a literal gettext call.
    pub(in crate::ui) label: fn() -> String,
    /// The full action name, such as `win.rename-chapter`.
    pub(in crate::ui) action: &'static str,
    /// The string target of the action, if it takes one.
    pub(in crate::ui) target: Option<&'static str>,
    /// The accelerator shown beside the label, in GTK syntax. It is a hint: the
    /// key itself is registered from the shortcut table.
    pub(in crate::ui) accelerator: Option<&'static str>,
    /// Hide the item while its action is disabled (`hidden-when`).
    pub(in crate::ui) hide_when_disabled: bool,
    /// The books whose menu has the entry.
    pub(in crate::ui) books: Books,
}

impl Keyed for MenuEntry {
    fn id(&self) -> &'static str {
        self.id
    }
    fn owner(&self) -> Owner {
        self.owner
    }
    fn order(&self) -> u32 {
        self.order
    }
}

impl MenuEntry {
    /// The `gio` item for this entry, built when it is inserted.
    fn to_item(&self) -> gio::MenuItem {
        let item = gio::MenuItem::new(Some(&(self.label)()), None);
        let target = self.target.map(|target| target.to_variant());
        item.set_action_and_target_value(Some(self.action), target.as_ref());
        if let Some(accelerator) = self.accelerator {
            item.set_attribute_value("accel", Some(&accelerator.to_variant()));
        }
        if self.hide_when_disabled {
            item.set_attribute_value(
                "hidden-when",
                Some(&HIDDEN_WHEN_ACTION_DISABLED.to_variant()),
            );
        }
        item
    }
}

/// One icon of a [`ChoiceRow`].
pub(in crate::ui) struct Choice {
    /// The string target that names the choice to the action.
    pub(in crate::ui) target: &'static str,
    pub(in crate::ui) icon: &'static str,
    /// The translated name, which the tooltip and the screen reader say.
    pub(in crate::ui) label: fn() -> String,
}

/// A few choices as a row of icons under a heading, below the entries of a section
/// (mockup 57). The state of the action says which one is on.
pub(in crate::ui) struct ChoiceRow {
    /// The id, unique among the rows of its section.
    pub(in crate::ui) id: &'static str,
    pub(in crate::ui) owner: Owner,
    /// The order among the rows; lower comes first.
    pub(in crate::ui) order: u32,
    pub(in crate::ui) heading: fn() -> String,
    /// The full name of an action that takes a string and has one as its state.
    pub(in crate::ui) action: &'static str,
    pub(in crate::ui) choices: &'static [Choice],
    /// The books whose menu has the row.
    pub(in crate::ui) books: Books,
}

impl Keyed for ChoiceRow {
    fn id(&self) -> &'static str {
        self.id
    }
    fn owner(&self) -> Owner {
        self.owner
    }
    fn order(&self) -> u32 {
        self.order
    }
}

impl ChoiceRow {
    /// The `gio` item for this row: a section that GTK shows as buttons side by side.
    fn to_item(&self) -> gio::MenuItem {
        let icons = gio::Menu::new();
        for choice in self.choices {
            let item = gio::MenuItem::new(Some(&(choice.label)()), None);
            item.set_action_and_target_value(Some(self.action), Some(&choice.target.to_variant()));
            item.set_attribute_value("verb-icon", Some(&choice.icon.to_variant()));
            icons.append_item(&item);
        }
        let row = gio::MenuItem::new_section(Some(&(self.heading)()), &icons);
        row.set_attribute_value("display-hint", Some(&"horizontal-buttons".to_variant()));
        row
    }
}

/// The table entry of `action` as an entry of the shell, labelled from the table.
///
/// The entry id is the action name, which is unique in the table.
///
/// # Panics
///
/// When `action` is not in `table`: a programmer error, caught by every debug
/// run and by the tests, never a runtime input failure.
pub(in crate::ui) fn table_entry(
    table: &[ShortcutEntry],
    action: &'static str,
    order: u32,
    hide_when_disabled: bool,
) -> MenuEntry {
    let Some(row) = table.iter().find(|row| row.action == action) else {
        panic!("{action} is not an action of the shortcut table");
    };
    MenuEntry {
        id: action,
        owner: Owner::Shell,
        order,
        label: row.label,
        action,
        target: None,
        accelerator: row.accelerators.first().copied(),
        hide_when_disabled,
        books: Books::Any,
    }
}

/// One section of the host: its slot, its entries and its `gio` menu.
struct Section {
    slot: &'static Slot,
    entries: Ordered<MenuEntry>,
    rows: Ordered<ChoiceRow>,
    menu: gio::Menu,
    linked: bool,
}

impl Section {
    /// Writes what is there in a screenplay, or in another book: the entries, the second
    /// group behind a separator, and then the rows.
    fn fill(&self, is_script: bool) {
        self.menu.remove_all();
        let behind = gio::Menu::new();
        let entries = self.entries.iter();
        for entry in entries.filter(|entry| entry.books.include(is_script)) {
            let is_behind = self
                .slot
                .second_group
                .is_some_and(|first| entry.order >= first);
            let menu = if is_behind { &behind } else { &self.menu };
            menu.append_item(&entry.to_item());
        }
        if behind.n_items() > 0 {
            self.menu.append_section(None, &behind);
        }
        let rows = self.rows.iter();
        for row in rows.filter(|row| row.books.include(is_script)) {
            self.menu.append_item(&row.to_item());
        }
    }
}

/// The ordered sections of one menu. Cloning shares the same menu.
#[derive(Clone)]
pub(in crate::ui) struct MenuHost {
    root: gio::Menu,
    sections: Rc<RefCell<Vec<Section>>>,
    /// The open book is a screenplay.
    is_script: Rc<Cell<bool>>,
}

impl MenuHost {
    /// A host with one empty, unlinked section per slot. `slots` must be in
    /// canonical order (the tables in `slots.rs` are).
    pub(in crate::ui) fn new(slots: &'static [Slot]) -> Self {
        let sections = slots
            .iter()
            .map(|slot| Section {
                slot,
                entries: Ordered::new(),
                rows: Ordered::new(),
                menu: gio::Menu::new(),
                linked: false,
            })
            .collect();
        Self {
            root: gio::Menu::new(),
            sections: Rc::new(RefCell::new(sections)),
            is_script: Rc::default(),
        }
    }

    /// The model to give to a `GtkMenuButton` or a popover.
    pub(in crate::ui) fn model(&self) -> &gio::Menu {
        &self.root
    }

    /// Adds `entry` to the section `section`. The section is linked into the
    /// root, at its slot position, when this is its first entry.
    ///
    /// # Errors
    ///
    /// `HostError::UnknownSlot(section)` when the slots have no such section;
    /// `HostError::DuplicateId` when the section already has that id. Nothing
    /// changes on error.
    pub(in crate::ui) fn add(&self, section: &str, entry: MenuEntry) -> Result<(), HostError> {
        let mut sections = self.sections.borrow_mut();
        let index = sections
            .iter()
            .position(|candidate| candidate.slot.id == section)
            .ok_or_else(|| HostError::UnknownSlot(section.to_owned()))?;
        sections[index].entries.insert(entry)?;
        self.show(&mut sections, index);
        Ok(())
    }

    /// Adds `row` below the entries of the section `section`, as [`MenuHost::add`] does.
    ///
    /// # Errors
    ///
    /// Those of [`MenuHost::add`].
    pub(in crate::ui) fn add_row(&self, section: &str, row: ChoiceRow) -> Result<(), HostError> {
        let mut sections = self.sections.borrow_mut();
        let index = sections
            .iter()
            .position(|candidate| candidate.slot.id == section)
            .ok_or_else(|| HostError::UnknownSlot(section.to_owned()))?;
        sections[index].rows.insert(row)?;
        self.show(&mut sections, index);
        Ok(())
    }

    /// Shows the entries and the rows for a screenplay, or those for the other books.
    pub(in crate::ui) fn set_script(&self, is_script: bool) {
        if self.is_script.replace(is_script) == is_script {
            return;
        }
        let mut sections = self.sections.borrow_mut();
        for index in 0..sections.len() {
            self.show(&mut sections, index);
        }
    }

    /// Writes the menu of the section `index` again, and links the section into the root
    /// while it holds anything.
    fn show(&self, sections: &mut [Section], index: usize) {
        sections[index].fill(self.is_script.get());
        let is_empty = sections[index].menu.n_items() == 0;
        if is_empty && sections[index].linked {
            Self::unlink(&self.root, sections, index);
        } else if !is_empty && !sections[index].linked {
            Self::link(&self.root, sections, index);
        }
    }

    /// Removes every entry and row of `owner` and unlinks each section left empty.
    /// Returns how many entries were removed.
    pub(in crate::ui) fn remove_owner(&self, owner: Owner) -> usize {
        let mut sections = self.sections.borrow_mut();
        let mut removed_total = 0;
        for index in 0..sections.len() {
            let entries = sections[index].entries.remove_owner(owner).len();
            let rows = sections[index].rows.remove_owner(owner).len();
            if entries + rows == 0 {
                continue;
            }
            removed_total += entries + rows;
            self.show(&mut sections, index);
        }
        removed_total
    }

    /// The linked sections in display order, each with the ids of its entries and then of
    /// its rows, in order.
    pub(in crate::ui) fn sections(&self) -> Vec<(&'static str, Vec<&'static str>)> {
        self.sections
            .borrow()
            .iter()
            .filter(|section| section.linked)
            .map(|section| {
                let entries = section.entries.iter().map(|entry| entry.id);
                let rows = section.rows.iter().map(|row| row.id);
                (section.slot.id, entries.chain(rows).collect())
            })
            .collect()
    }

    /// Where section `index` sits in the root: the count of linked sections
    /// before it in the slot table.
    fn root_position(sections: &[Section], index: usize) -> i32 {
        sections[..index]
            .iter()
            .filter(|before| before.linked)
            .count() as i32
    }

    fn link(root: &gio::Menu, sections: &mut [Section], index: usize) {
        let position = Self::root_position(sections, index);
        let heading = sections[index].slot.heading.map(|heading| heading());
        let menu = &sections[index].menu;
        if sections[index].slot.is_submenu {
            root.insert_submenu(position, heading.as_deref(), menu);
        } else {
            root.insert_section(position, heading.as_deref(), menu);
        }
        sections[index].linked = true;
    }

    fn unlink(root: &gio::Menu, sections: &mut [Section], index: usize) {
        root.remove(Self::root_position(sections, index));
        sections[index].linked = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::accelerators::SHORTCUTS;
    use crate::ui::hosts::slots::MAIN_MENU;
    use gtk::glib;

    fn entry(id: &'static str, owner: Owner, order: u32) -> MenuEntry {
        MenuEntry {
            id,
            owner,
            order,
            label: || String::from("Label"),
            action: "win.test",
            target: None,
            accelerator: None,
            hide_when_disabled: false,
            books: Books::Any,
        }
    }

    fn section_ids(host: &MenuHost) -> Vec<&'static str> {
        host.sections().iter().map(|(id, _)| *id).collect()
    }

    fn root_attribute(host: &MenuHost, position: i32, name: &str) -> Option<String> {
        let value = host.model().item_attribute_value(position, name, None)?;
        value.str().map(str::to_owned)
    }

    /// The menu of the linked slot at `position`, a section or a submenu.
    fn linked(host: &MenuHost, position: i32) -> Option<gio::MenuModel> {
        let links = ["section", "submenu"];
        links
            .iter()
            .find_map(|link| host.model().item_link(position, link))
    }

    fn first_item_attribute(host: &MenuHost, section: i32, name: &str) -> Option<glib::Variant> {
        let model = linked(host, section)?;
        model.item_attribute_value(0, name, None)
    }

    #[test]
    fn empty_host_has_no_items_and_sections_link_in_slot_order() {
        let host = MenuHost::new(MAIN_MENU);
        assert_eq!(host.model().n_items(), 0);
        host.add("format", entry("a", Owner::Shell, 0)).unwrap();
        assert_eq!(host.model().n_items(), 1);
        host.add("output", entry("b", Owner::Shell, 0)).unwrap();
        host.add("chapter", entry("c", Owner::Shell, 0)).unwrap();
        assert_eq!(section_ids(&host), ["format", "chapter", "output"]);
        assert_eq!(host.model().n_items(), 3);
    }

    #[test]
    fn heading_label_is_set_only_for_slots_that_have_one() {
        let host = MenuHost::new(MAIN_MENU);
        host.add("format", entry("a", Owner::Shell, 0)).unwrap();
        host.add("output", entry("b", Owner::Shell, 0)).unwrap();
        assert_eq!(root_attribute(&host, 0, "label").as_deref(), Some("Format"));
        assert_eq!(root_attribute(&host, 1, "label"), None);
    }

    #[test]
    fn a_submenu_slot_is_linked_as_a_menu_of_its_own() {
        let host = MenuHost::new(MAIN_MENU);
        host.add("format", entry("a", Owner::Shell, 0)).unwrap();
        host.add("output", entry("b", Owner::Shell, 0)).unwrap();
        assert!(host.model().item_link(0, "submenu").is_some());
        assert!(host.model().item_link(1, "section").is_some());
    }

    #[test]
    fn unknown_section_and_duplicate_id_are_refused_and_change_nothing() {
        let host = MenuHost::new(MAIN_MENU);
        host.add("format", entry("a", Owner::Shell, 0)).unwrap();
        let before = host.sections();
        assert_eq!(
            host.add("no-such", entry("x", Owner::Shell, 0)),
            Err(HostError::UnknownSlot(String::from("no-such")))
        );
        assert_eq!(
            host.add("format", entry("a", Owner::Feature("f"), 5)),
            Err(HostError::DuplicateId("a"))
        );
        assert_eq!(host.sections(), before);
        assert_eq!(host.model().n_items(), 1);
        assert_eq!(linked(&host, 0).unwrap().n_items(), 1);
    }

    #[test]
    fn entries_sit_in_order_inside_their_section() {
        let host = MenuHost::new(MAIN_MENU);
        host.add("format", entry("b", Owner::Shell, 20)).unwrap();
        host.add("format", entry("a", Owner::Shell, 10)).unwrap();
        assert_eq!(host.sections(), [("format", vec!["a", "b"])]);
    }

    #[test]
    fn the_second_group_and_a_row_of_icons_stand_behind_the_entries() {
        const ICONS: &[Choice] = &[Choice {
            target: "left",
            icon: "format-justify-left-symbolic",
            label: || String::from("Left"),
        }];
        let feature = Owner::Feature("fixture");
        let host = MenuHost::new(MAIN_MENU);
        let row = ChoiceRow {
            id: "row",
            owner: feature,
            order: 0,
            heading: || String::from("Align"),
            action: "win.align",
            choices: ICONS,
            books: Books::Any,
        };
        host.add_row("format", row).unwrap();
        host.add("format", entry("look", Owner::Shell, 40)).unwrap();
        host.add("format", entry("mark", Owner::Shell, 0)).unwrap();
        assert_eq!(host.sections(), [("format", vec!["mark", "look", "row"])]);
        let menu = linked(&host, 0).unwrap();
        assert_eq!(menu.n_items(), 3);
        assert!(menu.item_link(0, "section").is_none());
        assert_eq!(menu.item_link(1, "section").unwrap().n_items(), 1);
        let hint = menu.item_attribute_value(2, "display-hint", None).unwrap();
        assert_eq!(hint.str(), Some("horizontal-buttons"));
        let icons = menu.item_link(2, "section").unwrap();
        let icon = icons.item_attribute_value(0, "verb-icon", None).unwrap();
        assert_eq!(icon.str(), Some("format-justify-left-symbolic"));
        assert_eq!(host.remove_owner(feature), 1);
        assert_eq!(host.sections(), [("format", vec!["mark", "look"])]);
    }

    #[test]
    fn remove_owner_unlinks_an_emptied_section_and_keeps_a_shell_section() {
        let feature = Owner::Feature("fixture");
        let host = MenuHost::new(MAIN_MENU);
        host.add("format", entry("only", feature, 0)).unwrap();
        host.add("chapter", entry("shell", Owner::Shell, 0))
            .unwrap();
        host.add("chapter", entry("mine", feature, 10)).unwrap();
        assert_eq!(host.model().n_items(), 2);
        assert_eq!(host.remove_owner(feature), 2);
        assert_eq!(host.model().n_items(), 1);
        assert_eq!(host.sections(), [("chapter", vec!["shell"])]);
        assert_eq!(linked(&host, 0).unwrap().n_items(), 1);
        assert_eq!(host.remove_owner(feature), 0);
    }

    #[test]
    fn a_section_can_be_linked_again_after_it_was_unlinked() {
        let host = MenuHost::new(MAIN_MENU);
        host.add("output", entry("o", Owner::Shell, 0)).unwrap();
        host.add("format", entry("f", Owner::Feature("x"), 0))
            .unwrap();
        host.remove_owner(Owner::Feature("x"));
        host.add("format", entry("g", Owner::Shell, 0)).unwrap();
        assert_eq!(section_ids(&host), ["format", "output"]);
    }

    #[test]
    fn hide_when_disabled_sets_hidden_when_and_target_is_the_string_target() {
        let host = MenuHost::new(MAIN_MENU);
        let mut hidden = entry("a", Owner::Shell, 0);
        hidden.hide_when_disabled = true;
        hidden.target = Some("value");
        host.add("format", hidden).unwrap();
        host.add("chapter", entry("b", Owner::Shell, 0)).unwrap();
        let hidden_when = first_item_attribute(&host, 0, "hidden-when");
        assert_eq!(hidden_when.unwrap().str(), Some("action-disabled"));
        assert!(first_item_attribute(&host, 1, "hidden-when").is_none());
        let target = first_item_attribute(&host, 0, "target").unwrap();
        assert_eq!(target.str(), Some("value"));
        assert!(first_item_attribute(&host, 1, "target").is_none());
        let action = first_item_attribute(&host, 0, "action").unwrap();
        assert_eq!(action.str(), Some("win.test"));
    }

    #[test]
    fn table_entry_copies_label_and_action_of_every_table_row() {
        for row in SHORTCUTS {
            let made = table_entry(SHORTCUTS, row.action, 7, true);
            assert_eq!(made.action, row.action);
            assert_eq!((made.label)(), (row.label)());
            assert_eq!(made.accelerator, row.accelerators.first().copied());
            assert_eq!(
                (made.order, made.owner, made.hide_when_disabled),
                (7, Owner::Shell, true)
            );
        }
    }

    #[test]
    fn a_screenplay_has_no_row_of_the_other_books() {
        let host = MenuHost::new(MAIN_MENU);
        let row = ChoiceRow {
            id: "row",
            owner: Owner::Shell,
            order: 0,
            heading: || String::from("Heading"),
            action: "win.test",
            choices: &[],
            books: Books::Prose,
        };
        host.add_row("format", row).unwrap();
        host.add("output", entry("a", Owner::Shell, 0)).unwrap();
        host.set_script(true);
        assert_eq!(section_ids(&host), ["output"]);
        host.set_script(false);
        assert_eq!(section_ids(&host), ["format", "output"]);
    }

    #[test]
    #[should_panic(expected = "win.nope")]
    fn table_entry_panics_for_an_action_not_in_the_table() {
        table_entry(SHORTCUTS, "win.nope", 0, false);
    }
}
