//! The optional module More Exports: Markdown, a web page and plain text (EXP-01), and
//! Manuscript Format (EXP-03).
//!
//! It adds Import Chapters… to the main menu (IMP-02), whose work is that of the shell,
//! and its formats to the ones that Export… and Export Chapter… offer. The files
//! are written by the core; a format chosen while the module was on is not offered
//! once it is off.

mod manuscript_format;

use gettextrs::gettext;
use stesura_core::export::DocumentFormat;

use super::export_format::{ExportFormat, FormatItem};
use super::feature_modules::ModuleUi;
use super::hosts::menu_host::MenuEntry;
use super::hosts::{BookHosts, Books, HostError, HostItem, Owner};

/// The registry id of the feature and the owner of what it registers.
pub(super) const FEATURE_ID: &str = "more-exports";
const OWNER: Owner = Owner::Feature(FEATURE_ID);

pub(super) const FORMATS: [FormatItem; 3] = [
    FormatItem {
        id: "markdown",
        owner: OWNER,
        order: 400,
        format: ExportFormat::Document(DocumentFormat::Markdown),
        title: || gettext("Markdown"),
        subtitle: || gettext("Plain text with marks for italics and headings"),
    },
    FormatItem {
        id: "html",
        owner: OWNER,
        order: 500,
        format: ExportFormat::Document(DocumentFormat::Html),
        title: || gettext("Web Page"),
        subtitle: || gettext("One HTML file for a browser"),
    },
    FormatItem {
        id: "text",
        owner: OWNER,
        order: 600,
        format: ExportFormat::Document(DocumentFormat::Text),
        title: || gettext("Plain Text"),
        subtitle: || gettext("The words only, without formatting"),
    },
];

/// What the module gives to the window of a book.
pub(super) const UI: ModuleUi = ModuleUi {
    feature_id: FEATURE_ID,
    install: register,
};

fn register(hosts: &BookHosts) -> Result<(), HostError> {
    for format in FORMATS {
        hosts.register("export", HostItem::Format(format))?;
    }
    hosts.register(
        "export-page",
        HostItem::ExportPage(manuscript_format::MANUSCRIPT_FORMAT),
    )?;
    hosts.register(
        "main-menu.output",
        HostItem::Menu(MenuEntry {
            id: "import-chapters",
            owner: OWNER,
            // After Snapshots…, Preview, Export… and the email draft (mockup 52).
            order: 4,
            label: || gettext("Import Chapters…"),
            action: "win.import-chapters",
            target: None,
            accelerator: None,
            hide_when_disabled: false,
            books: Books::Prose,
        }),
    )
}
