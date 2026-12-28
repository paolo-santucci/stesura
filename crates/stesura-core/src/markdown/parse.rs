//! Markdown parsing into the document model.
//!
//! [parse_body] is the block parser of spec 5.2.2. It is total: any UTF-8
//! string yields a [Body], and `serialise_body` writes that body back as the
//! same bytes (spec 5.1.3). Whatever the model cannot represent canonically is
//! kept byte for byte in an unknown node, never rewritten.

use super::demote::{demote_inlines, Seen};
use super::inline::parse_inline;
use super::segments::segments;
use super::{litrpg, script, serialise_body};
use crate::document::model::{
    Alignment, Block, Body, ChapterDocument, LineEnding, LitrpgBox, Paragraph, ParagraphStyle,
    SectionId, SectionMark, UnknownBlock, Verse,
};
use uuid::Uuid;

/// Parses a body (a chapter, note or Darling file) into blocks.
///
/// The source is cut at its blank lines into [segments], one per block; the blank
/// lines of a fenced code block, such as a LitRPG box, stay inside it. One final
/// `"\n"` that is not part of a separator is stripped first and recorded as
/// [LineEnding::Newline]. Each segment is classified by [classify] (spec 5.2.2,
/// rules 1 to 6); a segment the grammar does not model becomes an unknown block.
///
/// Verse (FILE-FORMAT.md): a segment whose every line is `| ` followed by text
/// that does not start with a space or tab is one `Block::Verse`, one line per
/// source line. A bare `|`, a `| ` with nothing after it, a line that starts
/// with two spaces or a tab after the bar, or a line that is not a bar line at
/// all makes the whole segment an unknown block (MR-03).
///
/// Sections (FILE-FORMAT.md): a segment `***` is a `Block::SectionBreak`. A
/// segment `[]{#s-<uuid>}` is a section marker and is typed only at two places:
/// as the first segment, where it marks the first section, or directly after a
/// bare `***`, where it marks the section that break opens. Anywhere else, as a
/// second marker of one section, or in any other spelling (uppercase or malformed
/// UUID), it is an unknown block with the same bytes. A bare `***` stays
/// `SectionMark::Unmarked`: opening a chapter never invents an identifier (FR-09).
/// A chapter that is only a marker has no block.
///
/// Total and panic-free for every input. An anchor or placeholder identifier that
/// repeats inside the body keeps its first occurrence typed; each later one becomes
/// an unknown node with the same bytes, because [Body] refuses duplicates. A
/// section identifier that repeats stays typed (FR-11): reporting and reassigning
/// it is the work of the section identity step. Anchor and placeholder repeats
/// across chapters are demoted by the book assembly.
pub fn parse_body(source: &str) -> Body {
    parse_with(source, &mut Seen::new(), true)
}

/// Parses the body of an item file (a note or a Darling).
///
/// Like [parse_body], but an item owns no identifier and no section of the text:
/// every section break and marker is an unknown block, and every anchor and
/// placeholder is demoted to an unknown node holding its canonical spelling, the
/// first occurrence included. The bytes are preserved.
#[allow(dead_code)] // Wired into the item files by a later M4 task.
pub(crate) fn parse_item_body(source: &str) -> Body {
    let (text, ending) = split_final_newline(source);
    if let Some(body) = script::body(text, ending) {
        return body;
    }
    parse_with(source, &mut Seen::every(), false)
}

/// The body of an item as text again: its identifiers are typed once more. A piece of a
/// screenplay has kept them.
pub(crate) fn body_as_text(item: &Body) -> Body {
    if item.blocks().iter().any(|block| block.element().is_some()) {
        return item.clone();
    }
    parse_body(&serialise_body(item))
}

/// Parses `source` with the identifiers already typed in `seen`. `sections` tells
/// whether the body may hold sections (a chapter) or not (an item).
fn parse_with(source: &str, seen: &mut Seen, sections: bool) -> Body {
    let (text, ending) = split_final_newline(source);
    let mut first_section = SectionMark::Unmarked;
    let mut blocks: Vec<Block> = Vec::new();
    // There is always one segment at least. Each segment adds one block, except
    // a marker that is folded into the section it marks.
    for (index, segment) in segments(text).into_iter().enumerate() {
        match classify(segment, sections) {
            Shape::Marker(id) if index == 0 => first_section = SectionMark::Marked(id),
            Shape::Marker(id) => match blocks.last_mut() {
                // The previous segment is a bare break: the marker names its section.
                Some(Block::SectionBreak(mark @ SectionMark::Unmarked)) => {
                    *mark = SectionMark::Marked(id)
                }
                _ => blocks.push(Block::Unknown(UnknownBlock::new(segment.to_owned()))),
            },
            shape => blocks.push(parse_block(segment, shape, seen)),
        }
    }
    // Every state Body::new refuses is excluded above: the first segment is a block
    // unless it is a marker (then the section is marked), duplicates are demoted and
    // a final newline is never recorded after an empty segment. The fallback keeps
    // the function total should that reasoning ever be wrong; it loses no byte.
    Body::new(first_section, blocks, ending)
        .unwrap_or_else(|_| whole_source_as_unknown_block(source))
}

