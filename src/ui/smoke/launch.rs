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

/// Whether any widget under `root` (itself included) is a `T`.
fn contains<T: IsA<gtk::Widget>>(root: &gtk::Widget) -> bool {
    if root.is::<T>() {
        return true;
    }
    // Depth-first over the children, looking for one of that type.
    let mut child = root.first_child();
    while let Some(widget) = child {
        if contains::<T>(&widget) {
            return true;
        }
        child = widget.next_sibling();
    }
    false
}

/// What a book with one view shows: the book title in the header centre, no
/// switcher or bar anywhere, and a main menu of exactly Format and Chapter.
///
/// # Panics
/// When the single-view chrome or the menu differs from that.
fn assert_single_view_chrome(content: &gtk::Widget) {
    let views = find_named(content, "view-host")
        .and_downcast::<adw::ViewStack>()
        .expect("the open book has a view host");
    assert_eq!(views.pages().n_items(), 1, "the book has one view");
    assert!(
        !contains::<adw::ViewSwitcher>(content) && !contains::<adw::ViewSwitcherBar>(content),
        "one view needs no switcher and no bar"
    );
    assert!(
        contains::<adw::WindowTitle>(content),
        "the header centre holds the book title"
    );
    let menu = find_named(content, "main-menu")
        .and_downcast::<gtk::MenuButton>()
        .expect("the open book has a main menu button")
        .menu_model()
        .expect("the main menu has a model");
    let sections: Vec<Option<String>> = (0..menu.n_items())
        .map(|index| {
            menu.item_attribute_value(index, "label", None)
                .and_then(|label| label.get::<String>())
        })
        .collect();
    let format = gettextrs::gettext("Format");
    let chapter = gettextrs::gettext("Chapter");
    assert_eq!(
        sections,
        [Some(format), Some(chapter)],
        "the main menu lists the Format and Chapter sections only"
    );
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
    let stack = find_named(&content, "page-stack")
        .and_downcast::<gtk::Stack>()
        .expect("the window has a widget named page-stack");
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
    assert_single_view_chrome(&content);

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
