//! Vim keys: moving and editing on the page with the keys of Vim (EDT-09).

use super::{translatable, FeatureDescriptor, Platform};

/// It has no command of its own: its keys work on the page while it is on.
pub(super) const DESCRIPTOR: FeatureDescriptor = FeatureDescriptor {
    id: "vim-keys",
    label: translatable("Vim Keys"),
    description: translatable("Move and edit on the page with the keys of Vim"),
    platforms: &[Platform::GnomeDesktop],
    actions: &[],
};
