//! Smoke scenario of the fixture module: its contributions reach a book window
//! through the hosts, appear once each, leave together, and a second book
//! starts without a trace of the first (FR-33, EC-21).
//!
//! The scenario enables the fixture feature in `library.toml`, opens a book
//! through the workspace as a click on its shelf row does, and lets
//! `FeatureState::contribute` install the compiled modules into the hosts of
//! that book. A failed check panics, so `--smoke` fails; nothing is printed.

use std::fs;
use std::rc::Rc;
use std::time::{Duration, Instant};

use adw::prelude::*;
use gtk::{gio, glib};
use stesura_core::storage::Library;

use super::looks;
use crate::ui::feature_state::FeatureState;
use crate::ui::hosts::{BookHosts, HostsReport, Owner};
use crate::ui::smoke::launch::{OUTPUT, SHELL_MARGIN, SHELL_VIEWS};
use crate::ui::smoke::scenario_window;
use crate::ui::window::Workspace;

/// A library whose `library.toml` enables the fixture feature.
const FIXTURE_ENABLED: &str = "schema_version = 1\n\n[features]\nfixture = true\n";
/// The owner every contribution of the fixture module carries.
const OWNER: Owner = Owner::Feature("fixture");

/// Runs the main loop for `duration`: mapping and layout need frames.
fn run_loop_for(duration: Duration) {
    let context = glib::MainContext::default();
    let started = Instant::now();
    while started.elapsed() < duration {
        context.iteration(false);
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// Creates a book on the shelf and opens it, then returns the hosts of its window.
fn open_book(state: &Rc<Workspace>, title: &str) -> BookHosts {
    let opened = state.library.create(title, "it-IT").expect("a book");
    state.refresh_library();
    state.open_book(opened.manifest.book.id);
    run_loop_for(Duration::from_millis(150));
    let editor = state.current.borrow().clone().expect("the book opened");
    let hosts = editor.page().hosts.clone();
    hosts
}

/// The section names of a menu report.
fn names(menu: &[(&'static str, Vec<&'static str>)]) -> Vec<&'static str> {
    menu.iter().map(|(name, _)| *name).collect()
}

/// The first widget of type `type_name` at or below `root`.
fn find_type(root: &gtk::Widget, type_name: &str) -> Option<gtk::Widget> {
    if root.type_().name() == type_name {
        return Some(root.clone());
    }
    let mut child = root.first_child();
    while let Some(widget) = child {
        if let Some(found) = find_type(&widget, type_name) {
            return Some(found);
        }
        child = widget.next_sibling();
    }
    None
}

/// What the shell holds before any module installs: its views, the Format and
/// Chapter menu sections, and Export Chapter… in the row menu.
fn assert_shell_only(report: &HostsReport) {
    assert_eq!(report.views, SHELL_VIEWS);
    assert_eq!(report.margin, SHELL_MARGIN);
    assert_eq!(
        names(&report.main_menu),
        ["page", "view", "format", "chapter", "output", "app"]
    );
    assert_eq!(report.main_menu[4].1, OUTPUT);
    let export = report.row_menu.iter().find(|(name, _)| *name == "export");
    assert_eq!(
        export.map(|(_, ids)| ids.as_slice()),
        Some(&["win.export-chapter"][..])
    );
}

/// What the shell holds with the fixture module installed, each contribution once.
fn assert_with_fixture(report: &HostsReport) {
    assert_eq!(
        report.views,
        ["manuscript", "fixture-view", "notes", "outline", "darlings"]
    );
    assert_eq!(report.margin[..SHELL_MARGIN.len()], SHELL_MARGIN);
    assert_eq!(report.margin[SHELL_MARGIN.len()..], ["fixture-margin"]);
    assert_eq!(
        names(&report.main_menu),
        ["page", "view", "format", "chapter", "output", "app"]
    );
    assert_eq!(
        report.main_menu[4].1,
        [OUTPUT[0], OUTPUT[1], OUTPUT[2], OUTPUT[3], "fixture-output"]
    );
    let export = report.row_menu.iter().find(|(name, _)| *name == "export");
    assert_eq!(
        export.map(|(_, ids)| ids.as_slice()),
        Some(&["win.export-chapter", "fixture-export"][..])
    );
}

/// Runs the scenario.
pub(super) fn run() {
    let app = adw::Application::builder()
        .application_id("io.github.paolo_santucci.Stesura.SmokeFixtureModule")
        .flags(gio::ApplicationFlags::NON_UNIQUE)
        .build();
    app.register(None::<&gio::Cancellable>)
        .expect("the fixture module smoke application registers");
    let root = tempfile::tempdir().expect("a temporary library");
    fs::write(root.path().join("library.toml"), FIXTURE_ENABLED).expect("the library file");
    let library = Library::open(root.path()).expect("a library");
    let (window, state) = scenario_window(&app, library);
    window.set_default_size(1400, 800);
    // The feature actions go to a window of their own, so that they cannot
    // double the ones the book window may register itself.
    let feature_window = adw::ApplicationWindow::new(&app);
    let (features, error) = FeatureState::new(
        &state.library,
        &looks(&state.library),
        &feature_window,
        &app,
    );
    assert!(error.is_none(), "a healthy library file: {error:?}");
    assert!(features.enabled("fixture"), "the fixture feature is on");

    // Book A: opening it installs the four contributions once each, and the switcher shows.
    let hosts = open_book(&state, "Il ponte");
    assert_with_fixture(&hosts.describe());
    let editor = state.current.borrow().clone().expect("the book");
    let page = editor.page();
    run_loop_for(Duration::from_millis(100));
    let switcher = find_type(page.project.header().upcast_ref(), "AdwViewSwitcher")
        .expect("the views bring the switcher");
    assert!(switcher.is_visible(), "the switcher is visible");

    // Turning the module off removes exactly its four contributions.
    assert_eq!(hosts.remove_owner(OWNER), 4);
    assert_shell_only(&hosts.describe());
    assert!(
        find_type(page.project.header().upcast_ref(), "AdwViewSwitcher").is_some(),
        "the switcher stays for the views of the shell"
    );
    features
        .contribute(&hosts)
        .expect("the module installs again");
    assert_with_fixture(&hosts.describe());

    // Book B starts with hosts of its own, and the module installs there too.
    drop(editor);
    crate::ui::smoke::return_to_library(&state);
    let next = open_book(&state, "La diga");
    assert_with_fixture(&next.describe());
    drop(next);
    crate::ui::smoke::return_to_library(&state);
    feature_window.destroy();
    window.close();
}
