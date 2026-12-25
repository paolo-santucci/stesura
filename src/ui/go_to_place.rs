//! What a module offers to the Go to popover besides the chapters.

use std::rc::Rc;

/// One place the author can go to by its words.
#[derive(Clone)]
pub(super) struct GoToPlace {
    /// The words that are searched and shown.
    pub(super) title: String,
    /// What it is and where, such as `Placeholder · Chapter 3`.
    pub(super) detail: String,
    /// Goes there.
    pub(super) open: Rc<dyn Fn()>,
}
