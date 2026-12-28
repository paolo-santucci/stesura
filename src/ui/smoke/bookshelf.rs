//! The bookshelf on a synthetic library: every command writes to the disk and shows
//! what is there (LIB-02 to LIB-04, COV-01, BEN-01).

use std::fs;
use std::rc::Rc;
use std::time::{Duration, Instant};

use adw::prelude::*;
use gettextrs::pgettext;
use gtk::glib;
use stesura_core::storage::{BookCovers, Library};
use stesura_core::window_layout::Zoom;
use uuid::Uuid;

use super::launch::find_named;
use super::scenario_window;
use crate::ui::book_watch;
use crate::ui::bookshelf::shelf_export::Source;
use crate::ui::cover::CoverText;
use crate::ui::export_format::DOCUMENTS;
use crate::ui::window::Workspace;

const WAIT: Duration = Duration::from_secs(10);

fn wait_until(what: &str, condition: impl Fn() -> bool) {
    let context = glib::MainContext::default();
    let started = Instant::now();
    while !condition() {
        assert!(started.elapsed() < WAIT, "timed out waiting for {what}");
        context.iteration(false);
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// The titles on the shelf, in order.
pub(super) fn titles(state: &Workspace) -> Vec<String> {
    let title = |tile: gtk::Widget| tile.tooltip_text().unwrap_or_default().into();
    state.shelf.rows().into_iter().map(title).collect()
}

/// Runs the command `action` of the book called `title`, as its menu and key do.
pub(super) fn run_on(state: &Workspace, title: &str, action: &str) {
    let mut tiles = state.shelf.rows().into_iter();
    let tile = tiles.find(|tile| tile.tooltip_text().as_deref() == Some(title));
    let tile = tile.unwrap_or_else(|| panic!("{title} is on the shelf"));
    tile.activate_action(action, None)
        .unwrap_or_else(|_| panic!("{action} runs"));
}

/// Types `text` in the open name popover and presses Enter.
pub(super) fn type_name(state: &Workspace, text: &str) {
    let window = state.window.upgrade().expect("the window is open");
    wait_until("the name popover", || {
        let focus = gtk::prelude::GtkWindowExt::focus(&window);
        focus.is_some_and(|focus| focus.ancestor(gtk::Popover::static_type()).is_some())
    });
    let focus = gtk::prelude::GtkWindowExt::focus(&window).expect("the entry has the focus");
    let entry = focus.ancestor(gtk::Entry::static_type());
    let entry = entry.and_downcast::<gtk::Entry>().expect("an entry");
    entry.set_text(text);
    entry.emit_activate();
}

pub(super) fn run(app: &adw::Application) -> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::tempdir()?;
    let library = Library::open(root.path())?;
    library.change_shelves(&[], |shelves| shelves.set_author(Some("E. Marini")))?;
    let (window, state) = scenario_window(app, library.clone());

    // One click, no question asked, and the book has a page (BEN-01).
    let new_book = find_named(window.upcast_ref(), "new-book").and_downcast::<gtk::Button>();
    new_book.expect("the empty cover").emit_clicked();
    let editor = state
        .current
        .borrow()
        .clone()
        .expect("the new book is open");
    let first = editor.id;
    drop(editor);
    let untitled = pgettext("book", "Untitled");
    super::return_to_library(&state);
    assert_eq!(titles(&state), [untitled.as_str()]);
    let signed = library.load(first)?.manifest.book.author;
    assert_eq!(signed.as_deref(), Some("E. Marini"));

    run_on(&state, &untitled, "book.rename");
    type_name(&state, "Il faro");
    assert_eq!(library.load(first)?.manifest.book.title, "Il faro");
    assert_eq!(titles(&state), ["Il faro"]);

    // A new cover is another seed on disk; the words are as they were.
    run_on(&state, "Il faro", "book.new-cover");
    assert!(library.load(first)?.manifest.book.cover_seed.is_some());

    reads_again(&state, &library, first);
    moves_books(&state, &library, first)?;
    searches(&state);
    zooms(&state);
    exports(&state, first);
    deletes(&state, &library, first);

    // A new book comes first, in front of the others.
    let others = titles(&state);
    state.create_book();
    super::return_to_library(&state);
    let shown = titles(&state);
    assert_eq!(shown[0], untitled);
    assert_eq!(shown[1..], others);
    window.close();
    println!("Bookshelf: new, rename, cover, shelves, order, search, zoom, delete and undo");
    Ok(())
}

/// A book changed by another program while it is open shows the new text.
fn reads_again(state: &Rc<Workspace>, library: &Library, id: Uuid) {
    let text = || {
        let editor = state.current.borrow().clone()?;
        let buffer = editor.view().buffer();
        Some(
            buffer
                .text(&buffer.start_iter(), &buffer.end_iter(), true)
                .to_string(),
        )
    };
    state.open_book(id);
    book_watch::look(state, &Rc::default());
    let chapter = library.load(id).expect("the book").manifest.chapters[0]
        .file
        .clone();
    fs::write(library.book_folder(id).join(chapter), "Da fuori.").expect("a change");
    wait_until("the text of the other program", || {
        book_watch::look(state, &Rc::default());
        text().as_deref() == Some("Da fuori.")
    });
    super::return_to_library(state);
}

/// Order and shelves are in `shelves.toml`, and are the same after a new start.
fn moves_books(
    state: &Rc<Workspace>,
    library: &Library,
    first: Uuid,
) -> Result<(), Box<dyn std::error::Error>> {
    let second = library.create("Vie del sale", "it-IT")?.manifest.book.id;
    state.refresh_library();
    run_on(state, "Vie del sale", "book.earlier");
    assert_eq!(titles(state), ["Vie del sale", "Il faro"]);
    run_on(state, "Vie del sale", "book.later");
    assert_eq!(titles(state), ["Il faro", "Vie del sale"]);
    run_on(state, "Vie del sale", "book.later");
    assert_eq!(titles(state), ["Il faro", "Vie del sale"], "the end holds");

    let page = state.shelf.page();
    page.activate_action("library.new-shelf", None)?;
    type_name(state, "Finiti");
    run_on(state, "Il faro", "book.shelf-below");
    let shelves = library.shelves()?.arranged(&[first, second]);
    assert_eq!(shelves.len(), 2);
    assert_eq!(shelves[0].books, [second]);
    assert_eq!(shelves[1].books, [first]);
    assert_eq!(shelves[1].name.as_deref(), Some("Finiti"));
    assert_eq!(titles(state), ["Vie del sale", "Il faro"]);
    Ok(())
}

/// A book is exported without being opened.
fn exports(state: &Rc<Workspace>, id: Uuid) {
    let folder = tempfile::tempdir().expect("a folder");
    let path = folder.path().join("libro.epub");
    let manifest = state.library.load(id).expect("the book").manifest;
    let cover = CoverText::of_book(&manifest, &BookCovers::default());
    state.write_from_shelf(Source::Book(id), cover, DOCUMENTS[0], path.clone());
    assert!(state.is_exporting_from_shelf());
    wait_until("the file", || !state.is_exporting_from_shelf());
    assert!(fs::read(path).expect("the file").starts_with(b"PK"));
    assert!(state.current.borrow().is_none());
}

/// The covers grow and shrink by steps, and this computer remembers the size.
fn zooms(state: &Rc<Workspace>) {
    let page = state.shelf.page();
    let run = |name: &str| {
        let found = page.activate_action(&format!("library.{name}"), None);
        found.expect("a zoom command");
    };
    let widths = || -> Vec<i32> {
        let new_book = find_named(page.upcast_ref(), "new-book").expect("New Book");
        let tiles = state.shelf.rows().into_iter().chain([new_book]);
        tiles.map(|tile| tile.width()).collect()
    };
    wait_until("the covers are laid out", || {
        widths().iter().all(|it| *it > 0)
    });
    let usual = widths();
    run("zoom-in");
    wait_until("larger covers", || {
        widths().iter().zip(&usual).all(|(now, was)| now > was)
    });
    let kept = state.device.window_layout().expect("the settings").zooms;
    assert_eq!(kept.get("library"), Some(&Zoom::new(1.25)));
    state.refresh_library();
    wait_until("the size stays when the shelf is read again", || {
        widths().iter().zip(&usual).all(|(now, was)| now > was)
    });
    run("zoom-reset");
    run("zoom-out");
    wait_until("smaller covers", || {
        widths().iter().zip(&usual).all(|(now, was)| now < was)
    });
    run("zoom-reset");
    wait_until("the usual covers", || widths() == usual);
}

/// The search looks at the title and the author, and hides nothing when it ends.
fn searches(state: &Rc<Workspace>) {
    let page = state.shelf.page();
    let visible = || -> Vec<String> {
        let tiles = state.shelf.rows().into_iter();
        let shown = tiles.filter(|tile| tile.is_visible());
        shown
            .filter_map(|tile| Some(tile.tooltip_text()?.into()))
            .collect()
    };
    page.activate_action("library.search", None)
        .expect("search");
    let entry = find_named(page.upcast_ref(), "library-search");
    let entry = entry.and_downcast::<gtk::SearchEntry>().expect("a field");
    entry.set_text("SALE");
    wait_until("the title is found", || visible() == ["Vie del sale"]);
    entry.set_text("marini");
    wait_until("the author is found", || visible() == ["Il faro"]);
    entry.set_text("nessuno");
    wait_until("nothing is found", || visible().is_empty());
    entry.set_text("");
    wait_until("the search ends", || visible().len() == 2);
    entry.emit_stop_search();
}

/// A deleted book is on disk until its toast ends, and Undo needs nothing else.
fn deletes(state: &Rc<Workspace>, library: &Library, first: Uuid) {
    let folder = library.book_folder(first);
    run_on(state, "Il faro", "book.delete");
    assert_eq!(titles(state), ["Vie del sale"]);
    assert!(folder.exists(), "the book is still on disk");
    state.keep_book(first);
    assert_eq!(titles(state), ["Vie del sale", "Il faro"]);

    run_on(state, "Il faro", "book.delete");
    state.finish_deletions();
    // The folder of a test usually has no trash: then the book stays, whole.
    if folder.exists() {
        assert_eq!(titles(state), ["Vie del sale", "Il faro"]);
        library.load(first).expect("the book is whole");
    } else {
        assert_eq!(titles(state), ["Vie del sale"]);
    }
}
