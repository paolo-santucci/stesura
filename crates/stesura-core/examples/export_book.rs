//! Exports one book of a library, and draws its preview, for `tests/check_pdf.py`
//! and `tests/check_exports.py`.
//!
//! Usage: `cargo run -p stesura-core --example export_book -- LIBRARY DIR`
//!
//! Writes the first listed book of `LIBRARY` into the existing directory `DIR`:
//! `book.pdf`, `book.` and the extension of every other format of the build, and one
//! `page-N.png` per page of the preview, all through the public API that the
//! application uses. The cover of the EPUB is the first page. This is an example,
//! never part of the shipped application binary.

use std::error::Error;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use stesura_core::export::{
    CancelFlag, ChapterHeading, Composition, Destination, DocumentFormat, Publication, Typst,
};
use stesura_core::manuscript::Manuscript;
use stesura_core::storage::Library;

const USAGE: &str = "usage: export_book LIBRARY DIR";
/// Pages drawn by one run of the compiler, as in the application.
const PAGES_PER_RUN: usize = 24;

fn export(library: &Path, directory: &Path) -> Result<usize, Box<dyn Error>> {
    let library = Library::open(library)?;
    let listing = library.list()?;
    let first = listing.books.first().ok_or("the library has no book")?;
    let opened = library.load(first.manifest.book.id)?;
    let headings: Vec<ChapterHeading> = (1..)
        .zip(&opened.manifest.chapters)
        .map(|(number, chapter)| ChapterHeading {
            bookmark: Some(chapter.title.as_ref().map_or_else(
                || format!("Chapter {number}"),
                |title| format!("Chapter {number} – {title}"),
            )),
            number: Some(format!("Chapter {number}")),
            title: chapter.title.clone(),
        })
        .collect();
    let book = &opened.manifest.book;
    let manuscript = Manuscript::from_book(&opened)?;
    let publication = Publication {
        id: book.id,
        title: book.title.clone(),
        author: book.author.clone(),
        language: book.language.clone(),
        manuscript,
        headings,
        settings: library.page_settings()?,
        has_title_page: true,
    };
    let composition = Composition::new(&publication);
    let typst = Typst::find().ok_or("typst is not installed")?;
    let cancel = CancelFlag::default();
    let destination = Destination::chosen(directory.join("book.pdf"));
    typst
        .export_pdf(&composition, &destination, &cancel)
        .map_err(|error| format!("{error:?}"))?;
    let mut next = 1;
    // One run of the compiler at a time, until the last page of the book.
    loop {
        let drawn = typst
            .render_pages(&composition, next, PAGES_PER_RUN, &cancel)
            .map_err(|error| format!("{error:?}"))?;
        for (number, page) in (next..).zip(&drawn.pages) {
            std::fs::write(directory.join(format!("page-{number}.png")), page)?;
        }
        next += drawn.pages.len();
        if next > drawn.total {
            break;
        }
    }

    let cover = std::fs::read(directory.join("page-1.png"))?;
    for format in DocumentFormat::ALL {
        let path = directory.join(format!("book.{}", format.extension()));
        format
            .export(
                &publication,
                Some(&cover),
                &Destination::chosen(path),
                &cancel,
            )
            .map_err(|error| format!("{error:?}"))?;
    }
    Ok(next - 1)
}

fn main() -> ExitCode {
    let paths: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    let [library, directory] = paths.as_slice() else {
        eprintln!("{USAGE}");
        return ExitCode::from(1);
    };
    match export(library, directory) {
        Ok(pages) => {
            println!("exported {pages} pages to {}", directory.display());
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("export_book: {error}");
            ExitCode::from(2)
        }
    }
}
