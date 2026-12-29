//! GTK-free core of Stesura: the versioned document model, the lossless
//! Markdown codec, journaled storage with typed recovery, the manuscript
//! projection, the editing session, the page layout and the spelling.
//!
//! Failures are reported as [`Error`]; each public fallible item documents its
//! variants under `# Errors`.

pub mod calendar;
pub mod comparison;
pub mod cover;
#[cfg(feature = "covers")]
pub mod cover_painting;
#[cfg(feature = "read-aloud")]
pub mod dictionary;
mod document;
pub mod editing_session;
mod error;
pub mod export;
pub mod features;
pub mod fonts;
pub mod fountain;
pub mod import;
pub mod key_order;
pub mod layout;
pub mod manuscript;
pub mod markdown;
pub mod neo;
pub mod page_format;
pub mod page_kind;
pub mod page_look;
pub mod page_style;
pub mod pasted_outline;
pub mod progress;
pub mod screenplay;
#[cfg(any(feature = "focus-mode", feature = "read-aloud", feature = "vim-keys"))]
pub mod sentence;
#[cfg(feature = "read-aloud")]
pub mod speech;
pub mod spelling;
pub mod storage;
#[cfg(test)]
mod testing;
pub mod typing;
#[cfg(feature = "vim-keys")]
pub mod vim;
pub mod volume;
pub mod window_layout;

pub use error::{Error, Result};
