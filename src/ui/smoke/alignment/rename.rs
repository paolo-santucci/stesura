//! Alignment smoke scenario: Rename in the chapter row menu (FR-26, FR-27,
//! mockups 06 and 08, NAT-04).
//!
//! A three-chapter book opens with the caret in chapter 1. The row menu opened
//! on row 3 holds Rename, then Move Up, with one separator; choosing Rename
//! opens the rename popover for chapter 3 with its title selected. Return
//! writes the new title to the manifest entry of chapter 3 only, Esc changes
//! nothing, an empty title becomes the untitled title and a control character
//! keeps the popover open with the error text. Every check is an assertion and
//! nothing is printed. Esc is the popover's own `popdown`: the key reaches the
//! same close path, and the keyboard smoke owns the real key.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use adw::prelude::*;
use gtk::gdk;
use gtk::{gio, glib};
use stesura_core::storage::Library;
use stesura_core::Error;

use crate::ui::accelerators::label_of;
use crate::ui::error_text;
use crate::ui::rename_popover::validate_title;
use crate::ui::smoke::scenario_window;

/// How long a check waits for the main loop to reach a state.
const WAIT: Duration = Duration::from_secs(10);
/// How long a freshly opened popup is left alone before the scenario types into it.
const POPUP_SETTLE: Duration = Duration::from_millis(300);
/// The titles of the three chapters.
const TITLES: [&str; 3] = ["Primo", "Secondo", "Terzo"];

/// Runs the scenario.
pub(super) fn run() {
    let app = adw::Application::builder()
        .application_id("io.github.paolo_santucci.Stesura.SmokeRename")
        .flags(gio::ApplicationFlags::NON_UNIQUE)
        .build();
    app.register(None::<&gio::Cancellable>)
        .expect("the rename smoke application registers");
    let root = tempfile::tempdir().expect("a temporary library");
    let (library, book) = seeded_library(root.path());
    let (window, state) = scenario_window(&app, library);
    window.set_default_size(1440, 900);
    window.present();
    state.open_book(book);
    run_loop_for(Duration::from_millis(300));
    let editor = state.current.borrow().clone().expect("the book opened");
    let page = editor.page();
    let list = first_of::<gtk::ListBox>(page.book_pane.widget());
    let menu = first_of::<gtk::PopoverMenu>(page.book_pane.widget());
    open_book_pane(&window, &list);
    let manifest = root
        .path()
        .join("books")
        .join(book.to_string())
        .join("book.toml");
    let reader = Library::open(root.path()).expect("the library opens again");

    menu_holds_rename_then_the_moves(&list, &menu);

    // Return writes the title of chapter 3 only.
    let before = titles(&reader, book);
    open_rename_on_row_3(&editor, &list, &menu);
    let (popover, entry) = rename_popover(&editor);
    assert_eq!(
        entry.text(),
        "Terzo",
        "the entry holds the title of chapter 3"
    );
    assert_eq!(
        entry.selection_bounds(),
        Some((0, 5)),
        "the title is selected"
    );
    let focus = GtkWindowExt::focus(&window).expect("something holds the focus");
    assert!(
        focus.is_ancestor(&entry),
        "the focus is inside the entry (its inner text), not on {}",
        focus.type_().name()
    );
    entry.set_text("Terzo bis");
    entry.emit_by_name::<()>("activate", &[]);
    wait_until("the title in the manifest", || {
        titles(&reader, book)[2].as_deref() == Some("Terzo bis")
    });
    assert_eq!(
        titles(&reader, book)[..2],
        before[..2],
        "chapters 1 and 2 keep their titles"
    );
    settle_closed(&popover, &editor);

    // Esc changes nothing and returns the caret to the text.
    let saved = bytes(&manifest);
    open_rename_on_row_3(&editor, &list, &menu);
    let (popover, entry) = rename_popover(&editor);
    entry.set_text("Scartato");
    popover.popdown();
    settle_closed(&popover, &editor);
    assert_eq!(bytes(&manifest), saved, "Esc left book.toml untouched");

    // A control character keeps the popover open with the error text.
    open_rename_on_row_3(&editor, &list, &menu);
    let (popover, entry) = rename_popover(&editor);
    entry.set_text("A\u{7}B");
    entry.emit_by_name::<()>("activate", &[]);
    run_loop_for(Duration::from_millis(100));
    assert!(popover.is_visible(), "the popover stays open");
    assert_eq!(
        visible_error(&popover),
        error_text::message(&Error::InvalidTitle)
    );
    assert_eq!(
        bytes(&manifest),
        saved,
        "a refused title left book.toml untouched"
    );
    popover.popdown();
    settle_closed(&popover, &editor);

    // An empty title is the untitled title that validate_title returns.
    open_rename_on_row_3(&editor, &list, &menu);
    let (popover, entry) = rename_popover(&editor);
    entry.set_text("   ");
    entry.emit_by_name::<()>("activate", &[]);
    let untitled = validate_title("   ").expect("blank text is valid");
    wait_until("the untitled title in the manifest", || {
        titles(&reader, book)[2] == untitled
    });
    assert_eq!(titles(&reader, book)[..2], before[..2]);
    settle_closed(&popover, &editor);

    // A click on the head of chapter 2 asks for its title and leaves the caret.
    select_row(&list, 0);
    let caret = editor.view().buffer().cursor_position();
    click_head(&editor, TITLES[1]);
    let (popover, entry) = rename_popover(&editor);
    assert_eq!(entry.text(), TITLES[1], "the entry holds the clicked title");
    assert_eq!(editor.view().buffer().cursor_position(), caret);
    entry.set_text("Secondo bis");
    entry.emit_by_name::<()>("activate", &[]);
    wait_until("the title of the clicked head in the manifest", || {
        titles(&reader, book)[1].as_deref() == Some("Secondo bis")
    });
    assert_eq!(titles(&reader, book)[0], before[0]);
    assert_eq!(titles(&reader, book)[2], untitled);
    settle_closed(&popover, &editor);

    rename_stays_open_with_the_head_out_of_sight(&window, &editor, &list);

    drop(editor);
    crate::ui::smoke::return_to_library(&state);
    window.close();
}

