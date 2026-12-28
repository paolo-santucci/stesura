//! A book on the shelf: its cover, title and words, its commands and their keys
//! (LIB-02, LIB-03).

use std::rc::Rc;

use gettextrs::{gettext, pgettext};
use gtk::prelude::*;
use gtk::{gdk, gio, glib};
use stesura_core::storage::{CoverChoice, Manifest, ShelfPlace};
use uuid::Uuid;

use super::commands::Step;
use super::word_counts::WordsLine;
use super::{drag, keys, shelf_name};
use crate::ui::cover::{Cover, HEIGHT, WIDTH};
use crate::ui::feature_modules::on_shelf;
use crate::ui::window::Workspace;

/// One book on the shelf.
pub(super) struct Tile {
    pub(super) id: Uuid,
    pub(super) shelf: Uuid,
    pub(super) button: gtk::Button,
    /// Lies over the cover while another one is being made, and says so.
    awaited: gtk::Box,
    /// The line of the words, filled once they are counted; `None` for a book that
    /// needs recovery, whose label says so.
    pub(super) words: Option<WordsLine>,
    /// Title and author in lower case.
    pub(super) search_text: String,
}

impl Tile {
    pub(super) fn new(
        state: &Rc<Workspace>,
        manifest: &Manifest,
        shelf: Uuid,
        cover: &Cover,
        needs_recovery: bool,
    ) -> Self {
        let id = manifest.book.id;
        let title = &manifest.book.title;
        let author = manifest.book.author.clone().unwrap_or_default();
        let picture = gtk::Picture::builder()
            .paintable(cover)
            .content_fit(gtk::ContentFit::Fill)
            .width_request(WIDTH)
            .height_request(HEIGHT)
            .halign(gtk::Align::Center)
            .overflow(gtk::Overflow::Hidden)
            .build();
        picture.add_css_class("book-cover");
        let name = gtk::Label::builder()
            .label(title)
            .xalign(0.0)
            .wrap(true)
            .wrap_mode(gtk::pango::WrapMode::WordChar)
            .lines(2)
            .ellipsize(gtk::pango::EllipsizeMode::End)
            .max_width_chars(1)
            .margin_top(10)
            .build();
        name.add_css_class("heading");
        let words = gtk::Label::builder().xalign(0.0).build();
        words.add_css_class("caption");
        words.add_css_class("dim-label");
        if needs_recovery {
            words.set_label(&pgettext("book", "Recovery required"));
        }
        let content = gtk::Box::new(gtk::Orientation::Vertical, 0);
        let awaited = awaited_cover();
        let cover_and_wait = gtk::Overlay::builder()
            .child(&picture)
            .halign(gtk::Align::Center)
            .build();
        cover_and_wait.add_overlay(&awaited);
        content.append(&cover_and_wait);
        content.append(&name);
        content.append(&words);
        // The words say it: the bar is a picture of them.
        let goal = gtk::ProgressBar::builder()
            .margin_top(6)
            .visible(false)
            .accessible_role(gtk::AccessibleRole::Presentation)
            .build();
        content.append(&goal);
        let button = gtk::Button::builder()
            .child(&content)
            .valign(gtk::Align::Start)
            .tooltip_text(title)
            .build();
        button.add_css_class("flat");
        button.add_css_class("book-tile");
        button.set_widget_name(if needs_recovery {
            "recovery-tile"
        } else {
            "book-tile"
        });
        let spoken = if author.is_empty() {
            title.clone()
        } else {
            pgettext("book", "{title}, by {author}")
                .replace("{title}", title)
                .replace("{author}", &author)
        };
        button.update_property(&[gtk::accessible::Property::Label(&spoken)]);
        button.update_relation(&[gtk::accessible::Relation::DescribedBy(
            &[words.upcast_ref()],
        )]);

        let weak = Rc::downgrade(state);
        button.connect_clicked(move |_| {
            if let Some(state) = weak.upgrade() {
                state.open_book(id);
            }
        });
        let actions = actions(state, id, cover.choice());
        button.insert_action_group("book", Some(&actions));
        keys::add_keys(&button, "book");
        add_menu(state, &button, (id, shelf), actions);
        drag::offer(&button, id, cover);
        drag::accept(state, &button, shelf, ShelfPlace::Before(id));
        drag::accept_file(state, &button, shelf, Some(id));
        Self {
            id,
            shelf,
            button,
            awaited,
            words: (!needs_recovery).then_some(WordsLine {
                label: words,
                bar: goal,
            }),
            search_text: format!("{title} {author}").to_lowercase(),
        }
    }
}

impl Tile {
    /// Darkens the cover and says `what` on it; `None` shows it again.
    pub(super) fn wait_for_cover(&self, what: Option<&str>) {
        if let Some(label) = self.awaited.last_child().and_downcast::<gtk::Label>() {
            label.set_label(what.unwrap_or_default());
        }
        self.awaited.set_visible(what.is_some());
    }
}

