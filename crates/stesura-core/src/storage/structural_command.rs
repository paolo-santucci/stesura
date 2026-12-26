//! Reversible structural commands. Storage primitives remain responsible for
//! durability, conflict detection and preservation of participating prose.

use super::{
    ChapterDeletion, ChapterMerge, ChapterMetadataChange, ChapterReplacement, ChapterRestoration,
    ChapterSplit, Library, OpenedBook,
};
use crate::Result;

/// A reversible structural command using the existing storage primitives.
pub enum StructuralCommand {
    Metadata(ChapterMetadataChange),
    Delete(ChapterDeletion),
    Restore(ChapterRestoration),
    Split(ChapterSplit),
    Merge(ChapterMerge),
    Replace(Box<ChapterReplacement>),
}

impl StructuralCommand {
    pub(crate) fn apply(&self, library: &Library, book: &mut OpenedBook) -> Result<()> {
        match self {
            Self::Metadata(command) => command.apply(library, book),
            Self::Delete(command) => command.apply(library, book),
            Self::Restore(command) => command.apply(library, book),
            Self::Split(command) => command.apply(library, book),
            Self::Merge(command) => command.apply(library, book),
            Self::Replace(command) => command.apply(library, book),
        }
    }

    pub(crate) fn revert(&self, library: &Library, book: &mut OpenedBook) -> Result<()> {
        match self {
            Self::Metadata(command) => command.revert(library, book),
            Self::Delete(command) => command.revert(library, book),
            Self::Restore(command) => command.revert(library, book),
            Self::Split(command) => command.revert(library, book),
            Self::Merge(command) => command.revert(library, book),
            Self::Replace(command) => command.revert(library, book),
        }
    }
}
