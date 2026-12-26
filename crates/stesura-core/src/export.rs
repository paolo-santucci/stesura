//! The book as pages: one composition for the preview and for the PDF.
//!
//! [`Composition`] turns the text of a book into Typst source, a derived
//! intermediate that is written nowhere but in a private temporary directory.
//! [`Typst`] runs the compiler on it as a child process, either to publish a PDF
//! or to draw pages for a preview. Both take the same [`Composition`], so what
//! the preview shows is what the PDF has (PAG-04).
//!
//! Everything here blocks and needs no main loop: the caller runs it on a worker
//! thread and stops it with a [`CancelFlag`] (EXP-08). It is never run while the
//! author types (ADR-05).

mod composition;
mod destination;
mod process;

pub use composition::{ChapterHeading, Composition};
pub use destination::Destination;
pub use process::{CancelFlag, ExportError, RenderedPages, Typst};
