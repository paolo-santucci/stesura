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
use crate::ui::hosts::menu_host::MenuEntry;
use crate::ui::hosts::slots::{order_of, MARGIN_ORDER};
use crate::ui::hosts::view_host::ViewItem;
use crate::ui::hosts::{HostItem, Owner};
use crate::ui::smoke::launch::{self, SHELL_MARGIN, SHELL_VIEWS};
use crate::ui::window::{build_window, Workspace};

/// The id of the view a module registers in this scenario.
const TEST_VIEW: &str = "test-view";
/// The id of the MARGIN section a module registers in this scenario.
const TEST_SECTION: &str = "test-sec";
/// The owner of both test items.
const TEST_OWNER: Owner = Owner::Feature("test-integrated");
/// The owner of the menu entries of the main menu scenario.
const MENU_OWNER: Owner = Owner::Feature("test-main-menu");
/// How many entries the window build measurement registers, and how many
/// builds each series makes (NFR-04).
const MEASURED_ENTRIES: usize = 20;
const MEASURED_BUILDS: usize = 30;
/// Ids of the entries the measurement registers (half in each menu).
const MEASURED_IDS: [&str; MEASURED_ENTRIES] = [
    "perf-00", "perf-01", "perf-02", "perf-03", "perf-04", "perf-05", "perf-06", "perf-07",
    "perf-08", "perf-09", "perf-10", "perf-11", "perf-12", "perf-13", "perf-14", "perf-15",
    "perf-16", "perf-17", "perf-18", "perf-19",
];

/// Runs the scenario. Prints nothing; a failed check panics.
pub(super) fn run() {
    let app = adw::Application::builder()
        .application_id("io.github.paolosantucci.Stesura.SmokeHostsJoined")
        .flags(gio::ApplicationFlags::NON_UNIQUE)
        .build();
    app.register(None::<&gio::Cancellable>)
        .expect("the joined hosts smoke application registers");
    let root = tempfile::tempdir().expect("a temporary library");
    let (window, state) = build_window(&app, Library::open(root.path()).expect("a library"));
    joined(&window, &state);
    super::row_menu::run(&window, &state);
    measure_window_build(&state);
    window.close();
}

