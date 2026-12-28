//! The import of a manuscript written elsewhere: Word documents, plain text and
//! Markdown (IMP-01, IMP-02).
//!
//! [`FoundManuscript::read`] reads a file and writes nothing. What it finds is a
//! [`Manuscript`] like any other, so the application can show its pages, numbers and
//! words before anything is imported.
//! [`Library::create_with_pages`](crate::storage::Library::create_with_pages) then makes
//! a new book of it, and [`EditingSession::insert_pages`](crate::editing_session::EditingSession::insert_pages)
//! puts its pages in an open one.
//!
//! What a book of Stesura has no place for is left out or changed into the nearest
//! thing, and [`Notices`] says so. The file itself is never changed.
//!
//! The file is not trusted (STO-12). Only the parts of a document that hold its text are
//! read, up to a size; its links are not followed and nothing in it is run.

mod conversion;
mod division;
mod docx;
mod labels;
mod markdown;
mod notices;
mod plain_text;
mod script;
mod source;
#[cfg(test)]
mod tests;

pub use division::FoundBy;
pub use notices::{Notice, Notices};
pub use script::{FoundScript, SCRIPT_EXTENSIONS};

use crate::document::model::ChapterDocument;
use crate::manuscript::Manuscript;
use crate::page_kind::ChapterKind;
use crate::storage::chapter_title;
use division::{divide, Draft, Spacing};
use source::Source;
use std::fmt;
use std::fs;
use std::io;
use std::path::Path;
use uuid::Uuid;

/// The endings of the names of the files that can be imported, for a file chooser.
pub const EXTENSIONS: [&str; 5] = ["docx", "txt", "text", "md", "markdown"];

/// The most text read of a file, in bytes or letters. The longest novels have a few
/// millions, and each letter takes a hundred bytes of memory while it is converted.
const LARGEST_TEXT: u64 = 12 << 20;

/// Why a file cannot be imported.
#[derive(Debug)]
pub enum ImportError {
    /// The file cannot be read from the disk.
    Io(io::Error),
    /// The name has none of the [`EXTENSIONS`].
    UnknownFormat,
    /// The bytes are not text.
    NotText,
    /// A password protects the document.
    Protected,
    /// The document is one of Word 2003 or older.
    OldFormat,
    /// The file is no Word document, or a damaged one.
    Damaged,
    /// The file is larger than any manuscript, or says so.
    TooLarge,
    /// There is no text in the file.
    Empty,
}

impl From<io::Error> for ImportError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

/// Short English text for developers and logs; the application words its own messages.
impl fmt::Display for ImportError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Io(error) => return error.fmt(formatter),
            Self::UnknownFormat => "the format of the file is not known",
            Self::NotText => "the file holds no text",
            Self::Protected => "a password protects the document",
            Self::OldFormat => "the document is in the format of Word 2003 or older",
            Self::Damaged => "the document cannot be read",
            Self::TooLarge => "the file is too large",
            Self::Empty => "the file is empty",
        })
    }
}

impl std::error::Error for ImportError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(error) => Some(error),
            _ => None,
        }
    }
}

/// A manuscript as found in a file.
#[derive(Clone, Debug)]
pub struct FoundManuscript {
    /// The title the document gives, else the name of the file. It can be a title of a
    /// book as it is.
    pub title: String,
    /// The author the properties of the document name. Word fills them in by itself,
    /// so it can be the name of an account.
    pub author: Option<String>,
    pub found_by: FoundBy,
    /// The pages of the book, in order; there is one at least.
    pub pages: Manuscript,
    pub notices: Notices,
    /// The pages, by their index, with a table or a list that is paragraphs now.
    pub replaced: Vec<usize>,
}

