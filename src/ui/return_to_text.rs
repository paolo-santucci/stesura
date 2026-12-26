//! Escape goes back to the text from wherever the author is (NAT-04, BEN-18).
//!
//! Popovers, menus and dialogs close with their own Escape and give the focus
//! back by themselves. What is left is the window around the page: the panes, the
//! header, the corner status and the other views.

use std::rc::Rc;

use gtk::prelude::*;
use gtk::{gdk, glib};

use super::book_editor::BookEditor;

/// Lets Escape return to the text of `editor`, with the caret where it was.
///
/// The key is taken after every widget below had it, so a field, an input method
/// or a drag that uses Escape keeps it. On the page itself it does nothing.
pub(super) fn install(editor: &Rc<BookEditor>) {
    let keys = gtk::EventControllerKey::new();
    let weak = Rc::downgrade(editor);
    keys.connect_key_pressed(move |_, key, _, _| {
        let Some(editor) = weak.upgrade() else {
            return glib::Propagation::Proceed;
        };
        let on_page = editor.shows_manuscript() && editor.surface().text().has_focus();
        if key != gdk::Key::Escape || on_page {
            return glib::Propagation::Proceed;
        }
        editor.show_manuscript();
        editor.page().area.grab_focus();
        glib::Propagation::Stop
    });
    editor.page().project.widget().add_controller(keys);
}
