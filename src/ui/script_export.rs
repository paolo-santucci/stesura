//! What Export… offers for a screenplay (SCR-06, mockup 81).
//!
//! These take the place of the formats of the books: a layout of prose does not fit a
//! screenplay (SCR-07). They need no module, so a screenplay can always leave Stesura.

use gettextrs::gettext;
use stesura_core::export::{ScriptFormat, ScriptPublication};
use stesura_core::manuscript::Manuscript;
use stesura_core::storage::Manifest;

use super::export_format::{ExportFormat, FormatItem};
use super::hosts::Owner;
use super::look;

const PDF: FormatItem = FormatItem {
    id: "pdf",
    owner: Owner::Shell,
    order: 100,
    format: ExportFormat::Pdf,
    title: || gettext("PDF"),
    subtitle: || gettext("US Letter pages in the format of the industry"),
};

const FILES: [FormatItem; 2] = [
    FormatItem {
        id: "fountain",
        owner: Owner::Shell,
        order: 200,
        format: ExportFormat::Script(ScriptFormat::Fountain),
        title: || gettext("Fountain"),
        subtitle: || gettext("Plain text that most screenwriting applications open"),
    },
    FormatItem {
        id: "fdx",
        owner: Owner::Shell,
        order: 300,
        format: ExportFormat::Script(ScriptFormat::FinalDraft),
        title: || gettext("Final Draft"),
        subtitle: || gettext("An FDX file for Final Draft"),
    },
];

/// The formats of a screenplay, with the PDF where there is a compiler for it.
pub(super) fn formats(has_pages: bool) -> Vec<FormatItem> {
    has_pages.then_some(PDF).into_iter().chain(FILES).collect()
}

/// The screenplay `manuscript` of the book of `manifest`; `None` for a book of prose.
pub(super) fn publication(
    manuscript: &Manuscript,
    manifest: &Manifest,
) -> Option<ScriptPublication> {
    let page = manuscript.chapters().first();
    let page = page.filter(|_| manuscript.is_screenplay())?;
    let book = &manifest.book;
    Some(ScriptPublication {
        title: book.title.clone(),
        author: book.author.clone(),
        language: book.language.clone(),
        body: page.body().clone(),
        style: look::current().library.script,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_screenplay_has_its_own_formats_and_no_pdf_without_a_compiler() {
        let ids = |has_pages| {
            formats(has_pages)
                .iter()
                .map(|own| own.id)
                .collect::<Vec<_>>()
        };
        assert_eq!(ids(true), ["pdf", "fountain", "fdx"]);
        assert_eq!(ids(false), ["fountain", "fdx"]);
    }
}