/// Runs the main loop for `duration`: mapping, focus and layout need frames.
pub(super) fn run_loop_for(duration: Duration) {
    let context = glib::MainContext::default();
    let started = Instant::now();
    while started.elapsed() < duration {
        context.iteration(false);
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// Creates a book on the shelf and opens it, then waits for the page.
fn open_book(state: &std::rc::Rc<Workspace>, title: &str) {
    open_chapters(state, title, &[""]);
}

/// Creates a book with one chapter per entry of `texts` and opens it, then
/// waits for the page.
pub(super) fn open_chapters(state: &std::rc::Rc<Workspace>, title: &str, texts: &[&str]) {
    let library = &state.library;
    let mut opened = library.create(title, "it-IT").expect("a book");
    let first = opened.manifest.chapters[0].id;
    if !texts[0].is_empty() {
        library
            .save_chapter(&mut opened, first, texts[0])
            .expect("the first chapter");
    }
    for text in &texts[1..] {
        library
            .append_chapter(&mut opened, None, text)
            .expect("a chapter");
    }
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

/// An entry of a menu with the given id; no window action has its action name.
fn menu_entry(id: &'static str, owner: Owner) -> HostItem {
    HostItem::Menu(MenuEntry {
        id,
        owner,
        order: 100,
        label: || "Test entry".to_owned(),
        action: "win.integrated-test",
        target: None,
        accelerator: None,
        hide_when_disabled: false,
    })
}

/// The first widget of type `T` under `root`, itself excluded.
fn first_of<T: IsA<gtk::Widget>>(root: &gtk::Widget) -> Option<T> {
    let mut child = root.first_child();
    while let Some(widget) = child {
        if let Some(typed) = widget.downcast_ref::<T>() {
            return Some(typed.clone());
        }
        if let Some(found) = first_of::<T>(&widget) {
            return Some(found);
        }
        child = widget.next_sibling();
    }
    None
}

/// The 95th percentile of `samples` (nearest rank), in milliseconds.
fn p95_ms(mut samples: Vec<Duration>) -> f64 {
    samples.sort();
    let rank = (samples.len() * 95).div_ceil(100);
    samples[rank - 1].as_secs_f64() * 1000.0
}

/// One window build: a new book opens, then `entries` registered entries join
/// its two menus. Only that span is timed; creating and closing the book are not.
fn timed_build(state: &std::rc::Rc<Workspace>, entries: &[&'static str]) -> Duration {
    let opened = state.library.create("Il faro", "it-IT").expect("a book");
    state.refresh_library();
    let started = Instant::now();
    state.open_book(opened.manifest.book.id);
    let editor = state.current.borrow().clone().expect("the book opened");
    for (position, id) in entries.iter().enumerate() {
        let slot = if position % 2 == 0 {
            "main-menu.output"
        } else {
            "row-menu.export"
        };
        editor
            .page()
            .hosts
            .register(slot, menu_entry(id, Owner::Feature("test-measure")))
            .expect("a measured entry registers");
    }
    let elapsed = started.elapsed();
    drop(editor);
    crate::ui::smoke::return_to_library(state);
    elapsed
}

/// NFR-04: the cost of 20 registered entries on a window build, as the
/// difference of the 95th percentiles of 30 builds with and without them.
/// The result goes to stderr only: the threshold is judged in the checkpoint,
/// never gated here, and stdout stays equal to the golden.
fn measure_window_build(state: &std::rc::Rc<Workspace>) {
    let bare: Vec<Duration> = (0..MEASURED_BUILDS)
        .map(|_| timed_build(state, &[]))
        .collect();
    let loaded: Vec<Duration> = (0..MEASURED_BUILDS)
        .map(|_| timed_build(state, &MEASURED_IDS))
        .collect();
    let (bare, loaded) = (p95_ms(bare), p95_ms(loaded));
    eprintln!(
        "NFR-04: window build p95 {bare:.1} ms bare, {loaded:.1} ms with {MEASURED_ENTRIES} entries, difference {:.1} ms over {MEASURED_BUILDS} builds",
        loaded - bare
    );
}

/// The scenario: hosts of a book, registration effects, F6 and the next book.
fn joined(window: &adw::ApplicationWindow, state: &std::rc::Rc<Workspace>) {
    window.set_default_size(1400, 800);
    open_book(state, "Il ponte");
    let editor = state.current.borrow().clone().expect("the book opened");
    let hosts = editor.page().hosts.clone();

    // What the shell and its modules register at start.
    let start = hosts.describe();
    assert_eq!(start.views, SHELL_VIEWS);
    assert_eq!(start.margin, SHELL_MARGIN);
    // A build with an optional feature offers Preferences, so its main menu also has the app section.
    let app = usize::from(cfg!(any(feature = "cards", feature = "fixture")));
    let shell_sections = if app == 1 {
        vec!["format", "chapter", "output", "app"]
    } else {
        vec!["format", "chapter", "output"]
    };
    assert_eq!(names(&start.main_menu), shell_sections);
    assert_eq!(start.main_menu[2].1, launch::OUTPUT);
    assert_eq!(names(&start.row_menu), ["edit", "order", "darlings"]);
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
    assert_eq!(view_rows(), SHELL_VIEWS.len(), "one row per view");
    assert!(window.lookup_action("show-view").is_some());
    // With no optional module the window shows none of what a module adds (FR-32).
    let content: gtk::Widget = window.clone().upcast();
    launch::assert_shell_chrome(&content, SHELL_VIEWS.len());
    assert_eq!(
        launch::page_stack(&content).visible_child_name().as_deref(),
        Some("manuscript"),
        "the page stack is found by name, whatever other stacks the window holds"
    );
    #[cfg(not(any(feature = "cards", feature = "fixture")))]
    assert!(window.lookup_action("preferences").is_none());

    // A slot that names no host is refused and the hosts keep their state.
    assert_eq!(
        hosts.register("no-such-host", menu_entry("t-unknown", TEST_OWNER)),
        Err(crate::ui::hosts::HostError::UnknownSlot(
            "no-such-host".to_owned()
        ))
    );
    assert_eq!(hosts.describe(), start);

    // The main menu links an empty section when it gets an entry and unlinks it again.
    let main_menu = || {
        launch::find_named(&content, "main-menu")
            .and_downcast::<gtk::MenuButton>()
            .and_then(|button| button.menu_model())
            .expect("the main menu has a model")
    };
    assert_eq!(main_menu().n_items() as usize, 3 + app);
    hosts
        .register("main-menu.output", menu_entry("t-output", MENU_OWNER))
        .expect("an entry joins the output section");
    hosts
        .register("main-menu.page", menu_entry("t-page", MENU_OWNER))
        .expect("an entry joins the page section");
    let mut with_entries = vec!["page", "format", "chapter", "output"];
    with_entries.extend(&shell_sections[3..]);
    assert_eq!(names(&hosts.describe().main_menu), with_entries);
    assert_eq!(main_menu().n_items() as usize, 4 + app);
    assert_eq!(hosts.remove_owner(MENU_OWNER), 2);
    assert_eq!(main_menu().n_items() as usize, 3 + app);
    assert_eq!(hosts.describe(), start);

    // Another view brings one row more; removing it takes the row.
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
                follows_caret: false,
            }),
        )
        .expect("the test view registers");
    assert_eq!(view_rows(), SHELL_VIEWS.len() + 1, "one row per view");
    assert!(launch::contains::<adw::ViewSwitcher>(&content));
    // Below the compact breakpoint the switcher moves to the bottom bar.
    hosts.views.set_compact(true);
    run_loop_for(Duration::from_millis(100));
    let bar = first_of::<adw::ViewSwitcherBar>(&content).expect("the bottom bar is in the tree");
    assert!(bar.reveals(), "the compact window shows the bottom bar");
    hosts.views.set_compact(false);
    run_loop_for(Duration::from_millis(100));
    assert!(!bar.reveals(), "the wide window hides the bottom bar");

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
    assert_eq!(view_rows(), SHELL_VIEWS.len());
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
                follows_caret: false,
            }),
        )
        .expect("the test view registers again");
    hosts
        .register("main-menu.output", menu_entry("t-output", TEST_OWNER))
        .expect("an entry joins the output section");
    hosts
        .register("row-menu.export", menu_entry("t-export", TEST_OWNER))
        .expect("an entry joins the export group");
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
