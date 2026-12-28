//! Paragraphs and stanzas built from styled characters, for text that comes from
//! another application.
//!
//! The source of such a text says which marks each character has, not how they
//! nest. The nesting is the one formatting uses (see [`format`](super::format)),
//! so an imported paragraph has the shape it would have if it had been typed.

use super::edit::{build_inlines, Atom, Enclosing, Item, Wrapper};
use super::footnote::FootnoteWords;
use super::format::renested;
use super::model::{
    Inline, Mark, Paragraph, ParagraphStyle, PlaceholderId, SpanAttributes, UnknownInline, Verse,
};
use crate::Result;

/// One place of a styled line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Glyph {
    /// One character; never one the model reserves.
    Char(char),
    Placeholder {
        id: PlaceholderId,
        reminder: Box<str>,
    },
    /// Source the format defines and the model has no node for yet.
    Source(String),
    Footnote(FootnoteWords),
}

/// A place of a line and the marks it has.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Styled {
    pub(crate) glyph: Glyph,
    pub(crate) marks: Vec<Mark>,
}

impl Styled {
    fn item(self) -> Item {
        // Every item is its own node here; `renested` joins the runs.
        let enclosing = |mark| Enclosing {
            wrapper: Wrapper::Mark(mark),
            node: 0,
        };
        Item {
            marks: self.marks.into_iter().map(enclosing).collect(),
            atom: match self.glyph {
                Glyph::Char(c) => Atom::Char(c),
                Glyph::Placeholder { id, reminder } => Atom::Placeholder { id, reminder },
                Glyph::Source(raw) => Atom::Unknown(UnknownInline::new(raw)),
                Glyph::Footnote(words) => Atom::Footnote(words.content()),
            },
        }
    }
}

/// The inlines of one line. Marks never start or end on a space.
fn inlines(line: Vec<Styled>) -> Vec<Inline> {
    build_inlines(renested(line.into_iter().map(Styled::item).collect()), 0)
}

/// A paragraph of `style`.
///
/// # Errors
///
/// [`Error::UnsupportedText`](crate::Error::UnsupportedText) for a reserved character.
pub(crate) fn paragraph(style: ParagraphStyle, line: Vec<Styled>) -> Result<Paragraph> {
    Paragraph::new(style, inlines(line))
}

/// A paragraph whose whole text is in a span with `attributes`. An empty one has no
/// span, because a span holds something.
///
/// # Errors
/// As [`paragraph`].
pub(crate) fn spanned_paragraph(
    attributes: SpanAttributes,
    line: Vec<Styled>,
) -> Result<Paragraph> {
    let content = inlines(line);
    if content.is_empty() {
        return Paragraph::new(ParagraphStyle::Body, content);
    }
    Paragraph::new(
        ParagraphStyle::Body,
        vec![Inline::Span(attributes, content)],
    )
}

/// A stanza.
///
/// # Errors
///
/// As [`paragraph`], and
/// [`Error::InvalidDocument`](crate::Error::InvalidDocument) for a line that is empty
/// or starts with a space or a tab.
pub(crate) fn stanza(lines: Vec<Vec<Styled>>) -> Result<Verse> {
    Verse::new(lines.into_iter().map(inlines).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::model::{Block, Body, LineEnding, SectionMark};
    use crate::markdown::{parse_body, serialise_body};

    fn styled(text: &str, marks: &[Mark]) -> Vec<Styled> {
        text.chars()
            .map(|c| Styled {
                glyph: Glyph::Char(c),
                marks: marks.to_vec(),
            })
            .collect()
    }

    fn source(paragraph: Paragraph) -> String {
        let blocks = vec![Block::Paragraph(paragraph)];
        let body = Body::new(SectionMark::Unmarked, blocks, LineEnding::None).unwrap();
        let source = serialise_body(&body);
        assert_eq!(parse_body(&source), body, "{source}");
        source
    }

    #[test]
    fn overlapping_marks_nest_and_leave_the_spaces_outside() {
        let line = [
            styled("Uno ", &[Mark::Emphasis]),
            styled("due ", &[Mark::Emphasis, Mark::Strong]),
            styled("tre quattro", &[Mark::Strong]),
            styled(" ", &[Mark::Underline]),
            styled("cinque", &[]),
        ]
        .concat();
        assert_eq!(
            source(paragraph(ParagraphStyle::Body, line).unwrap()),
            "*Uno* ***due* tre quattro** cinque"
        );
    }

    #[test]
    fn a_span_goes_around_the_whole_paragraph() {
        let center = || SpanAttributes::new(".center".into()).unwrap();
        let line = [styled("Uno ", &[]), styled("due", &[Mark::Strong])].concat();
        assert_eq!(
            source(spanned_paragraph(center(), line).unwrap()),
            "[Uno **due**]{.center}"
        );
        assert_eq!(source(spanned_paragraph(center(), vec![]).unwrap()), "");
    }
}
