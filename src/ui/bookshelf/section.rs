//! One shelf: its label, which is also the button of its commands, and its books.

use std::rc::Rc;

use adw::prelude::*;
use gettextrs::{gettext, pgettext};
use gtk::gio;
use stesura_core::storage::{Shelf, ShelfPlace};
use uuid::Uuid;

use super::{drag, shelf_name};
use crate::ui::error_text::message;
use crate::ui::rename_popover::{RenamePopover, RenameWords};
use crate::ui::window::Workspace;

/// Where a shelf is among those on screen, and what its menu offers.
#[derive(Clone, Copy)]
pub(super) struct Position {
    pub(super) above: Option<Uuid>,
    pub(super) below: Option<Uuid>,
    pub(super) binding: Binding,
}

/// Whether the shelf is one book.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Binding {
    /// The module is off, or there is no book to bind.
    None,
    Offered,
    Bound,
}

/// Builds `shelf` at `position` and the line its books stand on.
///
/// The widget name of the shelf is its identifier, which is how the search and a new
/// name find it.
pub(super) fn build(
    state: &Rc<Workspace>,
    shelf: &Shelf,
    position: Position,
) -> (gtk::Box, adw::WrapBox) {
    let name = shelf_name(shelf);
    let heading = gtk::MenuButton::builder()
        .label(&name)
        .halign(gtk::Align::Start)
        .menu_model(&menu(position))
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
    section.insert_action_group("shelf", Some(&actions(state, shelf.id, position)));
    if position.binding == Binding::Bound {
        let bound = gtk::Label::new(Some(&gettext("Bound into one book")));
        bound.add_css_class("dim-label");
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        row.append(&heading);
        row.append(&bound);
        section.append(&row);
    } else {
        section.append(&heading);
    }
    section.append(&line);
    if shelf.books.is_empty() && position.above.is_some() {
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

fn menu(position: Position) -> gio::Menu {
    let menu = gio::Menu::new();
    let own = gio::Menu::new();
    own.append(Some(&gettext("Rename…")), Some("shelf.rename"));
    if position.above.is_some() {
        own.append(Some(&gettext("Move Up")), Some("shelf.up"));
    }
    if position.below.is_some() {
        own.append(Some(&gettext("Move Down")), Some("shelf.down"));
    }
    menu.append_section(None, &own);
    if position.binding == Binding::Offered {
        let bind = gio::Menu::new();
        bind.append(Some(&gettext("Bind Into One Book")), Some("shelf.bind"));
        menu.append_section(None, &bind);
    }
    if position.above.or(position.below).is_none() {
        return menu;
    }
    let remove = gio::Menu::new();
    remove.append(Some(&gettext("Remove Shelf")), Some("shelf.remove"));
    menu.append_section(None, &remove);
    menu
}

/// What a command of the shelf does.
type Run = Box<dyn Fn(&Rc<Workspace>)>;

fn actions(state: &Rc<Workspace>, id: Uuid, position: Position) -> gio::SimpleActionGroup {
    let group = gio::SimpleActionGroup::new();
    let add = |name: &str, enabled: bool, run: Run| {
        let action = gio::SimpleAction::new(name, None);
        action.set_enabled(enabled);
        let weak = Rc::downgrade(state);
        action.connect_activate(move |_, _| {
            if let Some(state) = weak.upgrade() {
                run(&state);
            }
        });
        group.add_action(&action);
    };
    let Position {
        above,
        below,
        binding,
    } = position;
    add(
        "rename",
        true,
        Box::new(move |state| state.rename_shelf(id)),
    );
    // Past the neighbour on screen: the shelves of another pen name can stand between.
    for (name, neighbour) in [("up", above), ("down", below)] {
        let run = move |state: &Rc<Workspace>| {
            if let Some(neighbour) = neighbour {
                state.change_shelves(|shelves| shelves.move_shelf_to(id, neighbour));
            }
        };
        add(name, neighbour.is_some(), Box::new(run));
    }
    add(
        "bind",
        binding == Binding::Offered,
        Box::new(move |state| state.bind_shelf(id)),
    );
    let heir = above.or(below);
    let remove = move |state: &Rc<Workspace>| {
        if let Some(heir) = heir {
            state.remove_shelf(id, heir);
        }
    };
    add("remove", heir.is_some(), Box::new(remove));
    group
}

impl Workspace {
    /// Takes shelf `id` away; its books go to `heir`. Words written in the pages of its
    /// volume become a book there: nothing is deleted.
    fn remove_shelf(self: &Rc<Self>, id: Uuid, heir: Uuid) {
        let released = match self.library.release_volume(id) {
            Ok(released) => released,
            Err(error) => {
                self.tell(&message(&error));
                return;
            }
        };
        self.change_shelves(|shelves| {
            shelves.remove_shelf(id, heir)?;
            match released {
                Some(book) => shelves.place(book, heir, ShelfPlace::End),
                None => Ok(()),
            }
        });
        if released.is_some() {
            self.tell(&gettext("The pages of the bound book are now a book"));
        }
    }

    /// Asks for a new name of shelf `id` in a popover on its label.
    pub(super) fn rename_shelf(self: &Rc<Self>, id: Uuid) {
        let mut child = self.shelf.sections.first_child();
        while let Some(section) = child {
            child = section.next_sibling();
            if section.widget_name() != id.to_string() {
                continue;
            }
            // The heading of a bound shelf has a word beside it.
            let first = section.first_child();
            let heading = match first.and_downcast::<gtk::Box>() {
                Some(row) => row.first_child(),
                None => section.first_child(),
            };
            let Some(heading) = heading.and_downcast::<gtk::MenuButton>() else {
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
