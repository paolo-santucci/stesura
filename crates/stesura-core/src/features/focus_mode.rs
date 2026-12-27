//! Focus Mode and typewriter scrolling (EDT-08).

use super::{translatable, FeatureDescriptor, Platform};

/// The descriptor of Focus Mode. Its two commands belong to the module that has
/// them, because they are switches with a state.
pub(super) const DESCRIPTOR: FeatureDescriptor = FeatureDescriptor {
    id: "focus-mode",
    label: translatable("Focus Mode"),
    description: translatable("Dim everything but the paragraph or sentence"),
    platforms: &[Platform::GnomeDesktop],
    actions: &[],
};
