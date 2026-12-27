//! The row menu of the BOOK pane: the grouped context menu of a chapter row.
//!
//! The menu is a [`MenuHost`] over the `ROW_MENU` groups (mockup 08). The
//! shell registers the `order` group (Move Up, Move Down) on the window
//! actions that `ChapterActions` keeps enabled or disabled, so the menu, the
//! shortcut and the palette share one path and one sensitivity. Other modules
//! register their groups through [`RowMenu::host`]; a group without an entry
//! leaves no gap and no separator.

use gtk::gdk;
use gtk::prelude::*;

use crate::ui::accelerators::SHORTCUTS;
use crate::ui::hosts::menu_host::{table_entry, MenuHost};
use crate::ui::hosts::slots::ROW_MENU;

/// Order of "Rename" inside the `edit` group.
const RENAME_ORDER: u32 = 100;
/// Order of "Page Kind…" inside the `edit` group.
const KIND_ORDER: u32 = 200;
/// Order of the numbering of the Parts inside the `edit` group.
const NUMBERING_ORDER: u32 = 300;
/// Order of "Move Up" inside the `order` group.
const MOVE_UP_ORDER: u32 = 100;
/// Order of "Move Down" inside the `order` group.
const MOVE_DOWN_ORDER: u32 = 200;

/// The row menu host with the shell's own entries registered: Rename in the
/// `edit` group (the action opens the rename popover for the caret's chapter,
/// which the row has just taken), Page Kind… and the numbering of the Parts, then Move Up and Move Down in `order`.
///
/// # Panics
///
/// Never in a shipped build: the actions are rows of the shortcut table,
/// and a missing row or a duplicate id is a programmer error that the tests of
/// this module catch.
fn shell_host() -> MenuHost {
    let host = MenuHost::new(ROW_MENU);
    for (action, order, hide) in [
        ("win.rename-chapter", RENAME_ORDER, false),
        ("win.page-kind", KIND_ORDER, false),
        // Only on a Part: the action is disabled on every other page.
        ("win.number-by-part", NUMBERING_ORDER, true),
    ] {
        host.add("edit", table_entry(SHORTCUTS, action, order, hide))
            .expect("the shell entries of the row menu are unique and its group exists");
    }
    for (action, order) in [
        ("win.move-chapter-up", MOVE_UP_ORDER),
        ("win.move-chapter-down", MOVE_DOWN_ORDER),
    ] {
        host.add("order", table_entry(SHORTCUTS, action, order, true))
            .expect("the shell entries of the row menu are unique and its group exists");
    }
    host
}

/// The row menu: its host and the popover that shows it. Cloning shares both.
#[derive(Clone)]
pub(super) struct RowMenu {
    host: MenuHost,
    popover: gtk::PopoverMenu,
}

impl RowMenu {
    /// Builds the menu and parents its popover to `parent`, which must be the
    /// widget whose coordinates `popup_at` receives (the chapter list). The owner
    /// calls [`RowMenu::leave`] before that widget goes.
    pub(super) fn new(parent: &gtk::Widget) -> Self {
        let host = shell_host();
        let popover = gtk::PopoverMenu::from_model(Some(host.model()));
        popover.set_parent(parent);
        popover.set_has_arrow(false);
        popover.set_halign(gtk::Align::Start);
        Self { host, popover }
    }

    /// The host other modules register their groups into.
    pub(super) fn host(&self) -> &MenuHost {
        &self.host
    }

    /// Takes the popover off its parent. A `GtkListBox` that ends with a child that
    /// is not a row never stops trying to remove it, so this comes first.
    pub(super) fn leave(&self) {
        self.popover.unparent();
    }

    /// Pops the menu up, pointing at `rect` in the coordinates of the parent.
    pub(super) fn popup_at(&self, rect: &gdk::Rectangle) {
        self.popover.set_pointing_to(Some(rect));
        self.popover.popup();
        // GTK chooses the item to focus by its place, and one that was hidden when
        // the menu was last open has none yet: it would take the focus from Rename.
        if let Some(first) = first_item(self.popover.upcast_ref()) {
            first.grab_focus();
        }
    }
}

/// The first item of the menu that is there to use, in the order of the model.
fn first_item(parent: &gtk::Widget) -> Option<gtk::Widget> {
    let mut next = parent.first_child();
    // Depth first: the items are inside the sections of the menu.
    while let Some(child) = next {
        if child.css_name() == "modelbutton" && child.is_visible() && child.is_sensitive() {
            return Some(child);
        }
        if let Some(found) = first_item(&child) {
            return Some(found);
        }
        next = child.next_sibling();
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::hosts::menu_host::MenuEntry;
    use crate::ui::hosts::Owner;
    use gtk::gio;
    use gtk::gio::prelude::MenuModelExt;

    /// Every (action, hidden-when) pair of the model, section by section.
    fn items(model: &gio::Menu) -> Vec<Vec<(String, Option<String>)>> {
        let text = |section: &gio::MenuModel, index: i32, name: &str| {
            section
                .item_attribute_value(index, name, None)
                .and_then(|value| value.str().map(str::to_owned))
        };
        (0..model.n_items())
            .filter_map(|position| model.item_link(position, "section"))
            .map(|section| {
                (0..section.n_items())
                    .map(|index| {
                        (
                            text(&section, index, "action").unwrap_or_default(),
                            text(&section, index, "hidden-when"),
                        )
                    })
                    .collect()
            })
            .collect()
    }

    fn fixture_entry() -> MenuEntry {
        MenuEntry {
            id: "fixture-export",
            owner: Owner::Feature("fixture"),
            order: 0,
            label: || String::from("Export"),
            action: "win.fixture-export",
            target: None,
            accelerator: None,
            hide_when_disabled: false,
        }
    }

    #[test]
    fn the_shell_registers_the_page_then_the_order_group() {
        let host = shell_host();
        assert_eq!(
            host.sections(),
            [
                (
                    "edit",
                    vec!["win.rename-chapter", "win.page-kind", "win.number-by-part"]
                ),
                (
                    "order",
                    vec!["win.move-chapter-up", "win.move-chapter-down"]
                ),
            ]
        );
        let hidden = Some(String::from("action-disabled"));
        assert_eq!(
            items(host.model()),
            [
                vec![
                    (String::from("win.rename-chapter"), None),
                    (String::from("win.page-kind"), None),
                    (String::from("win.number-by-part"), hidden.clone()),
                ],
                vec![
                    (String::from("win.move-chapter-up"), hidden.clone()),
                    (String::from("win.move-chapter-down"), hidden),
                ],
            ]
        );
    }

    #[test]
    fn no_action_of_the_model_is_a_pane_local_book_action() {
        let host = shell_host();
        for section in items(host.model()) {
            for (action, _) in section {
                assert!(!action.starts_with("book."), "{action}");
            }
        }
    }

    #[test]
    fn a_feature_group_links_after_order_and_unlinks_when_removed() {
        let host = shell_host();
        host.add("export", fixture_entry()).unwrap();
        let ids: Vec<_> = host.sections().iter().map(|(id, _)| *id).collect();
        assert_eq!(ids, ["edit", "order", "export"]);
        // Export Chapter and Move to Darlings stay absent until their milestone.
        let actions: Vec<_> = items(host.model()).concat();
        assert_eq!(actions.len(), 6);
        assert_eq!(host.remove_owner(Owner::Feature("fixture")), 1);
        let ids: Vec<_> = host.sections().iter().map(|(id, _)| *id).collect();
        assert_eq!(ids, ["edit", "order"]);
        assert_eq!(host.model().n_items(), 2);
    }
}
