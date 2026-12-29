//! Smoke scenario of the Preferences entry in the main menu and of toggling a
//! feature with a book open or closed (FR-18, FR-19, FR-20, FR-21, FR-32, FR-37,
//! NFR-05, NFR-06; EC-13, EC-14).
//!
//! A build with no optional module has no Features page, and the main menu of a
//! book holds only the entries of the shell. The fixture build offers that page:
//! opening a book installs the enabled modules, a toggle
//! with a book open follows into its hosts, and a toggle with none changes only
//! the saved flag and the actions, which the next book reads.
//!
//! A failed check panics, so `--smoke` fails. The time of 30 flips goes to
//! stderr only: the threshold is judged in the checkpoint, never gated here.

use std::rc::Rc;
use std::time::Duration;

use adw::prelude::*;
use gtk::{gio, glib};
use stesura_core::storage::Library;

use crate::ui::hosts::BookHosts;
use crate::ui::smoke::scenario_window;
use crate::ui::window::Workspace;

/// A window over a temporary library, and what is needed to look into it.
struct Rig {
    _root: tempfile::TempDir,
    window: adw::ApplicationWindow,
    state: Rc<Workspace>,
}

/// Runs the main loop for `duration`: mapping and layout need frames.
fn run_loop_for(duration: Duration) {
    let context = glib::MainContext::default();
    let started = std::time::Instant::now();
    while started.elapsed() < duration {
        context.iteration(false);
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// A window over an empty temporary library.
fn rig(app: &adw::Application) -> Rig {
    let root = tempfile::tempdir().expect("a temporary library");
    let library = Library::open(root.path()).expect("the library opens");
    let (window, state) = scenario_window(app, library);
    window.set_default_size(1400, 800);
    Rig {
        _root: root,
        window,
        state,
    }
}

/// Creates a book and opens it as a click on its shelf row does; returns its hosts.
fn open_book(state: &Rc<Workspace>, title: &str) -> BookHosts {
    let opened = state.library.create(title, "it-IT").expect("a book");
    state.refresh_library();
    state.open_book(opened.manifest.book.id);
    run_loop_for(Duration::from_millis(150));
    let editor = state.current.borrow().clone().expect("the book opened");
    let hosts = editor.page().hosts.clone();
    hosts
}

/// The section ids of a menu report.
fn names(menu: &[(&'static str, Vec<&'static str>)]) -> Vec<&'static str> {
    menu.iter().map(|(name, _)| *name).collect()
}

/// A build with no optional module: Preferences has no Features page, and the
/// main menu holds what the shell puts there and nothing else (FR-18, FR-32).
#[cfg(not(any(
    feature = "cards",
    feature = "chapter-notes",
    feature = "fixture",
    feature = "footnotes",
    feature = "covers",
    feature = "focus-mode",
    feature = "goals",
    feature = "litrpg",
    feature = "more-exports",
    feature = "page-views",
    feature = "pen-names",
    feature = "poetry",
    feature = "screenplay",
    feature = "vim-keys"
)))]
fn without_modules(app: &adw::Application) {
    let rig = rig(app);
    assert_eq!(
        rig.state.preferences.page_ids(),
        ["general", "page", "shortcuts"]
    );
    let hosts = open_book(&rig.state, "Il ponte");
    let report = hosts.describe();
    assert_eq!(
        names(&report.main_menu),
        ["page", "view", "format", "chapter", "output", "app"]
    );
    assert_eq!(hosts.main_menu.model().n_items(), 6);
    crate::ui::smoke::return_to_library(&rig.state);
    rig.window.close();
    println!("Preferences: no Features page with no optional module");
}

/// The fixture build: toggling with and without a book open.
#[cfg(feature = "fixture")]
mod with_fixture {
    use std::fs;
    use std::time::Instant;

    use super::*;
    use crate::ui::feature_state::ToggleContext;
    use crate::ui::hosts::{HostsReport, Owner};
    use crate::ui::smoke::launch::{APP, OUTPUT, SHELL_MARGIN, SHELL_VIEWS};

    /// The owner of every contribution of the fixture module.
    const OWNER: Owner = Owner::Feature("fixture");
    /// The window actions the fixture feature registers.
    const ACTIONS: [&str; 2] = ["fixture-first", "fixture-second"];
    /// How many flips the timing covers.
    const FLIPS: usize = 30;

    /// Flips the fixture flag through the state of `rig`, with `hosts` of the open book if any.
    fn flip(rig: &Rig, hosts: Option<&BookHosts>, on: bool) {
        let context = ToggleContext {
            library: &rig.state.library,
            window: &rig.window,
            app: &rig.state.app,
            hosts,
        };
        rig.state
            .features
            .set("fixture", on, &context)
            .expect("the flag is saved");
    }

    /// Whether both fixture actions are on the window.
    fn actions_registered(window: &adw::ApplicationWindow) -> bool {
        ACTIONS
            .iter()
            .all(|name| window.lookup_action(name).is_some())
    }