/// Waits until `popover` is gone and the caret is back in the text (NAT-04),
/// then lets the loop run so that no late `closed` handler reaches the next
/// step: a focus return that lands after the next popover opened would close it.
fn settle_closed(popover: &gtk::Popover, editor: &crate::ui::book_editor::BookEditor) {
    wait_until("the rename popover to close", || !popover.is_mapped());
    wait_until("the caret back in the text", || editor.view().is_focus());
    run_loop_for(Duration::from_millis(150));
}

/// A library at `root` with one three-chapter book titled as [`TITLES`].
fn seeded_library(root: &Path) -> (Library, uuid::Uuid) {
    let library = Library::open(root).expect("a library");
    let mut opened = library.create("Il ponte", "it-IT").expect("a book");
    let first = opened.manifest.chapters[0].id;
    library
        .save_chapter(&mut opened, first, "uno")
        .expect("the first chapter text");
    library
        .set_chapter_title(&mut opened, first, Some(TITLES[0]))
        .expect("the first title");
    for (title, text) in [(TITLES[1], "due due"), (TITLES[2], "tre tre tre")] {
        library
            .append_chapter(&mut opened, Some(title), text)
            .expect("a chapter");
    }
    let book = opened.manifest.book.id;
    (library, book)
}

/// The chapter titles of the book as the core reads them from disk.
fn titles(library: &Library, book: uuid::Uuid) -> Vec<Option<String>> {
    let opened = library.load(book).expect("the book loads");
    opened
        .manifest
        .chapters
        .iter()
        .map(|chapter| chapter.title.clone())
        .collect()
}

/// The bytes of `path`.
fn bytes(path: &PathBuf) -> Vec<u8> {
    std::fs::read(path).expect("book.toml reads")
}

/// The row menu of the middle row lists Rename and Page Kind…, then Move Up and Move Down, then
/// Export Chapter…, then Move to Darlings, with a separator between the groups.
fn menu_holds_rename_then_the_moves(list: &gtk::ListBox, menu: &gtk::PopoverMenu) {
    select_row(list, 0);
    open_menu_on_row(list, 1);
    let mut labels: Vec<String> = [
        "win.rename-chapter",
        "win.page-kind",
        "win.move-chapter-up",
        "win.move-chapter-down",
        "win.export-chapter",
    ]
    .iter()
    .map(|action| label_of(action))
    .collect();
    labels.push(gettextrs::gettext("Move to Darlings"));
    assert_eq!(visible_items(menu), labels, "the middle row's menu");
    assert_eq!(
        visible_separators(menu),
        3,
        "a separator between the groups"
    );
    menu.popdown();
    run_loop_for(Duration::from_millis(100));
}

