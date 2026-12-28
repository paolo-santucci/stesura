//! The optional feature modules compiled into this build, as the shell sees them.
//!
//! A module contributes its views, MARGIN sections and menu entries to the
//! hosts of an open book through one function that only names slots, so the
//! shell never knows a module's widgets. `MODULES` is the one list the window
//! composition reads; a build without optional features has an empty one.

use std::path::Path;
use std::rc::Rc;

use gtk::gio;
use uuid::Uuid;

use super::hosts::{BookHosts, HostError};
use super::window::Workspace;

/// The contribution of one optional feature to the hosts of a book.
pub(super) struct ModuleUi {
    /// The registry id of the feature; the module installs only while that
    /// feature is enabled, and its items carry that id as their owner.
    pub(super) feature_id: &'static str,
    /// Registers every item of the module. A module that returns an error is
    /// removed again by its owner id, so it contributes all or nothing.
    pub(super) install: fn(&BookHosts) -> Result<(), HostError>,
}

/// The compiled modules in installation order. Each is listed only
/// in a build with its Cargo feature.
pub(super) const MODULES: &[ModuleUi] = &[
    #[cfg(feature = "cards")]
    super::cards::UI,
    #[cfg(feature = "chapter-notes")]
    super::chapter_notes::UI,
    #[cfg(feature = "footnotes")]
    super::footnotes::UI,
    #[cfg(feature = "poetry")]
    super::poetry::UI,
    #[cfg(feature = "goals")]
    super::goals::UI,
    #[cfg(feature = "litrpg")]
    super::litrpg::UI,
    #[cfg(feature = "page-views")]
    super::paged::UI,
    #[cfg(feature = "focus-mode")]
    super::focus_mode::UI,
    #[cfg(feature = "more-exports")]
    super::more_exports::UI,
    #[cfg(feature = "vim-keys")]
    super::vim_keys::UI,
    #[cfg(feature = "fixture")]
    super::fixture_module::UI,
];

/// What an optional feature gives to the bookshelf and to the General page of
/// Preferences, which are there without an open book. Everything is asked for only
/// while the feature is on.
pub(super) struct ShelfModuleUi {
    /// The registry id of the feature.
    pub(super) feature_id: &'static str,
    /// Adds the actions of book `id` to the group `book` of its tile.
    pub(super) add_actions: fn(&Rc<Workspace>, Uuid, &gio::SimpleActionGroup),
    /// The entries for the submenu Cover of book `id`, which is about to open, with
    /// their actions in the group as they are now.
    pub(super) cover_entries: fn(&Rc<Workspace>, Uuid, &gio::SimpleActionGroup) -> gio::Menu,
    /// Takes the file dropped on book `id`; `false` leaves it to the shelf.
    pub(super) take_file: fn(&Rc<Workspace>, Uuid, &Path) -> bool,
    /// A group for the General page.
    pub(super) preferences: fn(&Rc<Workspace>) -> adw::PreferencesGroup,
}

/// The modules that have a place on the bookshelf.
pub(super) const SHELF_MODULES: &[ShelfModuleUi] = &[
    #[cfg(feature = "covers")]
    super::covers::SHELF,
];

/// Those that are on in the library of `state`.
pub(super) fn on_shelf(state: &Workspace) -> impl Iterator<Item = &'static ShelfModuleUi> + '_ {
    let is_on = |module: &&ShelfModuleUi| state.features.enabled(module.feature_id);
    SHELF_MODULES.iter().filter(is_on)
}
