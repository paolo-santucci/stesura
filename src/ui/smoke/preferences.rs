//! Smoke scenarios of the Preferences dialog and the feature actions behind it.
//!
//! Only the toggle scenario prints (its golden line); the others panic on a
//! failed check. The Features page and its switch are driven with the fixture, or
//! checked to be absent; `smoke/cards.rs`, `smoke/goals.rs` and `smoke/page_views.rs`
//! switch the modules of the other builds.

#[cfg(any(
    feature = "fixture",
    not(any(
        feature = "cards",
        feature = "focus-mode",
        feature = "footnotes",
        feature = "goals",
        feature = "chapter-notes",
        feature = "more-exports",
        feature = "page-views",
        feature = "poetry"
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
        feature = "cards",
        feature = "focus-mode",
        feature = "footnotes",
        feature = "goals",
        feature = "chapter-notes",
        feature = "more-exports",
        feature = "page-views",
        feature = "poetry"
    ))
))]
mod toggle;
#[cfg(feature = "fixture")]
mod unregister;
mod wired;

/// Runs the scenarios of this module in the order of the golden output.
pub(super) fn run_all() {
    state::run();
    #[cfg(any(
        feature = "fixture",
        not(any(
            feature = "cards",
            feature = "focus-mode",
            feature = "footnotes",
            feature = "goals",
            feature = "chapter-notes",
            feature = "more-exports",
            feature = "page-views",
            feature = "poetry"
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
            feature = "cards",
            feature = "focus-mode",
            feature = "footnotes",
            feature = "goals",
            feature = "chapter-notes",
            feature = "more-exports",
            feature = "page-views",
            feature = "poetry"
        ))
    ))]
    toggle::run();
    robust::run();
}
