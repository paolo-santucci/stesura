//! Footnotes: the commands that write them (NOT-03). The book reads, shows and
//! prints its footnotes in every build.

use super::{translatable, ActionDescriptor, FeatureDescriptor, Platform};

/// The descriptor of the footnotes.
pub(super) const DESCRIPTOR: FeatureDescriptor = FeatureDescriptor {
    id: "footnotes",
    label: translatable("Footnotes"),
    description: translatable("Numbered notes at the end of each chapter"),
    platforms: &[Platform::GnomeDesktop],
    actions: &[ActionDescriptor {
        name: "footnote",
        label: translatable("New Footnote"),
        accelerator: "<Primary><Shift>n",
    }],
};
