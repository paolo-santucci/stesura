//! Smoke scenarios of the Preferences dialog and the feature actions behind it.
//!
//! Only the toggle scenario prints (its golden line); the others panic on a
//! failed check. `robust` is the place a later task fills.

mod features;
#[cfg(feature = "fixture")]
mod fixture;
mod robust;
mod state;
mod toggle;
#[cfg(feature = "fixture")]
mod unregister;
mod wired;

/// Runs the scenarios of this module in the order of the golden output.
pub(super) fn run_all() {
    state::run();
    features::run();
    #[cfg(feature = "fixture")]
    unregister::run();
    #[cfg(feature = "fixture")]
    fixture::run();
    wired::run();
    toggle::run();
    robust::run();
}
