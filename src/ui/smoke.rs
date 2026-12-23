//! The `--smoke` run of the binary on a synthetic library.

mod continuous_editor;
mod failure;
pub(super) mod keyboard;
mod locale_check;
mod projected_group;
#[cfg(feature = "fixture")]
mod recovery;
mod save_failure;

use super::window::build_window;
use adw::prelude::*;
use failure as failure_smoke;
use gtk::gio;
pub use keyboard::run as keyboard_smoke;
pub(crate) use locale_check::run as check_italian_locale;
use projected_group as projected_group_smoke;
#[cfg(feature = "fixture")]
use recovery::recovery_smoke;
use stesura_core::storage::Library;

pub fn smoke() -> Result<(), Box<dyn std::error::Error>> {
    adw::init()?;
    let root = tempfile::tempdir()?;
    let app = adw::Application::builder()
        .application_id("io.github.paolo_santucci.Stesura.Smoke")
        .flags(gio::ApplicationFlags::NON_UNIQUE)
        .build();
    app.register(None::<&gio::Cancellable>)?;
    let (window, state) = build_window(&app, Library::open(root.path())?);
    state.shelf.entry.set_text("Il ponte");
    state.create_book();
    assert_eq!(
        state.stack.visible_child_name().as_deref(),
        Some("manuscript")
    );
    let id = state.current.borrow().as_ref().unwrap().manifest.book.id;
    let buffer = state.editor.view.buffer();
    let prose = "Elisa arrivò.\n«Sono qui». 🌱";
    buffer.begin_user_action();
    buffer.insert_at_cursor(prose);
    buffer.end_user_action();
    assert!(state.flush());
    state.shelf();
    assert_eq!(state.stack.visible_child_name().as_deref(), Some("library"));
    state.open_book(id);
    assert_eq!(
        buffer.text(&buffer.start_iter(), &buffer.end_iter(), true),
        prose
    );
    assert_eq!(Library::open(root.path())?.load(id)?.prose()?, prose);
    state.shelf();
    failure_smoke::run(&app)?;
    #[cfg(feature = "fixture")]
    recovery_smoke(&state, root.path(), id)?;
    projected_group_smoke::run(&state.library)?;
    continuous_editor::run_all();
    save_failure::run_all();
    window.close();
    println!("Application smoke: create, native buffer, save, shelf, reopen, exact UTF-8");
    Ok(())
}
