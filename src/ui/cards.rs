//! The Corkboard module (Bacheca): the structure of the book as cards
//! (OUT-02, OUT-05 to OUT-07, OUT-09, ROW-01 to ROW-05, mockup 15).
//!
//! An optional feature, off until the author enables it. The module offers a face
//! of the structure view and, for the MARGIN pane, the cards of the chapter the
//! author is writing (OUT-08, mockup 01). What the author does with a card is the
//! same command, or the same edit, that the Outline gives.

mod board;
mod card;
mod desk;
mod drop;
mod geometry;
mod keys;
mod lasso;
mod layout;
mod look;
mod loose;
mod picture;
mod selection;
mod side;
mod surface;

pub(super) use look::{rules, side_rules};
pub(super) use picture::picture;

use std::rc::Rc;

use gettextrs::gettext;

use super::feature_modules::ModuleUi;
use super::hosts::slots::{order_of, FACE_ORDER, MARGIN_ORDER, SECTIONS_HOST, STRUCTURE_HOST};
use super::hosts::{BookHosts, Books, HostError, HostItem, Owner};
use super::sections_face::SectionsItem;
use super::structure_face::FaceItem;
use board::Board;
use geometry::BoardKind;
use side::SideCards;

/// The registry id of the feature.
const FEATURE_ID: &str = "cards";
/// The id of the face.
const CORKBOARD: &str = "corkboard";
/// The id of the face of a screenplay.
#[cfg(feature = "screenplay")]
const SCENE_CARDS: &str = "scene-cards";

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
        books: Books::Prose,
        build: |callbacks, menus| Rc::new(Board::new(BoardKind::Chapters, callbacks, menus)),
        shortcuts: keys::shortcuts,
    };
    hosts.register(STRUCTURE_HOST, HostItem::Face(face))?;
    let side = SectionsItem {
        id: FEATURE_ID,
        owner: Owner::Feature(FEATURE_ID),
        order: order_of(MARGIN_ORDER, FEATURE_ID),
        build: |callbacks| Rc::new(SideCards::new(callbacks)),
    };
    hosts.register(SECTIONS_HOST, HostItem::Sections(side))
}

/// Offers the cards of the scenes for the module `owner`. A screenplay has them whether or
/// not the Corkboard is on (MOD-08).
///
/// # Errors
/// [`HostError`] when the face is offered already.
#[cfg(feature = "screenplay")]
pub(super) fn install_scenes(hosts: &BookHosts, owner: Owner) -> Result<(), HostError> {
    let face = FaceItem {
        id: SCENE_CARDS,
        owner,
        order: order_of(FACE_ORDER, CORKBOARD),
        title: || gettext("Corkboard"),
        books: Books::Screenplays,
        build: |callbacks, menus| Rc::new(Board::new(BoardKind::Scenes, callbacks, menus)),
        shortcuts: keys::shortcuts,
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
            gettext("Chapters and sections as cards, in the Structure view and beside the page")
        );
    }
}
