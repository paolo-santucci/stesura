//! Chapter Notes Pages: a page of notes for each chapter (NOT-01, OPT-01). The notes of
//! the book are there in every build, and so are the chapter notes already written.

use super::{translatable, FeatureDescriptor, Platform};

/// Its page is reached from the Notes view, so it has no window action of its own.
pub(super) const DESCRIPTOR: FeatureDescriptor = FeatureDescriptor {
    id: "chapter-notes",
    label: translatable("Chapter Notes Pages"),
    description: translatable("A notes page for each chapter"),
    platforms: &[Platform::GnomeDesktop, Platform::Android],
    actions: &[],
};
