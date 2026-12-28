//! The bookshelf: the first page of the window (LIB-02, LIB-03, mockups 18 and 19).
//!
//! It shows the shelves of the library with a cover for each book, and leaves every
//! change to the library: a command writes, then [`Workspace::refresh_library`]
//! builds the shelves again from what is on disk. What the commands do is in
//! [`commands`]; a deleted book is in [`deletion`]; opening a book is in
//! [`book_lifecycle`](super::book_lifecycle).

mod commands;
mod cover_commands;
mod deletion;
mod details_dialog;
mod drag;
pub(super) mod keys;
mod recovery;
mod section;
mod style;
mod tile;
mod watch;
mod word_counts;
mod zoom;

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use adw::prelude::*;
use gettextrs::{gettext, pgettext};
use gtk::gio;
use stesura_core::storage::{
    BookCovers, BookDetails, BookState, Library, LibraryListing, Shelf, ShelfZoom, Shelves,
};
use uuid::Uuid;

use super::accelerators::{label_of, SHORTCUTS};
use super::app_actions;
use super::cover::{Cover, CoverText};
use super::error_text::message;
use super::library_folder;
use super::library_text;
use super::smoke::keyboard::{report, Line};
use super::window::Workspace;
use recovery::RecoveryPrompt;
use tile::Tile;
use word_counts::WordCounts;

/// The names of the two faces of the shelf in its stack.
const SHELVES: &str = "shelves";
const NO_RESULTS: &str = "no-results";

/// What the shelf shows: read from disk by one refresh.
#[derive(PartialEq)]
struct Shown {
    listing: LibraryListing,
    shelves: Shelves,
    /// The covers of the books that have more than the generated one.
    covers: HashMap<Uuid, BookCovers>,
}

impl Shown {
    /// `listing` on `shelves`, with the covers as they are on disk. A book whose covers
    /// cannot be read has the generated one here; a command on them says why.
    fn new(library: &Library, listing: LibraryListing, shelves: Shelves) -> Self {
        let ids = listing.books.iter().map(|book| book.manifest.book.id);
        let own = |id: Uuid| {
            let covers = library.book_covers(id).ok()?;
            (covers != BookCovers::default()).then_some((id, covers))
        };
        let covers = ids.filter_map(own).collect();
        Self {
            listing,
            shelves,
            covers,
        }
    }

    /// The books of the library, in the order of the listing.
    fn books(&self) -> Vec<Uuid> {
        let id = |book: &stesura_core::storage::ListedBook| book.manifest.book.id;
        self.listing.books.iter().map(id).collect()
    }
}

/// The widgets of the bookshelf that the workspace updates or connects.
pub(super) struct Bookshelf {
    page: adw::ToolbarView,
    /// The commands of the page, the group `library`.
    actions: gio::SimpleActionGroup,
    search_bar: gtk::SearchBar,
    search: gtk::SearchEntry,
    folder_banner: adw::Banner,
    /// One message above the shelves; hidden while it is empty.
    pub(super) status: gtk::Label,
    pub(super) recovery: RecoveryPrompt,
    faces: gtk::Stack,
    sections: gtk::Box,
    damaged: gtk::Box,
    new_book: gtk::Button,
    /// The New menu, which the name of a new shelf hangs from.
    add: gtk::MenuButton,
    tiles: RefCell<Vec<Tile>>,
    shown: RefCell<Option<Shown>>,
    /// The shelves on screen, from the top, with the books on them.
    arranged: RefCell<Vec<Shelf>>,
    /// The covers on screen, kept so that a refresh paints only new ones.
    covers: RefCell<HashMap<CoverText, Cover>>,
    words: WordCounts,
    /// The books whose next cover is being made, with what their tile says meanwhile.
    awaited: RefCell<HashMap<Uuid, String>>,
    /// How large the covers are.
    zoom: Cell<ShelfZoom>,
    /// Deleted books whose toast still offers Undo: off the shelf, still on disk.
    leaving: RefCell<Vec<deletion::Leaving>>,
}

