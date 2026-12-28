//! Lossless, reversible Markdown codec for chapter and note bodies.
//!
//! [`parse_chapter`] and [`parse_body`] read stored source into the document
//! model, keeping every block or inline run they do not recognise verbatim;
//! [`serialise_chapter`] and [`serialise_body`] write it back so that parsing
//! then serialising reproduces the source. This is not a general CommonMark
//! parser, and it never rewrites source it does not understand.

pub(crate) mod attributes;
mod canonical;
pub(crate) mod demote;
mod escape;
mod inline;
pub(crate) mod litrpg;
#[cfg(test)]
mod pandoc_oracle;
mod parse;
#[cfg(test)]
mod performance;
#[cfg(test)]
mod properties;
mod script;
pub(crate) mod segments;
mod serialise;

pub(crate) use canonical::canonical_block;
pub(crate) use parse::{body_as_text, parse_item_body};
pub use parse::{parse_body, parse_chapter};
pub(crate) use serialise::footnote_source;
pub(crate) use serialise::opening_char;
#[cfg(feature = "more-exports")]
pub(crate) use serialise::{escape_line, inline_source};
pub use serialise::{serialise_body, serialise_chapter};
