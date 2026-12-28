//! The page host: the ways the text of the book can be laid out.
//!
//! The continuous view is always there and belongs to the shell. A module can add
//! layouts; while there is one, `win.page-layout` chooses among them, by id. The
//! layouts share the buffer, so choosing one changes neither the text nor the
//! caret, the selection or the history. A layout is built when it is shown and
//! dropped when it is left; its zoom is kept for the next time.
//!
//! A screenplay has no choice: it is always on typed pages (SCR-01) while a module
//! offers them, and in the continuous view without one.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use gtk::prelude::*;
use gtk::{gdk, gio, glib};
use stesura_core::manuscript::{Manuscript, SectionId};
use uuid::Uuid;

use super::ordered::{Keyed, Ordered};
use super::{HostError, Owner};
use crate::ui::page_area::PageArea;
use crate::ui::page_surface::PageSurface;
use crate::ui::passage_clipboard::PasteAsHandler;

/// The window action that chooses a layout; its parameter and state are the id.
const PAGE_LAYOUT_ACTION: &str = "page-layout";
/// The id of the layout of the shell.
pub(in crate::ui) const CONTINUOUS: &str = "continuous";

/// The text of the open book, as a layout needs it. Cloning shares it.
#[derive(Clone)]
pub(in crate::ui) struct PageText {
    /// The text, its caret and its selection. An edit is a user action on it.
    pub(in crate::ui) buffer: gtk::TextBuffer,
    /// The book as it is now; `None` while it cannot be read.
    pub(in crate::ui) book: Rc<dyn Fn() -> Option<Manuscript>>,
    /// The tag of the book's language, such as `it-IT`.
    pub(in crate::ui) language: String,
    /// The book is a screenplay.
    pub(in crate::ui) is_script: bool,
    /// Copies the selection, and cuts it for `true`; `false` when the text has to
    /// be copied in the plain way.
    pub(in crate::ui) copy: Rc<dyn Fn(bool) -> bool>,
    /// Puts the text of the clipboard at the caret, or says why there is none.
    pub(in crate::ui) paste: Rc<dyn Fn(Result<String, glib::Error>)>,
    /// Pastes a text of the clipboard at the caret in another way than the usual one.
    pub(in crate::ui) paste_as: PasteAsHandler,
    /// Asks for the title of a chapter; the area is that of its heading.
    pub(in crate::ui) rename: Rc<dyn Fn(Uuid, gdk::Rectangle)>,
    /// Takes the sketch of a section off the page.
    pub(in crate::ui) dismiss_sketch: Rc<dyn Fn(SectionId)>,
    /// What the context menu has after the entries of every text.
    pub(in crate::ui) menu: gio::Menu,
    /// Where the layout is shown. Weak, because the area holds the layout.
    pub(in crate::ui) area: glib::WeakRef<PageArea>,
}

/// A layout a module offers to the window.
pub(in crate::ui) struct PageItem {
    /// The layout id, unique in the host; also the target of `win.page-layout`.
    pub(in crate::ui) id: &'static str,
    /// Who registered the layout.
    pub(in crate::ui) owner: Owner,
    /// The canonical order; lower comes first.
    pub(in crate::ui) order: u32,
    /// The layout is that of the screenplays, and of no other book.
    pub(in crate::ui) for_scripts: bool,
    /// Builds the layout on the text of the open book.
    pub(in crate::ui) build: fn(&PageText) -> Rc<dyn PageSurface>,
}

impl Keyed for PageItem {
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

struct Inner {
    area: PageArea,
    items: RefCell<Ordered<PageItem>>,
    text: RefCell<Option<PageText>>,
    shown: Cell<&'static str>,
    /// The zoom of each layout that was left.
    zooms: RefCell<HashMap<&'static str, f64>>,
    window: glib::WeakRef<gtk::ApplicationWindow>,
    action: gio::SimpleAction,
}

/// The layouts of one book window. Cloning shares them.
#[derive(Clone)]
pub(in crate::ui) struct PageHost {
    inner: Rc<Inner>,
}

impl PageHost {
    /// A host with the continuous view alone, for `area`.
    pub(in crate::ui) fn new(area: &PageArea) -> Self {
        let action = gio::SimpleAction::new_stateful(
            PAGE_LAYOUT_ACTION,
            Some(glib::VariantTy::STRING),
            &CONTINUOUS.to_variant(),
        );
        let inner = Rc::new(Inner {
            area: area.clone(),
            items: RefCell::new(Ordered::new()),
            text: RefCell::new(None),
            shown: Cell::new(CONTINUOUS),
            zooms: RefCell::default(),
            window: glib::WeakRef::new(),
            action: action.clone(),
        });
        let weak = Rc::downgrade(&inner);
        action.connect_activate(move |_, target| {
            let id = target.and_then(|value| value.str());
            if let (Some(inner), Some(id)) = (weak.upgrade(), id) {
                let area = inner.area.clone();
                Self { inner }.show(id);
                // The author chose from a menu and goes on writing.
                area.grab_focus();
            }
        });
        Self { inner }
    }

