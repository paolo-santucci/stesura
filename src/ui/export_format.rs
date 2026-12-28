//! What Export… needs to know of each format, and the three that every build has
//! (EXP-01).
//!
//! The formats are offers of the window (slot `export`), so a module adds its own
//! without the dialog knowing which they are.

use gettextrs::gettext;
use stesura_core::export::{DocumentFormat, ScriptFormat};

use super::hosts::ordered::Keyed;
use super::hosts::Owner;

/// How the file is made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ExportFormat {
    /// Pages, which the Typst compiler lays out.
    Pdf,
    /// Text that flows, written by Stesura.
    Document(DocumentFormat),
    /// A screenplay for another application, written by Stesura.
    Script(ScriptFormat),
}

impl ExportFormat {
    /// The ending of a file name, without its dot.
    pub(super) fn extension(self) -> &'static str {
        match self {
            Self::Pdf => "pdf",
            Self::Document(format) => format.extension(),
            Self::Script(format) => format.extension(),
        }
    }

    /// The type of the file, for a file chooser.
    pub(super) fn media_type(self) -> &'static str {
        match self {
            Self::Pdf => "application/pdf",
            Self::Document(format) => format.media_type(),
            Self::Script(format) => format.media_type(),
        }
    }
}

/// One format the author can choose.
#[derive(Clone, Copy)]
pub(super) struct FormatItem {
    /// Also kept on the device as the last format used, so it is never renamed.
    pub(super) id: &'static str,
    pub(super) owner: Owner,
    /// The canonical order; lower comes first.
    pub(super) order: u32,
    pub(super) format: ExportFormat,
    /// Its name, translated when called.
    pub(super) title: fn() -> String,
    /// What it is good for, translated when called.
    pub(super) subtitle: fn() -> String,
}

impl Keyed for FormatItem {
    fn id(&self) -> &'static str {
        self.id
    }
    fn owner(&self) -> Owner {
        self.owner
    }
    fn order(&self) -> u32 {
        self.order
    }
}

/// The pages of the preview, for a build that finds the Typst compiler.
pub(super) const PDF: FormatItem = FormatItem {
    id: "pdf",
    owner: Owner::Shell,
    order: 100,
    format: ExportFormat::Pdf,
    title: || gettext("PDF"),
    subtitle: || gettext("Pages as in the preview, to print or to read"),
};

/// The formats that need nothing but Stesura.
pub(super) const DOCUMENTS: [FormatItem; 2] = [
    FormatItem {
        id: "epub",
        owner: Owner::Shell,
        order: 200,
        format: ExportFormat::Document(DocumentFormat::Epub),
        title: || gettext("EPUB"),
        subtitle: || gettext("For e-readers and online bookstores"),
    },
    FormatItem {
        id: "docx",
        owner: Owner::Shell,
        order: 300,
        format: ExportFormat::Document(DocumentFormat::Docx),
        title: || gettext("Word Document"),
        subtitle: || gettext("To edit, or to send to an editor"),
    },
];
