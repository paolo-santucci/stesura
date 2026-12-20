//! GTK-free core of Stesura: Markdown codec, journaled storage, manuscript
//! projection and editing session.

mod document;
pub mod editing_session;
mod error;
pub mod manuscript;
pub mod markdown;
pub mod storage;
#[cfg(test)]
mod testing;

pub use error::{Error, Result};
