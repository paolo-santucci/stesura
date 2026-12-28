//! What a screenplay is on paper and under the fingers: its lines and pages, its
//! counts, and what the keys do in it (SCR-01 to SCR-04, GOA-04).
//!
//! Everything here is pure: it reads the paragraphs of a script and answers. The
//! page on screen and the PDF take their lines from the one [`layout::ScriptPages`],
//! so that both have the same pages.

pub mod counts;
pub mod layout;
pub(crate) mod printed;
pub mod suggest;
pub(crate) mod typing;
