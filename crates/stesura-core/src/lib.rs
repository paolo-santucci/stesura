//! GTK-free core of Stesura: the versioned document model, the lossless
//! Markdown codec, journaled storage with typed recovery, the manuscript
//! projection, the editing session, the page layout and the spelling.
//!
//! Failures are reported as [`Error`]; each public fallible item documents its
//! variants under `# Errors`.

pub mod calendar;
pub mod comparison;
mod document;
pub mod editing_session;
mod error;
pub mod export;
pub mod features;
pub mod layout;
pub mod manuscript;
pub mod markdown;
pub mod page_format;
pub mod spelling;
pub mod storage;
#[cfg(test)]
mod testing;

pub use error::{Error, Result};
