//! Commands that wait for the signal that asked for them, and for nothing else.
//!
//! A command that writes the book, moves the caret or moves the focus cannot run
//! inside the signal of the buffer or of the widget that asked for it. A plain
//! idle is too late: its priority is below that of input and of drawing, so on a
//! busy computer the keys typed next arrive first. They would then write in the
//! place the command is about to leave, or change the text the command was asked
//! about.

use gtk::glib;

/// Runs `command` once the current signal has ended, before the next key, click
/// or frame. Commands run in the order they were asked for.
///
/// Main thread only. Work that only shows the state of the book, and may be late,
/// belongs on a plain idle instead: here it would hold up the typing.
pub(super) fn run(command: impl FnOnce() + 'static) {
    let mut command = Some(command);
    glib::idle_add_local_full(glib::Priority::HIGH, move || {
        if let Some(command) = command.take() {
            command();
        }
        glib::ControlFlow::Break
    });
}
