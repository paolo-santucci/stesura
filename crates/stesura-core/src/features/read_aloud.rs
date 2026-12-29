//! Read Aloud and Look Up (LNG-07): a voice of the computer reads the text, and a word
//! opens in a dictionary.

use super::{translatable, FeatureDescriptor, Platform};

/// Its commands need the open book, so the module adds them to the window itself.
pub(super) const DESCRIPTOR: FeatureDescriptor = FeatureDescriptor {
    id: "read-aloud",
    label: translatable("Read Aloud and Look Up"),
    description: translatable("Listen to your text, and look up a word in a dictionary"),
    platforms: &[Platform::GnomeDesktop, Platform::Android],
    actions: &[],
};
