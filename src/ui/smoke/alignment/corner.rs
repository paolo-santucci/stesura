//! Alignment smoke scenario: the short form of the right corner status
//! (FR-28 to FR-31, EC-11, EC-18, EC-19, bible 6.2).
//!
//! A book opens in a 1440 x 900 window with BOOK open and MARGIN closed. The
//! scenario checks the boundary of the form by telling the page a desk
//! margin, and the whole path (sheet geometry, layout listener, label) by
//! changing the zoom. It also checks that the pane footer and the compact
//! subtitle keep the full text, that a save error shows the failed state in
//! the short form with its banner and exactly one announcement, and that a
//! second view does not take the subtitle. Nothing is printed.

use std::os::unix::fs::PermissionsExt;
use std::rc::Rc;
use std::time::{Duration, Instant};

use adw::prelude::*;
use gtk::{gio, glib};
use stesura_core::storage::Library;

use crate::ui::book_editor::BookEditor;
use crate::ui::corner_status::SaveState;
use crate::ui::hosts::view_host::ViewItem;
use crate::ui::hosts::{HostItem, Owner};
use crate::ui::project_window::ProjectPage;
use crate::ui::smoke::scenario_window;

/// How long a check waits for the main loop to reach a state.
const WAIT: Duration = Duration::from_secs(10);

/// The zoom at which the sheet is narrow enough for any window size to leave
/// the full right label room: the full label of a save error is wider than
/// that of the saved state, and a window clamped by a small screen leaves
/// about 116 px of desk at 100 %.
const WIDE_DESK_ZOOM: f64 = 0.5;

/// Runs the scenario.
pub(super) fn run() {
    let app = adw::Application::builder()
        .application_id("io.github.paolo_santucci.Stesura.SmokeCornerStatus")
        .flags(gio::ApplicationFlags::NON_UNIQUE)
        .build();
    app.register(None::<&gio::Cancellable>)
        .expect("the corner status smoke application registers");
    let root = tempfile::tempdir().expect("a temporary library");
    let (library, book) = seeded_library(root.path(), "Il ponte");
    let (window, state) = scenario_window(&app, library);
    window.set_default_size(1440, 900);
    state.open_book(book);
    let editor = state.current.borrow().clone().expect("the book opened");
    let page = editor.page().project.clone();

    let saved = SaveState::Saved.label();
    wait_until("the wide layout with the desk label", || {
        !page.observed().status_in_subtitle && page.visible_status() == Some(page.corner_status())
    });
    wait_until("the saved state on the desk", || {
        page.corner_status().label().ends_with(&saved)
    });
    // The window is clamped by a small screen (CI's Italian run), so the desk at 100 %
    // can already be too narrow for the full label: take the zoom where it always fits.
    editor.view().set_zoom(WIDE_DESK_ZOOM);
    wait_until("the full form at 50 %", || shown(&page) != saved);
    run_loop_for(Duration::from_millis(200));
    let full_text = shown(&page);
    assert_ne!(full_text, saved, "the wide desk shows the full label");

    boundary(&page, &saved, &full_text);
    zoom_follows_the_form(&editor, &page, &saved, &full_text);
    pane_footer_keeps_the_full_text(&page, &saved, &full_text);
    save_error_in_the_short_form(&editor, &page, &root, book);

    drop(editor);
    crate::ui::smoke::return_to_library(&state);
    window.close();
    compact_keeps_the_full_subtitle(&app);
}

/// A library at `root` with one book of one chapter.
fn seeded_library(root: &std::path::Path, title: &str) -> (Library, uuid::Uuid) {
    let library = Library::open(root).expect("a library");
    let mut opened = library.create(title, "it-IT").expect("a book");
    let chapter = opened.manifest.chapters[0].id;
    library
        .save_chapter(&mut opened, chapter, "Elisa arrivò.")
        .expect("the chapter text");
    let book = opened.manifest.book.id;
    (library, book)
}

/// EC-18: the form changes exactly at the label plus two desk margins, the
/// comparison is strict, and the page applies it at once.
fn boundary(page: &ProjectPage, saved: &str, full_text: &str) {
    let full_px = page.full_status_px();
    assert!(full_px > 0, "the full label was measured");
    page.set_desk_margin(full_px + 24);
    assert_eq!(shown(page), full_text, "equality keeps the full form");
    page.set_desk_margin(full_px + 23);
    assert_eq!(shown(page), saved, "one pixel less gives the short form");
    page.set_desk_margin(full_px + 24);
    assert_eq!(shown(page), full_text, "the full form returns");
}

/// EC-19 and FR-29: the sheet geometry and the layout listener decide the
/// form, the zoom re-evaluates it, and the left label never moves.
fn zoom_follows_the_form(editor: &BookEditor, page: &ProjectPage, saved: &str, full_text: &str) {
    let left_x = left_x(page);
    editor.view().set_zoom(2.0);
    wait_until("the short form at 200 %", || shown(page) == saved);
    assert_eq!(left_x_after_layout(page), left_x, "the left label stays");
    editor.view().set_zoom(WIDE_DESK_ZOOM);
    wait_until("the full form at 50 %", || shown(page) == full_text);
    assert_eq!(left_x_after_layout(page), left_x, "the left label stays");
}

