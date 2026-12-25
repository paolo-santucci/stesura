//! Placeholders in the text of a chapter: listing, inserting and rewording.
//!
//! A placeholder is one atomic inline, so it moves with the text around it and
//! resolving it is [`ChapterDocument::replace`] over its one scalar. What that
//! function cannot do, because a replacement is plain text, is here.

use super::edit::{
    flatten, kind_block, line_feed, locate_block, split_items, Atom, BlockKind, Item,
};
use super::format::renested;
use super::model::{Block, ChapterDocument, Inline, Paragraph, PlaceholderId, Verse};
use crate::{Error, Result};

/// One placeholder as it stands in the text of a chapter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PlacedMark {
    pub(crate) id: PlaceholderId,
    /// Offset of its scalar in the visible text of the chapter.
    pub(crate) offset: usize,
    pub(crate) reminder: Box<str>,
}

impl ChapterDocument {
    /// This chapter with a placeholder inserted at `offset`.
    ///
    /// Inside a run of marked text the placeholder takes the marks both of its
    /// neighbours carry, so the run stays one and resolving the placeholder gives
    /// back the text as it was.
    ///
    /// # Errors
    ///
    /// - [`Error::InvalidLocation`]: `offset` is past the end of the text.
    /// - [`Error::ProtectedContent`]: `offset` is on a scene break or an unknown
    ///   block, or inside an unknown inline.
    /// - [`Error::UnsupportedText`]: the reminder holds a line feed, `\r`, NUL or
    ///   U+FFFC.
    /// - [`Error::DuplicateIdentifier`]: the chapter holds `id` already.
    pub(crate) fn with_placeholder_at(
        &self,
        offset: usize,
        id: PlaceholderId,
        reminder: &str,
    ) -> Result<Self> {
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
        items.push(Item {
            marks,
            atom: Atom::Placeholder {
                id,
                reminder: reminder.into(),
            },
        });
        items.extend(tail);
        if reminder.contains(['\n', '\r', '\0', '\u{FFFC}']) {
            return Err(Error::UnsupportedText);
        }
        let mut next = blocks.to_vec();
        next[index] = kind_block(kind, renested(items))?;
        self.with_blocks(next)
    }

    /// This chapter with the reminder of placeholder `id` set to `reminder`, or
    /// `None` when the chapter does not hold it.
    ///
    /// # Errors
    ///
    /// [`Error::UnsupportedText`]: as [`ChapterDocument::with_placeholder_at`].
    pub(crate) fn with_reminder(&self, id: PlaceholderId, reminder: &str) -> Result<Option<Self>> {
        for (index, block) in self.body().blocks().iter().enumerate() {
            let reworded = match block {
                Block::Paragraph(paragraph) => {
                    let Some(content) = reworded(paragraph.content(), id, reminder) else {
                        continue;
                    };
                    Block::Paragraph(Paragraph::new(paragraph.style(), content)?)
                }
                Block::Verse(verse) => {
                    let Some((at, line)) = verse
                        .lines()
                        .iter()
                        .enumerate()
                        .find_map(|(at, line)| Some((at, reworded(line, id, reminder)?)))
                    else {
                        continue;
                    };
                    let mut lines = verse.lines().to_vec();
                    lines[at] = line;
                    Block::Verse(Verse::new(lines)?)
                }
                Block::SectionBreak(_) | Block::Unknown(_) => continue,
            };
            let mut next = self.body().blocks().to_vec();
            next[index] = reworded;
            return self.with_blocks(next).map(Some);
        }
        Ok(None)
    }

    /// The placeholders of the chapter in reading order.
    pub(crate) fn placeholders(&self) -> Vec<PlacedMark> {
        let mut found = Vec::new();
        let mut offset = 0;
        for (index, block) in self.body().blocks().iter().enumerate() {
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
                Block::SectionBreak(_) | Block::Unknown(_) => offset += 1,
            }
        }
        found
    }
}

/// The kind and items of a text block.
///
/// # Errors
///
/// [`Error::ProtectedContent`]: a scene break or an unknown block holds no text.
fn text_items(block: &Block) -> Result<(BlockKind, Vec<Item>)> {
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
        Block::SectionBreak(_) | Block::Unknown(_) => Err(Error::ProtectedContent),
    }
}

