//! The start of the application on folders of its own: the first start, the next one,
//! a library that is missing and the change of its folder (LIB-01, LIB-06, UX-11).

use std::fs;
use std::path::Path;
use std::rc::Rc;
use std::time::{Duration, Instant};

use adw::prelude::*;
use gtk::{gio, glib};
use stesura_core::storage::{DeviceSettings, Library};

use super::launch::find_named;
use crate::ui::library_folder::Chosen;
use crate::ui::start::{self, Places, Start};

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

/// An application that starts with the folders below `root`. Its window is on screen
/// when `ready` says so.
/// Each has its own `name`: the one before it is still on the bus.
fn launch(
    root: &Path,
    name: &str,
) -> Result<(adw::Application, Rc<Start>), Box<dyn std::error::Error>> {
    let app = adw::Application::builder()
        .application_id(format!("io.github.paolo_santucci.Stesura.Start.{name}"))
        .flags(gio::ApplicationFlags::NON_UNIQUE)
        .build();
    app.register(None::<&gio::Cancellable>)?;
    let places = Places {
        private: root.join("private"),
        proposed: Some(root.join("Documents/Stesura")),
    };
    let device = DeviceSettings::at(root.join("config"));
    let start = start::install(&app, device, places);
    app.activate();
    Ok((app, start))
}

/// The widget called `name` in a window of `app`.
fn find(app: &adw::Application, name: &str) -> Option<gtk::Widget> {
    let windows = app.windows().into_iter();
    let mut found = windows.filter_map(|window| find_named(window.upcast_ref(), name));
    found.next()
}

fn press(app: &adw::Application, name: &str) {
    let button = find(app, name).and_downcast::<gtk::Button>();
    button
        .unwrap_or_else(|| panic!("{name} is on screen"))
        .emit_clicked();
}

fn close_all(app: &adw::Application) {
    for window in app.windows() {
        window.destroy();
    }
}

pub(super) fn run() -> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::tempdir()?;
    let visible = root.path().join("Documents/Stesura");
    first_start(root.path(), &visible)?;

    // The next start asks nothing.
    let (app, start) = launch(root.path(), "Next")?;
    wait_until("the library of the last time", || {
        start.workspace().is_some()
    });
    let workspace = start.workspace().expect("the library is open");
    assert_eq!(workspace.library.folder(), visible);
    let book = workspace.library.create("Il faro", "it-IT")?;
    changes_folder(root.path(), &app, &start, book.manifest.book.id)?;
    close_all(&app);

    missing_library(root.path())?;
    println!("Start: first start, next start, missing library and another folder");
    Ok(())
}

/// A name, and Enter on everything else.
fn first_start(root: &Path, visible: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let (app, start) = launch(root, "First")?;
    let entry = find(&app, "author-name").and_downcast::<adw::EntryRow>();
    let entry = entry.expect("the first page asks for a name");
    entry.set_text(" E. Marini ");
    assert!(!visible.exists(), "nothing is written before the last page");
    let pages = app.active_window().expect("the first start has a window");
    for _ in 0..3 {
        WidgetExt::activate_action(&pages, "welcome.next", None)?;
    }
    press(&app, "start-writing");
    wait_until("the library", || start.workspace().is_some());
    let workspace = start.workspace().expect("the library is open");
    assert_eq!(workspace.library.folder(), visible);
    assert_eq!(workspace.library.shelves()?.author(), Some("E. Marini"));
    let settings = DeviceSettings::at(root.join("config")).start()?;
    assert_eq!(settings.library.as_deref(), Some(visible));
    assert!(settings.welcomed);
    close_all(&app);
    Ok(())
}

/// The books are copied, the old folder keeps them, and the next start has the new one.
fn changes_folder(
    root: &Path,
    app: &adw::Application,
    start: &Rc<Start>,
    book: uuid::Uuid,
) -> Result<(), Box<dyn std::error::Error>> {
    let (old, new) = (root.join("Documents/Stesura"), root.join("Other"));
    let window = app.active_window().expect("the library has a window");
    start.change_to(&window, Chosen::New(new.clone()), true);
    wait_until("the new folder", || {
        let open = start.workspace();
        open.is_some_and(|open| open.library.folder() == new)
    });
    assert!(Library::open_existing(&new)?.load(book).is_ok());
    assert!(
        Library::open_existing(&old)?.load(book).is_ok(),
        "the old folder keeps it"
    );
    let settings = DeviceSettings::at(root.join("config")).start()?;
    assert_eq!(settings.library, Some(new));
    Ok(())
}

/// A folder that is gone is told, not replaced; it opens when it is back.
fn missing_library(root: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let (folder, away) = (root.join("Other"), root.join("Away"));
    fs::rename(&folder, &away)?;
    let (app, start) = launch(root, "Missing")?;
    wait_until("the notice", || find(&app, "try-again").is_some());
    assert!(start.workspace().is_none());
    assert!(!folder.exists(), "no empty library in its place");
    fs::rename(&away, &folder)?;
    press(&app, "try-again");
    wait_until("the library that is back", || start.workspace().is_some());
    let workspace = start.workspace().expect("the library is open");
    assert_eq!(workspace.library.list()?.books.len(), 1);
    close_all(&app);
    Ok(())
}
