//! Serialisation of the document model to Markdown.

//!
//! The inverse of the parser for every valid model: parsing the output yields an
//! equal [`Body`] (spec 5.1.3). Text runs are spelled by [`escape_text`]; every
//! other construct is written in its one canonical form (spec 5.2.2). Unknown
//! nodes hold source that the parser kept byte for byte, so they are copied as is.

use super::escape::{escape_text, Position};
use super::{litrpg, script};
use crate::document::model::{
    Block, Body, ChapterDocument, Inline, LineEnding, Mark, Paragraph, ParagraphStyle,
    PlaceholderId, SectionId, SectionMark, Verse,
};

/// Serialises a body as a list of segments joined by `"\n\n"`, then one `"\n"` only
/// for [`LineEnding::Newline`].
///
/// The segments are: the marker `[]{#s-<uuid>}` of a marked first section; then
/// for each block its source, where a break is `***` followed, when the section it
/// opens is marked, by one more segment, the marker of that section.
///
/// Infallible: the model's constructors already refuse every state that could
/// not be written back. The spellings are the ones of FILE-FORMAT.md.
///
/// A piece of a screenplay, which an item file can hold, is one fenced block of
/// Fountain: see [`super::script`].
pub fn serialise_body(body: &Body) -> String {
    if let Some(mut out) = script::source(body) {
        if body.ending() == LineEnding::Newline {
            out.push('\n');
        }
        return out;
    }
    let mut out = String::new();
    // Whether a segment is already written, so the next one needs a separator.
    let mut written = false;
    if let SectionMark::Marked(id) = body.first_section() {
        write_marker(&mut out, id);
        written = true;
    }
    for block in body.blocks() {
        if written {
            out.push_str("\n\n");
        }
        written = true;
        match block {
            Block::Paragraph(paragraph) => write_paragraph(&mut out, paragraph),
            Block::Verse(verse) => write_verse(&mut out, verse),
            Block::Litrpg(boxed) => out.push_str(&litrpg::source(boxed)),
            Block::SectionBreak(SectionMark::Unmarked) => out.push_str("***"),
            Block::SectionBreak(SectionMark::Marked(id)) => {
                out.push_str("***\n\n");
                write_marker(&mut out, *id);
            }
            Block::Unknown(unknown) => out.push_str(unknown.raw()),
        }
    }
    if body.ending() == LineEnding::Newline {
        out.push('\n');
    }
    out
}

/// Appends the marker of a section: `[]{#s-<uuid>}`.
fn write_marker(out: &mut String, id: SectionId) {
    out.push_str(&format!("[]{{#s-{}}}", id.uuid().hyphenated()));
}

/// Serialises the body of a chapter. The title mirrors the manifest and is not
/// part of the chapter file, so it is not written.
pub fn serialise_chapter(chapter: &ChapterDocument) -> String {
    serialise_body(chapter.body())
}

/// Appends one paragraph in the form of its style. The inline content is the
/// paragraph content, so its first and last text runs sit at the paragraph edges.
fn write_paragraph(out: &mut String, paragraph: &Paragraph) {
    let content = paragraph.content();
    match paragraph.style() {
        // One of a screenplay is written by `script::source`, never here.
        ParagraphStyle::Body | ParagraphStyle::Script(_) => write_content(out, content),
        ParagraphStyle::Flush => write_spanned(out, content, "flush"),
        ParagraphStyle::Aligned(alignment) => write_spanned(out, content, alignment.word()),
    }
}

/// Appends the content of a paragraph in a span with one class.
fn write_spanned(out: &mut String, content: &[Inline], class: &str) {
    out.push('[');
    write_content(out, content);
    out.push_str(&format!("]{{.{class}}}"));
}

/// Appends a stanza: one `| ` line per model line, joined by `"\n"`. Each line
/// is written as the content of a paragraph that begins after the bar and space, so
/// a line escapes its text exactly as the first line of a paragraph does.
fn write_verse(out: &mut String, verse: &Verse) {
    for (index, line) in verse.lines().iter().enumerate() {
        if index > 0 {
            out.push('\n');
        }
        out.push_str("| ");
        write_content(out, line);
    }
}

