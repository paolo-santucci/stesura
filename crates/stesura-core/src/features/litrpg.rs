//! LitRPG boxes: the keys and the command that write a box of system text (EDT-10).

use super::{translatable, FeatureDescriptor, Platform};

/// Its command needs the open book, so the module adds it to the window itself.
pub(super) const DESCRIPTOR: FeatureDescriptor = FeatureDescriptor {
    id: "litrpg",
    label: translatable("LitRPG Boxes"),
    description: translatable("Framed system messages and stat boxes in game fiction"),
    platforms: &[Platform::GnomeDesktop, Platform::Android],
    actions: &[],
};
