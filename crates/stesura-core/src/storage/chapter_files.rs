//! Which files hold a chapter, and how its text goes to them and back (FILE-FORMAT.md).
//!
//! A chapter of a book is one Markdown file. A screenplay is one Fountain file and, in
//! `script.toml`, the identities that Fountain has no place for. Where a chapter is kept
//! as one text, as in a snapshot, a screenplay is a Fountain text with the identities
//! in it: its [`carried`] text.

use super::baseline::Baseline;
use super::book_file::BookFile;
use super::manifest::Chapter;
use crate::document::model::ChapterDocument;
use crate::fountain::{self, index, Identities};
use crate::markdown::{parse_chapter, serialise_chapter};
use crate::page_kind::ChapterKind;
use crate::{Error, Result};
use std::io;
use std::path::Path;
use uuid::Uuid;

/// The file with the text of a chapter.
pub(super) fn text_file(kind: ChapterKind, id: Uuid) -> BookFile {
    match kind {
        ChapterKind::Screenplay => BookFile::Script(id),
        _ => BookFile::Chapter(id),
    }
}

/// The files of `chapter` with what each holds, that of the text first.
///
/// # Errors
/// [`Error::Serialization`] when `script.toml` cannot be written.
pub(super) fn files_of(chapter: &ChapterDocument) -> Result<Vec<(BookFile, String)>> {
    let file = text_file(chapter.kind(), chapter.id());
    if chapter.kind() != ChapterKind::Screenplay {
        return Ok(vec![(file, serialise_chapter(chapter))]);
    }
    let text = fountain::write(chapter.body(), Identities::Apart);
    let identities = index::source(chapter.body())?;
    Ok(vec![(file, text), (BookFile::ScriptIndex, identities)])
}

/// Reads the files of the chapter that `entry` lists and records them in `baseline`.
///
/// A screenplay without `script.toml` is read as it is: its scenes get new identities at
/// the next save.
///
/// # Errors
/// Those of [`BookFile::read_text`] for the text, and [`Error::InvalidBook`] for a
/// `script.toml` that this build cannot read: a save would lose what it says.
pub(super) fn read(
    book_dir: &Path,
    entry: &Chapter,
    baseline: &mut Baseline,
) -> Result<ChapterDocument> {
    let file = text_file(entry.kind, entry.id);
    let text = file.read_text(book_dir)?.ok_or(Error::InvalidBook)?;
    let mut chapter = from_carried(entry, &text);
    baseline.record(file, Some(text));
    if entry.kind == ChapterKind::Screenplay {
        let identities = match BookFile::ScriptIndex.read_text(book_dir) {
            Err(Error::Io(error)) if error.kind() == io::ErrorKind::NotFound => None,
            read => read?,
        };
        if let Some(identities) = &identities {
            let body = index::applied(chapter.body(), identities).ok_or(Error::InvalidBook)?;
            chapter = chapter.with_body(body)?;
        }
        baseline.record(BookFile::ScriptIndex, identities);
    }
    Ok(chapter)
}

/// The whole of `chapter` as one text.
pub(super) fn carried(chapter: &ChapterDocument) -> String {
    match chapter.kind() {
        ChapterKind::Screenplay => fountain::write(chapter.body(), Identities::InText),
        _ => serialise_chapter(chapter),
    }
}

/// The carried text of the chapter that `entry` lists, as it was last read or written:
/// for a Markdown chapter, byte for byte.
///
/// # Errors
/// [`Error::InvalidBook`] when the book as read lacks the text.
pub(super) fn carried_as_read(
    entry: &Chapter,
    baseline: &Baseline,
    document: &ChapterDocument,
) -> Result<String> {
    if entry.kind == ChapterKind::Screenplay {
        return Ok(carried(document));
    }
    let text = baseline.text(text_file(entry.kind, entry.id));
    text.map(str::to_owned).ok_or(Error::InvalidBook)
}

/// The chapter that `entry` lists, from its [`carried`] text.
pub(super) fn from_carried(entry: &Chapter, text: &str) -> ChapterDocument {
    match entry.kind {
        ChapterKind::Screenplay => {
            ChapterDocument::new(entry.id, entry.title.clone(), fountain::parse(text))
                .of_kind(entry.kind)
        }
        kind => parse_chapter(entry.id, entry.title.clone(), text).of_kind(kind),
    }
}

#[cfg(test)]
mod tests;
