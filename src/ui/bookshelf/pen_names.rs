//! The pen names of the author: the menu on the title of the library, and the commands
//! that make, rename and remove one or move a book to one (LIB-05, mockup 64).
//!
//! The shelf shows the shelves of the name in use, which signs new books. Without the
//! module every shelf is shown, whoever it belongs to.

use std::rc::Rc;

use adw::prelude::*;
use gettextrs::{gettext, ngettext, pgettext};
use gtk::gio;
use stesura_core::storage::{PenNames, SignedBooks};
use uuid::Uuid;

use super::commands::Command;
use super::Shown;
use crate::ui::corner_status::grouped;
use crate::ui::error_text::message;
use crate::ui::rename_popover::{RenamePopover, RenameWords};
use crate::ui::window::Workspace;

pub(super) const FEATURE_ID: &str = "pen-names";

/// How a name is written on screen.
pub(super) fn shown(name: Option<&str>) -> String {
    name.map_or_else(|| pgettext("pen name", "No Name"), str::to_owned)
}

/// The name as the target of an action; a blank one stands for no name.
pub(super) fn target_of(name: Option<&str>) -> &str {
    name.unwrap_or_default()
}

/// The name that `target` stands for.
pub(super) fn of_target(target: &str) -> Option<&str> {
    Some(target).filter(|name| !name.is_empty())
}

/// The title of the library in the header: plain text, or a menu button that names the
/// pen name of now while the module is on.
pub(super) struct LibraryTitle {
    place: adw::Bin,
    /// What stands under the title while there is no name.
    folder: String,
}

impl LibraryTitle {
    /// The title over `folder`, the library as the author calls it.
    pub(super) fn new(folder: String) -> Self {
        let this = Self {
            place: adw::Bin::new(),
            folder,
        };
        this.place.set_child(Some(&this.words(None)));
        this
    }

    pub(super) fn widget(&self) -> &adw::Bin {
        &self.place
    }

    fn words(&self, name: Option<&str>) -> adw::WindowTitle {
        let title = pgettext("window title", "Library");
        adw::WindowTitle::new(&title, name.unwrap_or(&self.folder))
    }

    /// The menu button, while the module is on.
    pub(super) fn button(&self) -> Option<gtk::MenuButton> {
        self.place.child().and_downcast()
    }

    /// Shows the title for what `shown` holds.
    pub(super) fn show(&self, state: &Rc<Workspace>, shown_now: &Shown) {
        let Some(names) = &shown_now.names else {
            self.place.set_child(Some(&self.words(None)));
            return;
        };
        let current = shown_now.shelves.author();
        let words = self.words(current);
        // The button is kept, so that the focus and a popover on it are too.
        let button = self.button().unwrap_or_else(|| {
            let button = gtk::MenuButton::builder()
                .always_show_arrow(true)
                .tooltip_text(gettext("Pen Names"))
                .build();
            button.add_css_class("flat");
            button.add_css_class("library-title");
            button.set_widget_name("pen-names");
            self.place.set_child(Some(&button));
            button
        });
        button.set_child(Some(&words));
        let spoken = gettext("Library, pen name {name}").replace("{name}", &shown(current));
        button.update_property(&[gtk::accessible::Property::Label(&spoken)]);
        button.set_popover(Some(&popover(state, names, shown_now)));
    }
}

/// The names with their books, and the commands on the one in use.
fn popover(state: &Rc<Workspace>, names: &PenNames, shown_now: &Shown) -> gtk::PopoverMenu {
    let current = shown_now.shelves.author();
    let menu = gio::Menu::new();
    let list = gio::Menu::new();
    for index in 0..names.all().len() {
        let item = gio::MenuItem::new(None, None);
        item.set_attribute_value("custom", Some(&row_id(index).to_variant()));
        list.append_item(&item);
    }
    menu.append_section(Some(&gettext("Pen Names")), &list);
    let commands = gio::Menu::new();
    commands.append(
        Some(&gettext("New Pen Name…")),
        Some("library.new-pen-name"),
    );
    let named = shown(current);
    let rename = pgettext("pen name", "Rename “{name}”…").replace("{name}", &named);
    commands.append(Some(&rename), Some("library.rename-pen-name"));
    // The last name stays: its books have to be somebody's.
    if names.all().len() > 1 {
        let remove = pgettext("pen name", "Remove “{name}”…").replace("{name}", &named);
        commands.append(Some(&remove), Some("library.remove-pen-name"));
    }
    menu.append_section(None, &commands);
    let popover = gtk::PopoverMenu::from_model(Some(&menu));
    let arranged = shown_now.shelves.arranged(&shown_now.books());
    for (index, own) in names.all().iter().enumerate() {
        let of_name = arranged.iter().filter(|s| own.shelves.contains(&s.id));
        let books = of_name.map(|shelf| shelf.books.len()).sum();
        let row = row(own.name.as_deref(), books, own.name.as_deref() == current);
        let (weak, name) = (Rc::downgrade(state), own.name.clone());
        let menu = popover.downgrade();
        row.connect_clicked(move |_| {
            if let Some(menu) = menu.upgrade() {
                menu.popdown();
            }
            if let Some(state) = weak.upgrade() {
                state.use_pen_name(name.as_deref());
            }
        });
        popover.add_child(&row, &row_id(index));
    }
    popover
}

