//! A piece of a screenplay in a Markdown file: a fenced code block with the class
//! `fountain` (FILE-FORMAT.md).
//!
//! A scene that is set aside, a loose card and a note are Markdown files in every book.
//! Their screenplay text has to come back as it was, elements and identities too, so it
//! is spelled in Fountain and not as prose.

use super::segments::fence_around;
use crate::document::model::{Block, Body, LineEnding, SectionMark};
use crate::fountain::{self, Identities};

/// The source of `body` when it holds paragraphs of a screenplay; `None` for prose.
pub(super) fn source(body: &Body) -> Option<String> {
    let is_script = body.blocks().iter().any(|block| block.element().is_some());
    if !is_script {
        return None;
    }
    let text = fountain::write(&body.clone().of_script().ok()?, Identities::InText);
    let fence = fence_around(&text);
    Some(format!("{fence} fountain\n{text}{fence}"))
}

/// The blocks that `text`, the source of an item without its last line feed, spells
/// when it is nothing but what [`source`] writes.
pub(super) fn read(text: &str) -> Option<Vec<Block>> {
    let (opening, rest) = text.split_once('\n')?;
    let fence = opening.strip_suffix(" fountain")?;
    let script = rest.strip_suffix(fence)?;
    if !script.ends_with('\n') {
        return None;
    }
    let body = fountain::parse(script);
    // Another spelling is a code block of the author, which keeps its bytes.
    (source(&body).as_deref() == Some(text)).then(|| body.blocks().to_vec())
}

/// The body of an item file that holds a piece of a screenplay.
pub(super) fn body(text: &str, ending: LineEnding) -> Option<Body> {
    Body::new(SectionMark::Unmarked, read(text)?, ending).ok()
}
