//! The Corkboard module (Bacheca): the structure of the book as cards
//! (OUT-02, OUT-05, ROW-01 to ROW-05, mockup 15).
//!
//! An optional feature, off until the author enables it. The module offers one
//! face of the structure view and nothing else: what the author does with a card
//! is the same command, or the same edit, that the Outline gives.

mod board;
mod card;
mod drop;
mod geometry;
mod layout;
mod look;

pub(super) use look::rules;

use std::rc::Rc;

use gettextrs::gettext;

use super::feature_modules::ModuleUi;
use super::hosts::slots::{order_of, FACE_ORDER, STRUCTURE_HOST};
use super::hosts::{BookHosts, HostError, HostItem, Owner};
use super::structure_face::FaceItem;
use board::Board;

/// The registry id of the feature.
const FEATURE_ID: &str = "cards";
/// The id of the face.
const CORKBOARD: &str = "corkboard";

/// The entry of this module in `MODULES`.
pub(super) const UI: ModuleUi = ModuleUi {
    feature_id: FEATURE_ID,
    install,
};

fn install(hosts: &BookHosts) -> Result<(), HostError> {
    let face = FaceItem {
        id: CORKBOARD,
        owner: Owner::Feature(FEATURE_ID),
        order: order_of(FACE_ORDER, CORKBOARD),
        title: || gettext("Corkboard"),
        build: |callbacks, menus| Rc::new(Board::new(callbacks, menus)),
    };
    hosts.register(STRUCTURE_HOST, HostItem::Face(face))
}

#[cfg(test)]
mod tests {
    use super::*;
    use stesura_core::features::FeatureRegistry;

    /// The core keeps its texts free of translation: the literals here put them in
    /// the catalog, and fail when the core changes one.
    #[test]
    fn the_catalog_has_the_texts_of_the_feature() {
        let registry = FeatureRegistry::compiled();
        let feature = registry.get(FEATURE_ID).unwrap();
        assert_eq!(feature.label, gettext("Corkboard"));
        assert_eq!(
            feature.description,
            gettext("Chapters and sections as cards in the Structure view")
        );
    }
}
