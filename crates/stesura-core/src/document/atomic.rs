//! The atomic inlines of a chapter: finding them and putting one in the text.
//!
//! A placeholder, an anchor and a footnote each take one scalar of the visible text.
//! What they mean is the matter of their own modules; how one stands in the text
//! around it is here.

use super::edit::{
    block_len, flatten, kind_block, line_feed, locate_block, split_items, Atom, BlockKind, Item,
};
use super::format::renested;
use super::model::{Block, Body, ChapterDocument, Inline};
use crate::{Error, Result};

impl ChapterDocument {
    /// This chapter with `atom` inserted at `offset`.
    ///
    /// Inside a run of marked text it takes the marks both of its neighbours carry,
    /// so the run stays one and removing the atom gives back the text as it was.
    ///
    /// # Errors
    ///
    /// - [`Error::InvalidLocation`]: `offset` is past the end of the text.
    /// - [`Error::ProtectedContent`]: `offset` is on a scene break, an unknown
    ///   block or a LitRPG box, inside an unknown inline, or where the atom has no spelling.
    pub(super) fn with_atom_at(&self, offset: usize, atom: Atom) -> Result<Self> {
        let blocks = self.body().blocks();
        let (index, rel) = locate_block(blocks, offset)?;
        let (kind, items) = text_items(&blocks[index])?;
        let (mut items, tail) = split_items(items, rel)?;
        let marks = match (items.last(), tail.first()) {
            (Some(left), Some(right)) => left
                .marks
                .iter()
                .filter(|mark| right.marks.contains(mark))
                .cloned()
                .collect(),
            _ => Vec::new(),
        };
        items.push(Item { marks, atom });
        items.extend(tail);
        let mut next = blocks.to_vec();
        next[index] = kind_block(kind, renested(items))?;
        self.with_blocks(next)
    }
}

impl Body {
    /// The atomic inlines of the text in reading order, each with the offset of
    /// its scalar in the visible text.
    pub(crate) fn atomic_inlines(&self) -> Vec<(usize, &Inline)> {
        let mut found = Vec::new();
        let mut offset = 0;
        for (index, block) in self.blocks().iter().enumerate() {
            if index > 0 {
                offset += 1;
            }
            match block {
                Block::Paragraph(paragraph) => {
                    collect(paragraph.content(), &mut offset, &mut found);
                }
                Block::Verse(verse) => {
                    for (line_index, line) in verse.lines().iter().enumerate() {
                        if line_index > 0 {
                            offset += 1;
                        }
                        collect(line, &mut offset, &mut found);
                    }
                }
                Block::Litrpg(_) | Block::SectionBreak(_) | Block::Unknown(_) => {
                    offset += block_len(block);
                }
            }
        }
        found
    }
}

/// The kind and items of a text block.
///
/// # Errors
///
/// [`Error::ProtectedContent`]: a scene break or an unknown block holds no text, and a
/// box holds nothing but text.
pub(super) fn text_items(block: &Block) -> Result<(BlockKind, Vec<Item>)> {
    let mut items = Vec::new();
    match block {
        Block::Paragraph(paragraph) => {
            flatten(paragraph.content(), &mut Vec::new(), &mut items);
            Ok((BlockKind::Paragraph(paragraph.style()), items))
        }
        Block::Verse(verse) => {
            for (index, line) in verse.lines().iter().enumerate() {
                if index > 0 {
                    items.push(line_feed());
                }
                flatten(line, &mut Vec::new(), &mut items);
            }
            Ok((BlockKind::Verse, items))
        }
        // The text of a box is literal: no atom has a spelling there.
        Block::Litrpg(_) | Block::SectionBreak(_) | Block::Unknown(_) => {
            Err(Error::ProtectedContent)
        }
    }
}

/// Adds the atomic inlines of a sibling list to `found` and moves `offset` past it.
fn collect<'a>(content: &'a [Inline], offset: &mut usize, found: &mut Vec<(usize, &'a Inline)>) {
    for inline in content {
        match inline {
            Inline::Text(text) => *offset += text.chars().count(),
            Inline::Marked(_, children) | Inline::Span(_, children) => {
                collect(children, offset, found);
            }
            Inline::Placeholder { .. } | Inline::Anchor(_) | Inline::Footnote(_) => {
                found.push((*offset, inline));
                *offset += 1;
            }
            Inline::Unknown(unknown) => *offset += unknown.raw().chars().count(),
        }
    }
}