fn row_id(index: usize) -> String {
    format!("name-{index}")
}

/// A name in the menu, with a dot when it is the one in use and its books at the end.
///
/// A menu model has no place for a second text, so the row is a button that has the
/// style and the role of an item.
fn row(name: Option<&str>, books: usize, is_current: bool) -> gtk::Button {
    let dot = gtk::Image::builder()
        .icon_name("media-record-symbolic")
        .pixel_size(12)
        .margin_end(12)
        .opacity(if is_current { 1.0 } else { 0.0 })
        .build();
    let label = gtk::Label::builder()
        .label(shown(name))
        .xalign(0.0)
        .hexpand(true)
        .ellipsize(gtk::pango::EllipsizeMode::End)
        .max_width_chars(28)
        .build();
    let count = gtk::Label::builder()
        .label(books_label(books))
        .margin_start(24)
        .build();
    count.add_css_class("dim-label");
    count.add_css_class("caption");
    let content = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    content.append(&dot);
    content.append(&label);
    content.append(&count);
    let row = gtk::Button::builder()
        .css_name("modelbutton")
        .accessible_role(gtk::AccessibleRole::MenuItemRadio)
        .child(&content)
        .build();
    row.add_css_class("flat");
    row.update_state(&[gtk::accessible::State::Checked(if is_current {
        gtk::AccessibleTristate::True
    } else {
        gtk::AccessibleTristate::False
    })]);
    row.update_property(&[
        gtk::accessible::Property::Label(&shown(name)),
        gtk::accessible::Property::Description(&books_label(books)),
    ]);
    row
}

/// `7 books`.
pub(super) fn books_label(books: usize) -> String {
    let plural = u32::try_from(books).unwrap_or(u32::MAX);
    let count = u64::try_from(books).unwrap_or(u64::MAX);
    ngettext("{count} book", "{count} books", plural).replace("{count}", &grouped(count))
}

/// The commands of the menu; the switch of the module enables them.
pub(super) fn install(state: &Rc<Workspace>) {
    let commands: [(&str, Command); 3] = [
        ("new-pen-name", Workspace::ask_new_pen_name),
        ("rename-pen-name", Workspace::ask_pen_name),
        ("remove-pen-name", Workspace::ask_remove_pen_name),
    ];
    for (name, run) in commands {
        let action = gio::SimpleAction::new(name, None);
        let weak = Rc::downgrade(state);
        action.connect_activate(move |_, _| {
            if let Some(state) = weak.upgrade().filter(|state| state.has_pen_names()) {
                run(&state);
            }
        });
        state.shelf.actions.add_action(&action);
    }
}

impl Workspace {
    /// Whether the module is on.
    pub(super) fn has_pen_names(&self) -> bool {
        self.features.enabled(FEATURE_ID)
    }

    /// The name that signs new books, as the shelf shows it.
    fn pen_name(&self) -> Option<String> {
        let shown = self.shelf.shown.borrow();
        shown.as_ref()?.shelves.author().map(str::to_owned)
    }

    /// The pen names but for the one in use; none while the module is off.
    pub(super) fn other_pen_names(&self) -> Vec<Option<String>> {
        let current = self.pen_name();
        let shown = self.shelf.shown.borrow();
        let names = shown.as_ref().and_then(|shown| shown.names.as_ref());
        let names = names.map(PenNames::all).unwrap_or_default().iter();
        let others = names.filter(|own| own.name != current);
        others.map(|own| own.name.clone()).collect()
    }

    fn books_of_library(&self) -> Vec<Uuid> {
        let shown = self.shelf.shown.borrow();
        shown.as_ref().map(Shown::books).unwrap_or_default()
    }

    fn use_pen_name(self: &Rc<Self>, name: Option<&str>) {
        if self.pen_name().as_deref() == name {
            return;
        }
        let written = self.library.use_pen_name(name);
        self.refresh_library();
        self.shelf.focus_book(None);
        if let Err(error) = written {
            self.tell(&message(&error));
        }
    }

    fn ask_new_pen_name(self: &Rc<Self>) {
        self.ask_name(&gettext("New Pen Name"), None, |state, name| {
            let written = state.library.add_pen_name(name);
            state.refresh_library();
            if let Err(error) = written {
                state.tell(&message(&error));
            }
        });
    }

    fn ask_pen_name(self: &Rc<Self>) {
        let current = self.pen_name();
        let from = current.clone();
        self.ask_name(
            &gettext("Rename Pen Name"),
            current.as_deref(),
            move |state, name| {
                let books = state.books_of_library();
                let signed = state.library.rename_pen_name(from.as_deref(), name, &books);
                state.refresh_library();
                state.tell_signed(signed);
            },
        );
    }

