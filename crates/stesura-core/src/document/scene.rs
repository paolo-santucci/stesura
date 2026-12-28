//! Chapter-document operations for scene breaks.
//!
//! The three commands of the Enter gesture change the block structure of one
//! chapter, never its typed text: a scene break replaces an empty paragraph, a
//! stanza ends after one of its lines, and a break is removed so that the chapter
//! can be cut after it (M6D-14). Each is a pure function of the document and an
//! offset, so the session decides history and storage and this module decides
//! only what the new blocks are.

use super::edit::block_len;
use super::model::{
    Block, Body, ChapterDocument, LineEnding, Paragraph, ParagraphStyle, SectionMark, Verse,
};
use crate::{Error, Result};
use std::ops::Range;

/// Where a section starts in the visible text of its chapter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct SectionStart {
    /// The offset of what opens it: a scene break, or the heading of a scene.
    pub(crate) opens: usize,
    /// The offset of its first letter. The heading of a scene is part of its text.
    pub(crate) text: usize,
    pub(crate) mark: SectionMark,
}

impl SectionStart {
    /// The first offset where the caret is in the section and not in the one before.
    pub(crate) fn first_offset(self) -> usize {
        self.text.min(self.opens + 1)
    }
}

impl ChapterDocument {
    /// The document with the empty paragraph at `offset` replaced by a scene break
    /// followed by an empty body paragraph.
    ///
    /// The visible text grows by two scalars at `offset`: the break's U+FFFC and the
    /// separator before the new paragraph. The break is unmarked; it takes its
    /// identity when the chapter is next written.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidLocation`]: `offset` is past the end of the text, or is not
    /// the position of an empty text paragraph (a non-empty paragraph, a stanza, a
    /// scene break or an unknown block).
    pub(crate) fn with_scene_break_at(&self, offset: usize) -> Result<Self> {
        let index = self.empty_paragraph_at(offset)?;
        let mut blocks = self.body().blocks().to_vec();
        let replacement = [
            Block::SectionBreak(SectionMark::Unmarked),
            empty_body_paragraph()?,
        ];
        blocks.splice(index..=index, replacement);
        self.with_blocks(blocks)
    }

    /// The document with the stanza that holds `offset` cut after the line that ends
    /// there: the earlier lines stay a stanza, an empty body paragraph follows, and
    /// the later lines, if any, form a stanza after it.
    ///
    /// The visible text grows by one scalar at `offset`.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidLocation`]: `offset` is past the end of the text or is not the
    /// end of a stanza line.
    pub(crate) fn with_stanza_end_at(&self, offset: usize) -> Result<Self> {
        let locus = self.body().offsets().locate(offset)?;
        let Some(Block::Verse(verse)) = self.body().blocks().get(locus.block) else {
            return Err(Error::InvalidLocation);
        };
        // A stanza line is never empty and never holds a line feed, so the scalar
        // after a line end is the feed that joins it to the next line, the separator
        // after the stanza, or nothing at the end of the text. Inside a line the
        // scalar is text. The locus of a line end names that line first, because a
        // boundary belongs to the earlier leaf.
        let next = self.body().visible_text().chars().nth(offset);
        let (Some(&line), None | Some('\n')) = (locus.path.first(), next) else {
            return Err(Error::InvalidLocation);
        };
        let (head, tail) = verse.lines().split_at(line + 1);
        let mut replacement = vec![
            Block::Verse(Verse::new(head.to_vec())?),
            empty_body_paragraph()?,
        ];
        if !tail.is_empty() {
            replacement.push(Block::Verse(Verse::new(tail.to_vec())?));
        }
        let mut blocks = self.body().blocks().to_vec();
        blocks.splice(locus.block..=locus.block, replacement);
        self.with_blocks(blocks)
    }

    /// The range of visible text to delete so that the scene break just before the
    /// empty paragraph at `offset` disappears and the paragraph before the break
    /// absorbs that empty paragraph: the break, the separator after it and the
    /// separator before it (none when the break opens the chapter). Cutting the
    /// result at the start of the range leaves the earlier text in one chapter and
    /// an empty paragraph first in the next.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidLocation`]: `offset` is past the end of the text or is not the
    /// position of an empty text paragraph that directly follows a scene break.
    pub(crate) fn scene_break_removal_before(&self, offset: usize) -> Result<Range<usize>> {
        let index = self.empty_paragraph_at(offset)?;
        let after_break = index
            .checked_sub(1)
            .and_then(|before| self.body().blocks().get(before))
            .is_some_and(|block| matches!(block, Block::SectionBreak(_)));
        if !after_break {
            return Err(Error::InvalidLocation);
        }
        // The break is one scalar and the separator after it one more.
        let break_start = offset - 2;
        Ok(match break_start.checked_sub(1) {
            Some(separator_before) => separator_before..offset,
            None => 0..offset,
        })
    }