/// The sibling list with the reminder of `id` replaced at any depth, or `None`
/// when the list does not hold it.
fn reworded(content: &[Inline], id: PlaceholderId, reminder: &str) -> Option<Vec<Inline>> {
    let (index, inline) = content.iter().enumerate().find_map(|(index, inline)| {
        let inline = match inline {
            Inline::Placeholder { id: found, .. } if *found == id => Inline::Placeholder {
                id,
                reminder: reminder.into(),
            },
            Inline::Marked(mark, children) => {
                Inline::Marked(*mark, reworded(children, id, reminder)?)
            }
            Inline::Span(attributes, children) => {
                Inline::Span(attributes.clone(), reworded(children, id, reminder)?)
            }
            _ => return None,
        };
        Some((index, inline))
    })?;
    let mut next = content.to_vec();
    next[index] = inline;
    Some(next)
}

/// Adds the placeholders of a sibling list to `found` and moves `offset` past it.
fn collect(content: &[Inline], offset: &mut usize, found: &mut Vec<PlacedMark>) {
    for inline in content {
        match inline {
            Inline::Text(text) => *offset += text.chars().count(),
            Inline::Marked(_, children) | Inline::Span(_, children) => {
                collect(children, offset, found);
            }
            Inline::Placeholder { id, reminder } => {
                found.push(PlacedMark {
                    id: *id,
                    offset: *offset,
                    reminder: reminder.clone(),
                });
                *offset += 1;
            }
            Inline::Anchor(_) => *offset += 1,
            Inline::Unknown(unknown) => *offset += unknown.raw().chars().count(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::markdown::{parse_chapter, serialise_chapter};
    use uuid::Uuid;

    const RAW: u128 = 0x0000_0000_0000_4000_8000_0000_0000_0003;

    fn id() -> PlaceholderId {
        PlaceholderId::from_uuid(Uuid::from_u128(RAW))
    }

    fn chapter(source: &str) -> ChapterDocument {
        parse_chapter(Uuid::from_u128(1), None, source)
    }

    #[test]
    fn insert_list_reword_and_resolve_give_the_text_back() {
        for (source, offset) in [
            ("uno due", 3),
            ("uno due", 0),
            ("uno due", 7),
            ("", 0),
            ("un *corsivo lungo* qui", 6),
            ("a\n\n***\n\nb", 4),
            ("| verso uno\n| verso due", 14),
        ] {
            let before = chapter(source);
            let with = before.with_placeholder_at(offset, id(), "chi è?").unwrap();
            let found = with.placeholders();
            assert_eq!(found.len(), 1, "{source}");
            assert_eq!(found[0].offset, offset);
            assert_eq!(&*found[0].reminder, "chi è?");
            let reworded = with.with_reminder(id(), "il *fratello*").unwrap().unwrap();
            assert_eq!(&*reworded.placeholders()[0].reminder, "il *fratello*");
            // What is stored reads back as the same document.
            let stored = serialise_chapter(&reworded);
            assert_eq!(chapter(&stored).body(), reworded.body());
            let mut without = reworded;
            without.replace(offset..offset + 1, "").unwrap();
            assert_eq!(serialise_chapter(&without), source);
        }
    }

    #[test]
    fn a_placeholder_needs_text_around_it_and_a_one_line_reminder() {
        let doc = chapter("a\n\n***\n\nb `x` c");
        for (offset, reminder) in [(2, ""), (3, ""), (7, "")] {
            assert!(
                matches!(
                    doc.with_placeholder_at(offset, id(), reminder),
                    Err(Error::ProtectedContent)
                ),
                "{offset}"
            );
        }
        assert!(matches!(
            doc.with_placeholder_at(0, id(), "a\nb"),
            Err(Error::UnsupportedText)
        ));
        assert!(matches!(
            doc.with_placeholder_at(99, id(), ""),
            Err(Error::InvalidLocation)
        ));
        assert!(doc.with_reminder(id(), "x").unwrap().is_none());
    }
}
