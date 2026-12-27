//! The offer of a notes page for each chapter (NOT-01).
//!
//! The Notes view shows and writes every note; a module only says that the author wants
//! a page for each chapter, also for those without a note.

use super::hosts::ordered::Keyed;
use super::hosts::Owner;

/// A page of notes for each chapter, offered by a module.
#[derive(Clone)]
pub(super) struct NotePagesItem {
    pub(super) id: &'static str,
    pub(super) owner: Owner,
    /// The canonical order; lower comes first.
    pub(super) order: u32,
}

impl Keyed for NotePagesItem {
    fn id(&self) -> &'static str {
        self.id
    }
    fn owner(&self) -> Owner {
        self.owner
    }
    fn order(&self) -> u32 {
        self.order
    }
}