impl Bookshelf {
    /// Builds the page for the library in `folder`. Signals are connected by
    /// [`connect`], once the workspace exists.
    pub(super) fn new(folder: &std::path::Path) -> Self {
        style::install();
        let search = gtk::SearchEntry::builder()
            .placeholder_text(gettext("Search by title or author"))
            .hexpand(true)
            .build();
        search.set_widget_name("library-search");
        let search_bar = gtk::SearchBar::builder()
            .child(
                &adw::Clamp::builder()
                    .maximum_size(400)
                    .child(&search)
                    .build(),
            )
            .build();
        search_bar.connect_entry(&search);

        let folder_banner = adw::Banner::builder()
            .title(gettext("Your books are in a hidden folder"))
            .button_label(gettext("Choose Folder…"))
            .action_name("win.choose-library-folder")
            .build();

        let status = gtk::Label::builder()
            .wrap(true)
            .xalign(0.0)
            .visible(false)
            .margin_start(8)
            .build();
        let recovery = RecoveryPrompt::new();
        let sections = gtk::Box::new(gtk::Orientation::Vertical, 32);
        let damaged = gtk::Box::new(gtk::Orientation::Vertical, 12);
        damaged.set_margin_start(8);
        let content = gtk::Box::new(gtk::Orientation::Vertical, 24);
        content.set_margin_start(40);
        content.set_margin_end(40);
        content.set_margin_top(24);
        content.set_margin_bottom(24);
        content.append(&status);
        content.append(recovery.widget());
        content.append(&sections);
        content.append(&damaged);
        let scroller = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .child(&content)
            .build();
        let nothing = adw::StatusPage::builder()
            .icon_name("edit-find-symbolic")
            .title(gettext("No Results Found"))
            .description(gettext("Try a different search."))
            .build();
        let faces = gtk::Stack::new();
        faces.add_named(&scroller, Some(SHELVES));
        faces.add_named(&nothing, Some(NO_RESULTS));

        let page = adw::ToolbarView::new();
        page.add_css_class("view");
        // Before the content: GTK does not tell the widgets that are already inside
        // about a group added later.
        let actions = gio::SimpleActionGroup::new();
        page.insert_action_group("library", Some(&actions));
        keys::add_keys(&page, "library");
        let add = new_menu();
        page.add_top_bar(&header(folder, &add, &search_bar));
        page.add_top_bar(&search_bar);
        page.set_top_bar_style(adw::ToolbarStyle::RaisedBorder);
        let below = gtk::Box::new(gtk::Orientation::Vertical, 0);
        faces.set_vexpand(true);
        below.append(&folder_banner);
        below.append(&faces);
        page.set_content(Some(&below));
        search_bar.set_key_capture_widget(Some(&page));
        Self {
            page,
            actions,
            search_bar,
            search,
            folder_banner,
            status,
            recovery,
            faces,
            sections,
            damaged,
            new_book: tile::new_book(),
            add,
            tiles: RefCell::default(),
            shown: RefCell::default(),
            arranged: RefCell::default(),
            covers: RefCell::default(),
            words: WordCounts::default(),
            awaited: RefCell::default(),
            zoom: Cell::default(),
            leaving: RefCell::default(),
        }
    }

    pub(super) fn page(&self) -> &adw::ToolbarView {
        &self.page
    }

    /// Asks for a visible folder: the books are in one the author does not see.
    pub(super) fn offer_folder(&self) {
        self.folder_banner.set_revealed(true);
    }

    /// Shows `text` above the shelves; an empty one hides the line.
    pub(super) fn say(&self, text: &str) {
        self.status.set_text(text);
        self.status.set_visible(!text.is_empty());
    }

    /// The books on the shelf, in reading order, and then the damaged folders: a
    /// button for a book, a label for a folder.
    pub(super) fn rows(&self) -> Vec<gtk::Widget> {
        let tiles = self.tiles.borrow();
        let mut rows: Vec<gtk::Widget> = tiles.iter().map(|t| t.button.clone().upcast()).collect();
        let mut child = self.damaged.first_child();
        while let Some(row) = child {
            child = row.next_sibling();
            rows.push(row);
        }
        rows
    }

    /// Puts the focus on book `id`, or on the first one; New Book on an empty shelf.
    pub(super) fn focus_book(&self, id: Option<Uuid>) {
        let tiles = self.tiles.borrow();
        let wanted = tiles.iter().find(|tile| Some(tile.id) == id);
        match wanted.or(tiles.first()) {
            Some(tile) => tile.button.grab_focus(),
            None => self.new_book.grab_focus(),
        };
    }

