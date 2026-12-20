//! GTK-free core of Stesura: Markdown codec, journaled storage, manuscript
//! projection and editing session.

pub mod editing_session;
mod error;
pub mod manuscript;
pub mod markdown;
pub mod storage;

pub use error::{Error, Result};
