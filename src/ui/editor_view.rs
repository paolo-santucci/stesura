//! The manuscript editor: loading a book, status, autosave and saving.

use super::error_text::message;
use super::style::margin;
use super::tr;
use super::window::Workspace;
use adw::prelude::*;
use gtk::glib;
use std::rc::Rc;
use std::time::Duration;
use stesura_core::storage::OpenedBook;

/// Idle time after the last change before the manuscript is saved.
const AUTOSAVE_DELAY: Duration = Duration::from_millis(800);

/// The widgets of the manuscript page that the workspace updates or connects.
pub(super) struct EditorWidgets {
    pub(super) view: gtk::TextView,
    pub(super) status: gtk::Label,
    pub(super) retry: gtk::Button,
    pub(super) back: gtk::Button,
}

impl EditorWidgets {
    /// Builds the editor and returns it with the page that shows it. Signals are
    /// connected by the window composition, which owns the workspace.
    pub(super) fn build() -> (Self, gtk::Box) {
        let view = manuscript_view();
        let editor_scroll = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .vexpand(true)
            .child(&view)
            .build();
        let clamp = adw::Clamp::builder()
            .maximum_size(720)
            .child(&editor_scroll)
            .vexpand(true)
            .build();
        let status = gtk::Label::new(None);
        status.set_wrap(true);
        status.set_hexpand(true);
        status.set_xalign(1.0);
        let retry = gtk::Button::with_label(tr("Retry save", "Riprova salvataggio"));
        retry.set_visible(false);
        let back = gtk::Button::with_mnemonic(tr("_Library", "_Libreria"));
        let footer = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        margin(&footer, 6);
        footer.append(&back);
        footer.append(&retry);
        footer.append(&status);
        let page = gtk::Box::new(gtk::Orientation::Vertical, 0);
        page.append(&clamp);
        page.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
        page.append(&footer);
        let widgets = Self {
            view,
            status,
            retry,
            back,
        };
        (widgets, page)
    }
}

/// The editable manuscript view with its own empty, undo-enabled buffer.
fn manuscript_view() -> gtk::TextView {
    let buffer = gtk::TextBuffer::new(None::<&gtk::TextTagTable>);
    buffer.set_enable_undo(true);
    let view = gtk::TextView::builder()
        .buffer(&buffer)
        .wrap_mode(gtk::WrapMode::WordChar)
        .left_margin(44)
        .right_margin(44)
        .top_margin(36)
        .bottom_margin(36)
        .pixels_below_lines(10)
        .accepts_tab(false)
        .vexpand(true)
        .build();
    view.add_css_class("manuscript");
    view.update_property(&[gtk::accessible::Property::Label(tr(
        "Manuscript",
        "Manoscritto",
    ))]);
    view
}

impl Workspace {
    pub(super) fn enter_book(&self, book: OpenedBook) -> stesura_core::Result<()> {
        let prose = book.prose()?;
        let title = book.manifest.book.title.clone();
        let buffer = self.editor.view.buffer();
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
        self.editor.view.grab_focus();
        Ok(())
    }

    fn update_status(&self, prose: &str) {
        self.editor.status.set_text(&format!(
            "{} {} · {}",
            prose.split_whitespace().count(),
            tr("words", "parole"),
            tr("Saved", "Salvato"),
        ));
        self.editor.retry.set_visible(false);
    }

    pub(super) fn schedule(self: &Rc<Self>) {
        if self.current.borrow().is_none() {
            return;
        }
        if let Some(id) = self.pending.borrow_mut().take() {
            id.remove();
        }
        self.editor
            .status
            .set_text(tr("Unsaved changes", "Modifiche da salvare"));
        let weak = Rc::downgrade(self);
        let id = glib::timeout_add_local_once(AUTOSAVE_DELAY, move || {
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
        let buffer = self.editor.view.buffer();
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
                self.editor.status.set_text(&format!(
                    "{}: {}",
                    tr("Not saved", "Non salvato"),
                    message(&error),
                ));
                self.editor.retry.set_visible(true);
                false
            }
        }
    }
}
