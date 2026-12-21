//! Test-only feature that exercises the omission path. Its msgids are not
//! translated and it is never part of a shipped build.

use super::{ActionDescriptor, FeatureDescriptor, Platform};

/// The descriptor of the fixture feature.
pub(super) const DESCRIPTOR: FeatureDescriptor = FeatureDescriptor {
    id: "fixture",
    label: "Fixture feature",
    description: "Exercises the omission path",
    platforms: &[Platform::GnomeDesktop, Platform::Android],
    actions: &[
        ActionDescriptor {
            name: "fixture-first",
            label: "First fixture action",
            accelerator: "<Primary><Alt>1",
        },
        ActionDescriptor {
            name: "fixture-second",
            label: "Second fixture action",
            accelerator: "<Primary><Alt>2",
        },
    ],
};
