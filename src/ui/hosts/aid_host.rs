//! The host of the writing aids: what a module does beside the text for as long as
//! the book is open and the module is on, with no widget of its own.
//!
//! An aid starts when both the module and the book are there, in either order, and
//! what it returns lives until one of them goes: dropping it must put back whatever it
//! changed.

use std::any::Any;
use std::cell::RefCell;
use std::rc::Rc;

use super::ordered::{Keyed, Ordered};
use super::page_host::PageText;
use super::{HostError, Owner};
use crate::ui::book_commands::BookCommands;
use crate::ui::key_caps::KeyGroup;
use crate::ui::look_store::LookStore;

/// Shows the name of the mode the keys have now, or none.
pub(in crate::ui) type ShowMode = Rc<dyn Fn(Option<&str>)>;

/// What an aid can reach.
#[derive(Clone)]
pub(in crate::ui) struct AidContext {
    /// The text of the open book and the place where it is shown.
    pub(in crate::ui) text: PageText,
    /// What the aid may do to the book.
    pub(in crate::ui) commands: BookCommands,
    /// The window, for the actions of the aid.
    pub(in crate::ui) window: adw::ApplicationWindow,
    /// Where the settings of the aid are kept.
    pub(in crate::ui) looks: LookStore,
    /// Presents a toast in the window.
    pub(in crate::ui) show_toast: Rc<dyn Fn(&adw::Toast)>,
    /// What lies over the desk, for a control of the aid at its edge.
    pub(in crate::ui) desk: gtk::Overlay,
    /// Shows the name of the mode of the keys in the corner, for `None` no more, and
    /// tells it to the screen reader.
    pub(in crate::ui) show_mode: ShowMode,
}

/// An aid a module offers to the open book.
pub(in crate::ui) struct WritingAid {
    /// The id, unique in the host.
    pub(in crate::ui) id: &'static str,
    /// Who registered the aid.
    pub(in crate::ui) owner: Owner,
    /// Starts the aid. What it returns is dropped to end it.
    pub(in crate::ui) start: fn(&AidContext) -> Box<dyn Any>,
    /// The keys it gives a meaning to that are no shortcuts, for the lists of keys.
    pub(in crate::ui) keys: fn() -> Vec<KeyGroup>,
}

struct Entry {
    aid: WritingAid,
    running: Option<Box<dyn Any>>,
}

impl Keyed for Entry {
    fn id(&self) -> &'static str {
        self.aid.id
    }
    fn owner(&self) -> Owner {
        self.aid.owner
    }
    fn order(&self) -> u32 {
        0
    }
}

#[derive(Default)]
struct Inner {
    entries: RefCell<Ordered<Entry>>,
    context: RefCell<Option<AidContext>>,
}

/// The aids of one book window. Cloning shares them.
#[derive(Clone, Default)]
pub(in crate::ui) struct AidHost {
    inner: Rc<Inner>,
}

impl AidHost {
    /// Adds `aid`, and starts it when the book is connected.
    ///
    /// # Errors
    ///
    /// `HostError::DuplicateId` when an aid with that id exists; nothing starts.
    pub(in crate::ui) fn add(&self, aid: WritingAid) -> Result<(), HostError> {
        let (id, start) = (aid.id, aid.start);
        let entry = Entry { aid, running: None };
        self.inner.entries.borrow_mut().insert(entry)?;
        self.start(id, start);
        Ok(())
    }

    /// Ends and removes every aid of `owner` and returns how many were removed.
    pub(in crate::ui) fn remove_owner(&self, owner: Owner) -> usize {
        // The borrow ends before the aids are dropped: they put things back.
        let removed = self.inner.entries.borrow_mut().remove_owner(owner);
        removed.len()
    }

    /// The ids of the aids.
    pub(in crate::ui) fn ids(&self) -> Vec<&'static str> {
        self.inner.entries.borrow().iter().map(Keyed::id).collect()
    }

    /// The keys of the aids, for the lists of keys.
    pub(in crate::ui) fn key_groups(&self) -> Vec<KeyGroup> {
        let entries = self.inner.entries.borrow();
        entries
            .iter()
            .flat_map(|entry| (entry.aid.keys)())
            .collect()
    }

    /// Starts every aid on the book that was just connected.
    pub(in crate::ui) fn open(&self, context: AidContext) {
        self.inner.context.replace(Some(context));
        let all: Vec<_> = {
            let entries = self.inner.entries.borrow();
            let aids = entries.iter().map(|entry| &entry.aid);
            aids.map(|aid| (aid.id, aid.start)).collect()
        };
        for (id, start) in all {
            self.start(id, start);
        }
    }

    /// Ends every aid and lets the book go: it was closed.
    pub(in crate::ui) fn close(&self) {
        self.inner.context.replace(None);
        let mut entries = self.inner.entries.borrow_mut();
        let mut ended = Vec::new();
        for entry in entries.iter_mut() {
            ended.extend(entry.running.take());
        }
        // The borrow ends before the aids are dropped: they put things back.
        drop(entries);
        drop(ended);
    }

    /// Runs `start` with no borrow held, and keeps what it returns under `id`.
    fn start(&self, id: &'static str, start: fn(&AidContext) -> Box<dyn Any>) {
        let Some(context) = self.inner.context.borrow().clone() else {
            return;
        };
        let running = start(&context);
        let mut entries = self.inner.entries.borrow_mut();
        let entry = entries.iter_mut().find(|entry| entry.aid.id == id);
        if let Some(entry) = entry {
            entry.running = Some(running);
        }
    }
}