    /// Where the sections of the chapter start, in reading order. The first starts with
    /// the text, whatever its first block is.
    pub(crate) fn section_starts(&self) -> Vec<SectionStart> {
        let len = self.body().offsets().len();
        let mut starts = vec![SectionStart {
            opens: 0,
            text: 0,
            mark: self.body().first_section(),
        }];
        let mut offset = 0;
        for block in self.body().blocks() {
            if let Some(mark) = block.opens() {
                let text = match block {
                    // Past the break and the separator, except at the end of a chapter.
                    Block::SectionBreak(_) => (offset + 2).min(len),
                    _ => offset,
                };
                starts.push(SectionStart {
                    opens: offset,
                    text,
                    mark,
                });
            }
            offset += block_len(block) + 1;
        }
        starts
    }

    /// The index of the empty text paragraph whose start is `offset`. An empty
    /// paragraph is as long as nothing, so the offset that locates it is its start.
    fn empty_paragraph_at(&self, offset: usize) -> Result<usize> {
        let locus = self.body().offsets().locate(offset)?;
        match self.body().blocks().get(locus.block) {
            Some(Block::Paragraph(paragraph)) if paragraph.content().is_empty() => Ok(locus.block),
            _ => Err(Error::InvalidLocation),
        }
    }

    /// This chapter with other blocks: same identity, title and first section.
    /// A last empty body paragraph forbids a final newline, so the ending follows.
    pub(super) fn with_blocks(&self, blocks: Vec<Block>) -> Result<Self> {
        let ends_in_empty_body_paragraph = matches!(
            blocks.last(),
            Some(Block::Paragraph(paragraph))
                if paragraph.style() == ParagraphStyle::Body && paragraph.content().is_empty()
        );
        let ending = if ends_in_empty_body_paragraph {
            LineEnding::None
        } else {
            self.body().ending()
        };
        let body = Body::new(self.body().first_section(), blocks, ending)?;
        self.with_body(body)
    }
}

