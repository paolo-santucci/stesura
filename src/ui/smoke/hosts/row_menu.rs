//! Hosts smoke scenario: the chapter row menu in a real book window.
//!
//! On a three-chapter book the menu opens on the row that was asked for, by
//! every gesture the pane installs, whatever chapter the caret was in, and
//! lists only what the shell and the registered modules offer: the entries of
//! a chapter that cannot move are absent, not insensitive, an empty group
//! leaves no separator, and the empty area below the last row opens nothing.
//! The gestures are driven through their own controllers (signal and shortcut
//! action), so the pane's handlers run exactly as they do for a pointer or a
//! key; the real pointer and key paths are the keyboard smoke's. A failed
//! check panics, so `--smoke` fails; nothing is printed.

use std::rc::Rc;
use std::time::Duration;

use adw::prelude::*;
use gtk::gio::prelude::ListModelExt;
use gtk::{gdk, glib};

use crate::ui::accelerators::SHORTCUTS;
use crate::ui::hosts::menu_host::MenuEntry;
use crate::ui::hosts::{Books, HostItem, Owner};
use crate::ui::window::Workspace;

use super::integrated::{open_chapters, run_loop_for};

/// The id of the entry a module registers in the `export` group.
const TEST_ENTRY: &str = "row-test";
/// The action of that entry; no window action has this name, so it is shown disabled.
const TEST_ACTION: &str = "win.row-test";
/// The label of the test entry.
const TEST_LABEL: &str = "Test entry";
/// The owner of the test entry.
const TEST_OWNER: Owner = Owner::Feature("test-row-menu");
/// The chapters of the book: one, two and three words, so that the MARGIN
/// word count names the caret's chapter.
const CHAPTERS: [&str; 3] = ["uno", "due due", "tre tre tre"];
/// The caret offset where the third chapter starts: the text of the first two
/// chapters and the newline after each.
const THIRD_CHAPTER_START: i32 = 12;
/// The only actions the row menu of a one-chapter book may show, and the moves.
const ALLOWED_ACTIONS: [&str; 6] = [
    "win.rename-chapter",
    "win.page-kind",
    "win.move-chapter-up",
    "win.move-chapter-down",
    "win.export-chapter",
    TEST_ACTION,
];

/// Every descendant of `root` that is a `T`, depth first.
fn descendants<T: IsA<gtk::Widget>>(root: &gtk::Widget, found: &mut Vec<T>) {
    let mut child = root.first_child();
    while let Some(widget) = child {
        if let Some(typed) = widget.downcast_ref::<T>() {
            found.push(typed.clone());
        }
        descendants(&widget, found);
        child = widget.next_sibling();
    }
}

/// What the row menu shows: the label of each visible item, in order, and
/// how many separators are visible. (A tracked model button does not report
/// its action name, so items are told apart by their label.)
#[derive(Debug, PartialEq, Eq)]
struct Shown {
    actions: Vec<String>,
    separators: usize,
}

/// The widgets of one book pane that the scenario drives.
struct Pane {
    list: gtk::ListBox,
    popover: gtk::PopoverMenu,
}

impl Pane {
    fn of(root: &gtk::Widget) -> Self {
        let mut lists = Vec::new();
        descendants::<gtk::ListBox>(root, &mut lists);
        let mut popovers = Vec::new();
        descendants::<gtk::PopoverMenu>(root, &mut popovers);
        Self {
            list: lists
                .into_iter()
                .next()
                .expect("the pane has a chapter list"),
            popover: popovers
                .into_iter()
                .next()
                .expect("the pane has a row menu"),
        }
    }

    fn row(&self, index: i32) -> gtk::ListBoxRow {
        self.list
            .row_at_index(index)
            .unwrap_or_else(|| panic!("the list has no row {index}"))
    }

    /// The centre of row `index`, in the coordinates of the list.
    fn centre(&self, index: i32) -> (f64, f64) {
        let bounds = self
            .row(index)
            .compute_bounds(&self.list)
            .expect("the row is laid out");
        (
            f64::from(bounds.x() + bounds.width() / 2.0),
            f64::from(bounds.y() + bounds.height() / 2.0),
        )
    }

