//! The open book changed by another program: a sync client, an editor, another computer
//! (STO-04, LIB-06).
//!
//! No notice comes for a change made outside a folder of the document portal, so the
//! book is asked: when the window is active again, and at intervals while it is. Only a
//! book with nothing left to save is read again; the save of the others finds the
//! change itself and keeps both versions.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use gettextrs::gettext;
use gtk::prelude::*;
use gtk::{gio, glib};
use stesura_core::storage::BookStamp;
use uuid::Uuid;

use super::window::Workspace;

const INTERVAL: Duration = Duration::from_secs(10);

/// What the last look at the files of the open book saw.
#[derive(Default)]
pub(super) struct Seen {
    book: RefCell<Option<(Uuid, BookStamp)>>,
    /// One look at a time: a slow disk must not gather them.
    looking: Cell<bool>,
}

/// Watches the open book for as long as `window` lives.
pub(super) fn install(state: &Rc<Workspace>, window: &adw::ApplicationWindow) {
    let seen = Rc::new(Seen::default());
    let (weak, again) = (Rc::downgrade(state), Rc::clone(&seen));
    window.connect_is_active_notify(move |window| {
        if let Some(state) = weak.upgrade().filter(|_| window.is_active()) {
            look(&state, &again);
        }
    });
    let weak = Rc::downgrade(state);
    glib::timeout_add_local(INTERVAL, move || {
        let Some(state) = weak.upgrade() else {
            return glib::ControlFlow::Break;
        };
        let window = state.window.upgrade();
        if window.is_some_and(|window| window.is_active()) {
            look(&state, &seen);
        }
        glib::ControlFlow::Continue
    });
}

/// Compares the files with the last look, and with the book when they differ: most
/// differences are the saves of Stesura.
pub(super) fn look(state: &Rc<Workspace>, seen: &Rc<Seen>) {
    let Some(editor) = state.current.borrow().clone() else {
        return;
    };
    let Some(check) = editor.session().borrow().disk_check() else {
        return;
    };
    if state.closing.get() || seen.looking.replace(true) {
        return;
    }
    let (id, library) = (editor.id, state.library_of(editor.id));
    drop(editor);
    let before = seen.book.borrow().clone();
    let (weak, seen) = (Rc::downgrade(state), Rc::clone(seen));
    glib::spawn_future_local(async move {
        let found = gio::spawn_blocking(move || {
            let stamp = library.book_stamp(id).ok()?;
            let is_as_seen = before.is_some_and(|(book, last)| book == id && last == stamp);
            Some((!is_as_seen && check.finds_another_version(), stamp))
        });
        let found = found.await;
        seen.looking.set(false);
        let (Ok(Some((differs, stamp))), Some(state)) = (found, weak.upgrade()) else {
            return;
        };
        if differs {
            state.read_again(id);
        } else {
            seen.book.replace(Some((id, stamp)));
        }
    });
}

impl Workspace {
    /// Opens book `id` again, as it is on disk now, at the place the author left.
    fn read_again(self: &Rc<Self>, id: Uuid) {
        let is_open = |editor: &Rc<super::book_editor::BookEditor>| {
            // The author may have written while the files were read.
            editor.id == id && editor.session().borrow().disk_check().is_some()
        };
        if self.closing.get() || !self.current.borrow().as_ref().is_some_and(is_open) {
            return;
        }
        self.close_book(move |state| {
            state.show_shelf(Some(id));
            state.open_book(id);
            state.tell(&gettext(
                "Another program changed this book: this is the new version",
            ));
        });
    }
}
