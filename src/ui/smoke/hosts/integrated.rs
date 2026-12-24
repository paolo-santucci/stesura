//! Hosts smoke scenario: the hosts together in a real book window.
//!
//! A book is opened through the workspace, as a click on its shelf row does.
//! The scenario checks what the shell registers at start, that a view added
//! by a module brings `win.show-view` and one shortcuts row, that a MARGIN
//! section does not change the F6 cycle (the pane root is the region, the
//! section is reached by Tab), and that the next book starts with hosts that
//! hold nothing of the last (FR-11). A failed check panics, so `--smoke`
//! fails; nothing is printed.

use std::time::{Duration, Instant};

use adw::prelude::*;
use gtk::{gio, glib};
use stesura_core::storage::Library;

use crate::ui::accelerators::Section;
use crate::ui::hosts::margin_host::MarginSection;
use crate::ui::hosts::slots::{order_of, MARGIN_ORDER};
use crate::ui::hosts::view_host::ViewItem;
use crate::ui::hosts::{HostItem, Owner};
use crate::ui::window::{build_window, Workspace};

/// The id of the view a module registers in this scenario.
const TEST_VIEW: &str = "test-view";
/// The id of the MARGIN section a module registers in this scenario.
const TEST_SECTION: &str = "test-sec";
/// The owner of both test items.
const TEST_OWNER: Owner = Owner::Feature("test-integrated");

/// Runs the scenario. Prints nothing; a failed check panics.
pub(super) fn run() {
    let app = adw::Application::builder()
        .application_id("io.github.paolo_santucci.Stesura.SmokeHostsJoined")
        .flags(gio::ApplicationFlags::NON_UNIQUE)
        .build();
    app.register(None::<&gio::Cancellable>)
        .expect("the joined hosts smoke application registers");
    let root = tempfile::tempdir().expect("a temporary library");
    let (window, state) = build_window(&app, Library::open(root.path()).expect("a library"));
    joined(&window, &state);
    window.close();
}

/// Runs the main loop for `duration`: mapping, focus and layout need frames.
fn run_loop_for(duration: Duration) {
    let context = glib::MainContext::default();
    let started = Instant::now();
    while started.elapsed() < duration {
        context.iteration(false);
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// Creates a book on the shelf and opens it, then waits for the page.
fn open_book(state: &std::rc::Rc<Workspace>, title: &str) {
    let library = &state.library;
    let opened = library.create(title, "it-IT").expect("a book");
    state.refresh_library();
    state.open_book(opened.manifest.book.id);
    assert!(state.current.borrow().is_some(), "the book opened");
    run_loop_for(Duration::from_millis(150));
}

/// The ids of the section names of a menu report.
fn names(menu: &[(&'static str, Vec<&'static str>)]) -> Vec<&'static str> {
    menu.iter().map(|(name, _)| *name).collect()
}

/// Activates a window action and lets the loop run.
fn act(window: &adw::ApplicationWindow, name: &str) {
    window
        .lookup_action(name)
        .unwrap_or_else(|| panic!("the window has no action {name}"))
        .activate(None);
    run_loop_for(Duration::from_millis(100));
}

/// The widget that holds the focus of `window`.
fn focused(window: &adw::ApplicationWindow) -> gtk::Widget {
    GtkWindowExt::focus(window).expect("something holds the focus")
}

/// Whether `widget` is `root` or below it.
fn within(widget: &gtk::Widget, root: &gtk::Widget) -> bool {
    widget == root || widget.is_ancestor(root)
}

/// The scenario: hosts of a book, registration effects, F6 and the next book.
fn joined(window: &adw::ApplicationWindow, state: &std::rc::Rc<Workspace>) {
    window.set_default_size(1400, 800);
    open_book(state, "Il ponte");
    let editor = state.current.borrow().clone().expect("the book opened");
    let hosts = editor.page().hosts.clone();

    // What the shell and its modules register at start.
    let start = hosts.describe();
    assert_eq!(start.views, ["manuscript"]);
    assert!(start.margin.is_empty(), "no MARGIN section yet");
    assert_eq!(names(&start.main_menu), ["format", "chapter"]);
    assert_eq!(names(&start.row_menu), ["order"]);
    let navigation = state
        .shell
        .borrow()
        .as_ref()
        .expect("the shell")
        .navigation()
        .clone();
    let view_rows = || {
        navigation
            .extra_shortcuts()
            .iter()
            .filter(|row| row.section == Section::View)
            .count()
    };
    assert_eq!(view_rows(), 0, "one view lists no view shortcut");
    assert!(window.lookup_action("show-view").is_none());

    // A second view brings the action and one row per view; removing it takes both.
    let second = gtk::Label::new(None);
    hosts
        .register(
            "view",
            HostItem::View(ViewItem {
                id: TEST_VIEW,
                owner: TEST_OWNER,
                order: 50,
                title: || "Test view".to_owned(),
                icon: "view-list-symbolic",
                widget: second.upcast(),
                focus: None,
            }),
        )
        .expect("the test view registers");
    assert!(window.lookup_action("show-view").is_some());
    assert_eq!(view_rows(), 2, "one row per view");

    // A focusable MARGIN section joins the pane; F6 from BOOK still lands on the root.
    let section_body = gtk::Button::new();
    hosts
        .register(
            "margin",
            HostItem::Margin(MarginSection {
                id: TEST_SECTION,
                owner: TEST_OWNER,
                order: order_of(MARGIN_ORDER, TEST_SECTION),
                heading: || "Test section".to_owned(),
                widget: section_body.clone().upcast(),
            }),
        )
        .expect("the test section registers");
    let page = editor.page();
    if !page.margin_pane.widget().is_mapped() {
        act(window, "toggle-margin-pane");
    }
    let book_pane = page.book_pane.widget();
    if !book_pane.grab_focus() {
        book_pane.child_focus(gtk::DirectionType::TabForward);
    }
    run_loop_for(Duration::from_millis(100));
    assert!(
        within(&focused(window), book_pane),
        "the focus starts in BOOK"
    );
    act(window, "next-region");
    assert_eq!(
        &focused(window),
        page.margin_pane.widget(),
        "F6 from BOOK lands on the MARGIN root, not on its section"
    );
    act(window, "next-region");
    assert!(
        within(&focused(window), page.project.header().upcast_ref()),
        "the next region is the header bar"
    );

    // The owner leaves: both registrations and their effects go.
    assert_eq!(hosts.remove_owner(TEST_OWNER), 2);
    assert!(window.lookup_action("show-view").is_none());
    assert_eq!(view_rows(), 0);
    assert_eq!(hosts.describe(), start);

    // The next book starts with hosts of its own (FR-11).
    hosts
        .register(
            "view",
            HostItem::View(ViewItem {
                id: TEST_VIEW,
                owner: TEST_OWNER,
                order: 50,
                title: || "Test view".to_owned(),
                icon: "view-list-symbolic",
                widget: gtk::Label::new(None).upcast(),
                focus: None,
            }),
        )
        .expect("the test view registers again");
    drop(editor);
    drop(navigation);
    crate::ui::smoke::return_to_library(state);
    assert!(window.lookup_action("show-view").is_none());
    open_book(state, "La diga");
    let next = state
        .current
        .borrow()
        .clone()
        .expect("the second book opened");
    let report = next.page().hosts.describe();
    assert_eq!(report, start, "book B holds nothing of book A");
    assert!(!report.views.contains(&TEST_VIEW));
    assert!(!report.margin.contains(&TEST_SECTION));
    drop(next);
    crate::ui::smoke::return_to_library(state);
}