/// The dark over a cover with a spinner and a line under it (mockup 71).
fn awaited_cover() -> gtk::Box {
    let spinner = adw::Spinner::builder()
        .width_request(32)
        .height_request(32)
        .build();
    let label = gtk::Label::new(None);
    let shade = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(12)
        .visible(false)
        .build();
    spinner.set_vexpand(true);
    spinner.set_valign(gtk::Align::End);
    label.set_vexpand(true);
    label.set_valign(gtk::Align::Start);
    shade.append(&spinner);
    shade.append(&label);
    shade.add_css_class("awaited-cover");
    shade
}

/// The first tile of the first shelf: an empty cover that makes a book.
pub(super) fn new_book() -> gtk::Button {
    let icon = gtk::Image::from_icon_name("list-add-symbolic");
    icon.set_pixel_size(24);
    let label = gtk::Label::new(Some(&pgettext("bookshelf", "New book")));
    label.add_css_class("heading");
    let content = gtk::Box::new(gtk::Orientation::Vertical, 8);
    content.set_valign(gtk::Align::Center);
    content.append(&icon);
    content.append(&label);
    content.add_css_class("dim-label");
    let cover = adw::Bin::builder()
        .child(&content)
        .width_request(WIDTH)
        .height_request(HEIGHT)
        .halign(gtk::Align::Center)
        .build();
    cover.add_css_class("new-book-cover");
    let button = gtk::Button::builder()
        .child(&cover)
        .valign(gtk::Align::Start)
        .action_name("library.new-book")
        .build();
    button.add_css_class("flat");
    button.add_css_class("book-tile");
    button.set_widget_name("new-book");
    button
}

fn actions(state: &Rc<Workspace>, id: Uuid, shown: CoverChoice) -> gio::SimpleActionGroup {
    let group = gio::SimpleActionGroup::new();
    let add = |name: &str, run: fn(&Rc<Workspace>, Uuid)| {
        let action = gio::SimpleAction::new(name, None);
        let weak = Rc::downgrade(state);
        action.connect_activate(move |_, _| {
            if let Some(state) = weak.upgrade() {
                run(&state, id);
            }
        });
        group.add_action(&action);
    };
    add("open", Workspace::open_book);
    add("rename", Workspace::rename_book);
    add("details", Workspace::show_book_details);
    add("new-cover", Workspace::draw_new_cover);
    add("earlier", |state, id| state.step_book(id, Step::Back));
    add("later", |state, id| state.step_book(id, Step::Forward));
    add("shelf-above", |state, id| state.step_shelf(id, Step::Back));
    add("shelf-below", |state, id| {
        state.step_shelf(id, Step::Forward)
    });
    add("delete", Workspace::delete_book);
    let to_shelf = gio::SimpleAction::new("to-shelf", Some(glib::VariantTy::STRING));
    let weak = Rc::downgrade(state);
    to_shelf.connect_activate(move |_, target| {
        let shelf = target.and_then(|target| Uuid::try_parse(target.str()?).ok());
        if let (Some(state), Some(shelf)) = (weak.upgrade(), shelf) {
            state.move_book(id, shelf, ShelfPlace::End);
        }
    });
    group.add_action(&to_shelf);
    group.add_action(&show_cover(state, id, shown));
    for module in on_shelf(state) {
        (module.add_actions)(state, id, &group);
    }
    group
}

/// Changes between the covers of book `id`; the menu marks the one that is `shown`.
fn show_cover(state: &Rc<Workspace>, id: Uuid, shown: CoverChoice) -> gio::SimpleAction {
    let action = gio::SimpleAction::new_stateful(
        "show-cover",
        Some(glib::VariantTy::STRING),
        &shown.name().to_variant(),
    );
    let weak = Rc::downgrade(state);
    action.connect_activate(move |_, target| {
        let choice = target.and_then(|target| CoverChoice::from_name(target.str()?));
        if let (Some(state), Some(choice)) = (weak.upgrade(), choice) {
            state.show_cover(id, choice);
        }
    });
    action
}

