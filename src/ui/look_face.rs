//! A look of the paragraphs whose command a module offers (EDT-03).
//!
//! The formatting commands keep the action and what it does, because they write the
//! book; a module only says that the author wants the command. Text that has the look
//! shows it whether or not anything is offered.

use super::edit_actions::EditAction;
use super::hosts::ordered::Keyed;
use super::hosts::Owner;

/// The command of one look, offered by a module.
#[derive(Clone)]
pub(super) struct LookItem {
    pub(super) id: &'static str,
    pub(super) owner: Owner,
    /// The canonical order; lower comes first.
    pub(super) order: u32,
    pub(super) action: EditAction,
}

impl Keyed for LookItem {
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
