//! Smoke scenarios of `win.preferences` in the window: the action exists only
//! where the build offers a Features page (FR-18), a second activation opens no
//! second dialog, closing the dialog returns the focus and leaves the caret
//! (HD-14, bible 6.1), closing the window closes the dialog and runs the close
//! guard, and a damaged `library.toml` leaves the window usable and the file
//! untouched (FR-23, NFR-06).
//!
//! A failed check panics, so `--smoke` fails; nothing is printed. What the
//! scenarios cannot see is the text the window prints to stderr for a damaged
//! file: `damaged_library` checks the error the state returns, not the stream.

use std::fs;
use std::rc::Rc;
use std::time::{Duration, Instant};

use adw::prelude::*;
use gettextrs::gettext;
use gtk::{gio, glib};
use stesura_core::storage::Library;

#[cfg(not(any(feature = "cards", feature = "fixture")))]
use crate::ui::smoke::launch;
use crate::ui::window::{build_window, Workspace};

/// A `library.toml` the core cannot parse.
const DAMAGED: &str = "schema_version = 1\n\n[features\nfixture = tru";
/// The prose of the book the focus scenarios open.
const PROSE: &str = "Elisa arrivò sul ponte.";
/// How long a step waits for the interface to answer.
#[cfg(any(feature = "cards", feature = "fixture"))]
const WAIT: Duration = Duration::from_secs(10);

/// A window over a temporary library, and what is needed to look into it.
struct Rig {
    root: tempfile::TempDir,
    window: adw::ApplicationWindow,
    state: Rc<Workspace>,
}

