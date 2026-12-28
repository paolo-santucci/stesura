//! What of a screenplay leaves the book (SCR-06).
//!
//! Notes, Darlings and placeholders stay with the author, and so do the remarks that a
//! Fountain file keeps. Every export and every count reads the screenplay from here.

use crate::document::model::{Block, Body, ScriptElement};
use crate::document::script::{leaves, Leaf};

pub(crate) use crate::document::script::LeafMarks;

/// A paragraph as it is printed: each character with its marks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PrintedParagraph {
    pub(crate) element: ScriptElement,
    pub(crate) characters: Vec<(LeafMarks, char)>,
}

impl PrintedParagraph {
    pub(crate) fn text(&self) -> String {
        self.characters.iter().map(|(_, c)| c).collect()
    }
}

/// The paragraphs of `body` that are printed.
pub(crate) fn printed(body: &Body) -> Vec<PrintedParagraph> {
    let paragraph = |block: &Block| {
        let Block::Paragraph(paragraph) = block else {
            return None;
        };
        // A screenplay holds nothing that has no leaves.
        let leaves = leaves(paragraph.content()).unwrap_or_default();
        let characters = leaves.into_iter().filter_map(|(marks, leaf)| match leaf {
            Leaf::Char(c) => Some((marks, c)),
            Leaf::Placeholder(..) | Leaf::Unknown(_) => None,
        });
        Some(PrintedParagraph {
            element: paragraph.element()?,
            characters: characters.collect(),
        })
    };
    body.blocks().iter().filter_map(paragraph).collect()
}

/// Consecutive characters with the same marks, as one text.
pub(crate) fn runs(characters: &[(LeafMarks, char)]) -> Vec<(LeafMarks, String)> {
    let mut runs: Vec<(LeafMarks, String)> = Vec::new();
    for (marks, c) in characters {
        match runs.last_mut() {
            Some((last, text)) if last == marks => text.push(*c),
            _ => runs.push((*marks, c.to_string())),
        }
    }
    runs
}