/// Puts the caret in chapter 1, opens the row menu on row 3 and chooses Rename.
fn open_rename_on_row_3(
    editor: &crate::ui::book_editor::BookEditor,
    list: &gtk::ListBox,
    menu: &gtk::PopoverMenu,
) {
    select_row(list, 0);
    open_menu_on_row(list, 2);
    assert_eq!(
        list.selected_row().map(|row| row.index()),
        Some(2),
        "opening the menu selected row 3"
    );
    let rename = label_of("win.rename-chapter");
    let mut widgets = Vec::new();
    descendants::<gtk::Widget>(menu.upcast_ref(), &mut widgets);
    let item = widgets
        .iter()
        .find(|widget| {
            widget.type_().name() == "GtkModelButton"
                && widget.is_visible()
                && widget.property::<Option<String>>("text").as_deref() == Some(rename.as_str())
        })
        .expect("the menu has a Rename item");
    assert!(item.activate(), "the Rename item activated");
    wait_until("the rename popover", || {
        rename_popover_of(editor).is_some_and(|(popover, _)| popover.is_visible())
    });
    // A popup is configured by the display server a few frames after it opens, and a
    // resize inside that window closes it under a bare Xvfb: the error label of the
    // refused-title step resizes the popover, so the step waits like a user would.
    run_loop_for(POPUP_SETTLE);
}

/// With the page scrolled past the head of the caret's chapter, F2 still asks for
/// the title: GTK closes at once a popover that points outside its parent, and
/// the title would be typed into the text.
fn rename_stays_open_with_the_head_out_of_sight(
    window: &adw::ApplicationWindow,
    editor: &crate::ui::book_editor::BookEditor,
    list: &gtk::ListBox,
) {
    select_row(list, 0);
    run_loop_for(POPUP_SETTLE);
    let scroll = editor.view().vadjustment().expect("the page scrolls");
    scroll.set_value(scroll.upper() - scroll.page_size());
    run_loop_for(POPUP_SETTLE);
    window
        .lookup_action("rename-chapter")
        .expect("the window renames chapters")
        .activate(None);
    run_loop_for(POPUP_SETTLE);
    let (popover, _) = rename_popover(editor);
    assert!(popover.is_visible(), "the rename popover stays open");
    popover.popdown();
    settle_closed(&popover, editor);
}

/// Clicks the chapter head that shows `title` and waits for the rename popover.
fn click_head(editor: &crate::ui::book_editor::BookEditor, title: &str) {
    let mut labels = Vec::new();
    descendants::<gtk::Label>(editor.view().upcast_ref(), &mut labels);
    let head = labels
        .into_iter()
        .find(|label| {
            label.accessible_role() == gtk::AccessibleRole::Heading && label.text().contains(title)
        })
        .expect("the page has a head with the title");
    let controllers = head.observe_controllers();
    let click = (0..controllers.n_items())
        .filter_map(|position| controllers.item(position))
        .find_map(|object| object.downcast::<gtk::GestureClick>().ok())
        .expect("the head has a click gesture");
    let (x, y) = (
        f64::from(head.width()) / 2.0,
        f64::from(head.height()) / 2.0,
    );
    click.emit_by_name::<()>("released", &[&1_i32, &x, &y]);
    wait_until("the rename popover", || {
        rename_popover_of(editor).is_some_and(|(popover, _)| popover.is_visible())
    });
    run_loop_for(POPUP_SETTLE);
}

/// The rename popover of the editor and its entry.
fn rename_popover(editor: &crate::ui::book_editor::BookEditor) -> (gtk::Popover, gtk::Entry) {
    rename_popover_of(editor).expect("the editor has a rename popover")
}

/// The rename popover over the page and the entry inside it.
fn rename_popover_of(
    editor: &crate::ui::book_editor::BookEditor,
) -> Option<(gtk::Popover, gtk::Entry)> {
    let mut popovers = Vec::new();
    descendants::<gtk::Popover>(editor.page().area.upcast_ref(), &mut popovers);
    // The popover of the placeholders is there too: only this one has an entry.
    popovers.into_iter().find_map(|popover| {
        let mut entries = Vec::new();
        descendants::<gtk::Entry>(popover.upcast_ref(), &mut entries);
        Some((popover, entries.pop()?))
    })
}

