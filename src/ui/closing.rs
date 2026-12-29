//! The standard keys that end a window or the application: Ctrl+W and Ctrl+Q (HIG,
//! keyboard shortcuts).
//!
//! Both ask the window to close, as its button does, so an open book is written, or
//! the author chooses, before anything goes away (FR-68). Every window of the
//! application has them, that of the first start too. Under a dialog neither acts:
//! `AdwDialog` keeps the keys of the application to itself, and Esc closes it.

use adw::prelude::*;
use gtk::gio;

use super::accelerators::SHORTCUTS;

/// The action of GTK that closes the window with the focus.
pub(super) const CLOSE_WINDOW: &str = "window.close";
/// The action that ends the application.
pub(super) const QUIT: &str = "app.quit";

/// Adds the action and the two keys to `app`. The keys are those of the shortcut table.
pub(super) fn install(app: &adw::Application) {
    let quit = gio::SimpleAction::new("quit", None);
    let weak = app.downgrade();
    quit.connect_activate(move |_, _| {
        let Some(app) = weak.upgrade() else {
            return;
        };
        // Not `GApplication::quit`, which would not ask the windows: the last one that
        // closes ends the application, and one that waits for its book keeps it.
        for window in app.windows() {
            window.close();
        }
    });
    app.add_action(&quit);
    for entry in SHORTCUTS
        .iter()
        .filter(|entry| [CLOSE_WINDOW, QUIT].contains(&entry.action))
    {
        app.set_accels_for_action(entry.action, entry.accelerators);
    }
}
