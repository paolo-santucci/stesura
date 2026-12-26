//! The face host: the ways to show the structure of the book, in order.
//!
//! The host only keeps the offers. The structure view builds a face from each and
//! asks to be told when they change, because a feature can be turned on and off
//! while a book is open.

use std::cell::RefCell;
use std::rc::Rc;

use super::ordered::Ordered;
use super::{HostError, Owner};
use crate::ui::structure_face::FaceItem;

/// Runs after the offers changed.
type Listener = Rc<dyn Fn()>;

/// The faces offered in one book window. Cloning shares them.
#[derive(Clone, Default)]
pub(in crate::ui) struct FaceHost {
    items: Rc<RefCell<Ordered<FaceItem>>>,
    listener: Rc<RefCell<Option<Listener>>>,
}

impl FaceHost {
    /// Adds a face at its canonical place.
    ///
    /// # Errors
    ///
    /// `HostError::DuplicateId` when a face with that id exists; nothing changes.
    pub(in crate::ui) fn add(&self, item: FaceItem) -> Result<(), HostError> {
        self.items.borrow_mut().insert(item)?;
        self.notify();
        Ok(())
    }

    /// Removes every face of `owner` and returns how many were removed.
    pub(in crate::ui) fn remove_owner(&self, owner: Owner) -> usize {
        let removed = self.items.borrow_mut().remove_owner(owner).len();
        if removed > 0 {
            self.notify();
        }
        removed
    }

    /// The offers, in canonical order.
    pub(in crate::ui) fn items(&self) -> Vec<FaceItem> {
        self.items.borrow().iter().cloned().collect()
    }

    /// The ids of the offers, in canonical order.
    pub(in crate::ui) fn ids(&self) -> Vec<&'static str> {
        self.items.borrow().iter().map(|item| item.id).collect()
    }

    /// Sets the one listener, the structure view.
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
