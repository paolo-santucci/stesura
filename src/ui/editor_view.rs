//! The manuscript editor: loading a book, status, autosave and saving.

use super::error_text::message;
use super::window::Workspace;
use super::{tr, tr_message};
use adw::prelude::*;
use gtk::glib;
use std::rc::Rc;
use std::time::Duration;
use stesura_core::storage::OpenedBook;

impl Workspace {
    pub(super) fn enter_book(&self, book: OpenedBook) -> stesura_core::Result<()> {
        let prose = book.prose()?;
        let title = book.manifest.book.title.clone();
        let buffer = self.editor.buffer();
        buffer.set_enable_undo(false);
        buffer.set_text(&prose);
        buffer.set_enable_undo(true);
        buffer.place_cursor(&buffer.start_iter());
        buffer.set_modified(false);
        self.title.set_title(&title);
        self.title.set_subtitle("");
        *self.current.borrow_mut() = Some(book);
        self.stack.set_visible_child_name("manuscript");
        self.update_status(&prose);
        self.editor.grab_focus();
        Ok(())
    }

    fn update_status(&self, prose: &str) {
        self.editor_status.set_text(&format!(
            "{} {} · {}",
            prose.split_whitespace().count(),
            tr("words", "parole"),
            tr("Saved", "Salvato"),
        ));
        self.retry.set_visible(false);
    }

    pub(super) fn schedule(self: &Rc<Self>) {
        if self.current.borrow().is_none() {
            return;
        }
        if let Some(id) = self.pending.borrow_mut().take() {
            id.remove();
        }
        self.editor_status
            .set_text(tr("Unsaved changes", "Modifiche da salvare"));
        let weak = Rc::downgrade(self);
        let id = glib::timeout_add_local_once(Duration::from_millis(800), move || {
            if let Some(state) = weak.upgrade() {
                state.pending.borrow_mut().take();
                state.flush();
            }
        });
        *self.pending.borrow_mut() = Some(id);
    }

    pub(super) fn flush(&self) -> bool {
        if let Some(id) = self.pending.borrow_mut().take() {
            id.remove();
        }
        let buffer = self.editor.buffer();
        let mut current = self.current.borrow_mut();
        let Some(book) = current.as_mut() else {
            return true;
        };
        let text = buffer.text(&buffer.start_iter(), &buffer.end_iter(), true);
        match self.library.save(book, &text) {
            Ok(()) => {
                buffer.set_modified(false);
                self.update_status(&text);
                true
            }
            Err(error) => {
                self.editor_status.set_text(&format!(
                    "{}: {}",
                    tr("Not saved", "Non salvato"),
                    tr_message(message(&error)),
                ));
                self.retry.set_visible(true);
                false
            }
        }
    }
}
