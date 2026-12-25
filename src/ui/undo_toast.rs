//! The toast that offers Undo after a reversible change (bible 6.8).
//!
//! Its button runs `win.undo`, so it must never outlive the change it names: the
//! next change of the text ends it, and every command that changes the book
//! without the text calls [`UndoToast::dismiss`] first.

use std::cell::RefCell;
use std::rc::Rc;

use gettextrs::gettext;
use gtk::glib;
use gtk::prelude::*;

/// Seconds the toast stays (bible 6.8, reversible result).
const SECONDS: u32 = 5;

struct Pending {
    toast: adw::Toast,
    /// The buffer whose next change ends the toast.
    buffer: gtk::TextBuffer,
    changed: glib::SignalHandlerId,
}

/// The Undo toast of one open book. At most one waits at a time.
pub(super) struct UndoToast {
    /// Shows a toast in the window's overlay.
    show: Rc<dyn Fn(&adw::Toast)>,
    pending: RefCell<Option<Pending>>,
}

impl UndoToast {
    pub(super) fn new(show: Rc<dyn Fn(&adw::Toast)>) -> Rc<Self> {
        Rc::new(Self {
            show,
            pending: RefCell::new(None),
        })
    }

    /// Shows `title` with Undo. Call it after the change was written to `buffer`.
    pub(super) fn offer(self: &Rc<Self>, buffer: &gtk::TextBuffer, title: &str) {
        self.dismiss();
        let toast = adw::Toast::builder()
            .title(title)
            .use_markup(false)
            .button_label(gettext("Undo"))
            .action_name("win.undo")
            .timeout(SECONDS)
            .build();
        let weak = Rc::downgrade(self);
        toast.connect_dismissed(move |_| {
            if let Some(this) = weak.upgrade() {
                this.dismiss();
            }
        });
        (self.show)(&toast);
        let weak = Rc::downgrade(self);
        let changed = buffer.connect_changed(move |_| {
            if let Some(this) = weak.upgrade() {
                this.dismiss();
            }
        });
        self.pending.replace(Some(Pending {
            toast,
            buffer: buffer.clone(),
            changed,
        }));
    }

    /// Ends the toast, if one waits. The state is taken first, so the toast's own
    /// `dismissed` signal finds nothing.
    pub(super) fn dismiss(&self) {
        let pending = self.pending.take();
        if let Some(pending) = pending {
            pending.buffer.disconnect(pending.changed);
            pending.toast.dismiss();
        }
    }

    /// Whether a toast waits for the author.
    pub(super) fn is_waiting(&self) -> bool {
        self.pending.borrow().is_some()
    }
}