/// Parses the body of a chapter file. The identity and title come from the
/// manifest and are carried through unchanged: they never depend on the source.
pub fn parse_chapter(id: Uuid, title: Option<String>, source: &str) -> ChapterDocument {
    ChapterDocument::new(id, title, parse_body(source))
}

/// What a segment is, before its content is parsed.
enum Shape<'a> {
    Unknown,
    /// `***` alone.
    SectionBreak,
    /// `[]{#s-<uuid>}` alone, with a lowercase hyphenated UUID; whether it is typed
    /// depends on where it stands, which only the caller knows.
    Marker(SectionId),
    /// A paragraph of the given style whose inline source is the borrowed text.
    Paragraph(ParagraphStyle, &'a str),
    /// A stanza: the whole segment, every line of which [is_stanza] accepted.
    Verse(&'a str),
    /// A LitRPG box.
    Litrpg(LitrpgBox),
}

/// Splits off the final newline. It is a line ending only when it is not the
/// second newline of a separator, and not the whole source: a lone `"\n"` would
/// leave an empty last paragraph, a state [Body::new] refuses.
fn split_final_newline(source: &str) -> (&str, LineEnding) {
    match source.strip_suffix('\n') {
        Some(rest) if !rest.is_empty() && !rest.ends_with('\n') => (rest, LineEnding::Newline),
        _ => (source, LineEnding::None),
    }
}

fn whole_source_as_unknown_block(source: &str) -> Body {
    let block = Block::Unknown(UnknownBlock::new(source.to_owned()));
    Body::new(SectionMark::Unmarked, vec![block], LineEnding::None)
        .expect("a body of one unknown block is always valid")
}

/// Builds the block of a classified segment, demoting a repeated identifier. A
/// [Shape::Marker] is placed by the caller, so here it is an unknown block.
fn parse_block(segment: &str, shape: Shape<'_>, seen: &mut Seen) -> Block {
    let unknown = || Block::Unknown(UnknownBlock::new(segment.to_owned()));
    match shape {
        Shape::Unknown | Shape::Marker(_) => unknown(),
        Shape::SectionBreak => Block::SectionBreak(SectionMark::Unmarked),
        Shape::Litrpg(boxed) => Block::Litrpg(boxed),
        Shape::Verse(stanza) => {
            let mut lines = Vec::new();
            // Every line was checked by is_stanza, so each starts with the bar
            // and a space. The lines are demoted in order, so the first
            // occurrence of an identifier is the one that stays typed.
            for line in stanza.split('\n') {
                let inline_source = line.strip_prefix("| ").unwrap_or(line);
                lines.push(demote_inlines(parse_inline(inline_source), seen));
            }
            match Verse::new(lines) {
                Ok(verse) => Block::Verse(verse),
                // parse_inline satisfies the line invariants; keep the bytes if not.
                Err(_) => unknown(),
            }
        }
        Shape::Paragraph(style, inline_source) => {
            let content = demote_inlines(parse_inline(inline_source), seen);
            match Paragraph::new(style, content) {
                Ok(paragraph) => Block::Paragraph(paragraph),
                // parse_inline satisfies the paragraph invariants; keep the bytes if not.
                Err(_) => unknown(),
            }
        }
    }
}

/// Classifies one segment by the first matching rule of spec 5.2.2. `sections` is
/// false for an item body, where a break and a marker are unknown blocks.
fn classify(segment: &str, sections: bool) -> Shape<'_> {
    // Rule 1: a multi-line construct is unmodelled (a CRLF file lands here too),
    // except a stanza, whose every line is a bar line, and a LitRPG box.
    if segment.contains('\n') {
        return match is_stanza(segment) {
            true => Shape::Verse(segment),
            false => litrpg::read(segment).map_or(Shape::Unknown, Shape::Litrpg),
        };
    }
    // Rule 2: the section grammar. A segment spelled like a marker but not
    // canonical (uppercase or malformed UUID) is an unknown block, not a span.
    if sections && segment == "***" {
        return Shape::SectionBreak;
    }
    if is_marker_spelling(segment) {
        return match (sections, marker_id(segment)) {
            (true, Some(id)) => Shape::Marker(id),
            _ => Shape::Unknown,
        };
    }
    // Rule 3.
    if starts_unmodelled_block(segment) {
        return Shape::Unknown;
    }
    // Rule 4: a one-line stanza. A bare bar, a bar and space with nothing after
    // it, and a line led by a space or tab are not canonical lines and stay
    // unknown to keep their bytes (MR-03).
    if segment == "|" || segment.starts_with("| ") {
        return match is_stanza(segment) {
            true => Shape::Verse(segment),
            false => Shape::Unknown,
        };
    }
    // Rule 5.
    if let Some((style, inner)) = styled_paragraph(segment) {
        return Shape::Paragraph(style, inner);
    }
    // Rule 6.
    Shape::Paragraph(ParagraphStyle::Body, segment)
}

