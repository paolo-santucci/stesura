//! Changes made to the library by another program: a sync client, another computer.
//!
//! No notice comes for them in a folder of the document portal, so the shelf asks:
//! when the window is active again, and at intervals while it is.

use std::rc::Rc;
use std::time::Duration;

use gtk::prelude::*;
use gtk::{gio, glib};

use super::Shown;
use crate::ui::window::Workspace;

const INTERVAL: Duration = Duration::from_secs(20);

pub(super) fn install(state: &Rc<Workspace>, window: &adw::ApplicationWindow) {
    let weak = Rc::downgrade(state);
    window.connect_is_active_notify(move |window| {
        if let Some(state) = weak.upgrade().filter(|_| window.is_active()) {
            look_again(&state);
        }
    });
    let weak = Rc::downgrade(state);
    glib::timeout_add_local(INTERVAL, move || {
        let Some(state) = weak.upgrade() else {
            return glib::ControlFlow::Break;
        };
        let window = state.window.upgrade();
        if window.is_some_and(|window| window.is_active()) {
            look_again(&state);
        }
        glib::ControlFlow::Continue
    });
}

/// Reads the library away from the main thread and shows it when it differs.
fn look_again(state: &Rc<Workspace>) {
    if !state.shelf.page.is_mapped() || state.shelf.is_busy() {
        return;
    }
    let (library, has_names) = (state.library.clone(), state.has_pen_names());
    let weak = Rc::downgrade(state);
    glib::spawn_future_local(async move {
        let read = gio::spawn_blocking(move || {
            let (shown, fault) = Shown::read(&library, has_names).ok()?;
            // A file that is being written by the other program: the next round reads it.
            fault.is_none().then_some(shown)
        });
        let (Ok(Some(found)), Some(state)) = (read.await, weak.upgrade()) else {
            return;
        };
        let differs = state.shelf.shown.borrow().as_ref() != Some(&found);
        // A name being typed or a menu being read must not lose its tile; the next
        // round comes soon.
        if differs && state.shelf.page.is_mapped() && !state.shelf.is_busy() {
            state.show_library(found);
        } else {
            state
                .shelf
                .count_words(&state.library, state.features.enabled("goals"));
        }
    });
}
