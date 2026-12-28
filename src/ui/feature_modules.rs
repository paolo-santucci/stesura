//! The optional feature modules compiled into this build, as the shell sees them.
//!
//! A module contributes its views, MARGIN sections and menu entries to the
//! hosts of an open book through one function that only names slots, so the
//! shell never knows a module's widgets. `MODULES` is the one list the window
//! composition reads; a build without optional features has an empty one.

use super::export_format::FormatItem;
#[cfg(feature = "screenplay")]
use super::hosts::Owner;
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
    #[cfg(feature = "alignment-fonts")]
    super::alignment::UI,
    #[cfg(feature = "goals")]
    super::goals::UI,
    #[cfg(feature = "litrpg")]
    super::litrpg::UI,
    #[cfg(feature = "page-views")]
    super::paged::UI,
    #[cfg(feature = "screenplay")]
    SCREENPLAY,
    #[cfg(feature = "focus-mode")]
    super::focus_mode::UI,
    #[cfg(feature = "more-exports")]
    super::more_exports::UI,
    #[cfg(feature = "read-aloud")]
    super::read_aloud::UI,
    #[cfg(feature = "vim-keys")]
    super::vim_keys::UI,
    #[cfg(feature = "fixture")]
    super::fixture_module::UI,
];

/// The screenplay: what writes one, and the typed page. The page belongs to the module of
/// the pages, and the cards of the scenes to that of the Corkboard. Neither knows this
/// one, so they are put together here.
#[cfg(feature = "screenplay")]
const SCREENPLAY: ModuleUi = ModuleUi {
    feature_id: super::screenplay::FEATURE_ID,
    install: |hosts| {
        let owner = Owner::Feature(super::screenplay::FEATURE_ID);
        super::paged::install_typed(hosts, owner)?;
        #[cfg(feature = "cards")]
        super::cards::install_scenes(hosts, owner)?;
        super::screenplay::install(hosts)
    },
};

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
