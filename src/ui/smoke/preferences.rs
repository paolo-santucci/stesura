//! Smoke scenarios of the Preferences dialog and the feature actions behind it.
//!
//! Only the toggle scenario prints (its golden line); the others panic on a
//! failed check. The Features page and its switch are driven with the fixture, or
//! checked to be absent; the smokes of the modules, such as `smoke/cards.rs`,
//! switch those of the other builds.

use stesura_core::storage::{DeviceSettings, Library};

use crate::ui::look_store::LookStore;

#[cfg(any(
    feature = "fixture",
    not(any(
        feature = "alignment-fonts",
        feature = "cards",
        feature = "covers",
        feature = "focus-mode",
        feature = "footnotes",
        feature = "goals",
        feature = "chapter-notes",
        feature = "litrpg",
        feature = "more-exports",
        feature = "page-views",
        feature = "pen-names",
        feature = "poetry",
        feature = "read-aloud",
        feature = "screenplay",
        feature = "vim-keys"
    ))
))]
mod features;
#[cfg(feature = "fixture")]
mod fixture;
mod robust;
mod state;
#[cfg(any(
    feature = "fixture",
    not(any(
        feature = "alignment-fonts",
        feature = "cards",
        feature = "covers",
        feature = "focus-mode",
        feature = "footnotes",
        feature = "goals",
        feature = "chapter-notes",
        feature = "litrpg",
        feature = "more-exports",
        feature = "page-views",
        feature = "pen-names",
        feature = "poetry",
        feature = "read-aloud",
        feature = "screenplay",
        feature = "vim-keys"
    ))
))]
mod toggle;
#[cfg(feature = "fixture")]
mod unregister;
mod wired;

/// Settings of a computer in a folder of the temporary `library`.
fn looks(library: &Library) -> LookStore {
    let device = DeviceSettings::at(library.folder().join("device"));
    LookStore::load(library.clone(), device)
}

/// Runs the scenarios of this module in the order of the golden output.
pub(super) fn run_all() {
    state::run();
    #[cfg(any(
        feature = "fixture",
        not(any(
            feature = "alignment-fonts",
            feature = "cards",
            feature = "covers",
            feature = "focus-mode",
            feature = "footnotes",
            feature = "goals",
            feature = "chapter-notes",
            feature = "litrpg",
            feature = "more-exports",
            feature = "page-views",
            feature = "pen-names",
            feature = "poetry",
            feature = "read-aloud",
            feature = "screenplay",
            feature = "vim-keys"
        ))
    ))]
    features::run();
    #[cfg(feature = "fixture")]
    unregister::run();
    #[cfg(feature = "fixture")]
    fixture::run();
    wired::run();
    #[cfg(any(
        feature = "fixture",
        not(any(
            feature = "alignment-fonts",
            feature = "cards",
            feature = "covers",
            feature = "focus-mode",
            feature = "footnotes",
            feature = "goals",
            feature = "chapter-notes",
            feature = "litrpg",
            feature = "more-exports",
            feature = "page-views",
            feature = "pen-names",
            feature = "poetry",
            feature = "read-aloud",
            feature = "screenplay",
            feature = "vim-keys"
        ))
    ))]
    toggle::run();
    robust::run();
}
