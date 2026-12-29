//! Reading aloud with the voices of the computer (requirement LNG-07).
//!
//! The voices belong to Speech Dispatcher, the service every GNOME desktop has for its
//! screen reader. [`Speaker`] talks to it over the socket of the author's session, so
//! nothing leaves the computer and no voice is part of Stesura. Which voice reads a book
//! is decided by [`voice_for`]; how fast is a [`Speed`].

mod socket;
mod speaker;
mod voices;

pub use speaker::{Speaker, SpeechError, Spoken};
pub use voices::{voice_for, Speed, Voice};
