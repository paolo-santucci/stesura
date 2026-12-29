//! Alignment and other fonts: the commands that say where prose stands (EDT-05) and the
//! choice of any font of the computer for the page (EDT-04).

use super::{translatable, FeatureDescriptor, Platform};

/// Its commands need the open book, so the module adds them to the window itself.
pub(super) const DESCRIPTOR: FeatureDescriptor = FeatureDescriptor {
    id: "alignment-fonts",
    label: translatable("Alignment and Other Fonts"),
    description: translatable("Text to the left, centered or to the right, and any installed font"),
    platforms: &[Platform::GnomeDesktop, Platform::Android],
    actions: &[],
};
