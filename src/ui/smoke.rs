//! The `--smoke` run of the binary on a synthetic library.

mod alignment;
mod author_tools;
mod bookshelf;
#[cfg(feature = "cards")]
mod cards;
#[cfg(feature = "chapter-notes")]
mod chapter_notes;
mod closed_book;
mod continuous_editor;
#[cfg(feature = "covers")]
mod covers;
mod editor_modules;
mod email_draft;
mod export_pages;
mod failure;
mod fast_input;
mod find;
#[cfg(feature = "focus-mode")]
mod focus_mode;
mod footnotes;
#[cfg(feature = "goals")]
mod goals;
mod hosts;
pub(super) mod keyboard;
mod launch;
#[cfg(feature = "litrpg")]
mod litrpg;
mod locale_check;
mod manuscript_import;
#[cfg(feature = "more-exports")]
mod more_exports;
mod neo_import;
mod new_page;
mod output;
mod page_kinds;
mod page_look;
#[cfg(feature = "page-views")]
mod page_views;
#[cfg(feature = "pen-names")]
mod pen_names;
#[cfg(feature = "poetry")]
mod poetry;
mod preferences;
#[cfg(feature = "alignment-fonts")]
mod prose_alignment;
#[cfg(feature = "read-aloud")]
mod read_aloud;
#[cfg(feature = "fixture")]
mod recovery;
mod rename_notice;
mod save_failure;
#[cfg(feature = "screenplay")]
mod screenplay;
mod snapshots;
mod spelling;
mod start;
mod structure;
#[cfg(feature = "vim-keys")]
mod vim_keys;

use super::window::{build_window_with, Workspace};
use adw::prelude::*;
use failure as failure_smoke;
use gtk::{gio, glib};
pub use keyboard::run as keyboard_smoke;
pub(crate) use locale_check::run as check_italian_locale;
#[cfg(feature = "fixture")]
use recovery::recovery_smoke;
use std::rc::Rc;
use std::time::{Duration, Instant};
use stesura_core::storage::{DeviceSettings, Library};

/// How long a smoke waits for a book to close before it fails.
const CLOSE_WAIT: Duration = Duration::from_secs(10);

/// Returns to the library and runs the main loop until the open book has
/// closed, which waits for its text to be durable.
///
/// On a slow disk the application stops waiting after `CLOSE_BUDGET` and asks
/// whether to discard the text. The smoke then answers Cancel and asks again.
///
/// # Panics
/// When the book is still open after [`CLOSE_WAIT`].
pub(super) fn return_to_library(state: &Rc<Workspace>) {
    state.return_to_library();
    let context = glib::MainContext::default();
    let started = Instant::now();
    while state.current.borrow().is_some() {
        assert!(started.elapsed() < CLOSE_WAIT, "the book did not close");
        if !state.closing.get() {
            let window = state.window.upgrade();
            if let Some(question) = window.and_then(|window| window.visible_dialog()) {
                question.force_close();
            }
            state.return_to_library();
        }
        context.iteration(false);
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// A window on `library` with the settings of a first start, in a folder of their own
/// that goes with the window: a scenario never sees or changes those of the person
/// who runs it.
///
/// # Panics
/// Without a temporary folder.
pub(super) fn scenario_window(
    app: &adw::Application,
    library: Library,
) -> (adw::ApplicationWindow, Rc<Workspace>) {
    let folder = tempfile::tempdir().expect("a folder for the settings");
    let device = DeviceSettings::at(folder.path().to_path_buf());
    let (window, state) = build_window_with(app, library, device);
    window.connect_destroy(move |_| {
        // Held until now, so that the folder is there for as long as the window.
        let _ = &folder;
    });
    (window, state)
}

pub fn smoke() -> Result<(), Box<dyn std::error::Error>> {
    // Before GTK starts a thread: the smoke never makes the computer speak.
    #[cfg(feature = "read-aloud")]
    let speech = read_aloud::silence_the_computer()?;
    adw::init()?;
    let root = tempfile::tempdir()?;
    let app = adw::Application::builder()
        .application_id("io.github.paolo_santucci.Stesura.Smoke")
        .flags(gio::ApplicationFlags::NON_UNIQUE)
        .build();
    app.register(None::<&gio::Cancellable>)?;
    let (window, state) = scenario_window(&app, Library::open(root.path())?);
    state.create_book();
    assert_eq!(
        state.stack.visible_child_name().as_deref(),
        Some("manuscript")
    );
    let editor = state.current.borrow().clone().unwrap();
    let id = editor.id;
    let prose = "Elisa arrivò.\n«Sono qui». 🌱";
    let buffer = editor.view().buffer();
    let mut at = buffer.end_iter();
    assert!(buffer.insert_interactive(&mut at, prose, true));
    drop(editor);
    return_to_library(&state);
    assert_eq!(state.stack.visible_child_name().as_deref(), Some("library"));
    // The book opens again, and again: opening does not depend on the first time.
    for _ in 0..2 {
        state.open_book(id);
        let editor = state.current.borrow().clone().unwrap();
        let buffer = editor.view().buffer();
        assert_eq!(
            buffer.text(&buffer.start_iter(), &buffer.end_iter(), true),
            prose
        );
        drop(editor);
        return_to_library(&state);
    }
    assert_eq!(Library::open(root.path())?.load(id)?.prose()?, prose);
    failure_smoke::run(&app)?;
    launch::run()?;
    bookshelf::run(&app)?;
    rename_notice::run(&app)?;
    neo_import::run(&app)?;
    manuscript_import::run(&app)?;
    start::run()?;
    hosts::run();
    alignment::run();
    #[cfg(feature = "fixture")]
    recovery_smoke(&state, root.path(), id)?;
    editor_modules::run_all();
    continuous_editor::run_all();
    fast_input::run_all();
    new_page::run_all();
    closed_book::run_all();
    page_kinds::run_all();
    author_tools::run_all();
    footnotes::run_all();
    #[cfg(feature = "poetry")]
    poetry::run_all();
    #[cfg(feature = "chapter-notes")]
    chapter_notes::run_all();
    snapshots::run_all();
    structure::run_all();
    #[cfg(feature = "cards")]
    cards::run_all();
    output::run_all();
    export_pages::run_all();
    email_draft::run_all();
    spelling::run_all();
    find::run_all();
    save_failure::run_all();
    #[cfg(feature = "page-views")]
    page_views::run_all();
    #[cfg(feature = "focus-mode")]
    focus_mode::run_all();
    #[cfg(feature = "alignment-fonts")]
    prose_alignment::run_all();
    #[cfg(feature = "litrpg")]
    litrpg::run_all();
    #[cfg(feature = "read-aloud")]
    read_aloud::run_all(speech.path());
    #[cfg(feature = "screenplay")]
    screenplay::run_all();
    #[cfg(feature = "vim-keys")]
    vim_keys::run_all();
    #[cfg(feature = "goals")]
    goals::run_all();
    #[cfg(feature = "more-exports")]
    more_exports::run_all();
    #[cfg(feature = "covers")]
    covers::run_all();
    #[cfg(feature = "pen-names")]
    pen_names::run_all();
    preferences::run_all();
    page_look::run_all();
    window.close();
    println!("Application smoke: create, native buffer, save, shelf, reopen, exact UTF-8");
    Ok(())
}