/// Appends the inline content of a paragraph. The content begins at the current
/// end of `out`, which is how a run knows what source character precedes it.
fn write_content(out: &mut String, content: &[Inline]) {
    let content_start = out.len();
    write_inlines(out, content, content_start, None);
}

/// Appends sibling inlines. `content_start` is the byte of `out` where the
/// paragraph content begins. `after` is the source character that follows the
/// list: `None` at the end of the paragraph content, otherwise the first character
/// of the closing delimiter of the enclosing mark. Only a list that starts and
/// ends the paragraph content has runs at its edges: inside a mark the delimiter
/// precedes and follows every run.
fn write_inlines(out: &mut String, content: &[Inline], content_start: usize, after: Option<char>) {
    let at_edges = content_start == out.len();
    let last = content.len().saturating_sub(1);
    for (index, inline) in content.iter().enumerate() {
        match inline {
            Inline::Text(text) => {
                let next = match content.get(index + 1) {
                    Some(sibling) => opening_char(sibling),
                    None => after,
                };
                let position = Position {
                    starts_paragraph: at_edges && index == 0,
                    ends_paragraph: after.is_none() && index == last,
                    previous: out[content_start..].chars().next_back(),
                    next,
                };
                out.push_str(&escape_text(text, position));
            }
            Inline::Marked(mark, children) => {
                let (open, close) = match mark {
                    Mark::Emphasis => ("*", "*"),
                    Mark::Strong => ("**", "**"),
                    Mark::Underline => ("[", "]{.underline}"),
                    Mark::Strike => ("~~", "~~"),
                };
                out.push_str(open);
                write_inlines(out, children, content_start, close.chars().next());
                out.push_str(close);
            }
            Inline::Span(attributes, children) => {
                out.push('[');
                write_inlines(out, children, content_start, Some(']'));
                out.push_str("]{");
                out.push_str(attributes.as_str());
                out.push('}');
            }
            Inline::Placeholder { id, reminder } => {
                out.push_str(&placeholder_source(*id, reminder))
            }
            Inline::Anchor(id) => out.push_str(&format!("[]{{#a-{}}}", id.uuid().hyphenated())),
            Inline::Footnote(words) => {
                out.push_str("^[");
                write_inlines(out, words, content_start, Some(']'));
                out.push(']');
            }
            Inline::Unknown(unknown) => out.push_str(unknown.raw()),
        }
    }
}

/// The canonical source of a placeholder: `[reminder]{#p-<uuid> .placeholder}`.
///
/// The reminder sits between the brackets, so a bracket is its neighbour on both
/// sides and it never begins or ends the paragraph; it is spelled by the one
/// escape table, like prose. Also the bytes an unknown inline keeps when a
/// repeated placeholder identifier is demoted.
pub(crate) fn placeholder_source(id: PlaceholderId, reminder: &str) -> String {
    let position = Position {
        starts_paragraph: false,
        ends_paragraph: false,
        previous: Some('['),
        next: Some(']'),
    };
    format!(
        "[{}]{{#p-{} .placeholder}}",
        escape_text(reminder, position),
        id.uuid().hyphenated()
    )
}

/// The source of a footnote whose text has no marks (FILE-FORMAT.md):
/// `^[text]`. The brackets around the text are its neighbours, as in a placeholder.
pub(crate) fn footnote_source(text: &str) -> String {
    let position = Position {
        starts_paragraph: false,
        ends_paragraph: false,
        previous: Some('['),
        next: Some(']'),
    };
    format!("^[{}]", escape_text(text, position))
}

/// The source of `content` as the whole of a paragraph.
#[cfg(feature = "more-exports")]
pub(crate) fn inline_source(content: &[Inline]) -> String {
    let mut out = String::new();
    write_content(&mut out, content);
    out
}

/// The source of `text`, a line without marks, as the whole of a paragraph.
#[cfg(feature = "more-exports")]
pub(crate) fn escape_line(text: &str) -> String {
    let position = Position {
        starts_paragraph: true,
        ends_paragraph: true,
        previous: None,
        next: None,
    };
    escape_text(text, position)
}