    /// The first book that the search leaves on the shelves.
    fn first_visible(&self) -> Option<Uuid> {
        let tiles = self.tiles.borrow();
        let mut visible = tiles.iter().filter(|tile| tile.button.is_visible());
        visible.next().map(|tile| tile.id)
    }

    fn tile_button(&self, id: Uuid) -> Option<gtk::Button> {
        let tiles = self.tiles.borrow();
        let tile = tiles.iter().find(|tile| tile.id == id);
        tile.map(|tile| tile.button.clone())
    }

    /// The details of book `id` as the shelf shows them.
    fn details_of(&self, id: Uuid) -> Option<BookDetails> {
        let shown = self.shown.borrow();
        let mut books = shown.as_ref()?.listing.books.iter();
        let book = &books
            .find(|book| book.manifest.book.id == id)?
            .manifest
            .book;
        Some(BookDetails {
            title: book.title.clone(),
            author: book.author.clone(),
            language: book.language.clone(),
            cover_seed: book.cover_seed,
        })
    }

    /// The covers of book `id` as the shelf shows them.
    fn covers_of(&self, id: Uuid) -> BookCovers {
        let shown = self.shown.borrow();
        let covers = shown.as_ref().and_then(|shown| shown.covers.get(&id));
        covers.cloned().unwrap_or_default()
    }

    /// The book after `id`, or the one before the last: where the focus goes when `id`
    /// leaves.
    fn neighbour_of(&self, id: Uuid) -> Option<Uuid> {
        let tiles = self.tiles.borrow();
        let index = tiles.iter().position(|tile| tile.id == id)?;
        let next = tiles.get(index + 1);
        let next = next.or_else(|| tiles.get(index.checked_sub(1)?));
        next.map(|tile| tile.id)
    }

    /// Whether a menu or a name is open on the shelf.
    fn is_busy(&self) -> bool {
        let window = self.page.root().and_downcast::<gtk::Window>();
        let focus = window.and_then(|window| gtk::prelude::GtkWindowExt::focus(&window));
        focus.is_some_and(|focus| focus.ancestor(gtk::Popover::static_type()).is_some())
    }

    /// Counts the words of the books that can be read, with their goals when asked.
    fn count_words(&self, library: &Library, with_goals: bool) {
        let tiles = self.tiles.borrow();
        let counted = tiles
            .iter()
            .filter_map(|tile| Some((tile.id, tile.words.clone()?)));
        self.words.show(library, counted.collect(), with_goals);
    }

    fn focused_book(&self) -> Option<Uuid> {
        let tiles = self.tiles.borrow();
        tiles
            .iter()
            .find(|tile| tile.button.has_focus())
            .map(|tile| tile.id)
    }

    /// Hides the books that the search does not name, and the shelves left empty.
    fn filter(&self) {
        let wanted = self.search.text().to_lowercase();
        let searching = self.search_bar.is_search_mode() && !wanted.trim().is_empty();
        self.new_book.set_visible(!searching);
        let mut found: HashSet<Uuid> = HashSet::new();
        for tile in self.tiles.borrow().iter() {
            let matches = !searching || tile.search_text.contains(wanted.trim());
            tile.button.set_visible(matches);
            if matches {
                found.insert(tile.shelf);
            }
        }
        let mut child = self.sections.first_child();
        while let Some(section) = child {
            child = section.next_sibling();
            let shelf = Uuid::try_parse(&section.widget_name()).unwrap_or_default();
            section.set_visible(!searching || found.contains(&shelf));
        }
        self.damaged.set_visible(!searching);
        let face = if searching && found.is_empty() {
            NO_RESULTS
        } else {
            SHELVES
        };
        self.faces.set_visible_child_name(face);
    }
}

