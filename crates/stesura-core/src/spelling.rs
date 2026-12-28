//! Spelling of the text of a book: the dictionaries of this build, the words
//! the author added, the misspelled words of a text and their suggestions
//! (LNG-03 to LNG-06, PORT-06).
//!
//! The Hunspell dictionaries are compiled into the crate, so a language that
//! is listed always works: offline, in the Flatpak, and without a dictionary of
//! the host. Their sources, checksums and licences are in
//! `crates/stesura-core/dictionaries/README.md`.
//!
//! Nothing here changes a text. Every range is in Unicode scalar values.

mod language;
mod personal;
mod speller;
mod words;

pub use language::Language;
pub use speller::Speller;
#[cfg(feature = "read-aloud")]
pub(crate) use words::word_at;
