//! Goals and sprints: word goals for a day and a book, and timed sprints (GOA-01,
//! GOA-02).

use super::{translatable, FeatureDescriptor, Platform};

/// Its commands need the open book, so the module adds them to the window itself.
pub(super) const DESCRIPTOR: FeatureDescriptor = FeatureDescriptor {
    id: "goals",
    label: translatable("Goals and Sprints"),
    description: translatable("Daily and book word goals, timed sprints"),
    platforms: &[Platform::GnomeDesktop, Platform::Android],
    actions: &[],
};
