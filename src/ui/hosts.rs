//! The GTK-free core of the shell hosts: who registered an item, why a
//! registration is refused, and the canonical slot orders.
//!
//! A host is a small ordered registry that a window part owns (the view
//! switcher, the MARGIN sections, the menus). Modules register items into it by
//! string id and order, and remove them by owner, so that no module needs to
//! know its siblings. The widgets of each host live in their own file.

#![allow(
    dead_code,
    reason = "the host core is consumed by the host widgets and the feature modules of the following tasks of Milestone 6A"
)]

pub(super) mod margin_host;
pub(super) mod menu_host;
pub(super) mod ordered;
pub(super) mod slots;
pub(super) mod view_host;

/// Who registered an item. Removing by owner is how a module turns itself off
/// without touching the items of the shell or of other modules.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Owner {
    /// The application shell itself; its items are never removed while the
    /// window content lives.
    Shell,
    /// An optional feature, named by its registry id.
    Feature(&'static str),
}

/// Why a registration is refused. A refused registration changes nothing.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum HostError {
    /// The slot id names no host, or no section of a menu host.
    UnknownSlot(String),
    /// The id is already registered in that host or menu section.
    DuplicateId(&'static str),
    /// The item kind does not fit the slot, for example a view sent to a menu slot.
    WrongKind {
        /// The slot id the item was sent to.
        slot: String,
    },
}
