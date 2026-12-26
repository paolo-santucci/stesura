//! The `--smoke` run of the binary on a synthetic library.

mod alignment;
mod author_tools;
mod bookshelf;
#[cfg(feature = "cards")]
mod cards;
mod continuous_editor;
mod editor_modules;
mod failure;
mod fast_input;
mod hosts;
pub(super) mod keyboard;
mod launch;
mod locale_check;
mod new_page;
mod output;
mod page_look;
#[cfg(feature = "page-views")]
mod page_views;
mod preferences;
#[cfg(feature = "fixture")]
mod recovery;
mod save_failure;
mod spelling;
mod start;
mod structure;

use super::window::{build_window, Workspace};
use adw::prelude::*;
use failure as failure_smoke;
use gtk::{gio, glib};
pub use keyboard::run as keyboard_smoke;
pub(crate) use locale_check::run as check_italian_locale;
#[cfg(feature = "fixture")]
use recovery::recovery_smoke;
use std::rc::Rc;
use std::time::{Duration, Instant};
use stesura_core::storage::Library;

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

pub fn smoke() -> Result<(), Box<dyn std::error::Error>> {
    adw::init()?;
    let root = tempfile::tempdir()?;
    let app = adw::Application::builder()
        .application_id("io.github.paolosantucci.Stesura.Smoke")
        .flags(gio::ApplicationFlags::NON_UNIQUE)
        .build();
    app.register(None::<&gio::Cancellable>)?;
    let (window, state) = build_window(&app, Library::open(root.path())?);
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
    start::run()?;
    hosts::run();
    alignment::run();
    #[cfg(feature = "fixture")]
    recovery_smoke(&state, root.path(), id)?;
    editor_modules::run_all();
    continuous_editor::run_all();
    fast_input::run_all();
    new_page::run_all();
    author_tools::run_all();
    structure::run_all();
    #[cfg(feature = "cards")]
    cards::run_all();
    output::run_all();
    spelling::run_all();
    save_failure::run_all();
    #[cfg(feature = "page-views")]
    page_views::run_all();
    preferences::run_all();
    page_look::run_all();
    window.close();
    println!("Application smoke: create, native buffer, save, shelf, reopen, exact UTF-8");
    Ok(())
}