/// Runs the main loop for `duration`: dialogs and focus need frames.
fn run_loop_for(duration: Duration) {
    let context = glib::MainContext::default();
    let started = Instant::now();
    while started.elapsed() < duration {
        context.iteration(false);
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// Runs the main loop until `done` holds.
///
/// # Panics
/// When `done` still fails after [`WAIT`].
#[cfg(any(feature = "cards", feature = "fixture"))]
fn wait_until(what: &str, done: impl Fn() -> bool) {
    let context = glib::MainContext::default();
    let started = Instant::now();
    while !done() {
        assert!(started.elapsed() < WAIT, "timed out waiting for {what}");
        context.iteration(false);
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// A window over a library whose `library.toml` holds `file` when it is given.
fn rig(app: &adw::Application, file: Option<&str>) -> Rig {
    let root = tempfile::tempdir().expect("a temporary library");
    if let Some(text) = file {
        fs::write(root.path().join("library.toml"), text).expect("the library file");
    }
    let library = Library::open(root.path()).expect("the library opens");
    let (window, state) = build_window(app, library);
    window.set_default_size(1000, 700);
    Rig {
        root,
        window,
        state,
    }
}

/// Creates a book with `PROSE` and opens it, as a click on its shelf row does.
fn open_book(state: &Rc<Workspace>) {
    let mut opened = state.library.create("Il ponte", "it-IT").expect("a book");
    let first = opened.manifest.chapters[0].id;
    state
        .library
        .save_chapter(&mut opened, first, PROSE)
        .expect("the chapter text");
    state.refresh_library();
    state.open_book(opened.manifest.book.id);
    assert!(state.current.borrow().is_some(), "the book opened");
    run_loop_for(Duration::from_millis(150));
}

/// Every widget below `root`, depth first.
fn descendants(root: &gtk::Widget) -> Vec<gtk::Widget> {
    let mut found = Vec::new();
    let mut child = root.first_child();
    while let Some(widget) = child {
        found.push(widget.clone());
        found.extend(descendants(&widget));
        child = widget.next_sibling();
    }
    found
}

/// The texts of the labels below `root`.
fn label_texts(root: &gtk::Widget) -> Vec<String> {
    descendants(root)
        .iter()
        .filter_map(|widget| widget.downcast_ref::<gtk::Label>())
        .map(|label| label.label().to_string())
        .collect()
}

/// Activates a window action and lets the loop run.
fn act(window: &adw::ApplicationWindow, name: &str) {
    window
        .lookup_action(name)
        .unwrap_or_else(|| panic!("the window has no action {name}"))
        .activate(None);
    run_loop_for(Duration::from_millis(250));
}

/// Opens a book, shows the shortcuts dialog and returns the label texts it holds.
fn shortcuts_labels(rig: &Rig) -> Vec<String> {
    open_book(&rig.state);
    act(&rig.window, "show-shortcuts");
    let dialog = rig
        .window
        .visible_dialog()
        .expect("the shortcuts dialog opened");
    assert!(dialog.is::<adw::ShortcutsDialog>());
    let labels = label_texts(dialog.upcast_ref());
    dialog.close();
    run_loop_for(Duration::from_millis(300));
    labels
}

/// Closes the book of `rig` and its window.
fn finish(rig: Rig) {
    crate::ui::smoke::return_to_library(&rig.state);
    rig.window.close();
}

/// A build without a module has no `win.preferences`, no dialog and no row for
/// it in the shortcuts dialog, so Ctrl+comma does nothing (FR-18).
#[cfg(not(any(feature = "cards", feature = "fixture")))]
fn without_modules(app: &adw::Application) {
    // Another module offers the page.
    if crate::ui::feature_modules::HAS_MODULES {
        return;
    }
    let rig = rig(app, None);
    assert!(!rig.state.preferences.has_content());
    assert!(
        rig.window.lookup_action("preferences").is_none(),
        "no module, so no Preferences action"
    );
    assert!(!launch::contains::<adw::PreferencesDialog>(
        rig.window.upcast_ref()
    ));
    let labels = shortcuts_labels(&rig);
    assert!(
        labels.contains(&gettext("Back to the library")),
        "the walk sees the rows of the dialog: {labels:?}"
    );
    assert!(
        !labels.contains(&gettext("Preferences")),
        "no Preferences row without the action: {labels:?}"
    );
    finish(rig);
}

/// The dialog of `window` as a Preferences dialog.
#[cfg(any(feature = "cards", feature = "fixture"))]
fn preferences_dialog(window: &adw::ApplicationWindow) -> adw::PreferencesDialog {
    window
        .visible_dialog()
        .and_downcast::<adw::PreferencesDialog>()
        .expect("the Preferences dialog is the visible one")
}

/// The action opens one dialog and a second activation opens none; the dialog
/// closes (as Esc closes it) and the focus and the caret are where they were.
#[cfg(any(feature = "cards", feature = "fixture"))]
fn opens_once_and_returns_the_focus(app: &adw::Application) {
    let rig = rig(app, None);
    assert!(rig.state.preferences.has_content());
    open_book(&rig.state);
    let editor = rig.state.current.borrow().clone().expect("the book");
    let buffer = editor.view().buffer();
    buffer.place_cursor(&buffer.iter_at_offset(5));
    editor.view().grab_focus();
    run_loop_for(Duration::from_millis(100));
    let focus = GtkWindowExt::focus(&rig.window).expect("the text view has the focus");
    assert_eq!(focus, editor.view().clone().upcast::<gtk::Widget>());
    let caret = buffer.cursor_position();

    act(&rig.window, "preferences");
    let dialog = preferences_dialog(&rig.window);
    let opened = || {
        descendants(rig.window.upcast_ref())
            .iter()
            .filter(|widget| widget.is::<adw::PreferencesDialog>())
            .count()
    };
    assert_eq!(opened(), 1, "exactly one dialog is open");
    act(&rig.window, "preferences");
    assert_eq!(opened(), 1, "a second activation opens none");
    assert_eq!(
        rig.window.visible_dialog().as_ref(),
        Some(dialog.upcast_ref::<adw::Dialog>()),
        "the dialog on screen is still the first one"
    );

    // The close path of Esc: the dialog's own close, which emits `closed`.
    dialog.close();
    wait_until("the dialog to close", || {
        rig.window.visible_dialog().is_none()
    });
    wait_until("the focus to return", || {
        GtkWindowExt::focus(&rig.window).as_ref() == Some(&focus)
    });
    assert_eq!(buffer.cursor_position(), caret, "the caret did not move");
    // The widget leaves the tree when the closing animation ends, a few frames after
    // `visible_dialog` is empty: wait for it, and fail if it never goes.
    wait_until("no dialog is left", || opened() == 0);

    // A new activation opens a dialog again once the first one is gone.
    act(&rig.window, "preferences");
    assert_eq!(opened(), 1, "the dialog opens again");
    preferences_dialog(&rig.window).close();
    wait_until("the second dialog to close", || {
        rig.window.visible_dialog().is_none()
    });
    drop(editor);
    finish(rig);
}

/// The shortcuts dialog lists Preferences where the action exists.
#[cfg(any(feature = "cards", feature = "fixture"))]
fn shortcuts_list_preferences(app: &adw::Application) {
    let rig = rig(app, None);
    let labels = shortcuts_labels(&rig);
    assert!(
        labels.contains(&gettext("Preferences")),
        "a Preferences row with the action: {labels:?}"
    );
    finish(rig);
}

/// Closing the window with the dialog open: libadwaita answers the first close
/// request by closing the dialog and keeps the window, and the focus goes back
/// to where it was; the next request runs the close guard unchanged, which
/// closes the book, its text durable (EC-20). The window itself stays open
/// after that request, because the guard answers a clean book at once, inside
/// the emission of the request, where GTK ignores the `close()` it calls; the
/// scenario closes the window with one more request.
#[cfg(any(feature = "cards", feature = "fixture"))]
fn closing_the_window_closes_the_dialog(app: &adw::Application) {
    let rig = rig(app, None);
    open_book(&rig.state);
    let book = rig.state.current.borrow().as_ref().expect("the book").id;
    act(&rig.window, "preferences");
    let _ = preferences_dialog(&rig.window);

    rig.window.close();
    wait_until("the dialog to close with the window's request", || {
        rig.window.visible_dialog().is_none()
    });
    assert!(
        rig.window.is_visible(),
        "the first request only closed the dialog"
    );

    rig.window.close();
    wait_until("the close guard to close the book", || {
        rig.state.current.borrow().is_none()
    });
    let reopened = Library::open(rig.root.path()).expect("the library opens again");
    assert_eq!(
        reopened
            .load(book)
            .expect("the book loads")
            .prose()
            .expect("prose"),
        PROSE,
        "the text is durable"
    );
    rig.window.close();
}

/// A damaged `library.toml`: the window opens with every module off, the state
/// reports the read error, and the file's bytes are the same after the dialog
/// has been opened (FR-23, NFR-06).
fn damaged_library(app: &adw::Application) {
    let rig = rig(app, Some(DAMAGED));
    let path = rig.root.path().join("library.toml");
    assert!(
        rig.state.library.library_state().is_err(),
        "the file is unreadable to the core"
    );
    assert!(
        !rig.state.features.enabled("fixture"),
        "every module is off on the default state"
    );
    #[cfg(any(feature = "cards", feature = "fixture"))]
    {
        assert!(rig.window.lookup_action("preferences").is_some());
        act(&rig.window, "preferences");
        let dialog = preferences_dialog(&rig.window);
        dialog.close();
        wait_until("the dialog to close", || {
            rig.window.visible_dialog().is_none()
        });
    }
    assert_eq!(
        rig.window.lookup_action("preferences").is_some(),
        crate::ui::feature_modules::HAS_MODULES
    );
    assert_eq!(
        fs::read_to_string(&path).expect("the file"),
        DAMAGED,
        "a damaged file is never written over"
    );
    rig.window.close();
}

/// Runs the scenarios.
pub(super) fn run() {
    let app = adw::Application::builder()
        .application_id("io.github.paolosantucci.Stesura.SmokePreferencesWired")
        .flags(gio::ApplicationFlags::NON_UNIQUE)
        .build();
    app.register(None::<&gio::Cancellable>)
        .expect("the preferences wiring smoke application registers");
    #[cfg(not(any(feature = "cards", feature = "fixture")))]
    without_modules(&app);
    #[cfg(any(feature = "cards", feature = "fixture"))]
    {
        opens_once_and_returns_the_focus(&app);
        shortcuts_list_preferences(&app);
    }
    damaged_library(&app);
    #[cfg(any(feature = "cards", feature = "fixture"))]
    closing_the_window_closes_the_dialog(&app);
}
