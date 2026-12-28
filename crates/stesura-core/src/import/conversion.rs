//! The pieces of a page as the body of a chapter.

use super::division::Spacing;
use super::source::{plain_line, words_of, Align, Line, Look, Piece, Text};
use crate::document::fragment::{collect_identifiers, with_fresh_identifiers};
use crate::document::model::{
    Block, Body, LineEnding, Paragraph, ParagraphStyle, SectionMark, SpanAttributes,
};
use crate::document::styled::{paragraph, spanned_paragraph, stanza};
use crate::markdown::{parse_body, serialise_body};
use crate::Result;
use std::collections::HashSet;

/// The body of `pieces`, as it reads once it is saved. Its placeholders and anchors
/// have identifiers of their own, and its sections none.
///
/// A break at either end of a page divides nothing and is left out.
pub(super) fn body(pieces: Vec<Piece>, spacing: Spacing) -> Body {
    let mut writer = Writer::default();
    let mut blanks = 0;
    for piece in pieces {
        match piece {
            Piece::Blank => {
                blanks += 1;
                continue;
            }
            Piece::Break => writer.divide(),
            Piece::Text(text) => {
                if spacing.divides(blanks) {
                    writer.divide();
                }
                // An empty line ends a stanza.
                if text.look != Look::Verse || blanks > 0 {
                    writer.end_stanza();
                }
                writer.text(text);
            }
            Piece::Block(block) => {
                if spacing.divides(blanks) {
                    writer.divide();
                }
                writer.block(block);
            }
            // Pages, titles and headings were dealt with when the text was divided.
            Piece::PageBreak | Piece::Title(_) | Piece::Heading(..) => {}
        }
        blanks = 0;
    }
    writer.end_stanza();
    let written = Body::new(SectionMark::Unmarked, writer.blocks, LineEnding::None);
    let read_back = |body: &Body| {
        let body = parse_body(&serialise_body(body));
        let mut own = HashSet::new();
        collect_identifiers(&body, &mut own);
        with_fresh_identifiers(&body, &own)
    };
    // Only a page without a block is refused here.
    written
        .and_then(|body| read_back(&body))
        .unwrap_or_else(|_| parse_body(""))
}

#[derive(Default)]
struct Writer {
    blocks: Vec<Block>,
    /// The lines of the stanza that is open.
    stanza: Vec<Line>,
    /// A break waits for the text after it.
    has_break: bool,
}

impl Writer {
    /// Puts a break between what is written and what comes next.
    fn divide(&mut self) {
        self.end_stanza();
        self.has_break = true;
    }

    fn block(&mut self, block: Block) {
        self.end_stanza();
        self.push(block);
    }

    fn push(&mut self, block: Block) {
        if std::mem::take(&mut self.has_break) && !self.blocks.is_empty() {
            self.blocks.push(Block::SectionBreak(SectionMark::Unmarked));
        }
        self.blocks.push(block);
    }

    fn text(&mut self, text: Text) {
        if text.look == Look::Verse && text.align.is_none() {
            self.stanza.extend(text.lines);
            return;
        }
        self.end_stanza();
        for (index, line) in text.lines.into_iter().enumerate() {
            // A line break starts another paragraph without an indent, which looks the
            // same.
            let style = if index > 0 || text.look == Look::Flush {
                ParagraphStyle::Flush
            } else {
                ParagraphStyle::Body
            };
            let built = built(style, text.align, line);
            self.push(Block::Paragraph(built));
        }
    }

    fn end_stanza(&mut self) {
        let lines = std::mem::take(&mut self.stanza);
        if lines.is_empty() {
            return;
        }
        match stanza(lines.clone()) {
            Ok(verse) => self.push(Block::Verse(verse)),
            Err(_) => {
                for line in lines {
                    let line = built(ParagraphStyle::Flush, None, line);
                    self.push(Block::Paragraph(line));
                }
            }
        }
    }
}

