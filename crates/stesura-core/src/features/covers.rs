//! Covers (COV-02 to COV-04): a picture of the author, or one painted from the text.

use super::{translatable, FeatureDescriptor, Platform};

/// The descriptor of Covers. It has no command of the window: its commands are in the
/// menu of a book on the shelf.
pub(super) const DESCRIPTOR: FeatureDescriptor = FeatureDescriptor {
    id: "covers",
    label: translatable("Painted Covers"),
    description: translatable("Your own pictures as covers, and covers painted from the text"),
    platforms: &[Platform::GnomeDesktop],
    actions: &[],
};
