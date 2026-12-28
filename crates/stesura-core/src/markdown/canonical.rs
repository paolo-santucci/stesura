//! Canonical form of one edited block.
//!
//! An edit rebuilds a paragraph from items and can leave a tree that no source
//! spells back: an unknown inline that ends in an unmatched opener next to typed
//! text, or an unknown inline that now spells a whole block. [canonical_block]
//! asks the codec itself, so no second copy of the grammar exists in the editor.

use super::{parse_body, serialise_body};
use crate::document::model::{Block, Body, LineEnding, SectionMark};
use crate::fountain::canonical_paragraph;
use crate::{Error, Result};

/// Returns `block` as the parser reads its own serialisation: that of Fountain for a
/// paragraph of a screenplay, that of Markdown for any other block.
///
/// A block the codec reads back unchanged is returned as it is. When the parser
/// reads the source as a different block with the same visible text (typed text
/// that an unknown opener absorbs, for example), the parsed block is returned:
/// offsets, carets and selections stay valid. Blocks are separated by a blank
/// line, so one block never changes how a neighbour is read.
///
/// The cost is linear in the size of the block.
///
/// # Errors
///
/// [`Error::ProtectedContent`]: the source would be read as a block of another
/// shape or width (an unknown inline that spells a section break or an
/// unknown block, for example), so the edit has no canonical result and is refused.
pub(crate) fn canonical_block(block: Block) -> Result<Block> {
    if let Block::Paragraph(paragraph) = &block {
        if paragraph.element().is_some() {
            return canonical_paragraph(paragraph).map(Block::Paragraph);
        }
    }
    let alone = Body::new(SectionMark::Unmarked, vec![block], LineEnding::None)?;
    let reparsed = parse_body(&serialise_body(&alone));
    if reparsed == alone {
        return Ok(alone.into_single_block());
    }
    let [parsed] = reparsed.blocks() else {
        return Err(Error::ProtectedContent);
    };
    // A break comes from an explicit break, never from text that spells one.
    if matches!(parsed, Block::SectionBreak(_)) {
        return Err(Error::ProtectedContent);
    }
    if reparsed.visible_text() != alone.visible_text() {
        return Err(Error::ProtectedContent);
    }
    Ok(parsed.clone())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::model::{Inline, Mark, Paragraph, ParagraphStyle, UnknownInline, Verse};

    fn paragraph(content: Vec<Inline>) -> Block {
        Block::Paragraph(Paragraph::new(ParagraphStyle::Body, content).unwrap())
    }

    fn unknown(raw: &str) -> Inline {
        Inline::Unknown(UnknownInline::new(raw.to_owned()))
    }

    #[test]
    fn a_canonical_block_is_returned_unchanged() {
        let block = paragraph(vec![Inline::Text("plain".to_owned())]);
        assert_eq!(canonical_block(block.clone()).unwrap(), block);
    }

    #[test]
    fn text_after_an_unmatched_opener_merges_into_the_unknown_inline() {
        let block = paragraph(vec![unknown("~~"), Inline::Text("0".to_owned())]);
        assert_eq!(
            canonical_block(block).unwrap(),
            paragraph(vec![unknown("~~0")])
        );
    }

    #[test]
    fn an_unknown_inline_that_spells_a_section_break_or_marker_is_refused() {
        for raw in ["***", "[]{#s-0b9f3a4e-6c1d-4a52-9d7e-3f8a1c2b4d5e}"] {
            let block = paragraph(vec![unknown(raw)]);
            assert!(
                matches!(canonical_block(block), Err(Error::ProtectedContent)),
                "{raw}"
            );
        }
    }

    #[test]
    fn a_stanza_is_canonical_and_a_stanza_line_is_read_as_a_line() {
        let stanza = |lines: Vec<Vec<Inline>>| Block::Verse(Verse::new(lines).unwrap());
        let block = stanza(vec![
            vec![Inline::Text("a".to_owned())],
            vec![Inline::Marked(
                Mark::Strong,
                vec![Inline::Text("b".to_owned())],
            )],
        ]);
        assert_eq!(canonical_block(block.clone()).unwrap(), block);
        let merged = stanza(vec![vec![unknown("~~"), Inline::Text("0".to_owned())]]);
        assert_eq!(
            canonical_block(merged).unwrap(),
            stanza(vec![vec![unknown("~~0")]])
        );
    }

    #[test]
    fn a_marked_section_break_is_canonical() {
        let id = crate::document::model::SectionId::new();
        let block = Block::SectionBreak(SectionMark::Marked(id));
        assert_eq!(canonical_block(block.clone()).unwrap(), block);
    }

    #[test]
    fn an_unknown_inline_that_would_read_as_another_block_is_refused() {
        let block = paragraph(vec![unknown("```")]);
        assert!(matches!(
            canonical_block(block),
            Err(Error::ProtectedContent)
        ));
    }
}
