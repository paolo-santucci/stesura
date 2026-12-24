//! Smoke scenarios of the Preferences dialog and the feature actions behind it.
//!
//! The runner prints nothing yet: the scenarios of later tasks add their golden
//! lines here. Modules without a body are the places those scenarios will fill.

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
}