/// The paragraph of `line`. When its marks make no paragraph the format can hold, its
/// words come without them.
fn built(style: ParagraphStyle, align: Option<Align>, line: Line) -> Paragraph {
    let attributes = align.and_then(|align| {
        let name = match align {
            Align::Center => ".center",
            Align::Right => ".right",
        };
        SpanAttributes::new(name.to_owned())
    });
    let build = |line: Line| -> Result<Paragraph> {
        match &attributes {
            Some(attributes) => spanned_paragraph(attributes.clone(), line),
            None => paragraph(style, line),
        }
    };
    let unmarked = |mut line: Line| {
        line.iter_mut().for_each(|styled| styled.marks.clear());
        line
    };
    build(line.clone())
        .or_else(|_| build(unmarked(line.clone())))
        .or_else(|_| build(plain_line(&words_of(&line))))
        .expect("plain text without reserved characters makes a paragraph")
}

#[cfg(test)]
mod tests {
    use super::super::source::add_styled;
    use super::*;
    use crate::document::model::Mark;
    use crate::document::styled::{Glyph, Styled};
    use crate::document::FootnoteWords;

    fn text(look: Look, align: Option<Align>, lines: &[&str]) -> Piece {
        let lines = lines.iter().map(|line| plain_line(line)).collect();
        Piece::Text(Text::new(look, align, lines).unwrap())
    }

    fn prose(line: &str) -> Piece {
        text(Look::Prose, None, &[line])
    }

    fn source(pieces: Vec<Piece>) -> String {
        serialise_body(&body(pieces, Spacing::Usual(1)))
    }

    #[test]
    fn breaks_divide_scenes_and_nothing_at_the_ends() {
        use Piece::{Blank, Break};
        let pieces = vec![
            Break,
            prose("Uno."),
            Blank,
            prose("Due."),
            Break,
            Blank,
            Break,
        ];
        let more = [
            prose("Tre."),
            Blank,
            Blank,
            prose("Quattro."),
            Blank,
            Blank,
            Break,
        ];
        assert_eq!(
            source(pieces.into_iter().chain(more).collect()),
            "Uno.\n\nDue.\n\n***\n\nTre.\n\n***\n\nQuattro."
        );
        assert_eq!(source(vec![Blank, Break]), "");
    }

    #[test]
    fn looks_alignment_and_line_breaks() {
        let pieces = vec![
            text(Look::Prose, None, &["Uno", "due"]),
            text(Look::Flush, None, &["Tre"]),
            text(Look::Prose, Some(Align::Center), &["Quattro"]),
            text(Look::Verse, None, &["Il fiume,"]),
            text(Look::Verse, None, &["la notte."]),
            Piece::Blank,
            text(Look::Verse, None, &["Ancora."]),
        ];
        assert_eq!(
            source(pieces),
            "Uno\n\n[due]{.flush}\n\n[Tre]{.flush}\n\n[Quattro]{.center}\n\n\
             | Il fiume,\n| la notte.\n\n| Ancora."
        );
    }

    #[test]
    fn signs_of_markdown_in_the_words_stay_signs() {
        let words = [
            "# uno",
            "* due *",
            "[a](b) ^[c] <br> &amp; _x_",
            "1. tre",
            "| x",
            "~~~",
            "```",
        ];
        for words in words {
            let body = body(vec![prose(words)], Spacing::Rare);
            assert_eq!(body.visible_text(), words);
            assert!(body.is_plain_prose(), "{words}");
        }
    }

    #[test]
    fn underlined_text_next_to_a_note_keeps_both() {
        let mut line = Line::new();
        add_styled(&mut line, "Uno", &[]);
        line.push(Styled {
            glyph: Glyph::Footnote(FootnoteWords::plain("nota")),
            marks: Vec::new(),
        });
        add_styled(&mut line, "due", &[Mark::Underline]);
        let text = Text::new(Look::Prose, None, vec![line]).unwrap();
        assert_eq!(
            source(vec![Piece::Text(text)]),
            "Uno[^[nota]due]{.underline}"
        );
    }

    #[test]
    fn identifiers_are_new() {
        let id = "1c8e4b5f-7d2e-4b63-8e8f-4a9b2d3c5e6f";
        let marked = parse_body(&format!(
            "[]{{#s-{id}}}\n\n[Il ponte]{{#p-{id} .placeholder}} uno"
        ));
        let blocks = marked.blocks().iter().cloned().map(Piece::Block).collect();
        let source = source(blocks);
        assert!(source.starts_with("[Il ponte]{#p-"), "{source}");
        assert!(!source.contains(id), "{source}");
    }
}