/// The menu of a book: on the secondary button, a long press, the Menu key and
/// Shift+F10. It is made when it opens, because the shelves to move to change.
fn add_menu(
    state: &Rc<Workspace>,
    button: &gtk::Button,
    (id, shelf): (Uuid, Uuid),
    actions: gio::SimpleActionGroup,
) {
    let weak = Rc::downgrade(state);
    let weak_button = button.downgrade();
    // Opens the menu at the pointer, or at the tile for a key.
    let open = Rc::new(move |at: Option<(f64, f64)>| {
        let (Some(state), Some(button)) = (weak.upgrade(), weak_button.upgrade()) else {
            return;
        };
        let popover = gtk::PopoverMenu::from_model(Some(&menu(&state, (id, shelf), &actions)));
        popover.set_has_arrow(false);
        popover.set_halign(gtk::Align::Start);
        popover.set_parent(&button);
        #[allow(clippy::cast_possible_truncation)]
        if let Some((x, y)) = at {
            popover.set_pointing_to(Some(&gdk::Rectangle::new(x as i32, y as i32, 1, 1)));
        }
        // The command runs after the popover closed, through this parent.
        popover.connect_closed(|popover| {
            let popover = popover.clone();
            glib::idle_add_local_once(move || popover.unparent());
        });
        // A command draws the shelf again before that: the tile goes, and its menu with it.
        let menu = popover.downgrade();
        button.connect_destroy(move |_| {
            if let Some(menu) = menu.upgrade() {
                menu.unparent();
            }
        });
        popover.popup();
    });
    let click = gtk::GestureClick::builder()
        .button(gdk::BUTTON_SECONDARY)
        .build();
    let run = Rc::clone(&open);
    click.connect_pressed(move |_, _, x, y| run(Some((x, y))));
    button.add_controller(click);
    let press = gtk::GestureLongPress::builder().touch_only(true).build();
    let run = Rc::clone(&open);
    press.connect_pressed(move |_, x, y| run(Some((x, y))));
    button.add_controller(press);
    let keys = gtk::ShortcutController::new();
    keys.add_shortcut(gtk::Shortcut::new(
        gtk::ShortcutTrigger::parse_string("Menu|<Shift>F10"),
        Some(gtk::CallbackAction::new(move |_, _| {
            open(None);
            glib::Propagation::Stop
        })),
    ));
    button.add_controller(keys);
}

/// The submenu of the covers (mockups 69 and 82): the ones the book has, New Cover while
/// it shows the generated one, and what the modules offer. `None` when New Cover would
/// be alone in it.
fn cover_menu(
    state: &Rc<Workspace>,
    id: Uuid,
    actions: &gio::SimpleActionGroup,
) -> Option<gio::Menu> {
    let covers = state.shelf.covers_of(id);
    let available: Vec<_> = covers.available().collect();
    let offers: Vec<_> = on_shelf(state)
        .map(|module| (module.cover_entries)(state, id, actions))
        .collect();
    if available.len() == 1 && offers.is_empty() {
        return None;
    }
    let menu = gio::Menu::new();
    if available.len() > 1 {
        let choices = gio::Menu::new();
        for choice in available {
            let label = match choice {
                CoverChoice::Generated => gettext("Generated Cover"),
                CoverChoice::Picture => gettext("Your Picture"),
                CoverChoice::Painted => gettext("Painted Cover"),
            };
            let item = gio::MenuItem::new(Some(&label), None);
            let target = choice.name().to_variant();
            item.set_action_and_target_value(Some("book.show-cover"), Some(&target));
            choices.append_item(&item);
        }
        menu.append_section(None, &choices);
    }
    if covers.shown().is_none() {
        let own = gio::Menu::new();
        own.append_item(&keys::menu_item(&gettext("New Cover"), "book.new-cover"));
        menu.append_section(None, &own);
    }
    for offer in offers {
        menu.append_section(None, &offer);
    }
    Some(menu)
}

pub(super) fn menu(
    state: &Rc<Workspace>,
    (id, shelf): (Uuid, Uuid),
    actions: &gio::SimpleActionGroup,
) -> gio::Menu {
    let entry = keys::menu_item;
    let section = |entries: &[gio::MenuItem]| {
        let section = gio::Menu::new();
        for entry in entries {
            section.append_item(entry);
        }
        section
    };
    let menu = gio::Menu::new();
    menu.append_section(
        None,
        &section(&[entry(&pgettext("book", "Open"), "book.open")]),
    );
    let own = section(&[
        entry(&gettext("Rename…"), "book.rename"),
        entry(&gettext("Details…"), "book.details"),
    ]);
    match cover_menu(state, id, actions) {
        Some(covers) => own.append_submenu(Some(&gettext("Cover")), &covers),
        None => own.append_item(&entry(&gettext("New Cover"), "book.new-cover")),
    }
    menu.append_section(None, &own);
    let place = section(&[
        entry(&gettext("Move Left"), "book.earlier"),
        entry(&gettext("Move Right"), "book.later"),
    ]);
    let shelves = gio::Menu::new();
    for other in state.shelves_on_screen() {
        if other.id != shelf {
            let item = gio::MenuItem::new(Some(&shelf_name(&other)), None);
            let target = other.id.to_string().to_variant();
            item.set_action_and_target_value(Some("book.to-shelf"), Some(&target));
            shelves.append_item(&item);
        }
    }
    if shelves.n_items() > 0 {
        place.append_submenu(Some(&gettext("Move to Shelf")), &shelves);
    }
    menu.append_section(None, &place);
    menu.append_section(None, &section(&[entry(&gettext("Delete"), "book.delete")]));
    menu
}