/// The paragraph that follows a scene break and ends a stanza.
fn empty_body_paragraph() -> Result<Block> {
    Paragraph::new(ParagraphStyle::Body, Vec::new()).map(Block::Paragraph)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::model::{Block, Inline, ParagraphStyle};
    use crate::markdown::{parse_chapter, serialise_chapter};
    use uuid::Uuid;

    const BREAK: char = '\u{FFFC}';

    fn chapter(source: &str) -> ChapterDocument {
        parse_chapter(Uuid::new_v4(), None, source)
    }

    /// A chapter whose second paragraph is empty: `A`, then the empty one.
    fn a_then_empty() -> ChapterDocument {
        let mut document = chapter("A");
        document.replace(1..1, "\n").expect("a paragraph break");
        document
    }

    fn kinds(document: &ChapterDocument) -> Vec<&'static str> {
        document
            .body()
            .blocks()
            .iter()
            .map(|block| match block {
                Block::Paragraph(paragraph) if paragraph.content().is_empty() => "empty",
                Block::Paragraph(_) => "paragraph",
                Block::Verse(verse) if verse.lines().len() == 1 => "stanza1",
                Block::Verse(_) => "stanza",
                Block::Litrpg(_) => "box",
                Block::SectionBreak(_) => "break",
                Block::Unknown(_) => "unknown",
            })
            .collect()
    }

    fn round_trips(document: &ChapterDocument) {
        let source = serialise_chapter(document);
        let reparsed = parse_chapter(document.id(), document.title().map(str::to_owned), &source);
        assert_eq!(&reparsed, document, "{source:?}");
    }

    #[test]
    fn a_scene_break_replaces_the_empty_paragraph_with_a_break_and_an_empty_one() {
        let document = a_then_empty();
        let before = document.clone();
        let next = document.with_scene_break_at(2).expect("an empty paragraph");
        assert_eq!(document, before, "the source document is untouched");
        assert_eq!(kinds(&next), ["paragraph", "break", "empty"]);
        assert_eq!(next.body().visible_text(), format!("A\n{BREAK}\n"));
        assert_eq!(next.body().ending(), LineEnding::None);
        let Block::Paragraph(last) = &next.body().blocks()[2] else {
            panic!("a paragraph is last");
        };
        assert_eq!(last.style(), ParagraphStyle::Body);
        round_trips(&next);
    }

    #[test]
    fn a_scene_break_keeps_the_blocks_after_the_empty_paragraph() {
        let mut document = chapter("A\n\nB");
        document
            .replace(2..2, "\n")
            .expect("an empty paragraph before B");
        assert_eq!(kinds(&document), ["paragraph", "empty", "paragraph"]);
        let next = document.with_scene_break_at(2).expect("an empty paragraph");
        assert_eq!(kinds(&next), ["paragraph", "break", "empty", "paragraph"]);
        assert_eq!(next.body().ending(), document.body().ending());
        round_trips(&next);
    }

    #[test]
    fn a_scene_break_is_refused_anywhere_but_on_an_empty_paragraph() {
        let mut document = chapter("A\n\nB");
        document.replace(1..1, "\n").expect("a paragraph break");
        let with_break = a_then_empty().with_scene_break_at(2).expect("a break");
        let stanza = chapter("| ab\n| cd");
        for (document, offset) in [
            (&document, 0),
            (&document, 99),
            (&with_break, 2),
            (&with_break, 1),
            (&stanza, 1),
            (&stanza, 5),
        ] {
            let before = document.clone();
            let error = document.with_scene_break_at(offset).expect_err("refused");
            assert!(
                matches!(error, Error::InvalidLocation),
                "{offset}: {error:?}"
            );
            assert_eq!(*document, before);
        }
    }

    #[test]
    fn a_stanza_ends_after_the_line_and_the_rest_forms_a_stanza() {
        let document = chapter("| ab\n| cd");
        let next = document.with_stanza_end_at(2).expect("the end of line one");
        assert_eq!(kinds(&next), ["stanza1", "empty", "stanza1"]);
        assert_eq!(next.body().visible_text(), "ab\n\ncd");
        round_trips(&next);
    }

    #[test]
    fn the_last_line_of_a_stanza_ends_it_with_an_empty_paragraph() {
        let document = chapter("| ab\n| cd");
        let next = document.with_stanza_end_at(5).expect("the end of line two");
        assert_eq!(kinds(&next), ["stanza", "empty"]);
        assert_eq!(next.body().visible_text(), "ab\ncd\n");
        assert_eq!(next.body().ending(), LineEnding::None);
        round_trips(&next);
    }

    #[test]
    fn a_stanza_end_keeps_marks_on_each_side() {
        let document = chapter("| *ab*\n| *cd*\n| ef");
        let next = document.with_stanza_end_at(2).expect("the end of line one");
        assert_eq!(kinds(&next), ["stanza1", "empty", "stanza"]);
        let Block::Verse(first) = &next.body().blocks()[0] else {
            panic!("a stanza first");
        };
        assert!(matches!(first.lines()[0][0], Inline::Marked(..)));
        round_trips(&next);
    }

    #[test]
    fn a_stanza_end_is_refused_anywhere_but_at_a_line_end() {
        let stanza = chapter("| ab\n| cd");
        let prose = chapter("ab\n\n| cd");
        for (document, offset) in [
            (&stanza, 0),
            (&stanza, 1),
            (&stanza, 3),
            (&stanza, 4),
            (&stanza, 99),
            (&prose, 2),
            (&prose, 0),
        ] {
            let before = document.clone();
            let error = document.with_stanza_end_at(offset).expect_err("refused");
            assert!(
                matches!(error, Error::InvalidLocation),
                "{offset}: {error:?}"
            );
            assert_eq!(*document, before);
        }
    }

    #[test]
    fn the_removal_covers_the_break_and_both_separators() {
        let document = a_then_empty().with_scene_break_at(2).expect("a break");
        assert_eq!(
            document
                .scene_break_removal_before(4)
                .expect("after a break"),
            1..4
        );
    }

    #[test]
    fn the_removal_of_a_leading_break_has_no_earlier_separator() {
        let mut document = chapter("***\n\nB");
        document.replace(2..2, "\n").expect("an empty paragraph");
        assert_eq!(kinds(&document), ["break", "empty", "paragraph"]);
        assert_eq!(
            document
                .scene_break_removal_before(2)
                .expect("after a break"),
            0..2
        );
    }

    #[test]
    fn the_removal_is_refused_unless_an_empty_paragraph_follows_a_break() {
        let after_break_text = chapter("A\n\n***\n\nB");
        let empty_after_text = a_then_empty();
        for (document, offset) in [
            (&after_break_text, 4),
            (&after_break_text, 2),
            (&empty_after_text, 2),
            (&empty_after_text, 99),
        ] {
            let error = document
                .scene_break_removal_before(offset)
                .expect_err("refused");
            assert!(
                matches!(error, Error::InvalidLocation),
                "{offset}: {error:?}"
            );
        }
    }
}