/// FR-28: the footer twin in the open MARGIN pane has the full text even
/// while the desk label is short.
fn pane_footer_keeps_the_full_text(page: &ProjectPage, saved: &str, full_text: &str) {
    page.set_desk_margin(0);
    assert_eq!(shown(page), saved);
    page.toggle_margin();
    let footer = page.visible_status().expect("a status label is on screen");
    assert_ne!(footer, page.corner_status(), "the label moved to the pane");
    assert_eq!(footer.label(), full_text);
    page.toggle_margin();
    assert_eq!(page.visible_status(), Some(page.corner_status()));
    run_loop_for(Duration::from_millis(200));
}

/// EC-11 and FR-31: a save error while the form is short.
fn save_error_in_the_short_form(
    editor: &Rc<BookEditor>,
    page: &ProjectPage,
    root: &tempfile::TempDir,
    book: uuid::Uuid,
) {
    let not_saved = SaveState::NotSaved.label();
    editor.view().set_zoom(2.0);
    wait_until("the short form at 200 %", || {
        shown(page) == SaveState::Saved.label()
    });
    let announced = page.announcements();

    let book_dir = root.path().join("books").join(book.to_string());
    let buffer = editor.view().buffer();
    buffer.begin_user_action();
    let mut at = buffer.end_iter();
    buffer.insert(&mut at, " Altro testo.");
    buffer.end_user_action();
    drain_idle();
    std::fs::set_permissions(&book_dir, std::fs::Permissions::from_mode(0o555))
        .expect("the book directory is made read only");
    assert!(
        std::fs::File::create(book_dir.join("probe")).is_err(),
        "the write fault needs a user that is not root"
    );
    editor.pump().request_flush();
    wait_until("the save banner", || banner_revealed(editor));
    wait_until("the failed state on the desk", || shown(page) == not_saved);
    assert_eq!(page.announcements(), announced + 1, "one announcement");

    // A change of form announces nothing, and the error stays one.
    editor.view().set_zoom(WIDE_DESK_ZOOM);
    wait_until("the full form at 50 %", || {
        shown(page) != not_saved && shown(page).ends_with(&not_saved)
    });
    editor.view().set_zoom(2.0);
    wait_until("the short form again", || shown(page) == not_saved);
    run_loop_for(Duration::from_millis(300));
    assert_eq!(page.announcements(), announced + 1, "none on a form change");
    assert!(banner_revealed(editor), "the banner stays");

    std::fs::set_permissions(&book_dir, std::fs::Permissions::from_mode(0o755))
        .expect("the book directory is writable again");
    editor
        .page()
        .banner
        .widget()
        .activate_action("banner.try-again", None)
        .expect("the banner action exists");
    wait_until("the banner to go", || !banner_revealed(editor));
    editor.view().set_zoom(WIDE_DESK_ZOOM);
    let saved = SaveState::Saved.label();
    wait_until("the saved state in full", || {
        shown(page) != saved && shown(page).ends_with(&saved)
    });
}

/// FR-30, EC-17: with a second view the compact layout keeps the corner
/// status in the header subtitle, in the full form.
///
/// The window is built at 400 x 860 sp from the start: a mapped window does
/// not shrink under a bare X server, so a resize would not be observed.
fn compact_keeps_the_full_subtitle(app: &adw::Application) {
    let root = tempfile::tempdir().expect("a temporary library");
    let (library, book) = seeded_library(root.path(), "La diga");
    let (window, state) = scenario_window(app, library);
    window.set_default_size(400, 860);
    state.open_book(book);
    let editor = state.current.borrow().clone().expect("the book opened");
    let page = editor.page().project.clone();
    editor
        .page()
        .hosts
        .register(
            "view",
            HostItem::View(ViewItem {
                id: "corner-test-view",
                owner: Owner::Feature("test-corner"),
                order: 50,
                title: || "Test view".to_owned(),
                icon: "view-list-symbolic",
                widget: gtk::Label::new(None).upcast(),
                focus: None,
                follows_caret: false,
            }),
        )
        .expect("the second view registers");
    wait_until("the compact layout", || page.observed().status_in_subtitle);
    run_loop_for(Duration::from_millis(200));
    let text = page.status_text();
    assert_ne!(
        text.right, text.right_short,
        "the short form is not the full one"
    );
    assert_eq!(
        page.status_subtitle(),
        text.subtitle(),
        "the subtitle keeps the full text of both corners"
    );
    drop(editor);
    crate::ui::smoke::return_to_library(&state);
    window.close();
}

/// What the right desk label says now.
fn shown(page: &ProjectPage) -> String {
    page.corner_status().label().to_string()
}

/// The x of the left desk label in its parent.
fn left_x(page: &ProjectPage) -> f32 {
    let label = page.left_status();
    let parent = label.parent().expect("the label is on the desk overlay");
    label
        .compute_bounds(&parent)
        .expect("the label is laid out")
        .x()
}

/// [`left_x`] after the layout of the last change has run.
fn left_x_after_layout(page: &ProjectPage) -> f32 {
    run_loop_for(Duration::from_millis(100));
    left_x(page)
}

/// Whether the save banner of the editor is revealed.
fn banner_revealed(editor: &BookEditor) -> bool {
    editor
        .page()
        .banner
        .widget()
        .first_child()
        .and_downcast::<adw::Banner>()
        .expect("the banner is the first child")
        .is_revealed()
}

/// Runs the main loop until `done` holds.
///
/// # Panics
/// When the condition does not hold after [`WAIT`].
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

/// Runs every pending idle callback.
fn drain_idle() {
    let context = glib::MainContext::default();
    while context.iteration(false) {}
}
