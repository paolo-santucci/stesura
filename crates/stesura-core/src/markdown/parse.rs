//! Markdown parsing into the document model.
//!
//! [parse_body] is the block parser of spec 5.2.2. It is total: any UTF-8
//! string yields a [Body], and `serialise_body` writes that body back as the
//! same bytes (spec 5.1.3). Whatever the model cannot represent canonically is
//! kept byte for byte in an unknown node, never rewritten.

use super::inline::parse_inline;
use crate::document::model::{
    AnchorId, Block, Body, ChapterDocument, Inline, LineEnding, Paragraph, ParagraphStyle,
    PlaceholderId, SceneId, UnknownBlock, UnknownInline,
};
use std::collections::HashSet;
use uuid::Uuid;

/// Parses a body (a chapter, note or Darling file) into blocks.
///
/// The source is split on `"\n\n"` into segments, one per block. One final
/// `"\n"` that is not part of a separator is stripped first and recorded as
/// [LineEnding::Newline]. Each segment is classified by [classify] (spec 5.2.2,
/// rules 1 to 6); a segment the grammar does not model becomes an unknown block.
///
/// Total and panic-free for every input. A scene break, anchor or placeholder
/// identifier that repeats inside the body keeps its first occurrence typed; each
/// later one becomes an unknown node with the same bytes, because [Body] refuses
/// duplicates. Repeats across chapters are demoted by the book assembly.
pub fn parse_body(source: &str) -> Body {
    let (text, ending) = split_final_newline(source);
    let mut seen = SeenIdentifiers::default();
    // str::split never yields zero segments, so the block list is never empty.
    let blocks: Vec<Block> = text
        .split("\n\n")
        .map(|segment| parse_block(segment, &mut seen))
        .collect();
    // Every state Body::new refuses is excluded above: duplicates are demoted and
    // a final newline is never recorded after an empty segment. The fallback keeps
    // the function total should that reasoning ever be wrong; it loses no byte.
    Body::new(blocks, ending).unwrap_or_else(|_| whole_source_as_unknown_block(source))
}

/// Parses the body of a chapter file. The identity and title come from the
/// manifest and are carried through unchanged: they never depend on the source.
pub fn parse_chapter(id: Uuid, title: Option<String>, source: &str) -> ChapterDocument {
    ChapterDocument::new(id, title, parse_body(source))
}

/// Identifiers already typed in the body being parsed, one set per kind.
#[derive(Default)]
struct SeenIdentifiers {
    scenes: HashSet<SceneId>,
    anchors: HashSet<AnchorId>,
    placeholders: HashSet<PlaceholderId>,
}

/// What a segment is, before its content is parsed.
enum Shape<'a> {
    Unknown,
    SceneBreak(SceneId),
    /// A paragraph of the given style whose inline source is the borrowed text.
    Paragraph(ParagraphStyle, &'a str),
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
    Body::new(vec![block], LineEnding::None).expect("a body of one unknown block is always valid")
}

/// Builds the block of one segment, demoting a repeated identifier.
fn parse_block(segment: &str, seen: &mut SeenIdentifiers) -> Block {
    let unknown = || Block::Unknown(UnknownBlock::new(segment.to_owned()));
    match classify(segment) {
        Shape::Unknown => unknown(),
        Shape::SceneBreak(id) if seen.scenes.insert(id) => Block::SceneBreak(id),
        Shape::SceneBreak(_) => unknown(),
        Shape::Paragraph(style, inline_source) => {
            let content = keep_first_identifiers(parse_inline(inline_source), seen);
            match Paragraph::new(style, content) {
                Ok(paragraph) => Block::Paragraph(paragraph),
                // parse_inline satisfies the paragraph invariants; keep the bytes if not.
                Err(_) => unknown(),
            }
        }
    }
}

/// Classifies one segment by the first matching rule of spec 5.2.2.
fn classify(segment: &str) -> Shape<'_> {
    // Rule 1: every multi-line construct is unmodelled (a CRLF file lands here too).
    if segment.contains('\n') {
        return Shape::Unknown;
    }
    // Rule 2.
    if let Some(id) = scene_break_id(segment) {
        return Shape::SceneBreak(id);
    }
    // Rule 3.
    if starts_unmodelled_block(segment) {
        return Shape::Unknown;
    }
    // Rule 4. A bar and space with nothing after is not the canonical empty
    // poetry line (that is the bare bar), so it stays unknown to keep its bytes.
    if segment == "|" {
        return Shape::Paragraph(ParagraphStyle::Poetry, "");
    }
    if let Some(verse) = segment.strip_prefix("| ") {
        return match verse.is_empty() {
            true => Shape::Unknown,
            false => Shape::Paragraph(ParagraphStyle::Poetry, verse),
        };
    }
    // Rule 5.
    if let Some(inner) = flush_inner(segment) {
        return Shape::Paragraph(ParagraphStyle::Flush, inner);
    }
    // Rule 6.
    Shape::Paragraph(ParagraphStyle::Body, segment)
}

