//! Deleting a book: it leaves the shelf at once and the disk when its toast ends, so
//! that Undo has nothing to repair (LIB-04).
//!
//! If the application is stopped in between, the book is still in the library.

use std::rc::Rc;

use gettextrs::{gettext, pgettext};
use gtk::gio;
use gtk::prelude::*;
use uuid::Uuid;

use crate::ui::error_text::message;
use crate::ui::window::Workspace;

/// Seconds the toast stays (bible 6.8, reversible result).
const SECONDS: u32 = 5;

/// A book off the shelf whose toast still offers Undo.
pub(super) struct Leaving {
    pub(super) id: Uuid,
    title: String,
    toast: adw::Toast,
}

impl Workspace {
    /// Takes book `id` off the shelf and offers Undo.
    pub(super) fn delete_book(self: &Rc<Self>, id: Uuid) {
        let Some(details) = self.shelf.details_of(id) else {
            return;
        };
        let title = pgettext("toast", "“{title}” deleted").replace("{title}", &details.title);
        let toast = adw::Toast::builder()
            .title(title)
            .use_markup(false)
            .button_label(gettext("Undo"))
            .timeout(SECONDS)
            .build();
        // The button comes before `dismissed`, which then finds nothing to delete.
        let weak = Rc::downgrade(self);
        toast.connect_button_clicked(move |_| {
            if let Some(state) = weak.upgrade() {
                state.keep_book(id);
            }
        });
        let weak = Rc::downgrade(self);
        toast.connect_dismissed(move |_| {
            if let Some(state) = weak.upgrade() {
                state.remove_from_disk(id);
            }
        });
        let neighbour = self.shelf.neighbour_of(id);
        self.shelf.leaving.borrow_mut().push(Leaving {
            id,
            title: details.title,
            toast: toast.clone(),
        });
        self.clear_recovery();
        self.refresh_library();
        self.shelf.focus_book(neighbour);
        self.toasts.add_toast(toast);
    }

    /// Puts a book that is leaving back on the shelf.
    pub(in crate::ui) fn keep_book(self: &Rc<Self>, id: Uuid) {
        self.shelf.leaving.borrow_mut().retain(|book| book.id != id);
        self.refresh_library();
        self.shelf.focus_book(Some(id));
    }

    /// Ends every toast and removes its book: the window or the library is closing.
    pub(in crate::ui) fn finish_deletions(self: &Rc<Self>) {
        loop {
            // Each `dismissed` removes its own book from the list.
            let Some((id, toast)) = self
                .shelf
                .leaving
                .borrow()
                .first()
                .map(|book| (book.id, book.toast.clone()))
            else {
                return;
            };
            toast.dismiss();
            // A toast that still waits for another one to end may not answer.
            self.remove_from_disk(id);
        }
    }

    /// Moves the book to the trash, or inside the library when there is no trash for
    /// it. When both fail the book is back on the shelf.
    fn remove_from_disk(self: &Rc<Self>, id: Uuid) {
        let mut leaving = self.shelf.leaving.borrow_mut();
        let Some(index) = leaving.iter().position(|book| book.id == id) else {
            return;
        };
        let book = leaving.remove(index);
        drop(leaving);
        let folder = gio::File::for_path(self.library.book_folder(id));
        if folder.trash(gio::Cancellable::NONE).is_ok() {
            return;
        }
        match self.library.set_book_aside(id) {
            Ok(_) => self.tell(
                &gettext("“{title}” is in the folder “deleted-books” of the library")
                    .replace("{title}", &book.title),
            ),
            Err(error) => {
                self.refresh_library();
                self.tell(&message(&error));
            }
        }
    }
}
