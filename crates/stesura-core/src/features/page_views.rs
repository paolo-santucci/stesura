//! Page views: the manuscript in single or facing pages (FR-27).

use super::{translatable, FeatureDescriptor, Platform};

/// The descriptor of the page views. The layouts are chosen in the main menu, so
/// the feature has no action of its own.
pub(super) const DESCRIPTOR: FeatureDescriptor = FeatureDescriptor {
    id: "page-views",
    label: translatable("Page Views"),
    description: translatable("Write on single or facing pages, with page numbers"),
    platforms: &[Platform::GnomeDesktop],
    actions: &[],
};
