//! The optional feature modules compiled into this build, as the shell sees them.
//!
//! A module contributes its views, MARGIN sections and menu entries to the
//! hosts of an open book through one function that only names slots, so the
//! shell never knows a module's widgets. `MODULES` is the one list the window
//! composition reads; a build without optional features has an empty one.

use super::export_format::FormatItem;
use super::hosts::{BookHosts, HostError};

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

/// The formats that the modules switched on add to Export… of a book on the shelf, which
/// has no hosts. `is_on` says whether a feature is.
pub(super) fn export_formats(is_on: impl Fn(&str) -> bool) -> Vec<FormatItem> {
    let modules: &[(&str, &[FormatItem])] = &[
        #[cfg(feature = "more-exports")]
        (
            super::more_exports::FEATURE_ID,
            &super::more_exports::FORMATS,
        ),
    ];
    let on = modules.iter().filter(|(id, _)| is_on(id));
    on.flat_map(|(_, formats)| *formats).copied().collect()
}
