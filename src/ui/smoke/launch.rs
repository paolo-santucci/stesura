//! The shelf of an application that was started the way the binary starts it.
//!
//! The other scenarios build the window with `build_window` and keep the
//! [`Workspace`](super::super::window::Workspace) it returns, so they cannot see
//! whether the real start-up keeps it alive. This one installs the production
//! `activate` handler, activates the application, and then uses only the
//! widgets of the window: it never holds the workspace.

use super::super::window::install_activation;
use adw::prelude::*;
use gtk::gio;
use gtk::glib;
use std::fs;
use std::time::{Duration, Instant};

/// How long a step of this scenario waits for the interface to answer.
const WAIT: Duration = Duration::from_secs(10);

/// The first widget under `root` (itself included) with the widget name `name`.
fn find_named(root: &gtk::Widget, name: &str) -> Option<gtk::Widget> {
    if root.widget_name() == name {
        return Some(root.clone());
    }
    // Depth-first over the children, looking for the widget of that name.
    let mut child = root.first_child();
    while let Some(widget) = child {
        if let Some(found) = find_named(&widget, name) {
            return Some(found);
        }
        child = widget.next_sibling();
    }
    None
}

/// The first `GtkStack` under `root`.
fn find_stack(root: &gtk::Widget) -> Option<gtk::Stack> {
    if let Some(stack) = root.downcast_ref::<gtk::Stack>() {
        return Some(stack.clone());
    }
    // Depth-first over the children, looking for the first stack.
    let mut child = root.first_child();
    while let Some(widget) = child {
        if let Some(found) = find_stack(&widget) {
            return Some(found);
        }
        child = widget.next_sibling();
    }
    None
}

/// Runs the main loop until `condition` holds.
///
/// # Panics
/// When it still does not hold after [`WAIT`].
fn wait_until(what: &str, condition: impl Fn() -> bool) {
    let context = glib::MainContext::default();
    let started = Instant::now();
    while !condition() {
        assert!(started.elapsed() < WAIT, "timed out waiting for {what}");
        context.iteration(false);
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// Activates a new application with the production handler and presses New book
/// and Back to the library through the window's own widgets.
///
/// # Errors
/// When the library directory or the application cannot be set up.
///
/// # Panics
/// When a button does nothing, which is what a workspace dropped after start-up
/// looks like.
pub(super) fn run() -> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::tempdir()?;
    let app = adw::Application::builder()
        .application_id("io.github.paolo_santucci.Stesura.Launch")
        .flags(gio::ApplicationFlags::NON_UNIQUE)
        .build();
    app.register(None::<&gio::Cancellable>)?;
    install_activation(&app, root.path().to_path_buf());
    app.activate();
    let window = app.active_window().expect("activation presents a window");
    let content = window.clone().upcast::<gtk::Widget>();
    let entry = find_named(&content, "title-entry")
        .and_downcast::<gtk::Entry>()
        .expect("the shelf has a title entry");
    let create = find_named(&content, "new-book")
        .and_downcast::<gtk::Button>()
        .expect("the shelf has a New book button");
    let stack = find_stack(&content).expect("the window has a page stack");
    assert_eq!(stack.visible_child_name().as_deref(), Some("library"));

    entry.set_text("Il faro");
    create.emit_clicked();
    let books = root.path().join("books");
    let created = fs::read_dir(&books).map_or(0, Iterator::count);
    assert_eq!(created, 1, "New book writes the book");
    assert_eq!(
        stack.visible_child_name().as_deref(),
        Some("manuscript"),
        "New book shows the book"
    );

    let back = find_named(&content, "library-button")
        .and_downcast::<gtk::Button>()
        .expect("the open book has a Back to the library button");
    back.emit_clicked();
    wait_until("Back to the library", || {
        stack.visible_child_name().as_deref() == Some("library")
    });
    window.close();
    println!("Launch: the shelf buttons work on an application started like the binary");
    Ok(())
}
