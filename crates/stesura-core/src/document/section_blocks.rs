//! A chapter as the list of its sections, and back.
//!
//! The model stores a section as the blocks between two breaks and its identity
//! as the mark of the break that opens it. Moving a section is moving both
//! together, so this module cuts a body into `(mark, blocks)` pairs and joins
//! such pairs into a body. What is moved where is the caller's decision.

use super::edit::valid_ending;
use super::model::{Block, Body, ChapterDocument, Paragraph, ParagraphStyle, SectionMark};
use crate::Result;

/// One section of a chapter: its identity and its text, without the break.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SectionBlocks {
    pub(crate) mark: SectionMark,
    pub(crate) blocks: Vec<Block>,
}

impl SectionBlocks {
    /// A section with one empty paragraph, where the author starts to write.
    ///
    /// # Errors
    /// None: an empty paragraph is valid.
    pub(crate) fn blank(mark: SectionMark) -> Result<Self> {
        let paragraph = Paragraph::new(ParagraphStyle::Body, Vec::new())?;
        Ok(Self {
            mark,
            blocks: vec![Block::Paragraph(paragraph)],
        })
    }

    /// Whether the section holds nothing but empty paragraphs.
    pub(crate) fn is_blank(&self) -> bool {
        self.blocks.iter().all(
            |block| matches!(block, Block::Paragraph(paragraph) if paragraph.content().is_empty()),
        )
    }
}

impl ChapterDocument {
    /// The sections in reading order; never empty.
    pub(crate) fn section_blocks(&self) -> Vec<SectionBlocks> {
        let mut sections = vec![SectionBlocks {
            mark: self.body().first_section(),
            blocks: Vec::new(),
        }];
        for block in self.body().blocks() {
            match (block, sections.last_mut()) {
                (Block::SectionBreak(mark), _) => sections.push(SectionBlocks {
                    mark: *mark,
                    blocks: Vec::new(),
                }),
                (block, Some(section)) => section.blocks.push(block.clone()),
                (_, None) => {}
            }
        }
        sections
    }

    /// This chapter with `sections` as its text: same identity and title. A
    /// chapter always has a section, so an empty list gives a blank one.
    ///
    /// # Errors
    /// [`crate::Error::DuplicateIdentifier`] when two sections hold the same
    /// anchor or placeholder.
    pub(crate) fn with_section_blocks(&self, sections: Vec<SectionBlocks>) -> Result<Self> {
        let mut sections = sections.into_iter();
        let first = match sections.next() {
            Some(first) if !first.blocks.is_empty() => first,
            // No text before the first break is one empty paragraph, as when the
            // author deletes it.
            first => {
                let mark = first.map_or(SectionMark::Unmarked, |section| section.mark);
                SectionBlocks::blank(mark)?
            }
        };
        let mark = first.mark;
        let mut blocks = first.blocks;
        for section in sections {
            blocks.push(Block::SectionBreak(section.mark));
            blocks.extend(section.blocks);
        }
        let ending = valid_ending(&blocks, self.body().ending());
        let body = Body::new(mark, blocks, ending)?;
        Ok(Self::new(self.id(), self.title().map(str::to_owned), body))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::markdown::{parse_chapter, serialise_chapter};
    use uuid::Uuid;

    fn chapter(source: &str) -> ChapterDocument {
        parse_chapter(Uuid::from_u128(1), None, source)
    }

    #[test]
    fn cutting_and_joining_gives_the_same_chapter() {
        let id = "0a1b2c3d-4e5f-4a6b-8c7d-9e0f1a2b3c4d";
        for source in [
            "",
            "one",
            "one\n\n***\n\ntwo\n",
            "one\n\n***\n\n***\n\nthree",
            &format!("[]{{#s-{id}}}\n\none\n\n***\n\ntwo"),
        ] {
            let chapter = chapter(source);
            let joined = chapter
                .with_section_blocks(chapter.section_blocks())
                .unwrap();
            assert_eq!(
                serialise_chapter(&joined),
                serialise_chapter(&chapter),
                "{source:?}"
            );
        }
    }

    #[test]
    fn a_blank_section_survives_the_file_wherever_it_is() {
        let written = chapter("one\n\n***\n\ntwo");
        for index in 0..=2 {
            let mut sections = written.section_blocks();
            let blank = SectionBlocks::blank(SectionMark::Unmarked).unwrap();
            sections.insert(index, blank);
            let joined = written.with_section_blocks(sections).unwrap();
            let read = chapter(&serialise_chapter(&joined));
            assert_eq!(read.section_blocks().len(), 3, "{index}");
            assert_eq!(read.body().visible_text(), joined.body().visible_text());
        }
    }

    #[test]
    fn a_chapter_that_lost_its_sections_is_blank() {
        let emptied = chapter("one").with_section_blocks(Vec::new()).unwrap();
        assert!(emptied.section_blocks()[0].is_blank());
        assert_eq!(emptied.body().visible_text(), "");
    }
}
