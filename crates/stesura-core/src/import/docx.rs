//! Word documents: the text of a `.docx` file as pieces.
//!
//! A document is an archive of XML parts. Only those with text are read: the main part,
//! its styles, numbers and notes, and the name of the author.

mod numbering;
mod package;
mod styles;
#[cfg(test)]
pub(super) mod tests;
mod text;
pub(super) mod xml;

use super::source::{note_words, Source};
use super::ImportError;
use crate::document::FootnoteWords;
use numbering::Numbering;
use package::Package;
use std::collections::HashMap;
use std::fs::File;
use std::io::BufRead;
use styles::Styles;
use text::{Notes, TextReader};
use xml::for_each_child;

/// Reads a Word document.
///
/// # Errors
/// [`ImportError::Protected`], [`ImportError::OldFormat`], [`ImportError::Damaged`], [`ImportError::TooLarge`]
/// and [`ImportError::Io`].
pub(super) fn read(file: File) -> Result<Source, ImportError> {
    let mut package = Package::open(file)?;
    let styles = match package.related("styles")? {
        Some(part) => Styles::read(part)?,
        None => Styles::default(),
    };
    let numbering = match package.related("numbering")? {
        Some(part) => Numbering::read(part)?,
        None => Numbering::default(),
    };
    let mut reader = TextReader::new(styles, numbering);
    let mut notes = Notes::default();
    if let Some(part) = package.related("footnotes")? {
        notes.footnotes = read_notes(&mut reader, part)?;
    }
    if let Some(part) = package.related("endnotes")? {
        notes.endnotes = read_notes(&mut reader, part)?;
    }
    reader.notes = notes;
    for_each_child(package.main()?, Some("body"), |element| {
        reader.block(&element)
    })?;
    if reader.is_cut_short() {
        return Err(ImportError::Damaged);
    }
    let mut author = None;
    if let Some(part) = package.properties()? {
        for_each_child(part, None, |property| {
            if property.name == "creator" {
                author = Some(property.text());
            }
            Ok(())
        })?;
    }
    Ok(Source {
        title: None,
        author,
        pieces: reader.pieces,
        notices: reader.notices,
        replaced: reader.replaced,
    })
}

/// The words of the notes of a part, by their identifier.
fn read_notes(
    reader: &mut TextReader,
    part: impl BufRead,
) -> Result<HashMap<String, FootnoteWords>, ImportError> {
    let mut notes = HashMap::new();
    for_each_child(part, None, |note| {
        // The notes with a type are the lines Word draws above the others.
        let is_text = matches!(note.attribute("type"), None | Some("normal"));
        if let (true, Some(id)) = (is_text, note.attribute("id")) {
            let pieces = reader.apart(&note)?;
            notes.insert(id.to_owned(), note_words(pieces.into_iter()));
        }
        Ok(())
    })?;
    Ok(notes)
}
