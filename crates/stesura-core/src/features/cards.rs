//! The Corkboard: the chapters and sections of the book as cards (OUT-02, OPT-01).

use super::{FeatureDescriptor, Platform};

/// It adds a way to show the structure view, whose keys it shares, so it has no
/// window action of its own.
pub(super) const DESCRIPTOR: FeatureDescriptor = FeatureDescriptor {
    id: "cards",
    label: "Corkboard",
    description: "Chapters and sections as cards, in the Structure view and beside the page",
    platforms: &[Platform::GnomeDesktop, Platform::Android],
    actions: &[],
};
