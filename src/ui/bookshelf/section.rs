//! One shelf: its label, which is also the button of its commands, and its books.

use std::rc::Rc;

use adw::prelude::*;
use gettextrs::{gettext, pgettext};
use gtk::gio;
use stesura_core::storage::{Shelf, ShelfPlace};
use uuid::Uuid;

use super::{drag, shelf_name};
use crate::ui::rename_popover::{RenamePopover, RenameWords};
use crate::ui::window::Workspace;

/// Builds shelf number `index` of `count` and the line its books stand on.
///
/// The widget name of the shelf is its identifier, which is how the search and a new
/// name find it.
pub(super) fn build(
    state: &Rc<Workspace>,
    shelf: &Shelf,
    index: usize,
    count: usize,
) -> (gtk::Box, adw::WrapBox) {
    let name = shelf_name(shelf);
    let heading = gtk::MenuButton::builder()
        .label(&name)
        .halign(gtk::Align::Start)
        .menu_model(&menu(index, count))
        .build();
    for class in ["flat", "title-4", "shelf-heading"] {
        heading.add_css_class(class);
    }
    heading.set_widget_name("shelf");
    let described = gettext("Shelf {name}").replace("{name}", &name);
    heading.update_property(&[gtk::accessible::Property::Label(&described)]);
    let line = adw::WrapBox::builder()
        .child_spacing(14)
        .line_spacing(14)
        .build();
    let section = gtk::Box::new(gtk::Orientation::Vertical, 5);
    section.set_widget_name(&shelf.id.to_string());
    // Before the content, as for the page.
    section.insert_action_group("shelf", Some(&actions(state, shelf.id, index, count)));
    section.append(&heading);
    section.append(&line);
    if shelf.books.is_empty() && index > 0 {
        let hint = gtk::Label::builder()
            .label(gettext("No books on this shelf"))
            .xalign(0.0)
            .margin_start(8)
            .build();
        hint.add_css_class("dim-label");
        section.append(&hint);
    }
    drag::accept(state, &section, shelf.id, ShelfPlace::End);
    drag::accept_file(state, &section, shelf.id, None);
    (section, line)
}

/// Takes `tile` off the line it stands on.
pub(super) fn take_from_line(tile: &gtk::Button) {
    if let Some(line) = tile.parent().and_downcast::<adw::WrapBox>() {
        line.remove(tile);
    }
}

fn menu(index: usize, count: usize) -> gio::Menu {
    let menu = gio::Menu::new();
    menu.append(Some(&gettext("Rename…")), Some("shelf.rename"));
    if count == 1 {
        return menu;
    }
    let order = gio::Menu::new();
    if index > 0 {
        order.append(Some(&gettext("Move Up")), Some("shelf.up"));
    }
    if index + 1 < count {
        order.append(Some(&gettext("Move Down")), Some("shelf.down"));
    }
    menu.append_section(None, &order);
    let remove = gio::Menu::new();
    remove.append(Some(&gettext("Remove Shelf")), Some("shelf.remove"));
    menu.append_section(None, &remove);
    menu
}

fn actions(state: &Rc<Workspace>, id: Uuid, index: usize, count: usize) -> gio::SimpleActionGroup {
    let group = gio::SimpleActionGroup::new();
    let add = |name: &str, enabled: bool, run: fn(&Rc<Workspace>, Uuid, usize)| {
        let action = gio::SimpleAction::new(name, None);
        action.set_enabled(enabled);
        let weak = Rc::downgrade(state);
        action.connect_activate(move |_, _| {
            if let Some(state) = weak.upgrade() {
                run(&state, id, index);
            }
        });
        group.add_action(&action);
    };
    add("rename", true, |state, id, _| state.rename_shelf(id));
    add("up", index > 0, |state, id, index| {
        state.change_shelves(|shelves| shelves.move_shelf(id, index - 1));
    });
    add("down", index + 1 < count, |state, id, index| {
        state.change_shelves(|shelves| shelves.move_shelf(id, index + 1));
    });
    add("remove", count > 1, |state, id, _| {
        state.change_shelves(|shelves| shelves.remove_shelf(id));
    });
    group
}

impl Workspace {
    /// Asks for a new name of shelf `id` in a popover on its label.
    pub(super) fn rename_shelf(self: &Rc<Self>, id: Uuid) {
        let mut child = self.shelf.sections.first_child();
        while let Some(section) = child {
            child = section.next_sibling();
            if section.widget_name() != id.to_string() {
                continue;
            }
            let Some(heading) = section.first_child().and_downcast::<gtk::MenuButton>() else {
                return;
            };
            let words = RenameWords {
                field: pgettext("shelf", "Shelf name"),
                name: gettext("Rename Shelf"),
            };
            let weak = Rc::downgrade(self);
            let popover = RenamePopover::new(&heading, &words, move |name| {
                // A blank name leaves the shelf as it is called.
                if let (Some(state), Some(name)) = (weak.upgrade(), name) {
                    state.change_shelves(|shelves| shelves.rename_shelf(id, &name));
                }
            });
            popover.present(heading.label().as_deref());
            return;
        }
    }
}
