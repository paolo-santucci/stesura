//! Poetry: the command that makes a paragraph verse (EDT-03, OPT-01). The book reads,
//! shows and prints its verse in every build, and Body Paragraph takes it back.

use super::{translatable, FeatureDescriptor, Platform};

/// Its command formats the open book, so the module adds it to the window itself.
pub(super) const DESCRIPTOR: FeatureDescriptor = FeatureDescriptor {
    id: "poetry",
    label: translatable("Poetry"),
    description: translatable("Verse paragraphs that keep their line breaks"),
    platforms: &[Platform::GnomeDesktop, Platform::Android],
    actions: &[],
};
