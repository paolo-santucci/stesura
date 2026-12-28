//! What the examples that export a book share.

use std::error::Error;
use std::path::Path;

use stesura_core::export::{ChapterHeading, Publication};
use stesura_core::manuscript::Manuscript;
use stesura_core::storage::Library;

/// The first listed book of the library at `library`, whole.
pub fn first_book(library: &Path) -> Result<Publication, Box<dyn Error>> {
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
    Ok(Publication {
        id: book.id,
        title: book.title.clone(),
        author: book.author.clone(),
        language: book.language.clone(),
        manuscript,
        headings,
        settings: library.page_settings()?,
        has_title_page: true,
    })
}
