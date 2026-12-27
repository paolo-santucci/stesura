//! The status host: what a module says before the words of the book in the corner
//! status, and what a click on that status does (bible 6.2).
//!
//! The status has room for one module, the first in canonical order. The host builds
//! its tool when the book is connected, or at once when the module is turned on while
//! a book is open, and lets it go when the module or the book leaves. The command of
//! the tool is a window action with a key, there only as long as the tool is.

use std::cell::RefCell;
use std::rc::Rc;

use gtk::gio;
use gtk::prelude::*;
use stesura_core::storage::{DeviceSettings, Library};
use uuid::Uuid;

use super::ordered::{Keyed, Ordered};
use super::{HostError, Owner};
use crate::ui::accelerators::Section;
use crate::ui::shortcuts_dialog::ExtraShortcut;

/// The open book as a status tool needs it. Cloning shares it.
#[derive(Clone)]
pub(in crate::ui) struct StatusBook {
    pub(in crate::ui) id: Uuid,
    pub(in crate::ui) library: Library,
    /// The settings of this computer.
    pub(in crate::ui) device: DeviceSettings,
    /// Opens a popover at the status, wherever the window shows it. Closed, it goes
    /// away and the author is back in the text.
    pub(in crate::ui) show_popover: Rc<dyn Fn(&gtk::Popover)>,
    /// Shows a dialog over the window. Closed, the author is back in the text.
    pub(in crate::ui) show_dialog: Rc<dyn Fn(&adw::Dialog)>,
    pub(in crate::ui) show_toast: Rc<dyn Fn(&adw::Toast)>,
    /// Asks for the status again, for a tool that changed without the book.
    pub(in crate::ui) refresh: Rc<dyn Fn()>,
}

/// The words of the open book at one moment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) struct BookWords {
    /// The words of the story.
    pub(in crate::ui) total: u64,
    /// How many of them came or went without being written, since the book was opened.
    pub(in crate::ui) carried: i64,
    /// Whether they are all on disk.
    pub(in crate::ui) is_saved: bool,
}

/// What a tool does for the open book.
pub(in crate::ui) trait StatusTool {
    /// Takes note of the words and says what comes before them in the status, such as
    /// `1,240 today`. It runs after a burst of typing and at every save, with nothing
    /// of the book borrowed. It must not ask for the status again.
    fn follow(&self, words: BookWords) -> String;

    /// The author chose the status, or its command.
    fn open(&self);

    /// The book or the module is leaving. What is not on disk is written now.
    fn leave(&self);
}

/// A tool a module offers to the status.
#[derive(Clone)]
pub(in crate::ui) struct StatusItem {
    pub(in crate::ui) id: &'static str,
    pub(in crate::ui) owner: Owner,
    /// The canonical order; the lowest is on screen.
    pub(in crate::ui) order: u32,
    /// The window action that opens the tool, without its `win.`.
    pub(in crate::ui) action: &'static str,
    /// The key of the action, in GTK syntax.
    pub(in crate::ui) accelerator: &'static str,
    /// The translated name of the command.
    pub(in crate::ui) label: fn() -> String,
    /// Builds the tool on the open book.
    pub(in crate::ui) build: fn(&StatusBook) -> Rc<dyn StatusTool>,
}

impl Keyed for StatusItem {
    fn id(&self) -> &'static str {
        self.id
    }
    fn owner(&self) -> Owner {
        self.owner
    }
    fn order(&self) -> u32 {
        self.order
    }
}

/// The book, and the window that shows it.
struct Connected {
    book: StatusBook,
    window: adw::ApplicationWindow,
    app: adw::Application,
}

/// The tool on screen and the item it comes from.
struct Shown {
    item: StatusItem,
    tool: Rc<dyn StatusTool>,
}

#[derive(Default)]
struct Inner {
    items: RefCell<Ordered<StatusItem>>,
    connected: RefCell<Option<Connected>>,
    shown: RefCell<Option<Shown>>,
}

/// The status tools of one book window. Cloning shares them.
#[derive(Clone, Default)]
pub(in crate::ui) struct StatusHost {
    inner: Rc<Inner>,
}

