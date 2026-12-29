//! Smoke scenario of a book that is closed: nothing of it stays in memory.
//!
//! A book holds its text, its history, its page and the thread that saves it. The
//! window lives as long as the application, so a book that stays after its close adds
//! up with every book the author opens. A widget stays when something it calls holds
//! it, directly or through what it shows. Nothing is printed, so the golden output
//! does not change; a failed check panics.

use std::collections::BTreeMap;
use std::rc::{Rc, Weak};
use std::time::Duration;

use adw::prelude::*;
use gtk::{gio, glib};

use super::continuous_editor::{
    act, assert_no_toolkit_warnings, commit, descendants, end_group, run_loop_for, settle,
    wait_until, Rig,
};
use crate::ui::book_editor::BookEditor;
use crate::ui::feature_state::ToggleContext;

/// What opens something of its own over the page.
const COMMANDS: &[&str] = &[
    "find",
    "go-to",
    "rename-chapter",
    "page-kind",
    "placeholder",
    #[cfg(feature = "footnotes")]
    "footnote",
];

/// Runs the scenarios.
///
/// # Panics
/// When something of a closed book is still alive, and when GTK logged a warning.
pub(super) fn run_all() {
    let app = adw::Application::builder()
        .application_id("io.github.paolo_santucci.Stesura.SmokeClosedBook")
        .flags(gio::ApplicationFlags::NON_UNIQUE)
        .build();
    app.register(None::<&gio::Cancellable>)
        .expect("the smoke application registers");
    let rig = Rig::with_defaults(&app);
    rig.window.present();
    leaves_nothing(&rig, "a book that was only read", |_| {});
    turn_on_the_modules(&rig);
    // Twice: what a book leaves must not depend on the one before.
    for _ in 0..2 {
        leaves_nothing(&rig, "a book that was worked on", |editor| {
            work_on(&rig, editor);
        });
    }
    rig.finish();
    assert_no_toolkit_warnings();
}

/// Turns on every module of this build, which adds its views and layouts to the book.
fn turn_on_the_modules(rig: &Rig) {
    let ids: Vec<&'static str> = rig
        .state
        .features
        .registry()
        .descriptors()
        .iter()
        .map(|f| f.id)
        .collect();
    for id in ids {
        let context = ToggleContext {
            library: &rig.state.library,
            window: &rig.window,
            app: &rig.state.app,
            hosts: None,
        };
        let saved = rig.state.features.set(id, true, &context);
        saved.expect("the switch is saved");
    }
}

/// Writes in the book, a footnote too, shows each view and layout, and opens what opens over the page.
fn work_on(rig: &Rig, editor: &Rc<BookEditor>) {
    commit(editor, "Qui ");
    let chapter = editor.session().borrow().manifest().chapters[0].id;
    super::footnotes::add(editor, chapter, 3, "Una nota.");
    end_group(editor);
    let hosts = &editor.page().hosts;
    for command in COMMANDS {
        act(&rig.window, command);
        settle();
    }
    for id in hosts.views.ids().into_iter().rev() {
        hosts.views.show(id);
        settle();
    }
    for id in hosts.pages.ids() {
        hosts.pages.show(id);
        settle();
    }
    #[cfg(feature = "cards")]
    super::cards::use_the_board(rig);
}

/// Opens a book, does `work` in it and closes it: its editor, its page, every widget
/// of the page and its text are gone.
pub(super) fn leaves_nothing(rig: &Rig, what: &str, work: impl FnOnce(&Rc<BookEditor>)) {
    let (editor, _) = rig.open(&["Elisa attraversò il ponte.", "Il secondo."]);
    work(&editor);
    let held: Weak<BookEditor> = Rc::downgrade(&editor);
    let buffer = editor.view().buffer().downgrade();
    let widgets: Vec<(String, glib::WeakRef<gtk::Widget>)> = {
        let page = editor.page().project.widget().upcast_ref();
        // The button back to the library is the window's, and goes to the next book.
        let back = rig.state.back.upcast_ref::<gtk::Widget>();
        let of_book = descendants(page)
            .into_iter()
            .filter(|widget| widget != back && !widget.is_ancestor(back));
        let inside = of_book.map(|widget| {
            let name = format!("{} ({})", widget.type_().name(), widget.widget_name());
            (name, widget.downgrade())
        });
        inside
            .chain([("the page".to_owned(), page.downgrade())])
            .collect()
    };
    assert!(widgets.len() > 100, "the page of {what} was looked at");
    drop(editor);
    super::return_to_library(&rig.state);
    assert!(held.upgrade().is_none(), "the editor of {what} is gone");

    // The stack lets a page go at the end of its transition.
    let alive = || {
        let mut alive: BTreeMap<&str, usize> = BTreeMap::new();
        for (name, widget) in &widgets {
            if widget.upgrade().is_some() {
                *alive.entry(name).or_default() += 1;
            }
        }
        alive
    };
    for _ in 0..20 {
        if alive().is_empty() {
            break;
        }
        run_loop_for(Duration::from_millis(50));
    }
    let left = alive();
    assert!(left.is_empty(), "widgets of {what} are alive: {left:?}");
    wait_until("the text goes with the page", || buffer.upgrade().is_none());
}
