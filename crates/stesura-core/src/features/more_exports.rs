//! More Exports (EXP-01): the formats beside PDF, EPUB and Word.

use super::{translatable, FeatureDescriptor, Platform};

/// The descriptor of More Exports. It has no command: its formats join the ones that
/// Export… offers.
pub(super) const DESCRIPTOR: FeatureDescriptor = FeatureDescriptor {
    id: "more-exports",
    label: translatable("More Exports"),
    description: translatable("Export as Markdown, web page and plain text, and import chapters"),
    platforms: &[Platform::GnomeDesktop],
    actions: &[],
};