impl StatusHost {
    /// Registers `item`; the status follows.
    ///
    /// # Errors
    ///
    /// `HostError::DuplicateId` when an item with that id exists; nothing changes.
    pub(in crate::ui) fn add(&self, item: StatusItem) -> Result<(), HostError> {
        self.inner.items.borrow_mut().insert(item)?;
        self.sync();
        Ok(())
    }

    /// Removes every item of `owner` and returns how many were removed.
    pub(in crate::ui) fn remove_owner(&self, owner: Owner) -> usize {
        let removed = self.inner.items.borrow_mut().remove_owner(owner).len();
        self.sync();
        removed
    }

    /// The ids of the items, in order.
    pub(in crate::ui) fn ids(&self) -> Vec<&'static str> {
        self.inner.items.borrow().iter().map(Keyed::id).collect()
    }

    /// Gives the host the open book, once its page is ready.
    pub(in crate::ui) fn connect(
        &self,
        book: StatusBook,
        window: &adw::ApplicationWindow,
        app: &adw::Application,
    ) {
        self.inner.connected.replace(Some(Connected {
            book,
            window: window.clone(),
            app: app.clone(),
        }));
        self.sync();
    }

    /// Lets the tool and the book go: the book was closed.
    pub(in crate::ui) fn disconnect(&self) {
        self.drop_shown();
        self.inner.connected.replace(None);
    }

    /// What the tool says about `words`; `None` without a tool.
    pub(in crate::ui) fn follow(&self, words: BookWords) -> Option<String> {
        self.tool().map(|tool| tool.follow(words))
    }

    /// Opens the tool, for a click on the status. `false` when there is none.
    pub(in crate::ui) fn open(&self) -> bool {
        let tool = self.tool();
        if let Some(tool) = &tool {
            tool.open();
        }
        tool.is_some()
    }

    /// The row of the shortcuts dialog for the tool on screen.
    pub(in crate::ui) fn shortcut(&self) -> Option<ExtraShortcut> {
        let shown = self.inner.shown.borrow();
        shown.as_ref().map(|shown| ExtraShortcut {
            label: (shown.item.label)(),
            accelerator: shown.item.accelerator.to_owned(),
            section: Section::General,
        })
    }

    /// The tool, with no borrow held while it runs.
    fn tool(&self) -> Option<Rc<dyn StatusTool>> {
        let shown = self.inner.shown.borrow();
        shown.as_ref().map(|shown| Rc::clone(&shown.tool))
    }

    /// Builds the tool of the first item, unless it is on screen already.
    fn sync(&self) {
        let first = self.inner.items.borrow().iter().next().cloned();
        let shown = self.inner.shown.borrow().as_ref().map(|it| it.item.id);
        if first.as_ref().map(|item| item.id) == shown {
            return;
        }
        self.drop_shown();
        let refresh = {
            let connected = self.inner.connected.borrow();
            let Some(connected) = connected.as_ref() else {
                return;
            };
            if let Some(item) = first {
                let tool = (item.build)(&connected.book);
                self.add_action(&item, connected);
                self.inner.shown.replace(Some(Shown { item, tool }));
            }
            Rc::clone(&connected.book.refresh)
        };
        refresh();
    }

    fn add_action(&self, item: &StatusItem, connected: &Connected) {
        let action = gio::SimpleAction::new(item.action, None);
        let weak = Rc::downgrade(&self.inner);
        action.connect_activate(move |_, _| {
            if let Some(inner) = weak.upgrade() {
                Self { inner }.open();
            }
        });
        connected.window.add_action(&action);
        let name = format!("win.{}", item.action);
        connected
            .app
            .set_accels_for_action(&name, &[item.accelerator]);
    }

    /// Lets the tool on screen go, with its action.
    fn drop_shown(&self) {
        let Some(Shown { item, tool }) = self.inner.shown.take() else {
            return;
        };
        if let Some(connected) = self.inner.connected.borrow().as_ref() {
            connected.window.remove_action(item.action);
            let name = format!("win.{}", item.action);
            connected.app.set_accels_for_action(&name, &[]);
        }
        tool.leave();
    }
}