/// The identifier of a canonical `*** {#s-<uuid>}` segment. The UUID must be in
/// its lowercase hyphenated spelling; any other spelling is not a scene break.
fn scene_break_id(segment: &str) -> Option<SceneId> {
    let spelling = segment.strip_prefix("*** {#s-")?.strip_suffix('}')?;
    let uuid = Uuid::try_parse(spelling).ok()?;
    (uuid.hyphenated().to_string() == spelling).then(|| SceneId::from_uuid(uuid))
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
        // "***" alone or followed by a space is a rule or a scene break without a
        // valid identifier; it is never a paragraph.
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

/// The inline source of a `[...]{.flush}` segment, only when the opening bracket
/// closes at the final `]`: a span followed by more text, or two spans, is not a
/// flush paragraph.
fn flush_inner(segment: &str) -> Option<&str> {
    let inner = segment.strip_suffix("]{.flush}")?.strip_prefix('[')?;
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

/// Keeps the first occurrence of each anchor and placeholder identifier typed and
/// turns later ones into unknown inlines with their canonical bytes, merging
/// them into a neighbouring unknown inline as the scanner would.
fn keep_first_identifiers(content: Vec<Inline>, seen: &mut SeenIdentifiers) -> Vec<Inline> {
    let mut kept: Vec<Inline> = Vec::with_capacity(content.len());
    for inline in content {
        let inline = match inline {
            Inline::Anchor(id) if !seen.anchors.insert(id) => Inline::Unknown(UnknownInline::new(
                format!("[]{{#a-{}}}", id.uuid().hyphenated()),
            )),
            Inline::Placeholder(id) if !seen.placeholders.insert(id) => Inline::Unknown(
                UnknownInline::new(format!("[]{{#p-{}}}", id.uuid().hyphenated())),
            ),
            Inline::Marked(mark, children) => {
                Inline::Marked(mark, keep_first_identifiers(children, seen))
            }
            other => other,
        };
        if let (Some(Inline::Unknown(previous)), Inline::Unknown(next)) = (kept.last_mut(), &inline)
        {
            *previous = UnknownInline::new(format!("{}{}", previous.raw(), next.raw()));
            continue;
        }
        kept.push(inline);
    }
    kept
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::model::{Mark, UnknownInline};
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
        Block::SceneBreak(SceneId::from_uuid(Uuid::parse_str(id).unwrap()))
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
    fn multi_line_segment_is_one_unknown_block() {
        assert_eq!(blocks("a\nb"), vec![unknown("a\nb")]);
        assert_eq!(blocks("| a\n| b"), vec![unknown("| a\n| b")]);
    }

    #[test]
    fn multi_line_segment_beats_the_scene_break_rule() {
        let source = format!("*** {{#s-{ID}}}\nx");
        assert_eq!(blocks(&source), vec![unknown(&source)]);
    }

    #[test]
    fn canonical_scene_break_is_typed() {
        let source = format!("*** {{#s-{ID}}}");
        assert_eq!(blocks(&source), vec![scene(ID)]);
        assert_round_trips(&source);
    }

    #[test]
    fn non_canonical_scene_breaks_are_unknown_blocks() {
        let upper = format!("*** {{#s-{}}}", ID.to_uppercase());
        for source in ["***", "*** {#s-}", "*** {#s-not-a-uuid}", upper.as_str()] {
            assert_eq!(blocks(source), vec![unknown(source)], "{source:?}");
        }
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
            "***",
            "* * *",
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

    #[test]
    fn poetry_takes_the_text_after_bar_and_space() {
        assert_eq!(
            blocks("| verse"),
            vec![para(ParagraphStyle::Poetry, vec![text("verse")])]
        );
        assert_eq!(blocks("|"), vec![para(ParagraphStyle::Poetry, vec![])]);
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
        let scene_source = format!("*** {{#s-{ID}}}\n\n*** {{#s-{ID}}}");
        assert_eq!(
            blocks(&scene_source),
            vec![scene(ID), unknown(&format!("*** {{#s-{ID}}}"))]
        );
        let inline_source = format!("[]{{#a-{ID}}}[]{{#a-{ID}}}[]{{#p-{ID}}}[]{{#p-{ID}}}");
        let parsed = blocks(&inline_source);
        let [Block::Paragraph(paragraph)] = parsed.as_slice() else {
            panic!("expected one paragraph, got {parsed:?}");
        };
        let duplicate_anchor = format!("[]{{#a-{ID}}}");
        let duplicate_placeholder = format!("[]{{#p-{ID}}}");
        assert_eq!(
            paragraph.content(),
            [
                Inline::Anchor(AnchorId::from_uuid(Uuid::parse_str(ID).unwrap())),
                Inline::Unknown(UnknownInline::new(duplicate_anchor)),
                Inline::Placeholder(PlaceholderId::from_uuid(Uuid::parse_str(ID).unwrap())),
                Inline::Unknown(UnknownInline::new(duplicate_placeholder)),
            ]
        );
        assert_round_trips(&scene_source);
        assert_round_trips(&inline_source);
    }

    #[test]
    fn one_uuid_may_be_a_scene_an_anchor_and_a_placeholder() {
        let source = format!("*** {{#s-{ID}}}\n\n[]{{#a-{ID}}}[]{{#p-{ID}}}\n\n*** {{#s-{OTHER}}}");
        let parsed = blocks(&source);
        assert!(matches!(parsed[0], Block::SceneBreak(_)));
        assert!(matches!(parsed[2], Block::SceneBreak(_)));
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