    /// Registers `item`; the action follows.
    ///
    /// # Errors
    ///
    /// `HostError::DuplicateId` when a layout with that id exists; nothing changes.
    pub(in crate::ui) fn add(&self, item: PageItem) -> Result<(), HostError> {
        if item.id == CONTINUOUS {
            return Err(HostError::DuplicateId(CONTINUOUS));
        }
        self.inner.items.borrow_mut().insert(item)?;
        self.sync_action();
        self.keep_typed();
        Ok(())
    }

    /// Removes every layout of `owner` and returns how many were removed. The
    /// continuous view comes back when the one on screen is among them.
    pub(in crate::ui) fn remove_owner(&self, owner: Owner) -> usize {
        let removed = self.inner.items.borrow_mut().remove_owner(owner);
        let shown = self.inner.shown.get();
        if removed.iter().any(|item| item.id == shown) {
            self.show(CONTINUOUS);
        }
        self.sync_action();
        removed.len()
    }

    /// The ids of the layouts of the modules, in order.
    pub(in crate::ui) fn ids(&self) -> Vec<&'static str> {
        self.inner.items.borrow().iter().map(Keyed::id).collect()
    }

    /// The id of the layout on screen.
    pub(in crate::ui) fn shown(&self) -> &'static str {
        self.inner.shown.get()
    }

    /// Gives the host the text its layouts show, once the book is connected.
    pub(in crate::ui) fn set_text(&self, text: PageText) {
        self.inner.text.replace(Some(text));
        self.sync_action();
        self.keep_typed();
    }

    /// Whether the open book is a screenplay.
    fn is_script(&self) -> bool {
        self.inner
            .text
            .borrow()
            .as_ref()
            .is_some_and(|text| text.is_script)
    }

    /// The layout that the open book is always in: the typed pages of a screenplay.
    fn only_layout(&self) -> Option<&'static str> {
        if !self.is_script() {
            return None;
        }
        let items = self.inner.items.borrow();
        let mut typed = items.iter().filter(|item| item.for_scripts);
        typed.next().map(|item| item.id)
    }

    /// Shows a screenplay on its typed pages.
    fn keep_typed(&self) {
        if let Some(id) = self.only_layout() {
            self.show(id);
        }
    }

    /// Shows the layout `id`, or that of a screenplay whatever `id` is. An id that names
    /// none for this book, and any id before the book is connected, changes nothing.
    pub(in crate::ui) fn show(&self, id: &str) {
        let inner = &self.inner;
        let id = self.only_layout().unwrap_or(id);
        let is_script = self.is_script();
        if id == inner.shown.get() {
            return;
        }
        let next: Option<(&'static str, Option<Rc<dyn PageSurface>>)> = if id == CONTINUOUS {
            Some((CONTINUOUS, None))
        } else {
            let (items, text) = (inner.items.borrow(), inner.text.borrow());
            let mut own = items.iter().filter(|item| item.for_scripts == is_script);
            let item = own.find(|item| item.id == id);
            item.zip(text.as_ref())
                .map(|(item, text)| (item.id, Some((item.build)(text))))
        };
        let Some((id, pages)) = next else {
            return;
        };
        let left = inner.shown.replace(id);
        let zoom = inner.area.surface().zoom();
        inner.zooms.borrow_mut().insert(left, zoom);
        let kept = inner.zooms.borrow().get(id).copied();
        if let (Some(pages), Some(zoom)) = (&pages, kept) {
            pages.set_zoom(zoom);
        }
        inner.area.show(pages);
        inner.action.set_state(&id.to_variant());
    }

    /// The zoom of every layout that was on screen.
    pub(in crate::ui) fn zooms(&self) -> HashMap<&'static str, f64> {
        let mut zooms = self.inner.zooms.borrow().clone();
        zooms.insert(self.shown(), self.inner.area.surface().zoom());
        zooms
    }

    /// Gives a book that has just opened the layout `id` and the zoom of each layout.
    /// Ids that name no layout of this window change nothing.
    pub(in crate::ui) fn restore<'a>(&self, id: &str, zooms: impl Iterator<Item = (&'a str, f64)>) {
        let inner = &self.inner;
        for (layout, zoom) in zooms {
            if layout == inner.shown.get() {
                inner.area.surface().set_zoom(zoom);
            } else if let Some(known) = self.ids().into_iter().find(|known| *known == layout) {
                inner.zooms.borrow_mut().insert(known, zoom);
            }
        }
        self.show(id);
    }

    /// Binds `win.page-layout` to `window`. It exists only while a module offers a
    /// layout.
    pub(in crate::ui) fn install_action(&self, window: &impl IsA<gtk::ApplicationWindow>) {
        self.inner.window.set(Some(window.upcast_ref()));
        self.sync_action();
    }

    /// Removes the action and lets the text go: the book was closed.
    pub(in crate::ui) fn uninstall_action(&self) {
        if let Some(window) = self.inner.window.upgrade() {
            window.remove_action(PAGE_LAYOUT_ACTION);
        }
        self.inner.window.set(None);
        self.inner.text.replace(None);
    }

    /// Adds the action while there is something to choose, and takes it away.
    fn sync_action(&self) {
        let Some(window) = self.inner.window.upgrade() else {
            return;
        };
        let has_choice = self
            .inner
            .items
            .borrow()
            .iter()
            .any(|item| !item.for_scripts);
        if !has_choice || self.is_script() {
            window.remove_action(PAGE_LAYOUT_ACTION);
        } else {
            window.add_action(&self.inner.action);
        }
    }
}