/// Whether every line of a segment is a canonical verse line: a bar, a space and
/// text that is not empty, does not start with a space or tab and holds none of
/// the characters a model line refuses (CR, NUL, U+FFFC). A segment of several
/// lines that is not entirely made of such lines is not a stanza, so a mixed block
/// is unknown as a whole.
fn is_stanza(segment: &str) -> bool {
    for line in segment.split('\n') {
        let Some(text) = line.strip_prefix("| ") else {
            return false;
        };
        if text.is_empty()
            || text.starts_with([' ', '\t'])
            || text.contains(['\r', '\0', '\u{FFFC}'])
        {
            return false;
        }
    }
    true
}

/// Whether a segment is written like a section marker: `[]{#s-`, a run without
/// space or brace, and the closing brace. Whether it is canonical is [marker_id]'s
/// question.
fn is_marker_spelling(segment: &str) -> bool {
    segment
        .strip_prefix("[]{#s-")
        .and_then(|rest| rest.strip_suffix('}'))
        .is_some_and(|spelling| !spelling.contains([' ', '{', '}']))
}

/// The identifier of a canonical `[]{#s-<uuid>}` segment. The UUID must be in its
/// lowercase hyphenated spelling; any other spelling is not a section marker.
fn marker_id(segment: &str) -> Option<SectionId> {
    let spelling = segment.strip_prefix("[]{#s-")?.strip_suffix('}')?;
    let uuid = Uuid::try_parse(spelling).ok()?;
    (uuid.hyphenated().to_string() == spelling).then(|| SectionId::from_uuid(uuid))
}

/// Whether a single-line segment opens a CommonMark or extension block the model
/// does not handle (spec 5.2.2, rule 3). The test is deliberately conservative: a
/// false positive keeps the segment as read-only unknown bytes, a false negative
/// would type text the serialiser spells differently.
fn starts_unmodelled_block(segment: &str) -> bool {
    segment.starts_with("    ")
        || segment.starts_with(['#', '>', '<'])
        || segment.starts_with("```")
        || segment.starts_with("~~~")
        || segment.starts_with(":::")
        // "***" alone or followed by a space is a rule or a first-text break; in a
        // chapter the bare "***" is typed before this test, anywhere else it is
        // never a paragraph.
        || segment.strip_prefix("***").is_some_and(|rest| rest.is_empty() || rest.starts_with(' '))
        || starts_list_item(segment)
        || is_thematic_break(segment)
        || starts_definition(segment)
}

/// A list marker (`-`, `+`, `*`, or up to nine digits and `.` or `)`) followed by a
/// space or the end of the segment.
fn starts_list_item(segment: &str) -> bool {
    let after_marker = match segment.strip_prefix(['-', '+', '*']) {
        Some(rest) => rest,
        None => {
            let digits = segment.bytes().take_while(u8::is_ascii_digit).count();
            if digits == 0 || digits > 9 {
                return false;
            }
            match segment[digits..].strip_prefix(['.', ')']) {
                Some(rest) => rest,
                None => return false,
            }
        }
    };
    after_marker.is_empty() || after_marker.starts_with(' ')
}

/// Three or more of one of `-`, `_`, `*`, optionally separated by spaces, and
/// nothing else on the line.
fn is_thematic_break(segment: &str) -> bool {
    let Some(marker) = segment
        .chars()
        .next()
        .filter(|ch| matches!(ch, '-' | '_' | '*'))
    else {
        return false;
    };
    let mut count = 0;
    for ch in segment.chars() {
        if ch == marker {
            count += 1;
        } else if ch != ' ' {
            return false;
        }
    }
    count >= 3
}

/// A link or footnote definition: a non-empty label in brackets, then a colon.
/// A backslash escapes the next character; a nested `[` ends the search.
fn starts_definition(segment: &str) -> bool {
    let Some(rest) = segment.strip_prefix('[') else {
        return false;
    };
    let mut chars = rest.char_indices();
    while let Some((index, ch)) = chars.next() {
        match ch {
            '\\' => {
                chars.next();
            }
            '[' => return false,
            // ']' is one byte, so index + 1 is a char boundary.
            ']' => return index > 0 && rest[index + 1..].starts_with(':'),
            _ => {}
        }
    }
    false
}

