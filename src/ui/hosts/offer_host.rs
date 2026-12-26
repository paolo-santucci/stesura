//! A host that only keeps offers: ways to show the structure of the book, in order.
//!
//! The structure view and the MARGIN pane build a widget from each offer and ask
//! to be told when the offers change, because a feature can be turned on and off
//! while a book is open.

use std::cell::RefCell;
use std::rc::Rc;

use super::ordered::{Keyed, Ordered};
use super::{HostError, Owner};

/// Runs after the offers changed.
type Listener = Rc<dyn Fn()>;

/// The offers of one kind in one book window. Cloning shares them.
#[derive(Clone)]
pub(in crate::ui) struct OfferHost<T: Keyed> {
    items: Rc<RefCell<Ordered<T>>>,
    listener: Rc<RefCell<Option<Listener>>>,
}

impl<T: Keyed + Clone> OfferHost<T> {
    /// A host without offers.
    pub(in crate::ui) fn new() -> Self {
        Self {
            items: Rc::new(RefCell::new(Ordered::new())),
            listener: Rc::default(),
        }
    }

    /// Adds an offer at its canonical place.
    ///
    /// # Errors
    ///
    /// `HostError::DuplicateId` when an offer with that id exists; nothing changes.
    pub(in crate::ui) fn add(&self, item: T) -> Result<(), HostError> {
        self.items.borrow_mut().insert(item)?;
        self.notify();
        Ok(())
    }

    /// Removes every offer of `owner` and returns how many were removed.
    pub(in crate::ui) fn remove_owner(&self, owner: Owner) -> usize {
        let removed = self.items.borrow_mut().remove_owner(owner).len();
        if removed > 0 {
            self.notify();
        }
        removed
    }

    /// The offers, in canonical order.
    pub(in crate::ui) fn items(&self) -> Vec<T> {
        self.items.borrow().iter().cloned().collect()
    }

    /// The ids of the offers, in canonical order.
    pub(in crate::ui) fn ids(&self) -> Vec<&'static str> {
        self.items.borrow().iter().map(Keyed::id).collect()
    }

    /// Sets the one listener, which builds the widgets.
    pub(in crate::ui) fn connect_offers(&self, listener: impl Fn() + 'static) {
        self.listener.replace(Some(Rc::new(listener)));
    }

    /// Calls the listener with no borrow held: it reads the offers.
    fn notify(&self) {
        let listener = self.listener.borrow().clone();
        if let Some(listener) = listener {
            listener();
        }
    }
}
