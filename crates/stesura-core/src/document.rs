//! Versioned document model: records, book metadata, offsets and edits.
//!
//! # Offset semantics
//!
//! - An offset is a Unicode scalar index into a chapter's **visible text**,
//!   matching `GtkTextIter` offsets.
//! - Visible text is the blocks' texts joined by one `"\n"`. A paragraph
//!   contributes the text of its `Text` leaves and the raw text of its `Unknown`
//!   inlines in order. `Marked` adds nothing. `Placeholder`, `Anchor` and
//!   `Footnote` add one U+FFFC each. A stanza and a LitRPG box contribute their lines
//!   joined by one `"\n"`. `SectionBreak` and `Unknown` blocks add one U+FFFC each. The
//!   chapter title and the `LineEnding` add nothing.
//! - The manuscript projection joins chapters with one virtual `"\n"` that
//!   belongs to no chapter. An edit may not remove it.
//! - For a plain-prose chapter the visible text equals the pre-M4 decoded prose.
//! - Positions are `(chapter UUID, offset)`. Node identity across edits is the
//!   UUID of atomic nodes, never an offset; a footnote has no identity.

mod atomic;
mod book;
// Crate-internal paths for the loader and the performance checks; the public
// export is pending.
pub(crate) use book::BookDocument;
// Wired in by the text save of a later M4 task.
#[allow(unused_imports)]
pub(crate) use book::{DuplicateSection, SectionIssues};
mod edit;
mod footnote;
mod format;
pub(crate) mod fragment;
mod items;
mod litrpg;
pub(crate) mod model;
mod offsets;
mod placeholder;
pub(crate) mod plain_text;
mod records;
pub(crate) mod scene;
pub(crate) mod script;
pub(crate) mod section_blocks;
pub(crate) mod section_identity;
pub(crate) use footnote::PlacedFootnote;
pub use footnote::{FootnoteRun, FootnoteWords};
pub(crate) mod styled;
pub use items::ItemLists;

pub use records::{
    CutDate, Darling, DarlingKind, DarlingOrigin, LooseCard, LooseKind, Note, NoteRole, NoteTarget,
    SectionNote,
};