    /// What the shell holds alone: its views, Format and Chapter, the Preferences entry.
    fn assert_shell_only(report: &HostsReport) {
        assert_eq!(report.views, SHELL_VIEWS);
        assert_eq!(report.margin, SHELL_MARGIN);
        assert_eq!(
            names(&report.main_menu),
            ["page", "view", "format", "chapter", "output", "app"]
        );
        assert_eq!(report.main_menu[4].1, OUTPUT);
        assert_eq!(report.main_menu[5].1, APP);
        let export = report.row_menu.iter().find(|(name, _)| *name == "export");
        assert_eq!(
            export.map(|(_, ids)| ids.as_slice()),
            Some(&["win.export-chapter"][..])
        );
    }

    /// The shell and the four contributions of the fixture module, once each.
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
        assert_eq!(report.main_menu[5].1, APP);
        let export = report.row_menu.iter().find(|(name, _)| *name == "export");
        assert_eq!(
            export.map(|(_, ids)| ids.as_slice()),
            Some(&["win.export-chapter", "fixture-export"][..])
        );
    }

    /// Toggle on with no book open writes the flag and registers the actions at
    /// once; the next book shows the four contributions and the Preferences
    /// entry (FR-19, FR-20).
    fn toggle_before_a_book(app: &adw::Application) {
        let rig = rig(app);
        assert_eq!(
            rig.state.preferences.page_ids(),
            ["general", "page", "features", "shortcuts"]
        );
        assert!(!actions_registered(&rig.window));

        flip(&rig, None, true);
        let stored = fs::read_to_string(rig._root.path().join("library.toml")).expect("the file");
        assert!(stored.contains("fixture = true"), "{stored}");
        assert!(
            actions_registered(&rig.window),
            "the actions follow at once"
        );

        let hosts = open_book(&rig.state, "Il ponte");
        assert_with_fixture(&hosts.describe());
        assert_eq!(hosts.main_menu.model().n_items(), 6);

        // Toggle off with the book open: its four contributions and the actions go.
        flip(&rig, Some(&hosts), false);
        assert_shell_only(&hosts.describe());
        assert!(!actions_registered(&rig.window), "the actions are removed");
        assert_eq!(
            hosts.remove_owner(OWNER),
            0,
            "nothing of the module is left"
        );

        // Toggle on again with the book open: the four come back, once each.
        flip(&rig, Some(&hosts), true);
        assert_with_fixture(&hosts.describe());
        assert!(actions_registered(&rig.window));

        // Toggle off with no book open leaves nothing for a hosts handle to
        // change, and the next book reads the stored state.
        crate::ui::smoke::return_to_library(&rig.state);
        drop(hosts);
        flip(&rig, None, false);
        let next = open_book(&rig.state, "La diga");
        assert_shell_only(&next.describe());
        assert!(!actions_registered(&rig.window));
        drop(next);
        crate::ui::smoke::return_to_library(&rig.state);
        rig.window.close();
    }

    /// The p95 of 30 flips with a book open, from the call to the registered
    /// actions and updated hosts, printed to stderr only (NFR-05).
    fn measure_flips(app: &adw::Application) {
        let rig = rig(app);
        let hosts = open_book(&rig.state, "Il faro");
        let mut samples = Vec::with_capacity(FLIPS);
        for step in 0..FLIPS {
            let on = step % 2 == 0;
            let started = Instant::now();
            flip(&rig, Some(&hosts), on);
            samples.push(started.elapsed());
        }
        samples.sort();
        let rank = (samples.len() * 95).div_ceil(100);
        eprintln!(
            "NFR-05: toggle to actions p95 {:.1} ms over {FLIPS} flips",
            samples[rank - 1].as_secs_f64() * 1000.0
        );
        drop(hosts);
        crate::ui::smoke::return_to_library(&rig.state);
        rig.window.close();
    }

    pub(super) fn run(app: &adw::Application) {
        toggle_before_a_book(app);
        measure_flips(app);
        println!(
            "Preferences: the Features page switches the fixture module and keeps unknown ids"
        );
    }
}

/// Runs the scenario of this build and prints its golden line.
pub(super) fn run() {
    let app = adw::Application::builder()
        .application_id("io.github.paolo_santucci.Stesura.SmokePreferencesToggle")
        .flags(gio::ApplicationFlags::NON_UNIQUE)
        .build();
    app.register(None::<&gio::Cancellable>)
        .expect("the preferences toggle smoke application registers");
    #[cfg(not(any(
        feature = "cards",
        feature = "chapter-notes",
        feature = "fixture",
        feature = "footnotes",
        feature = "covers",
        feature = "focus-mode",
        feature = "goals",
        feature = "litrpg",
        feature = "more-exports",
        feature = "page-views",
        feature = "pen-names",
        feature = "poetry",
        feature = "screenplay",
        feature = "vim-keys"
    )))]
    without_modules(&app);
    #[cfg(feature = "fixture")]
    with_fixture::run(&app);
}