    /// What the popover shows now.
    fn shown(&self) -> Shown {
        let mut buttons = Vec::new();
        descendants::<gtk::Widget>(self.popover.upcast_ref(), &mut buttons);
        let actions = buttons
            .iter()
            .filter(|widget| widget.type_().name() == "GtkModelButton" && widget.get_visible())
            .filter_map(|widget| widget.property::<Option<String>>("text"))
            .collect();
        let mut separators = Vec::new();
        descendants::<gtk::Separator>(self.popover.upcast_ref(), &mut separators);
        Shown {
            actions,
            separators: separators.iter().filter(|s| s.get_visible()).count(),
        }
    }

    /// The controllers of the list that are a `T`.
    fn controllers<T: IsA<glib::Object>>(&self) -> Vec<T> {
        let model = self.list.observe_controllers();
        (0..model.n_items())
            .filter_map(|index| model.item(index))
            .filter_map(|object| object.downcast::<T>().ok())
            .collect()
    }

    fn secondary_click(&self, x: f64, y: f64) {
        let clicks = self.controllers::<gtk::GestureClick>();
        let click = clicks
            .iter()
            .find(|click| click.button() == gdk::BUTTON_SECONDARY)
            .expect("the list has a secondary click gesture");
        click.emit_by_name::<()>("pressed", &[&1_i32, &x, &y]);
    }

    fn long_press(&self, x: f64, y: f64) {
        let presses = self.controllers::<gtk::GestureLongPress>();
        let press = presses.first().expect("the list has a long press gesture");
        press.emit_by_name::<()>("pressed", &[&x, &y]);
    }

    /// Runs the action of the shortcut whose trigger names `key`, as that key does.
    fn key(&self, key: &str) {
        let controllers = self.controllers::<gtk::ShortcutController>();
        let shortcut = controllers
            .iter()
            .flat_map(|controller| (0..controller.n_items()).filter_map(|i| controller.item(i)))
            .filter_map(|object| object.downcast::<gtk::Shortcut>().ok())
            .find(|shortcut| {
                shortcut
                    .trigger()
                    .is_some_and(|trigger| trigger.to_str().contains(key))
            })
            .unwrap_or_else(|| panic!("no list shortcut has the trigger {key}"));
        let action = shortcut.action().expect("the shortcut has an action");
        assert!(
            action.activate(gtk::ShortcutActionFlags::empty(), &self.list, None),
            "the {key} shortcut did not run"
        );
    }

    fn close_menu(&self) {
        self.popover.popdown();
        run_loop_for(Duration::from_millis(60));
    }
}

fn dump(widget: &gtk::Widget, depth: usize) {
    eprintln!(
        "{:indent$}{} visible={} mapped={}",
        "",
        widget.type_().name(),
        widget.is_visible(),
        widget.is_mapped(),
        indent = depth * 2
    );
    let mut child = widget.first_child();
    while let Some(c) = child {
        dump(&c, depth + 1);
        child = c.next_sibling();
    }
}

/// Opens the BOOK pane if it is closed and waits until its rows are laid out.
///
/// The split view's own flag changes at once; the layout of the rows follows
/// the opening animation and needs frames.
fn open_book_pane(window: &adw::ApplicationWindow, root: &gtk::Widget, pane: &Pane) {
    let split = root
        .ancestor(adw::OverlaySplitView::static_type())
        .and_downcast::<adw::OverlaySplitView>()
        .expect("the BOOK pane is the sidebar of a split view");
    if !split.shows_sidebar() {
        window
            .lookup_action("toggle-book-pane")
            .expect("the window toggles the BOOK pane")
            .activate(None);
    }
    let started = std::time::Instant::now();
    while pane.row(0).height() == 0 {
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "timed out waiting for the BOOK rows to be laid out"
        );
        run_loop_for(Duration::from_millis(20));
    }
}

