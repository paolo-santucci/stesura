//! Hosts smoke scenario: the view host on a standalone header and toolbar.
//!
//! One view shows the window title only; a second view brings the switcher and
//! its accelerators; a narrow window moves the switcher to the bottom bar; the
//! removal of the owner of the visible view returns to the Manuscript with the
//! text position intact; and refused or malformed requests change nothing.
//! A failed check panics, so `--smoke` fails; nothing is printed.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use adw::prelude::*;
use gtk::{gio, glib};

use crate::ui::hosts::slots::VIEW_ACCELERATORS;
use crate::ui::hosts::view_host::{ViewHost, ViewItem};
use crate::ui::hosts::{HostError, Owner};

/// The id of the view a module registers in this scenario.
const TEST_VIEW: &str = "test-view";
/// The book title the window title shows (author content, not interface text).
const BOOK_TITLE: &str = "Il ponte";
/// The owner of the test view.
const TEST_OWNER: Owner = Owner::Feature("test-views");

/// A header, a toolbar and a window around one view host, with the Manuscript
/// view registered by the shell as the application does.
struct Rig {
    app: adw::Application,
    window: adw::ApplicationWindow,
    header: adw::HeaderBar,
    toolbar: adw::ToolbarView,
    title: adw::WindowTitle,
    host: ViewHost,
    text: gtk::TextView,
    scroller: gtk::ScrolledWindow,
}

/// Runs the scenario. Prints nothing; a failed check panics.
pub(super) fn run() {
    let rig = rig();
    one_view_shows_the_title_only(&rig);
    a_second_view_brings_the_switcher_and_accelerators(&rig);
    a_narrow_window_moves_the_switcher_to_the_bottom_bar(&rig);
    removing_the_owner_returns_to_the_manuscript(&rig);
    refused_and_malformed_requests_change_nothing(&rig);
    rig.window.destroy();
}