/// The text of the error label shown in `popover`.
fn visible_error(popover: &gtk::Popover) -> String {
    let mut labels = Vec::new();
    descendants::<gtk::Label>(popover.upcast_ref(), &mut labels);
    let shown = labels
        .iter()
        .find(|label| label.has_css_class("error") && !label.label().is_empty())
        .expect("the popover shows an error label");
    shown.label().to_string()
}

/// Selects row `index` and activates it, as a click does.
fn select_row(list: &gtk::ListBox, index: i32) {
    let row = list.row_at_index(index).expect("the row exists");
    list.select_row(Some(&row));
    list.emit_by_name::<()>("row-activated", &[&row]);
    wait_until("the pane to follow the caret", || {
        list.selected_row().map(|row| row.index()) == Some(index)
    });
}

/// Opens the row menu on row `index` with the secondary click of the list.
fn open_menu_on_row(list: &gtk::ListBox, index: i32) {
    let bounds = list
        .row_at_index(index)
        .expect("the row exists")
        .compute_bounds(list)
        .expect("the row is laid out");
    let (x, y) = (
        f64::from(bounds.x() + bounds.width() / 2.0),
        f64::from(bounds.y() + bounds.height() / 2.0),
    );
    let controllers = list.observe_controllers();
    let click = (0..controllers.n_items())
        .filter_map(|position| controllers.item(position))
        .filter_map(|object| object.downcast::<gtk::GestureClick>().ok())
        .find(|click| click.button() == gdk::BUTTON_SECONDARY)
        .expect("the list has a secondary click gesture");
    click.emit_by_name::<()>("pressed", &[&1_i32, &x, &y]);
    run_loop_for(Duration::from_millis(150));
}

/// The labels of the visible items of `menu`, in order.
fn visible_items(menu: &gtk::PopoverMenu) -> Vec<String> {
    let mut widgets = Vec::new();
    descendants::<gtk::Widget>(menu.upcast_ref(), &mut widgets);
    widgets
        .iter()
        .filter(|widget| widget.type_().name() == "GtkModelButton" && widget.is_visible())
        .filter_map(|widget| widget.property::<Option<String>>("text"))
        .collect()
}

/// How many separators of `menu` are visible.
fn visible_separators(menu: &gtk::PopoverMenu) -> usize {
    let mut separators = Vec::new();
    descendants::<gtk::Separator>(menu.upcast_ref(), &mut separators);
    separators
        .iter()
        .filter(|separator| separator.is_visible())
        .count()
}

/// Opens the BOOK pane when it is closed and waits for its rows to be laid out.
fn open_book_pane(window: &adw::ApplicationWindow, list: &gtk::ListBox) {
    if list.row_at_index(0).is_none_or(|row| row.height() == 0) {
        window
            .lookup_action("toggle-book-pane")
            .expect("the window toggles the BOOK pane")
            .activate(None);
    }
    wait_until("the BOOK rows to be laid out", || {
        list.row_at_index(0).is_some_and(|row| row.height() > 0)
    });
}

/// Every descendant of `root` that is a `T`, depth first.
fn descendants<T: IsA<gtk::Widget>>(root: &gtk::Widget, found: &mut Vec<T>) {
    let mut child = root.first_child();
    while let Some(widget) = child {
        if let Some(typed) = widget.downcast_ref::<T>() {
            found.push(typed.clone());
        }
        descendants(&widget, found);
        child = widget.next_sibling();
    }
}

/// The first descendant of `root` that is a `T`.
fn first_of<T: IsA<gtk::Widget>>(root: &gtk::Widget) -> T {
    let mut found = Vec::new();
    descendants::<T>(root, &mut found);
    found
        .into_iter()
        .next()
        .unwrap_or_else(|| panic!("no {} below the widget", T::static_type().name()))
}

/// Runs the main loop until `done`.
fn wait_until(what: &str, mut done: impl FnMut() -> bool) {
    let context = glib::MainContext::default();
    let started = Instant::now();
    while !done() {
        assert!(started.elapsed() < WAIT, "timed out waiting for {what}");
        context.iteration(false);
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// Runs the main loop for `period` of real time.
fn run_loop_for(period: Duration) {
    let context = glib::MainContext::default();
    let started = Instant::now();
    while started.elapsed() < period {
        context.iteration(false);
        std::thread::sleep(Duration::from_millis(2));
    }
}