/// The labels the menu shows for these actions: the shortcut table's label for a
/// window action, and the test entry's own label.
fn actions(names: &[&str]) -> Vec<String> {
    names
        .iter()
        .map(|name| {
            if *name == TEST_ACTION {
                return TEST_LABEL.to_owned();
            }
            if *name == "win.delete-chapter" {
                // The row names the command by its result (mockup 08).
                return gettextrs::gettext("Move to Darlings");
            }
            let row = SHORTCUTS
                .iter()
                .find(|row| row.action == *name)
                .unwrap_or_else(|| panic!("{name} is not an action of the shortcut table"));
            (row.label)()
        })
        .collect()
}

/// Runs the scenario on the open workspace. Prints nothing; a failed check panics.
pub(super) fn run(window: &adw::ApplicationWindow, state: &Rc<Workspace>) {
    window.set_default_size(1400, 800);
    window.present();
    open_chapters(state, "Il ponte", &CHAPTERS);
    let editor = state.current.borrow().clone().expect("the book opened");
    let page = editor.page();
    let pane = Pane::of(page.book_pane.widget());
    open_book_pane(window, page.book_pane.widget(), &pane);
    let buffer = editor.view().buffer();
    let place_caret_in_first_chapter = || {
        buffer.place_cursor(&buffer.start_iter());
        // A click on row 1: the caret goes to chapter 1 by the pane's own path.
        pane.list.select_row(Some(&pane.row(0)));
        pane.list
            .emit_by_name::<()>("row-activated", &[&pane.row(0)]);
        let started = std::time::Instant::now();
        while pane.list.selected_row().map(|row| row.index()) != Some(0) {
            assert!(
                started.elapsed() < Duration::from_secs(5),
                "timed out waiting for the BOOK pane to follow the caret to chapter 1 (selected {:?}, cursor {})",
                pane.list.selected_row().map(|row| row.index()),
                buffer.cursor_position()
            );
            run_loop_for(Duration::from_millis(20));
        }
    };

    // The first row cannot move up and the last cannot move down: absent, not insensitive.
    // Rename is on every row, in its own group: one separator before the moves.
    for (index, expected) in [
        (
            0,
            actions(&[
                "win.rename-chapter",
                "win.page-kind",
                "win.move-chapter-down",
                "win.export-chapter",
                "win.delete-chapter",
            ]),
        ),
        (
            1,
            actions(&[
                "win.rename-chapter",
                "win.page-kind",
                "win.move-chapter-up",
                "win.move-chapter-down",
                "win.export-chapter",
                "win.delete-chapter",
            ]),
        ),
        (
            2,
            actions(&[
                "win.rename-chapter",
                "win.page-kind",
                "win.move-chapter-up",
                "win.export-chapter",
                "win.delete-chapter",
            ]),
        ),
    ] {
        place_caret_in_first_chapter();
        let (x, y) = pane.centre(index);
        pane.secondary_click(x, y);
        run_loop_for(Duration::from_millis(100));
        if pane.shown().actions != expected {
            dump(pane.popover.upcast_ref(), 0);
        }
        assert_eq!(pane.shown().actions, expected, "row {index} of three");
        assert_eq!(
            pane.shown().separators,
            3,
            "four groups have three separators"
        );
        pane.close_menu();
    }

    // Every gesture opens the menu on row 3, moves the caret there and lists the same entries.
    let on_third_row = |how: &str| {
        run_loop_for(Duration::from_millis(100));
        assert!(pane.popover.is_visible(), "{how}: the menu did not open");
        assert!(
            buffer.cursor_position() >= THIRD_CHAPTER_START,
            "{how}: the caret stayed outside chapter 3"
        );
        assert_eq!(
            pane.list.selected_row().map(|row| row.index()),
            Some(2),
            "{how}: row 3 is not selected"
        );
        assert_eq!(
            pane.shown().actions,
            actions(&[
                "win.rename-chapter",
                "win.page-kind",
                "win.move-chapter-up",
                "win.export-chapter",
                "win.delete-chapter",
            ]),
            "{how}: the entries differ"
        );
        pane.close_menu();
    };
    let (x, y) = pane.centre(2);
    place_caret_in_first_chapter();
    pane.secondary_click(x, y);
    on_third_row("secondary click");
    place_caret_in_first_chapter();
    pane.long_press(x, y);
    on_third_row("long press");
    for key in ["Menu", "F10"] {
        place_caret_in_first_chapter();
        assert!(pane.row(2).grab_focus(), "row 3 takes the focus");
        run_loop_for(Duration::from_millis(100));
        pane.key(key);
        on_third_row(key);
    }

    // The empty area below the last row opens no menu and moves nothing.
    place_caret_in_first_chapter();
    let last = pane.row(2).compute_bounds(&pane.list).expect("laid out");
    let below = f64::from(last.y() + last.height()) + 8.0;
    assert!(
        pane.list.row_at_y(below as i32).is_none(),
        "the point below the last row is on a row"
    );
    pane.secondary_click(x, below);
    run_loop_for(Duration::from_millis(100));
    assert!(
        !pane.popover.is_visible(),
        "a click on empty space opened the menu"
    );
    assert_eq!(pane.list.selected_row().map(|row| row.index()), Some(0));

    // A module's entry joins the export group in its place and goes with its owner.
    page.hosts
        .register(
            "row-menu.export",
            HostItem::Menu(MenuEntry {
                id: TEST_ENTRY,
                owner: TEST_OWNER,
                order: 100,
                label: || TEST_LABEL.to_owned(),
                action: TEST_ACTION,
                target: None,
                accelerator: None,
                hide_when_disabled: false,
                books: Books::Any,
            }),
        )
        .expect("the test entry registers");
    let (x, y) = pane.centre(1);
    pane.secondary_click(x, y);
    run_loop_for(Duration::from_millis(100));
    assert_eq!(
        pane.shown(),
        Shown {
            actions: actions(&[
                "win.rename-chapter",
                "win.page-kind",
                "win.move-chapter-up",
                "win.move-chapter-down",
                "win.export-chapter",
                TEST_ACTION,
                "win.delete-chapter",
            ]),
            separators: 3,
        },
        "the entry joins Export Chapter… in the export group"
    );
    pane.close_menu();
    assert_eq!(page.hosts.remove_owner(TEST_OWNER), 1);
    pane.secondary_click(x, y);
    run_loop_for(Duration::from_millis(100));
    assert_eq!(
        pane.shown().separators,
        3,
        "the removed entry changed the groups"
    );
    assert!(!pane.shown().actions.iter().any(|name| name == TEST_LABEL));
    pane.close_menu();
    drop((pane, buffer, editor));
    crate::ui::smoke::return_to_library(state);

    one_chapter_book(state);
}

/// A book of one chapter: its row can neither move up nor down, so the menu
/// holds nothing of the order group.
fn one_chapter_book(state: &Rc<Workspace>) {
    open_chapters(state, "La diga", &["uno"]);
    let editor = state.current.borrow().clone().expect("the book opened");
    let page = editor.page();
    let pane = Pane::of(page.book_pane.widget());
    let (x, y) = pane.centre(0);
    pane.secondary_click(x, y);
    run_loop_for(Duration::from_millis(100));
    let shown = pane.shown();
    assert_eq!(shown.separators, 1, "Export Chapter… stands apart");
    assert_eq!(
        shown.actions,
        actions(&["win.rename-chapter", "win.page-kind", "win.export-chapter"]),
        "a one-chapter menu holds no moves"
    );
    let allowed = actions(&ALLOWED_ACTIONS);
    let moves = actions(&["win.move-chapter-up", "win.move-chapter-down"]);
    for label in &shown.actions {
        assert!(
            allowed.contains(label) && !moves.contains(label),
            "{label} is in the menu of a one-chapter book"
        );
    }
    pane.close_menu();
    drop((pane, editor));
    crate::ui::smoke::return_to_library(state);
}
