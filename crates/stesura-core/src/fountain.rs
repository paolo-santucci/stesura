//! The Fountain spelling of a screenplay (SCR-06, MC-01).
//!
//! Fountain is plain text in which the shape of a line says what it is:
//! `EXT. PORT - DAY` alone on its line opens a scene, a name in capitals over a line
//! is who says it. A line that would be taken for something else has a character in
//! front: `.` for a heading, `!` for action, `@` for a name, `>` for a transition.
//!
//! [`parse`] reads any Fountain text. [`write`] gives a text that [`parse`] reads
//! as the same body: it forces every line whose shape alone could be mistaken, by this
//! reader or by another. What Fountain has and a screenplay of Stesura has not, such as
//! a synopsis or a remark over many lines, is kept as it is.
//!
//! # What Fountain has no line for
//!
//! A shot, and a speech without a name over it, are written as action with a note at
//! the end that another application hides: `ANGLE ON THE DOOR [[element: shot]]`.
//! A placeholder is a note too, `[[reminder]]`.
//!
//! # Identities
//!
//! A book keeps the identities of its scenes and placeholders apart, in `script.toml`
//! (see [`index`]). Where there is no such file, as in a snapshot, they are notes that
//! begin with a hash: [`Identities`] says which of the two to write, and [`parse`]
//! reads both.

pub(crate) mod index;
mod inline;
mod line;
mod note;
mod parse;
mod published;
#[cfg(test)]
mod tests;
mod write;

pub(crate) use crate::document::script::canonical_paragraph;
pub use line::{is_capitals, is_heading, is_parenthetical, is_transition, place_in};
pub(crate) use parse::is_title_entry;
pub use parse::parse;
pub use published::published;
pub use write::{write, Identities};