/// The New button and its menu.
fn new_menu() -> gtk::MenuButton {
    let menu = gio::Menu::new();
    menu.append_item(&keys::menu_item(&gettext("New Book"), "library.new-book"));
    menu.append_item(&keys::menu_item(
        &gettext("New Shelf…"),
        "library.new-shelf",
    ));
    let sources = gio::Menu::new();
    sources.append_item(&keys::menu_item(
        &gettext("Import Manuscript…"),
        "library.import-manuscript",
    ));
    sources.append_item(&keys::menu_item(
        &gettext("Import From NEO…"),
        "library.import-neo",
    ));
    menu.append_section(None, &sources);
    let button = gtk::MenuButton::builder()
        .icon_name("list-add-symbolic")
        .menu_model(&menu)
        .tooltip_text(gettext("New"))
        .build();
    button.update_property(&[gtk::accessible::Property::Label(&gettext("New"))]);
    button
}

/// The header: New at the start; search and the main menu at the end.
fn header(
    folder: &std::path::Path,
    add: &gtk::MenuButton,
    search_bar: &gtk::SearchBar,
) -> adw::HeaderBar {
    let title = pgettext("window title", "Library");
    let header = adw::HeaderBar::new();
    header.set_title_widget(Some(&adw::WindowTitle::new(
        &title,
        &library_folder::shown_name(folder),
    )));
    header.pack_start(add);

    let menu = gio::Menu::new();
    let zoom = gio::Menu::new();
    zoom.append_item(&keys::menu_item(&gettext("Zoom in"), "library.zoom-in"));
    zoom.append_item(&keys::menu_item(&gettext("Zoom out"), "library.zoom-out"));
    zoom.append_item(&keys::menu_item(
        &gettext("Reset zoom"),
        "library.zoom-reset",
    ));
    menu.append_section(None, &zoom);
    for actions in [
        &["win.fullscreen"][..],
        &["win.preferences", "win.show-shortcuts", "win.about"],
    ] {
        let section = gio::Menu::new();
        for action in actions {
            section.append_item(&menu_item(action));
        }
        menu.append_section(None, &section);
    }
    let main_menu = gtk::MenuButton::builder()
        .icon_name("open-menu-symbolic")
        .menu_model(&menu)
        .primary(true)
        .tooltip_text(gettext("Main menu"))
        .build();
    main_menu.update_property(&[gtk::accessible::Property::Label(&gettext("Main menu"))]);
    header.pack_end(&main_menu);
    let find = gtk::ToggleButton::builder()
        .icon_name("edit-find-symbolic")
        .tooltip_text(gettext("Search"))
        .build();
    find.update_property(&[gtk::accessible::Property::Label(&gettext("Search"))]);
    find.bind_property("active", search_bar, "search-mode-enabled")
        .bidirectional()
        .build();
    header.pack_end(&find);
    header.pack_end(&app_actions::leave_full_screen_button());
    header
}

/// The menu entry of an action of the shortcut table, with its key.
fn menu_item(action: &str) -> gio::MenuItem {
    let item = gio::MenuItem::new(Some(&label_of(action)), Some(action));
    let entry = SHORTCUTS.iter().find(|entry| entry.action == action);
    if let Some(accelerator) = entry.and_then(|entry| entry.accelerators.first()) {
        item.set_attribute_value("accel", Some(&accelerator.to_variant()));
    }
    item
}

/// The name of a shelf; the first one of a library has none until it is renamed.
fn shelf_name(shelf: &Shelf) -> String {
    let unnamed = || pgettext("shelf", "Writing now");
    shelf.name.clone().unwrap_or_else(unnamed)
}

/// Connects the shelf to the workspace, which every closure holds weakly.
pub(super) fn connect(state: &Rc<Workspace>, window: &adw::ApplicationWindow) {
    let weak = Rc::downgrade(state);
    state.shelf.search.connect_search_changed(move |_| {
        if let Some(state) = weak.upgrade() {
            state.shelf.filter();
        }
    });
    let weak = Rc::downgrade(state);
    let bar = &state.shelf.search_bar;
    bar.connect_search_mode_enabled_notify(move |bar| {
        let Some(state) = weak.upgrade() else {
            return;
        };
        let found = state.shelf.first_visible();
        state.shelf.filter();
        // The entry is about to hide: the author goes on from the book it found.
        let focus = bar.root().and_then(|root| root.focus());
        if !bar.is_search_mode() && focus.is_some_and(|widget| widget.is_ancestor(bar)) {
            state.shelf.focus_book(found);
        }
    });
    // Enter in the search opens the first book it found.
    let weak = Rc::downgrade(state);
    state.shelf.search.connect_activate(move |_| {
        let Some(state) = weak.upgrade() else {
            return;
        };
        if let Some(id) = state.shelf.first_visible() {
            state.open_book(id);
        }
    });
    recovery::connect(state);
    commands::install(state);
    zoom::install(state);
    watch::install(state, window);
}

