//! Chapter Notes Pages: a page of notes for each chapter (NOT-01, OPT-01, mockup 14).
//! An optional module.
//!
//! The module offers the pages and nothing else. The Notes view belongs to the shell,
//! because the book has notes too, and it still opens the page of a chapter that has
//! notes while this is off.

use super::feature_modules::ModuleUi;
use super::hosts::{BookHosts, HostError, HostItem, Owner};
use super::note_pages_face::NotePagesItem;

/// The registry id of the feature and the owner of what it registers.
const FEATURE_ID: &str = "chapter-notes";

/// The entry of this module in `MODULES`.
pub(super) const UI: ModuleUi = ModuleUi {
    feature_id: FEATURE_ID,
    install,
};

fn install(hosts: &BookHosts) -> Result<(), HostError> {
    hosts.register(
        "note-pages",
        HostItem::NotePages(NotePagesItem {
            id: FEATURE_ID,
            owner: Owner::Feature(FEATURE_ID),
            order: 0,
        }),
    )
}