    /// Asks for a name in a popover on the title, which starts from `current`. `named`
    /// runs with one that no other pen name has.
    fn ask_name(
        self: &Rc<Self>,
        name: &str,
        current: Option<&str>,
        named: impl Fn(&Rc<Workspace>, &str) + 'static,
    ) {
        let Some(button) = self.shelf.title.button() else {
            return;
        };
        let words = RenameWords {
            field: gettext("Pen name"),
            name: name.to_owned(),
        };
        let weak = Rc::downgrade(self);
        let popover = RenamePopover::new(&button, &words, move |name| {
            // A blank name leaves everything as it is.
            let (Some(state), Some(name)) = (weak.upgrade(), name) else {
                return;
            };
            if state.other_pen_names().contains(&Some(name.clone())) {
                let text = gettext("There is already a pen name “{name}”");
                state.tell(&text.replace("{name}", &name));
                return;
            }
            named(&state, &name);
        });
        popover.present(current);
    }

    /// Asks who takes the books and the shelves of the name in use, then removes it.
    fn ask_remove_pen_name(self: &Rc<Self>) {
        let others = self.other_pen_names();
        if others.is_empty() {
            return;
        }
        let current = self.pen_name();
        let heading =
            pgettext("pen name", "Remove “{name}”?").replace("{name}", &shown(current.as_deref()));
        let body = gettext(
            "Its books and shelves go to the pen name you choose, which then signs them. No book is deleted.",
        );
        let dialog = adw::AlertDialog::new(Some(&heading), Some(&body));
        dialog.set_widget_name("remove-pen-name");
        let list = gtk::ListBox::builder()
            .selection_mode(gtk::SelectionMode::None)
            .build();
        list.add_css_class("boxed-list");
        list.update_property(&[gtk::accessible::Property::Label(&gettext(
            "New owner of the books",
        ))]);
        let mut radios: Vec<gtk::CheckButton> = Vec::new();
        for name in &others {
            let radio = gtk::CheckButton::builder()
                .active(radios.is_empty())
                .valign(gtk::Align::Center)
                .build();
            radio.set_group(radios.first());
            let row = adw::ActionRow::builder()
                .use_markup(false)
                .title(shown(name.as_deref()))
                .activatable_widget(&radio)
                .build();
            row.add_prefix(&radio);
            list.append(&row);
            radios.push(radio);
        }
        dialog.set_extra_child(Some(&list));
        dialog.add_response("cancel", &pgettext("button", "_Cancel"));
        dialog.add_response("remove", &pgettext("button", "_Remove"));
        dialog.set_response_appearance("remove", adw::ResponseAppearance::Destructive);
        dialog.set_close_response("cancel");
        dialog.set_default_response(Some("cancel"));
        let weak = Rc::downgrade(self);
        dialog.connect_response(Some("remove"), move |_, _| {
            let chosen = radios.iter().position(|radio| radio.is_active());
            let heir = chosen.and_then(|index| others.get(index));
            let (Some(state), Some(heir)) = (weak.upgrade(), heir) else {
                return;
            };
            let books = state.books_of_library();
            let signed = state
                .library
                .remove_pen_name(current.as_deref(), heir.as_deref(), &books);
            state.refresh_library();
            state.tell_signed(signed);
        });
        dialog.present(self.window.upgrade().as_ref());
    }

    /// Puts book `id` on the first shelf of `name`, which signs it.
    pub(super) fn move_to_pen_name(self: &Rc<Self>, id: Uuid, name: Option<&str>) {
        let title = self.shelf.details_of(id).map(|details| details.title);
        let neighbour = self.shelf.neighbour_of(id);
        let books = self.books_of_library();
        let moved = self.library.move_to_pen_name(id, name, &books);
        self.refresh_library();
        self.shelf.focus_book(neighbour);
        let is_moved = moved.is_ok();
        self.tell_signed(moved);
        if let Some(title) = title.filter(|_| is_moved) {
            let text = pgettext("toast", "“{title}” moved to {name}");
            let text = text.replace("{title}", &title);
            self.tell(&text.replace("{name}", &shown(name)));
        }
    }

    /// Says why a command on the names failed, or how many books kept their signature.
    fn tell_signed(&self, signed: stesura_core::Result<SignedBooks>) {
        match signed {
            Err(error) => self.tell(&message(&error)),
            Ok(signed) if !signed.kept.is_empty() => {
                let plural = u32::try_from(signed.kept.len()).unwrap_or(u32::MAX);
                let text = ngettext(
                    "{count} book could not be signed again. Change its author in Details",
                    "{count} books could not be signed again. Change their author in Details",
                    plural,
                );
                self.tell(&text.replace("{count}", &signed.kept.len().to_string()));
            }
            Ok(_) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_survives_the_target_of_an_action() {
        for name in [None, Some("E. Marini")] {
            assert_eq!(of_target(target_of(name)), name);
        }
    }

    #[test]
    fn the_books_are_counted_in_words() {
        assert_eq!(books_label(1), "1 book");
        assert_eq!(books_label(1200), "1,200 books");
    }
}