impl FoundManuscript {
    /// Reads the file at `path`. Its format follows from its name.
    ///
    /// Reads the whole file: call it off the main thread.
    ///
    /// # Errors
    /// Every [`ImportError`].
    pub fn read(path: &Path) -> Result<Self, ImportError> {
        let extension = path.extension().and_then(|extension| extension.to_str());
        let extension = extension.unwrap_or_default().to_ascii_lowercase();
        let source = match extension.as_str() {
            "docx" => docx::read(open(path)?)?,
            "txt" | "text" => plain_text::read(&whole(path)?)?,
            "md" | "markdown" => markdown::read(&whole(path)?)?,
            "doc" => return Err(ImportError::OldFormat),
            _ => return Err(ImportError::UnknownFormat),
        };
        let name = path.file_stem().unwrap_or_default().to_string_lossy();
        Self::found(source, &name)
    }

    /// This manuscript without its list of contents, for a book that has one already.
    ///
    /// # Errors
    /// [`ImportError::Empty`] when there is no other page.
    pub fn without_contents(mut self) -> Result<Self, ImportError> {
        let is_contents = |page: &ChapterDocument| page.kind() == ChapterKind::Contents;
        let pages = self.pages.chapters();
        let Some(at) = pages.iter().position(|page| is_contents(page)) else {
            return Ok(self);
        };
        let left = pages.iter().filter(|page| !is_contents(page)).cloned();
        let left: Vec<_> = left.collect();
        if left.is_empty() {
            return Err(ImportError::Empty);
        }
        self.pages = self.pages.with_chapters(left);
        // A document has one page of contents at most, and no table or list in it.
        self.replaced.retain(|page| *page != at);
        for page in self.replaced.iter_mut().filter(|page| **page > at) {
            *page -= 1;
        }
        Ok(self)
    }

    /// Makes the pages of `source`, a file called `name`.
    fn found(mut source: Source, name: &str) -> Result<Self, ImportError> {
        let spacing = Spacing::of(&source.pieces);
        let divided = divide(&mut source);
        let chapter = |draft: Draft| {
            let title = draft.title.as_deref().map(without_controls);
            let title = chapter_title(title.as_deref()).ok().flatten();
            let body = conversion::body(draft.pieces, spacing);
            ChapterDocument::new(Uuid::new_v4(), title, body).of_kind(draft.kind)
        };
        let chapters: Vec<_> = divided.drafts.into_iter().map(chapter).collect();
        let is_empty = |page: &ChapterDocument| {
            page.title().is_none() && page.body().visible_text().trim().is_empty()
        };
        if chapters.iter().all(is_empty) {
            return Err(ImportError::Empty);
        }
        let titles = [divided.title, source.title, Some(name.to_owned())];
        let mut titles = titles.iter().flatten().map(|title| without_controls(title));
        Ok(Self {
            title: titles.find(|title| !title.is_empty()).unwrap_or_default(),
            author: source
                .author
                .map(|author| without_controls(&author))
                .filter(|author| !author.is_empty()),
            found_by: divided.found_by,
            // The identifiers are new, so no two pages share one.
            pages: Manuscript::new(chapters).map_err(|_| ImportError::Damaged)?,
            notices: source.notices,
            replaced: divided.replaced,
        })
    }
}

/// `text` on one line and without control characters, as a title has to be.
fn without_controls(text: &str) -> String {
    let spaced: String = text
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    spaced.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Opens a regular file: a device or a pipe could keep the reader waiting.
fn open(path: &Path) -> Result<fs::File, ImportError> {
    if !fs::metadata(path)?.is_file() {
        return Err(io::Error::from(io::ErrorKind::InvalidInput).into());
    }
    Ok(fs::File::open(path)?)
}

fn whole(path: &Path) -> Result<Vec<u8>, ImportError> {
    use io::Read;
    let mut bytes = Vec::new();
    // One byte more than the limit tells a file that goes on.
    open(path)?.take(LARGEST_TEXT + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > LARGEST_TEXT {
        return Err(ImportError::TooLarge);
    }
    Ok(bytes)
}
