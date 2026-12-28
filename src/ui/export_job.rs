//! One export, from the place of its files to what the author is told: what a format,
//! a page of the export dialog and the email draft each hand to [`BookExport`], which
//! runs them all in the same way (EXP-08).
//!
//! [`BookExport`]: super::book_export::BookExport

use std::path::{Path, PathBuf};

use stesura_core::export::{CancelFlag, ExportError};

use super::book_editor::BookEditor;
use super::export_format::FormatItem;
use super::output_tools::Scope;

/// Where the author puts the files.
pub(super) enum Place {
    /// One file, whose name the author chooses.
    File {
        /// The name that is proposed.
        name: String,
        /// The name of the format, translated.
        kind: String,
        media_type: &'static str,
        extension: &'static str,
    },
    /// A folder, for more files than one. None there is ever replaced.
    Folder,
    /// A file that the author did not ask for, such as an attachment.
    Fixed(PathBuf),
}

impl Place {
    /// One file in `format`, called `name` until the author changes it.
    pub(super) fn of_format(name: String, format: FormatItem) -> Self {
        Self::File {
            name,
            kind: (format.title)(),
            media_type: format.format.media_type(),
            extension: format.format.extension(),
        }
    }
}

/// What an export does. It is kept until the next one, for Try Again.
pub(super) struct Job {
    pub(super) scope: Scope,
    /// The id of the format that the next export proposes, for a job that has one.
    pub(super) format: Option<&'static str>,
    pub(super) place: Place,
    /// Takes the text as it is now, for the place that was chosen. An error is why there
    /// is nothing to export, for the author.
    pub(super) start: Start,
}

pub(super) type Start = Box<dyn Fn(&BookEditor, &Path) -> Result<Work, String>>;

/// The part of an export that runs away from the main thread.
pub(super) type Run = Box<dyn FnOnce(&CancelFlag) -> Result<(), ExportError> + Send>;

/// A text that is ready to be written.
pub(super) struct Work {
    pub(super) run: Run,
    pub(super) done: Done,
}

/// What follows an export that went well.
pub(super) enum Done {
    /// A toast that names the file and opens it.
    OpenFile(PathBuf),
    /// A toast that says `message` and shows `file` in its folder.
    OpenFolder { message: String, file: PathBuf },
    /// Whatever the job needs next.
    Then(Box<dyn FnOnce()>),
}
