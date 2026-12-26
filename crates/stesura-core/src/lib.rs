//! GTK-free core of Stesura: the versioned document model, the lossless
//! Markdown codec, journaled storage with typed recovery, the manuscript
//! projection, the editing session and the spelling.
//!
//! Failures are reported as [`Error`]; each public fallible item documents its
//! variants under `# Errors`.

mod document;
pub mod editing_session;
mod error;
pub mod features;
pub mod manuscript;
pub mod markdown;
pub mod spelling;
pub mod storage;
#[cfg(test)]
mod testing;

pub use error::{Error, Result};
