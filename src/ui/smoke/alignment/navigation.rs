//! Alignment smoke scenario: what the chrome shows while the author moves
//! through the book (UX-17, FR-54, mockups 01, 02 and 09).
//!
//! A three-chapter book opens at 1440 x 900 with both panes open, neither wider
//! than `pane.width`, and Back to Library comes before the BOOK toggle. Moving the
//! caret without editing takes BOOK, MARGIN and the corner status to the
//! caret's chapter; the Go to popover opens on the window, under the header
//! centre; the pane footers dim with their panes. Every check is an
//! assertion and nothing is printed.

use std::path::Path;
use std::time::{Duration, Instant};

use adw::prelude::*;
use gtk::{gdk, gio, glib};
use stesura_core::storage::Library;

use crate::ui::smoke::scenario_window;

/// How long a check waits for the main loop to reach a state.
const WAIT: Duration = Duration::from_secs(10);
/// `pane.width` of bible 5, in px at the default text scale.
const PANE_WIDTH: i32 = 260;
const PANE_MIN_WIDTH: i32 = 200;
/// How far from the header centre the middle of the Go to popover may sit, in px.
const CENTRE_TOLERANCE: i32 = 8;

/// Runs the scenario.
pub(super) fn run() {
    let app = adw::Application::builder()
        .application_id("io.github.paolo_santucci.Stesura.SmokeNavigation")
        .flags(gio::ApplicationFlags::NON_UNIQUE)
        .build();
    app.register(None::<&gio::Cancellable>)
        .expect("the navigation smoke application registers");
    let root = tempfile::tempdir().expect("a temporary library");
    let (library, book) = seeded_library(root.path());
    let (window, state) = scenario_window(&app, library);
    window.set_default_size(1440, 900);
    window.present();
    state.open_book(book);
    let editor = state.current.borrow().clone().expect("the book opened");
    let page = editor.page();
    let list = first_of::<gtk::ListBox>(page.book_pane.widget());

    // Bible 6.1: Back to Library is the first button of the header.
    let start = page.project.header_start();
    let back = first_of::<gtk::Button>(start.upcast_ref());
    assert!(
        !back.is::<gtk::ToggleButton>(),
        "the BOOK toggle comes first"
    );
    // Bible 5: both panes take their default width, so the sheet is centred.
    wait_until("the first layout", || page.view.width() > 0);
    activate(&window, "toggle-margin-pane");
    // On a screen narrower than the window a pane may take less, never more.
    for pane in [page.book_pane.widget(), page.margin_pane.widget()] {
        wait_until("a pane at its default width", || {
            (PANE_MIN_WIDTH..=PANE_WIDTH).contains(&pane.width())
        });
    }

    // UX-17: the caret moves by a navigation command, then by a plain caret
    // move, and the text never changes.
    for expected in [1, 2] {
        activate(&window, "next-chapter");
        wait_until("BOOK follows the caret", || {
            list.selected_row().map(|row| row.index()) == Some(expected)
        });
        // Mockup 01: the jump shows the sheet from its top, heading included.
        wait_until("the top of the sheet after a jump", || {
            let index = usize::try_from(expected).expect("a chapter index");
            let sheet = page.view.sheet_rect_of(index).expect("the sheet");
            let desk = sheet.top - f64::from(page.view.visible_rect().y());
            desk >= f64::from(page.view.theme().desk_top) - 1.0
        });
    }
    let status = page.project.left_status().label();
    assert!(
        status.contains("3 \u{b7} "),
        "the corner status names chapter 3: {status}"
    );
    let buffer = editor.view().buffer();
    buffer.place_cursor(&buffer.start_iter());
    wait_until("BOOK follows a plain caret move", || {
        list.selected_row().map(|row| row.index()) == Some(0)
    });

    // Bible 6.2: while a pane is open the corner status sits in its footer, and
    // it dims with the rest of the chrome.
    let shell = state.shell.borrow();
    let dimmed = shell
        .as_ref()
        .expect("the book has a shell")
        .navigation()
        .chrome_widgets();
    drop(shell);
    for footer in page.project.pane_footers() {
        assert!(footer.is_visible(), "both panes are open");
        assert!(
            dimmed.contains(footer.upcast_ref()),
            "a pane footer stays bright while the author types"
        );
    }

    go_to_opens_under_the_header_centre(&window, page.project.widget().upcast_ref());

    drop(editor);
    crate::ui::smoke::return_to_library(&state);
    window.close();
}

/// FR-54 and mockup 09: the popover is on the window, its top at the header's
/// lower edge and its middle at the window's. A popover placed outside the
/// screen leaves the keys the author types to the page behind it.
fn go_to_opens_under_the_header_centre(window: &adw::ApplicationWindow, project: &gtk::Widget) {
    activate(window, "go-to");
    let header = first_of::<adw::HeaderBar>(project);
    let entry = first_of::<gtk::SearchEntry>(header.upcast_ref());
    let popover = entry
        .ancestor(gtk::Popover::static_type())
        .and_downcast::<gtk::Popover>()
        .expect("the Go to entry sits in a popover");
    wait_until("the Go to popover on screen", || popover.is_mapped());
    let popup = popover
        .surface()
        .and_downcast::<gdk::Popup>()
        .expect("a mapped popover has a popup surface");
    wait_until("the size of the Go to popover", || popup.width() > 1);
    let centre = popup.position_x() + popup.width() / 2;
    assert!(
        (centre - window.width() / 2).abs() <= CENTRE_TOLERANCE,
        "the popover is centred at {centre} in a window {} wide",
        window.width()
    );
    assert!(
        popup.position_y() <= 2 * header.height(),
        "the popover starts at {}, under a header {} high",
        popup.position_y(),
        header.height()
    );
    popover.popdown();
    wait_until("the Go to popover to close", || !popover.is_mapped());
}

/// A library at `root` with one book of three titled chapters.
fn seeded_library(root: &Path) -> (Library, uuid::Uuid) {
    let library = Library::open(root).expect("a library");
    let mut opened = library.create("Il ponte", "it-IT").expect("a book");
    // The last chapter is long, so a jump to the second one has room to scroll.
    for (title, text) in [
        ("Secondo", "due due".to_owned()),
        ("Terzo", "tre tre\n\n".repeat(80)),
    ] {
        library
            .append_chapter(&mut opened, Some(title), text.trim_end())
            .expect("a chapter");
    }
    let book = opened.manifest.book.id;
    (library, book)
}

/// Activates the window action `name`, as its key does.
fn activate(window: &adw::ApplicationWindow, name: &str) {
    gio::prelude::ActionGroupExt::activate_action(window, name, None);
}

/// The first descendant of `root` of type `T`, depth first.
fn first_of<T: IsA<gtk::Widget>>(root: &gtk::Widget) -> T {
    let mut waiting = vec![root.clone()];
    // Depth-first walk of the widget tree, looking for the first `T`.
    while let Some(widget) = waiting.pop() {
        if let Some(found) = widget.downcast_ref::<T>() {
            return found.clone();
        }
        let mut child = widget.last_child();
        while let Some(next) = child {
            child = next.prev_sibling();
            waiting.push(next);
        }
    }
    panic!(
        "no {} below {}",
        T::static_type().name(),
        root.type_().name()
    );
}

/// Runs the main loop until `condition` holds.
fn wait_until(what: &str, condition: impl Fn() -> bool) {
    let started = Instant::now();
    while !condition() {
        assert!(started.elapsed() < WAIT, "timed out waiting for {what}");
        glib::MainContext::default().iteration(false);
        std::thread::sleep(Duration::from_millis(1));
    }
}