impl Workspace {
    /// Reads the library and builds the shelves again. The focus stays on its book.
    pub(super) fn refresh_library(self: &Rc<Self>) {
        let shelf = &self.shelf;
        let listing = match self.library.list() {
            Ok(listing) => listing,
            Err(error) => {
                shelf.say(&message(&error));
                return;
            }
        };
        // The books stay in reach when the file of the shelves cannot be read: they
        // stand on one shelf, and the file is left as it is.
        let shelves = self.library.shelves().unwrap_or_else(|error| {
            eprintln!("{}", message(&error));
            Shelves::default()
        });
        report(Line::Books(listing.books.len()));
        let empty = listing.books.is_empty() && listing.damaged.is_empty();
        shelf.say(&if empty {
            gettext("Create your first book.")
        } else {
            String::new()
        });
        self.show_library(Shown::new(&self.library, listing, shelves));
    }

    /// Builds the shelves of `shown`, less the books that are leaving.
    fn show_library(self: &Rc<Self>, shown: Shown) {
        let shelf = &self.shelf;
        let focused = shelf.focused_book();
        let leaving: HashSet<Uuid> = shelf.leaving.borrow().iter().map(|l| l.id).collect();
        let present: Vec<Uuid> = shown
            .books()
            .into_iter()
            .filter(|id| !leaving.contains(id))
            .collect();
        let arranged = shown.shelves.arranged(&present);

        // The New Book tile outlives the shelves: it must leave the old one first.
        if shelf.new_book.parent().is_some() {
            section::take_from_line(&shelf.new_book);
        }
        while let Some(old) = shelf.sections.first_child() {
            shelf.sections.remove(&old);
        }
        let mut covers = HashMap::new();
        let mut tiles = Vec::new();
        for (index, one) in arranged.iter().enumerate() {
            let (section, line) = section::build(self, one, index, arranged.len());
            if index == 0 {
                line.append(&shelf.new_book);
            }
            for id in &one.books {
                let book = shown
                    .listing
                    .books
                    .iter()
                    .find(|b| b.manifest.book.id == *id);
                let Some(book) = book else { continue };
                let own = shown.covers.get(id).cloned().unwrap_or_default();
                let text = CoverText::of_book(&book.manifest, &own);
                let kept = shelf.covers.borrow().get(&text).cloned();
                let cover = kept.unwrap_or_else(|| Cover::new(text.clone(), &self.library, *id));
                covers.insert(text, cover.clone());
                let needs_recovery = book.state == BookState::RecoveryPending;
                let tile = Tile::new(self, &book.manifest, one.id, &cover, needs_recovery);
                zoom::resize(&tile.button, shelf.zoom.get());
                tile.wait_for_cover(shelf.awaited.borrow().get(id).map(String::as_str));
                line.append(&tile.button);
                tiles.push(tile);
            }
            shelf.sections.append(&section);
        }
        shelf.covers.replace(covers);
        self.show_damaged(&shown.listing);
        shelf.tiles.replace(tiles);
        shelf.count_words(&self.library, self.features.enabled("goals"));
        shelf.arranged.replace(arranged);
        shelf.shown.replace(Some(shown));
        shelf.filter();
        if focused.is_some() {
            shelf.focus_book(focused);
        }
    }

    /// Lists the folders that hold no readable book, each with the reason.
    fn show_damaged(&self, listing: &LibraryListing) {
        while let Some(old) = self.shelf.damaged.first_child() {
            self.shelf.damaged.remove(&old);
        }
        for damaged in &listing.damaged {
            let text = library_text::damage_text(damaged.id, damaged.reason);
            let row = gtk::Label::new(Some(&text));
            row.set_wrap(true);
            row.set_xalign(0.0);
            row.set_focusable(true);
            row.update_property(&[gtk::accessible::Property::Label(&text)]);
            self.shelf.damaged.append(&row);
        }
    }
}