/// Lets the main loop settle: mapping, focus and layout happen on it.
fn pump() {
    let context = glib::MainContext::default();
    for _ in 0..20 {
        while context.iteration(false) {}
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn rig() -> Rig {
    let app = adw::Application::builder()
        .application_id("io.github.paolo_santucci.Stesura.SmokeViews")
        .flags(gio::ApplicationFlags::NON_UNIQUE)
        .build();
    app.register(None::<&gio::Cancellable>)
        .expect("the views smoke application registers");
    let window = adw::ApplicationWindow::new(&app);
    window.set_default_size(900, 600);
    let toolbar = adw::ToolbarView::new();
    let header = adw::HeaderBar::new();
    let title = adw::WindowTitle::new(BOOK_TITLE, "");
    header.set_title_widget(Some(&title));
    toolbar.add_top_bar(&header);
    let text = gtk::TextView::new();
    let scroller = gtk::ScrolledWindow::new();
    scroller.set_child(Some(&text));
    let host = ViewHost::new(&header, &toolbar, &title);
    toolbar.set_content(Some(host.stack()));
    window.set_content(Some(&toolbar));
    host.add(ViewItem {
        id: "manuscript",
        owner: Owner::Shell,
        order: 0,
        title: || "Manuscript".to_owned(),
        icon: "document-edit-symbolic",
        widget: scroller.clone().upcast(),
        focus: Some(text.clone().upcast()),
        follows_caret: false,
    })
    .expect("the Manuscript view registers");
    host.install_actions(&window, &app);
    window.present();
    pump();
    Rig {
        app,
        window,
        header,
        toolbar,
        title,
        host,
        text,
        scroller,
    }
}

/// How many descendants of `root` (itself included) have the GType name `type_name`.
fn count_type(root: &gtk::Widget, type_name: &str) -> usize {
    let own = usize::from(root.type_().name() == type_name);
    let mut below = 0;
    let mut child = root.first_child();
    while let Some(widget) = child {
        below += count_type(&widget, type_name);
        child = widget.next_sibling();
    }
    own + below
}

/// The first descendant of `root` with the GType name `type_name`, if any.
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

/// Switchers in the header; the bottom bar holds one of its own.
fn header_switchers(rig: &Rig) -> usize {
    count_type(rig.header.upcast_ref(), "AdwViewSwitcher")
}

/// Switchers anywhere under the toolbar, the bottom bar's included.
fn switchers(rig: &Rig) -> usize {
    count_type(rig.toolbar.upcast_ref(), "AdwViewSwitcher")
}

fn bars(rig: &Rig) -> usize {
    count_type(rig.toolbar.upcast_ref(), "AdwViewSwitcherBar")
}

fn bar_revealed(rig: &Rig) -> bool {
    find_type(rig.toolbar.upcast_ref(), "AdwViewSwitcherBar")
        .and_downcast::<adw::ViewSwitcherBar>()
        .is_some_and(|bar| bar.reveals())
}

/// Whether the header centre is the window title (and not the switcher).
fn centre_is_title(rig: &Rig) -> bool {
    rig.header.title_widget().as_ref() == Some(rig.title.upcast_ref())
}

fn accelerators(rig: &Rig, id: &str) -> Vec<String> {
    let action = gio::Action::print_detailed_name("win.show-view", Some(&id.to_variant()));
    rig.app
        .accels_for_action(&action)
        .iter()
        .map(|accel| accel.to_string())
        .collect()
}

/// The form GTK reports an accelerator in: `<Primary>` comes back as `<Control>`.
fn normalised(accelerator: &str) -> String {
    let (key, modifiers) = gtk::accelerator_parse(accelerator).expect("the accelerator parses");
    gtk::accelerator_name(key, modifiers).to_string()
}

/// The page is a button: an entry would take the primary selection on focus and
/// GTK then clears the selection of the text view, which is not the host's doing.
fn test_view() -> (gtk::Button, ViewItem) {
    let entry = gtk::Button::new();
    let item = ViewItem {
        id: TEST_VIEW,
        owner: TEST_OWNER,
        order: 20,
        title: || "Test".to_owned(),
        icon: "view-list-symbolic",
        widget: entry.clone().upcast(),
        focus: Some(entry.clone().upcast()),
        follows_caret: false,
    };
    (entry, item)
}

fn one_view_shows_the_title_only(rig: &Rig) {
    assert_eq!(rig.host.ids(), ["manuscript"]);
    assert!(centre_is_title(rig), "one view: the centre is the title");
    assert_eq!(switchers(rig), 0, "one view: no switcher");
    assert_eq!(bars(rig), 0, "one view: no bottom bar");
    assert!(
        rig.window.lookup_action("show-view").is_none(),
        "one view: no show-view action"
    );
    assert!(accelerators(rig, "manuscript").is_empty());
}

fn a_second_view_brings_the_switcher_and_accelerators(rig: &Rig) {
    let (_entry, item) = test_view();
    rig.host.add(item).expect("the test view registers");
    pump();
    assert_eq!(rig.host.ids(), ["manuscript", TEST_VIEW]);
    assert!(
        !centre_is_title(rig),
        "two views: the switcher is the centre"
    );
    assert_eq!(header_switchers(rig), 1);
    let switcher =
        find_type(rig.header.upcast_ref(), "AdwViewSwitcher").expect("the switcher is in the tree");
    assert_eq!(
        rig.header.title_widget().as_ref(),
        Some(&switcher),
        "the switcher sits in the header centre"
    );
    assert_eq!(rig.host.stack().pages().n_items(), 2);
    assert!(!bar_revealed(rig), "wide: the bottom bar is not revealed");
    assert!(rig.window.lookup_action("show-view").is_some());
    assert_eq!(
        accelerators(rig, "manuscript"),
        [normalised(VIEW_ACCELERATORS[0])]
    );
    assert_eq!(
        accelerators(rig, TEST_VIEW),
        [normalised(VIEW_ACCELERATORS[1])]
    );
    assert_eq!(rig.host.shortcuts().len(), 2, "one row per view");
    for id in [TEST_VIEW, "manuscript"] {
        gtk::prelude::WidgetExt::activate_action(
            &rig.window,
            "win.show-view",
            Some(&id.to_variant()),
        )
        .expect("win.show-view activates");
        assert_eq!(rig.host.stack().visible_child_name().as_deref(), Some(id));
    }
}

fn a_narrow_window_moves_the_switcher_to_the_bottom_bar(rig: &Rig) {
    rig.host.set_compact(true);
    pump();
    assert!(centre_is_title(rig), "compact: the centre is the title");
    assert!(bar_revealed(rig), "compact: the bottom bar is revealed");
    rig.host.set_compact(false);
    pump();
    assert!(!centre_is_title(rig), "wide again: the switcher returns");
    assert!(!bar_revealed(rig));
}

fn removing_the_owner_returns_to_the_manuscript(rig: &Rig) {
    let buffer = rig.text.buffer();
    buffer.set_text(&"Elisa arrivò.\n".repeat(200));
    pump();
    let vadj = rig.scroller.vadjustment();
    vadj.set_value(40.0);
    buffer.place_cursor(&buffer.iter_at_offset(12));
    let caret = buffer.cursor_position();
    let scroll = vadj.value();
    assert!(scroll > 0.0, "the page scrolled");

    gtk::prelude::WidgetExt::activate_action(
        &rig.window,
        "win.show-view",
        Some(&TEST_VIEW.to_variant()),
    )
    .expect("win.show-view activates");
    pump();
    assert_eq!(
        rig.host.stack().visible_child_name().as_deref(),
        Some(TEST_VIEW)
    );
    // The extent of a selection is not asserted: GTK clears it whenever the text
    // view loses or regains the focus (a plain button taking the focus does the
    // same, with no host involved), so only the caret and the scroll are held to.

    rig.host.set_compact(true);
    assert_eq!(rig.host.remove_owner(TEST_OWNER), 1);
    pump();
    assert_eq!(
        rig.host.stack().visible_child_name().as_deref(),
        Some("manuscript")
    );
    assert_eq!(
        gtk::prelude::GtkWindowExt::focus(&rig.window).as_ref(),
        Some(rig.text.upcast_ref()),
        "the text view takes the focus"
    );
    assert_eq!(buffer.cursor_position(), caret, "the caret is kept");
    assert!(
        (vadj.value() - scroll).abs() < f64::EPSILON,
        "the scroll is kept"
    );
    assert_eq!(switchers(rig), 0, "the switcher left the tree");
    assert_eq!(bars(rig), 0, "the bottom bar left the tree");
    assert!(centre_is_title(rig));
    assert!(rig.window.lookup_action("show-view").is_none());
    for id in ["manuscript", TEST_VIEW] {
        assert!(
            accelerators(rig, id).is_empty(),
            "{id}: accelerator cleared"
        );
    }
    assert_eq!(rig.host.remove_owner(TEST_OWNER), 0, "a second removal");
    assert_eq!(rig.host.remove_owner(Owner::Shell), 0, "the shell stays");
    assert_eq!(rig.host.ids(), ["manuscript"]);
    rig.host.set_compact(false);
}

fn refused_and_malformed_requests_change_nothing(rig: &Rig) {
    let (_entry, first) = test_view();
    rig.host.add(first).expect("the test view registers");
    let (_other, duplicate) = test_view();
    assert_eq!(
        rig.host.add(duplicate),
        Err(HostError::DuplicateId(TEST_VIEW))
    );
    assert_eq!(rig.host.ids(), ["manuscript", TEST_VIEW]);
    assert_eq!(rig.host.stack().pages().n_items(), 2);

    let criticals = Arc::new(AtomicUsize::new(0));
    let counter = criticals.clone();
    let handlers: Vec<_> = [
        None,
        Some("GLib"),
        Some("GLib-GIO"),
        Some("Gtk"),
        Some("Adwaita"),
    ]
    .into_iter()
    .map(|domain| {
        let counter = counter.clone();
        let id = glib::log_set_handler(
            domain,
            glib::LogLevels::LEVEL_CRITICAL | glib::LogLevels::LEVEL_WARNING,
            false,
            false,
            move |_, _, _| {
                counter.fetch_add(1, Ordering::SeqCst);
            },
        );
        (domain, id)
    })
    .collect();
    let shown = rig.host.stack().visible_child_name();
    gtk::prelude::WidgetExt::activate_action(
        &rig.window,
        "win.show-view",
        Some(&"no-such".to_variant()),
    )
    .expect("win.show-view activates");
    // An integer cannot reach the handler through GLib's own type check, so the
    // signal is emitted directly: the handler itself must ignore it.
    let action = rig
        .window
        .lookup_action("show-view")
        .and_downcast::<gio::SimpleAction>()
        .expect("show-view is a simple action");
    action.emit_by_name::<()>("activate", &[&Some(7_i32.to_variant())]);
    action.emit_by_name::<()>("activate", &[&None::<glib::Variant>]);
    pump();
    for (domain, handler) in handlers {
        glib::log_remove_handler(domain, handler);
    }
    assert_eq!(
        rig.host.stack().visible_child_name(),
        shown,
        "no view changed"
    );
    assert_eq!(criticals.load(Ordering::SeqCst), 0, "no GLib critical");
    assert_eq!(rig.host.remove_owner(TEST_OWNER), 1);
}