/// The first source character of a non-text inline, the one a preceding run abuts.
/// A text run is never followed by another, so `Text` has no answer here.
pub(crate) fn opening_char(inline: &Inline) -> Option<char> {
    match inline {
        Inline::Text(_) => None,
        Inline::Marked(Mark::Emphasis | Mark::Strong, _) => Some('*'),
        Inline::Marked(Mark::Underline, _) | Inline::Span(..) => Some('['),
        Inline::Marked(Mark::Strike, _) => Some('~'),
        Inline::Placeholder { .. } | Inline::Anchor(_) => Some('['),
        Inline::Footnote(_) => Some('^'),
        Inline::Unknown(unknown) => unknown.raw().chars().next(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::model::{
        AnchorId, LineEnding, Mark, Paragraph, PlaceholderId, SectionId, SectionMark, UnknownBlock,
        UnknownInline,
    };
    use uuid::Uuid;

    const ID: &str = "0b9f3a4e-6c1d-4a52-9d7e-3f8a1c2b4d5e";

    fn id() -> Uuid {
        Uuid::parse_str(ID).unwrap()
    }

    fn text(value: &str) -> Inline {
        Inline::Text(value.to_owned())
    }

    fn marked(mark: Mark, value: &str) -> Inline {
        Inline::Marked(mark, vec![text(value)])
    }

    fn paragraph(style: ParagraphStyle, content: Vec<Inline>) -> Block {
        Block::Paragraph(Paragraph::new(style, content).unwrap())
    }

    fn body(blocks: Vec<Block>, ending: LineEnding) -> Body {
        Body::new(SectionMark::Unmarked, blocks, ending).unwrap()
    }

    fn one(style: ParagraphStyle, content: Vec<Inline>) -> String {
        serialise_body(&body(vec![paragraph(style, content)], LineEnding::None))
    }

    #[test]
    fn every_inline_kind_has_its_canonical_spelling() {
        let content = vec![
            text("plain "),
            marked(Mark::Emphasis, "em"),
            text(" "),
            marked(Mark::Underline, "un"),
            text(" "),
            marked(Mark::Strike, "st"),
            Inline::Placeholder {
                id: PlaceholderId::from_uuid(id()),
                reminder: "note".into(),
            },
            Inline::Anchor(AnchorId::from_uuid(id())),
        ];
        let expected = format!(
            "plain *em* [un]{{.underline}} ~~st~~[note]{{#p-{ID} .placeholder}}[]{{#a-{ID}}}"
        );
        assert_eq!(one(ParagraphStyle::Body, content), expected);
    }

    #[test]
    fn a_placeholder_reminder_is_escaped_like_prose_and_may_be_empty() {
        let placeholder = |reminder: &str| Inline::Placeholder {
            id: PlaceholderId::from_uuid(id()),
            reminder: reminder.into(),
        };
        assert_eq!(
            one(
                ParagraphStyle::Body,
                vec![placeholder("a*b[c]\\\u{60}d\u{ab}\u{bb}")]
            ),
            format!("[a\\*b\\[c\\]\\\\\\\u{60}d\u{ab}\u{bb}]{{#p-{ID} .placeholder}}")
        );
        assert_eq!(
            one(ParagraphStyle::Body, vec![placeholder("")]),
            format!("[]{{#p-{ID} .placeholder}}")
        );
    }

    #[test]
    fn nested_marks_nest_their_delimiters() {
        let content = vec![Inline::Marked(
            Mark::Emphasis,
            vec![text("a"), marked(Mark::Strike, "b")],
        )];
        assert_eq!(one(ParagraphStyle::Body, content), "*a~~b~~*");
    }

    #[test]
    fn strong_and_its_nestings_have_one_spelling_each() {
        let strong = |children: Vec<Inline>| Inline::Marked(Mark::Strong, children);
        let emphasis = |children: Vec<Inline>| Inline::Marked(Mark::Emphasis, children);
        let rows = [
            (vec![strong(vec![text("a")])], "**a**"),
            (vec![strong(vec![emphasis(vec![text("x")])])], "***x***"),
            (
                vec![strong(vec![text("a "), emphasis(vec![text("b")])])],
                "**a *b***",
            ),
            (
                vec![emphasis(vec![text("a "), strong(vec![text("b")])])],
                "*a **b***",
            ),
            (
                vec![strong(vec![emphasis(vec![text("a")]), text(" b")])],
                "***a* b**",
            ),
            (
                vec![emphasis(vec![strong(vec![text("a")]), text(" b")])],
                "***a** b*",
            ),
        ];
        for (content, expected) in rows {
            assert_eq!(one(ParagraphStyle::Body, content), expected);
        }
    }

    #[test]
    fn every_block_kind_has_its_canonical_spelling() {
        let blocks = vec![
            paragraph(ParagraphStyle::Body, vec![text("body")]),
            Block::SectionBreak(SectionMark::Marked(SectionId::from_uuid(id()))),
            Block::Verse(Verse::new(vec![vec![text("verse")]]).unwrap()),
            Block::Verse(
                Verse::new(vec![vec![text("one")], vec![marked(Mark::Strong, "two")]]).unwrap(),
            ),
            paragraph(ParagraphStyle::Flush, vec![text("flush")]),
            paragraph(ParagraphStyle::Flush, vec![marked(Mark::Emphasis, "e")]),
            paragraph(ParagraphStyle::Body, vec![]),
        ];
        let expected = format!(
            "body\n\n***\n\n[]{{#s-{ID}}}\n\n| verse\n\n| one\n| **two**\n\n[flush]{{.flush}}\n\n[*e*]{{.flush}}\n\n"
        );
        let serialised = serialise_body(&body(blocks, LineEnding::None));
        assert_eq!(serialised, expected);
    }

    #[test]
    fn final_newline_follows_only_the_newline_ending() {
        let blocks = vec![paragraph(ParagraphStyle::Body, vec![text("a")])];
        assert_eq!(serialise_body(&body(blocks.clone(), LineEnding::None)), "a");
        assert_eq!(serialise_body(&body(blocks, LineEnding::Newline)), "a\n");
    }

    #[test]
    fn empty_body_paragraph_serialises_to_nothing() {
        assert_eq!(one(ParagraphStyle::Body, vec![]), "");
    }

    #[test]
    fn unknown_nodes_emit_their_raw_bytes() {
        let blocks = vec![
            Block::Unknown(UnknownBlock::new("# Heading\n".to_owned())),
            paragraph(
                ParagraphStyle::Body,
                vec![
                    text("see "),
                    Inline::Unknown(UnknownInline::new("[l](https://example.org)".to_owned())),
                    text(" now"),
                ],
            ),
            Block::Unknown(UnknownBlock::new("\n".to_owned())),
        ];
        let serialised = serialise_body(&body(blocks, LineEnding::None));
        assert_eq!(
            serialised,
            "# Heading\n\n\nsee [l](https://example.org) now\n\n\n"
        );
    }

    #[test]
    fn text_runs_follow_the_escape_table_and_paragraph_edges() {
        assert_eq!(
            one(ParagraphStyle::Body, vec![text("# a [b] *c*")]),
            "\\# a \\[b\\] \\*c\\*"
        );
        assert_eq!(
            one(ParagraphStyle::Body, vec![text(" a\t ")]),
            "&#32;a&#9;&#32;"
        );
        assert_eq!(one(ParagraphStyle::Body, vec![text("1. a")]), "1\\. a");
        let inner = vec![text("x "), marked(Mark::Emphasis, "# y"), text(" z")];
        assert_eq!(one(ParagraphStyle::Body, inner), "x *# y* z");
    }

    #[test]
    fn serialise_chapter_ignores_the_title() {
        let blocks = vec![paragraph(ParagraphStyle::Body, vec![text("a")])];
        let first = ChapterDocument::new(
            id(),
            Some("One".to_owned()),
            body(blocks.clone(), LineEnding::Newline),
        );
        let second = ChapterDocument::new(id(), None, body(blocks, LineEnding::Newline));
        assert_eq!(serialise_chapter(&first), "a\n");
        assert_eq!(serialise_chapter(&first), serialise_chapter(&second));
    }
}
