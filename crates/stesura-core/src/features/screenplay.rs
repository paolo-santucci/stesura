//! Screenplays: the typed page of a script, its scenes and its files (SCR-01..07).

use super::{translatable, FeatureDescriptor, Platform};

/// Its commands need the open screenplay, so the module adds them to the window itself.
pub(super) const DESCRIPTOR: FeatureDescriptor = FeatureDescriptor {
    id: "screenplay",
    label: translatable("Screenplay"),
    description: translatable("Scripts on typed pages, with scenes and a title page"),
    platforms: &[Platform::GnomeDesktop],
    actions: &[],
};
