//! The book as files for a reader (EXP-01, EXP-02).
//!
//! A [`Publication`] is what leaves the book: all of it or one chapter. From it
//! [`DocumentFormat`] makes the formats whose text flows, which Stesura writes
//! itself; [`Composition`] and [`Typst`] make the pages of the preview and the PDF.
//! What only the author sees is dropped in one place for each of the two ways.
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

mod archive;
mod composition;
mod destination;
mod document;
mod docx;
mod epub;
mod fdx;
mod fingerprint;
#[cfg(feature = "more-exports")]
mod html;
#[cfg(feature = "more-exports")]
mod manuscript_format;
#[cfg(feature = "more-exports")]
mod markdown;
mod markup;
mod paperback;
mod printed;
mod process;
mod publication;
mod script;
mod text;
mod xml;

pub use composition::Composition;
pub use destination::Destination;
pub use document::DocumentFormat;
pub use fingerprint::{fingerprint, script_fingerprint};
#[cfg(feature = "more-exports")]
pub use manuscript_format::{rounded_words, ManuscriptFont, ManuscriptFormat};
pub use paperback::{isbn_digits, BackPage, CoverFront, Paper, Paperback, Trim};
pub use process::{CancelFlag, ExportError, RenderedPages, Typst};
pub use publication::{ChapterHeading, Publication};
pub use script::{ScriptFormat, ScriptPublication};