/// The style and the inline source of a `[...]{.flush}` segment, or of one with an
/// alignment in the place of `flush`.
///
/// Only when the opening bracket closes at the final `]`: a span followed by more
/// text, or two spans, is not a paragraph of its own style.
fn styled_paragraph(segment: &str) -> Option<(ParagraphStyle, &str)> {
    let (rest, word) = segment.strip_suffix('}')?.rsplit_once("]{.")?;
    let style = match word {
        "flush" => ParagraphStyle::Flush,
        word => ParagraphStyle::Aligned(Alignment::from_word(word)?),
    };
    Some((style, spanned(rest.strip_prefix('[')?)?))
}

/// `inner` when no bracket in it closes the span it stands in.
fn spanned(inner: &str) -> Option<&str> {
    // Depth of brackets opened inside; a ']' at depth 0 would close the outer span early.
    let mut depth = 0usize;
    let mut chars = inner.chars();
    while let Some(ch) = chars.next() {
        match ch {
            // A trailing backslash would escape the final ']' of the suffix.
            '\\' => chars.next()?,
            '[' => {
                depth += 1;
                continue;
            }
            ']' => {
                depth = depth.checked_sub(1)?;
                continue;
            }
            _ => continue,
        };
    }
    (depth == 0).then_some(inner)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::model::{AnchorId, Inline, Mark, PlaceholderId, UnknownInline, Verse};
    use crate::markdown::{serialise_body, serialise_chapter};

    const ID: &str = "0b9f3a4e-6c1d-4a52-9d7e-3f8a1c2b4d5e";
    const OTHER: &str = "7c1e5d20-9a34-4b8f-8e61-2d4f6a8b0c13";

    fn text(value: &str) -> Inline {
        Inline::Text(value.to_owned())
    }

    fn para(style: ParagraphStyle, content: Vec<Inline>) -> Block {
        Block::Paragraph(Paragraph::new(style, content).unwrap())
    }

    fn unknown(raw: &str) -> Block {
        Block::Unknown(UnknownBlock::new(raw.to_owned()))
    }

    fn scene(id: &str) -> Block {
        Block::SectionBreak(SectionMark::Marked(section_id(id)))
    }

    fn section_id(id: &str) -> SectionId {
        SectionId::from_uuid(Uuid::parse_str(id).unwrap())
    }

    fn text_para(value: &str) -> Block {
        para(ParagraphStyle::Body, vec![text(value)])
    }

    fn bare() -> Block {
        Block::SectionBreak(SectionMark::Unmarked)
    }

    fn marker(id: &str) -> String {
        format!("[]{{#s-{id}}}")
    }

    fn blocks(source: &str) -> Vec<Block> {
        parse_body(source).blocks().to_vec()
    }

    fn assert_round_trips(source: &str) {
        let body = parse_body(source);
        assert_eq!(serialise_body(&body), source, "{source:?}");
    }

    fn assert_no_reserved_in_text(content: &[Inline]) {
        for inline in content {
            match inline {
                Inline::Text(value) => {
                    assert!(!value.contains(['\0', '\u{FFFC}', '\r', '\n']), "{value:?}")
                }
                Inline::Marked(_, children) => assert_no_reserved_in_text(children),
                _ => {}
            }
        }
    }

    #[test]
    fn item_body_demotes_every_identifier_to_its_canonical_bytes() {
        let source = format!("[]{{#a-{ID}}} [x]{{#p-{OTHER} .placeholder}}");
        let body = parse_item_body(&source);
        let Block::Paragraph(paragraph) = &body.blocks()[0] else {
            panic!("paragraph expected");
        };
        let expected = [
            Inline::Unknown(UnknownInline::new(format!("[]{{#a-{ID}}}"))),
            Inline::Text(" ".to_owned()),
            Inline::Unknown(UnknownInline::new(format!(
                "[x]{{#p-{OTHER} .placeholder}}"
            ))),
        ];
        assert_eq!(paragraph.content(), expected);
        assert_eq!(serialise_body(&body), source);
    }

    #[test]
    fn item_body_keeps_a_break_and_a_marker_as_unknown_blocks() {
        let marker_source = marker(ID);
        let first_text = format!("*** {{#s-{ID}}}");
        for source in ["***", marker_source.as_str(), first_text.as_str()] {
            let body = parse_item_body(source);
            assert_eq!(body.blocks().to_vec(), vec![unknown(source)], "{source:?}");
            assert_eq!(body.first_section(), SectionMark::Unmarked, "{source:?}");
            assert_eq!(serialise_body(&body), source);
        }
    }

    #[test]
    fn multi_line_segment_is_one_unknown_block() {
        assert_eq!(blocks("a\nb"), vec![unknown("a\nb")]);
        assert_eq!(blocks("| a\nb"), vec![unknown("| a\nb")]);
    }

    /// A LitRPG box is one block, whatever its lines look like, so nothing in it is read
    /// as prose, a break or a marker. A fenced block of another kind is read-only.
    #[test]
    fn a_fenced_block_is_one_block_with_its_blank_lines() {
        let lines = format!("HP: 10\n\n***\n\n{}\n\nMP: 5", marker(ID));
        let litrpg = Block::Litrpg(LitrpgBox::new(&lines).unwrap());
        let foreign = format!("``` rust\n{lines}\n```");
        for (boxed, block) in [
            (format!("``` litrpg\n{lines}\n```"), litrpg),
            (foreign.clone(), unknown(&foreign)),
        ] {
            let source = format!("prima\n\n{boxed}\n\ndopo\n");
            assert_eq!(
                blocks(&source),
                vec![text_para("prima"), block.clone(), text_para("dopo")]
            );
            assert_round_trips(&source);
            assert_eq!(parse_item_body(&boxed).blocks().to_vec(), vec![block]);
        }
    }

    #[test]
    fn multi_line_segment_beats_the_scene_break_rule() {
        let source = format!("*** {{#s-{ID}}}\nx");
        assert_eq!(blocks(&source), vec![unknown(&source)]);
    }

    /// FR-06, FR-07, FR-10, EC-02, EC-03, EC-04: where a marker is typed.
    #[test]
    fn section_grammar_placement_table_parses_and_serialises_back() {
        let first = marker(ID);
        let second = marker(OTHER);
        let para = |text_value: &str| para(ParagraphStyle::Body, vec![text(text_value)]);
        let cases: Vec<(String, SectionMark, Vec<Block>, LineEnding)> = vec![
            // A bare break is typed and carries no identifier.
            (
                "a\n\n***\n\nb".to_owned(),
                SectionMark::Unmarked,
                vec![para("a"), bare(), para("b")],
                LineEnding::None,
            ),
            (
                "***".to_owned(),
                SectionMark::Unmarked,
                vec![bare()],
                LineEnding::None,
            ),
            // The marker first in the chapter marks the first section.
            (
                format!("{first}\n\na"),
                SectionMark::Marked(section_id(ID)),
                vec![para("a")],
                LineEnding::None,
            ),
            // The marker directly after a break marks the section it opens.
            (
                format!("a\n\n***\n\n{first}\n\nb"),
                SectionMark::Unmarked,
                vec![para("a"), scene(ID), para("b")],
                LineEnding::None,
            ),
            // A marker-only chapter, with and without the final line feed.
            (
                first.clone(),
                SectionMark::Marked(section_id(ID)),
                vec![],
                LineEnding::None,
            ),
            (
                format!("{first}\n"),
                SectionMark::Marked(section_id(ID)),
                vec![],
                LineEnding::Newline,
            ),
            // A chapter that ends in a break, with and without a marker after it.
            (
                "a\n\n***".to_owned(),
                SectionMark::Unmarked,
                vec![para("a"), bare()],
                LineEnding::None,
            ),
            (
                "a\n\n***\n".to_owned(),
                SectionMark::Unmarked,
                vec![para("a"), bare()],
                LineEnding::Newline,
            ),
            (
                format!("a\n\n***\n\n{first}"),
                SectionMark::Unmarked,
                vec![para("a"), scene(ID)],
                LineEnding::None,
            ),
            // Two consecutive breaks: an empty section between them.
            (
                "a\n\n***\n\n***\n\nb".to_owned(),
                SectionMark::Unmarked,
                vec![para("a"), bare(), bare(), para("b")],
                LineEnding::None,
            ),
            (
                format!("***\n\n{first}\n\n***\n\n{second}"),
                SectionMark::Unmarked,
                vec![scene(ID), scene(OTHER)],
                LineEnding::None,
            ),
        ];
        for (source, first_section, expected, ending) in cases {
            let body = parse_body(&source);
            assert_eq!(body.first_section(), first_section, "{source:?}");
            assert_eq!(body.blocks(), expected.as_slice(), "{source:?}");
            assert_eq!(body.ending(), ending, "{source:?}");
            assert_eq!(serialise_body(&body), source, "{source:?}");
        }
    }

    /// FR-07, EC-03: a marker anywhere else, or a spelling that is not canonical,
    /// is an unknown block that keeps its bytes.
    #[test]
    fn misplaced_or_non_canonical_markers_are_unknown_blocks() {
        let first = marker(ID);
        let second = marker(OTHER);
        let upper = marker(&ID.to_uppercase());
        let first_text = format!("*** {{#s-{ID}}}");
        let cases: Vec<(String, usize)> = vec![
            // Between paragraphs.
            (format!("a\n\n{first}\n\nb"), 1),
            // A second marker in the same section, first section and later section.
            (format!("{first}\n\n{second}"), 0),
            (format!("a\n\n***\n\n{first}\n\n{second}"), 2),
            // Not a canonical UUID.
            (format!("***\n\n{upper}"), 1),
            ("***\n\n[]{#s-not-a-uuid}".to_owned(), 1),
            ("[]{#s-}".to_owned(), 0),
            // The first-text spelling of a break.
            (first_text.clone(), 0),
            (format!("a\n\n{first_text}\n\nb"), 1),
        ];
        for (source, index) in cases {
            let body = parse_body(&source);
            assert!(
                matches!(body.blocks()[index], Block::Unknown(_)),
                "{source:?}: {:?}",
                body.blocks()
            );
            assert_round_trips(&source);
        }
        assert_eq!(parse_body(&upper).first_section(), SectionMark::Unmarked);
        assert_eq!(blocks(&first_text), vec![unknown(&first_text)]);
    }

    /// FR-09, FR-20 seed: a bare break gets no identifier on opening.
    #[test]
    fn a_bare_break_loads_without_an_identifier_and_saves_untouched() {
        let source = "a\n\n***\n\nb\n";
        let body = parse_body(source);
        let marks: Vec<SectionMark> = body.sections().collect();
        assert_eq!(marks, [SectionMark::Unmarked, SectionMark::Unmarked]);
        assert_eq!(serialise_body(&body), source);
    }

    /// FR-22, FR-23: one U+FFFC per break, nothing for a marker.
    #[test]
    fn visible_text_has_one_object_character_per_break_and_none_for_markers() {
        let first = marker(ID);
        let second = marker(OTHER);
        let source = format!("{first}\n\na\n\n***\n\n{second}\n\nb\n\n***\n\n***");
        let body = parse_body(&source);
        assert_eq!(body.visible_text(), "a\n\u{FFFC}\nb\n\u{FFFC}\n\u{FFFC}");
        let marked_only = parse_body(&first);
        assert_eq!(marked_only.visible_text(), "");
    }

    #[test]
    fn every_unmodelled_block_start_is_an_unknown_block() {
        for source in [
            "# Heading",
            "#",
            "> quote",
            "- item",
            "-",
            "+ item",
            "+",
            "* item",
            "*",
            "1. item",
            "1)  item",
            "1.",
            "1)",
            "---",
            "___",
            "* * *",
            "*** x",
            "****",
            "- - -",
            "```",
            "``` rust",
            "~~~",
            "    code",
            "<div>",
            "[l]: https://example.org",
            "[^l]: note",
            ":::",
            "::: note",
        ] {
            assert_eq!(blocks(source), vec![unknown(source)], "{source:?}");
            assert_round_trips(source);
        }
    }

    #[test]
    fn near_misses_of_block_starts_stay_paragraphs() {
        for source in [
            "a - b",
            "-a",
            "1.5 apples",
            "12",
            "[l] x",
            "[l:",
            "--",
            "::",
        ] {
            let parsed = blocks(source);
            assert!(
                matches!(parsed.as_slice(), [Block::Paragraph(_)]),
                "{source:?}: {parsed:?}"
            );
            assert_round_trips(source);
        }
    }

    fn verse(lines: Vec<Vec<Inline>>) -> Block {
        Block::Verse(Verse::new(lines).unwrap())
    }

    #[test]
    fn consecutive_bar_lines_are_one_stanza() {
        assert_eq!(blocks("| verse"), vec![verse(vec![vec![text("verse")]])]);
        assert_eq!(
            blocks("| a\n| b"),
            vec![verse(vec![vec![text("a")], vec![text("b")]])]
        );
        assert_round_trips("| a\n| b");
        assert_round_trips("| a\n| b\n");
    }

    #[test]
    fn a_stanza_line_may_carry_marks_and_stanzas_are_separated_by_a_blank_line() {
        let emphasis = Inline::Marked(Mark::Emphasis, vec![text("a")]);
        assert_eq!(
            blocks("| *a* b\n| **c**\n\n| d"),
            vec![
                verse(vec![
                    vec![emphasis, text(" b")],
                    vec![Inline::Marked(Mark::Strong, vec![text("c")])],
                ]),
                verse(vec![vec![text("d")]]),
            ]
        );
        assert_round_trips("| *a* b\n| **c**\n\n| d");
    }

    #[test]
    fn a_block_with_a_line_that_is_not_canonical_verse_is_unknown_with_its_bytes() {
        for source in [
            "|",
            "| a\n|",
            "|\n| a",
            "| a\n| ",
            "| a\n|  b",
            "|  b",
            "| \tb",
            "| a\n| \tb",
            "| a\n|b",
            "| a\nplain",
            "plain\n| a",
            "| a\r\n| b",
        ] {
            assert_eq!(blocks(source), vec![unknown(source)], "{source:?}");
            assert_round_trips(source);
        }
    }

    #[test]
    fn an_identifier_repeated_across_stanza_lines_keeps_the_first_typed() {
        let anchor = format!("[]{{#a-{ID}}}");
        let source = format!("| {anchor}\n| x {anchor}");
        let parsed = blocks(&source);
        let [Block::Verse(stanza)] = parsed.as_slice() else {
            panic!("a stanza expected, got {parsed:?}");
        };
        assert!(matches!(stanza.lines()[0][0], Inline::Anchor(_)));
        assert!(matches!(stanza.lines()[1][1], Inline::Unknown(_)));
        assert_round_trips(&source);
    }

    #[test]
    fn bar_without_content_after_space_is_not_canonical_poetry() {
        assert_eq!(blocks("| "), vec![unknown("| ")]);
        assert_round_trips("| ");
    }

    #[test]
    fn bar_without_space_is_not_poetry() {
        let parsed = blocks("|verse");
        let [Block::Paragraph(paragraph)] = parsed.as_slice() else {
            panic!("expected one paragraph, got {parsed:?}");
        };
        assert_eq!(paragraph.style(), ParagraphStyle::Body);
        assert_round_trips("|verse");
    }

    #[test]
    fn flush_spans_the_whole_segment() {
        assert_eq!(
            blocks("[text]{.flush}"),
            vec![para(ParagraphStyle::Flush, vec![text("text")])]
        );
        assert_eq!(
            blocks("[*e*]{.flush}"),
            vec![para(
                ParagraphStyle::Flush,
                vec![Inline::Marked(Mark::Emphasis, vec![text("e")])]
            )]
        );
    }

    #[test]
    fn an_alignment_around_the_whole_paragraph_is_its_style() {
        for alignment in Alignment::ALL {
            let source = format!("[a *b*]{{.{}}}", alignment.word());
            let body = parse_body(&source);
            let [Block::Paragraph(paragraph)] = body.blocks() else {
                panic!("{body:?}");
            };
            assert_eq!(paragraph.style(), ParagraphStyle::Aligned(alignment));
            assert_eq!(body.visible_text(), "a b");
            assert_eq!(serialise_body(&body), source);
        }
    }

    #[test]
    fn an_alignment_around_a_part_stays_a_span_of_the_text() {
        for source in ["[a]{.center} b", "[a]{.center}[b]{.right}", "[a]{.middle}"] {
            let body = parse_body(source);
            let [Block::Paragraph(paragraph)] = body.blocks() else {
                panic!("{body:?}");
            };
            assert_eq!(paragraph.style(), ParagraphStyle::Body, "{source}");
            assert_eq!(serialise_body(&body), source);
        }
    }

    #[test]
    fn flush_span_followed_by_text_is_a_body_paragraph() {
        for source in [
            "[a]{.flush} tail",
            "[a]{.flush} [b]{.flush}",
            "[a]b]{.flush}",
            "[[a]{.flush}",
            "[a\\]{.flush}",
        ] {
            let parsed = blocks(source);
            let [Block::Paragraph(paragraph)] = parsed.as_slice() else {
                panic!("{source:?}: expected one paragraph, got {parsed:?}");
            };
            assert_eq!(paragraph.style(), ParagraphStyle::Body, "{source:?}");
            assert_round_trips(source);
        }
    }

    #[test]
    fn plain_text_is_a_body_paragraph() {
        assert_eq!(
            blocks("one\n\ntwo"),
            vec![
                para(ParagraphStyle::Body, vec![text("one")]),
                para(ParagraphStyle::Body, vec![text("two")]),
            ]
        );
    }

    #[test]
    fn empty_source_is_one_empty_body_paragraph() {
        let body = parse_body("");
        assert_eq!(body.blocks(), [para(ParagraphStyle::Body, vec![])]);
        assert_eq!(body.ending(), LineEnding::None);
        assert_eq!(serialise_body(&body), "");
    }

    #[test]
    fn final_newline_is_recorded_only_when_it_is_not_a_separator() {
        let a = || para(ParagraphStyle::Body, vec![text("a")]);
        let empty = || para(ParagraphStyle::Body, vec![]);
        let cases = [
            ("a\n", vec![a()], LineEnding::Newline),
            ("a\n\n", vec![a(), empty()], LineEnding::None),
            ("a\n\n\n", vec![a(), unknown("\n")], LineEnding::None),
            ("\n", vec![unknown("\n")], LineEnding::None),
        ];
        for (source, expected, ending) in cases {
            let body = parse_body(source);
            assert_eq!(body.blocks(), expected.as_slice(), "{source:?}");
            assert_eq!(body.ending(), ending, "{source:?}");
            assert_round_trips(source);
        }
    }

    #[test]
    fn crlf_source_is_one_unknown_block() {
        assert_eq!(blocks("a\r\nb"), vec![unknown("a\r\nb")]);
        assert_eq!(blocks("a\r\n\r\nb"), vec![unknown("a\r\n\r\nb")]);
        assert_round_trips("a\r\n");
    }

    #[test]
    fn reserved_characters_never_reach_a_typed_text() {
        for source in [
            "a\0b",
            "a\u{FFFC}b",
            "a\rb",
            "\0",
            "| a\0",
            "[a\u{FFFC}]{.flush}",
            "*a\0*",
        ] {
            for block in blocks(source) {
                if let Block::Paragraph(paragraph) = block {
                    assert_no_reserved_in_text(paragraph.content());
                }
            }
            assert_round_trips(source);
        }
    }

    #[test]
    fn repeated_identifiers_keep_the_first_occurrence_typed() {
        // A repeated section identifier stays typed (FR-11): the model keeps what
        // the file says and the first section keeps the identifier at assignment.
        let scene_source = format!("***\n\n{0}\n\na\n\n***\n\n{0}", marker(ID));
        assert_eq!(
            blocks(&scene_source),
            vec![scene(ID), text_para("a"), scene(ID)]
        );
        let inline_source = format!(
            "[]{{#a-{ID}}}[]{{#a-{ID}}}[a]{{#p-{ID} .placeholder}}[b\\*]{{#p-{ID} .placeholder}}"
        );
        let parsed = blocks(&inline_source);
        let [Block::Paragraph(paragraph)] = parsed.as_slice() else {
            panic!("expected one paragraph, got {parsed:?}");
        };
        let duplicate_anchor = format!("[]{{#a-{ID}}}");
        let duplicate_placeholder = format!("[b\\*]{{#p-{ID} .placeholder}}");
        assert_eq!(
            paragraph.content(),
            [
                Inline::Anchor(AnchorId::from_uuid(Uuid::parse_str(ID).unwrap())),
                Inline::Unknown(UnknownInline::new(duplicate_anchor)),
                Inline::Placeholder {
                    id: PlaceholderId::from_uuid(Uuid::parse_str(ID).unwrap()),
                    reminder: "a".into(),
                },
                Inline::Unknown(UnknownInline::new(duplicate_placeholder)),
            ]
        );
        assert_round_trips(&scene_source);
        assert_round_trips(&inline_source);
    }

    #[test]
    fn one_uuid_may_be_a_scene_an_anchor_and_a_placeholder() {
        let source = format!(
            "***\n\n{}\n\n[]{{#a-{ID}}}[]{{#p-{ID} .placeholder}}\n\n***\n\n{}",
            marker(ID),
            marker(OTHER)
        );
        let parsed = blocks(&source);
        assert!(matches!(parsed[0], Block::SectionBreak(_)));
        assert!(matches!(parsed[2], Block::SectionBreak(_)));
        assert_round_trips(&source);
    }

    #[test]
    fn parse_chapter_keeps_identity_and_title() {
        let id = Uuid::parse_str(ID).unwrap();
        for source in ["", "a\n", "# h\nx", "a\r\nb"] {
            let chapter = parse_chapter(id, Some("Title".to_owned()), source);
            assert_eq!(chapter.id(), id);
            assert_eq!(chapter.title(), Some("Title"));
            assert_eq!(serialise_chapter(&chapter), source);
        }
        assert_eq!(parse_chapter(id, None, "a").title(), None);
    }

    #[test]
    fn every_short_string_over_a_hostile_alphabet_round_trips() {
        let alphabet = [
            'a', ' ', '\n', '\r', '\0', '\u{FFFC}', '*', '[', ']', '|', '#', '1',
        ];
        let mut sources = vec![String::new()];
        let mut frontier = vec![String::new()];
        for _ in 0..4 {
            let mut next = Vec::new();
            for prefix in &frontier {
                for ch in alphabet {
                    let mut longer = prefix.clone();
                    longer.push(ch);
                    next.push(longer);
                }
            }
            sources.extend(next.iter().cloned());
            frontier = next;
        }
        for source in sources {
            assert_round_trips(&source);
        }
    }
}
