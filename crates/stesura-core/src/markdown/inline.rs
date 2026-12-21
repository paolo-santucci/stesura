//! Inline scanner: Markdown inline source to typed document nodes (spec 5.2.2).
//!
//! [parse_inline] is total: it accepts any string and never fails or panics.
//! A construct becomes a typed node only when its bytes are exactly its
//! canonical spelling (AD-01). Everything else is kept, byte for byte, in an
//! unknown inline, so rendering the nodes back reproduces the input.
//!
//! What becomes an unknown inline:
//!
//! - a recognised foreign construct, taken whole: link, image, footnote
//!   reference, code span, autolink, inline HTML, strong, `_x_` emphasis;
//! - a modelled construct in a non-canonical form: a mark with an edge space,
//!   an empty or same-kind-nested mark, a second adjacent mark of the same
//!   kind, an identifier that is not a lowercase hyphenated UUID, an
//!   attribute block the model does not know;
//! - an opening `*` or `~~` with no closer, together with the rest of its
//!   enclosing span (the unmatched span is kept raw);
//! - any other character that is not canonical text: a reserved character
//!   (line feed, carriage return, NUL, U+FFFC), a lone delimiter, an escape or
//!   numeric reference the escape table does not prescribe, a bare character
//!   the table would escape.
//!
//! Adjacent unknown pieces merge into one node.
//!
//! # Text runs and the escape table
//!
//! Plain characters, backslash escapes and the numeric references for space
//! and tab are collected into a run. Canonicality is decided by the single
//! escape table in [super::escape]: the run is decoded, re-spelled with
//! [escape_text] and compared token by token with the source. A token that
//! differs becomes unknown, which splits the run, so the pieces are checked
//! again as runs of their own until every remaining text piece is spelled
//! exactly as the serialiser would spell it. A run begins the paragraph when
//! it starts at byte 0 of the scanned text and ends it when it ends at the
//! last byte; a run inside a mark never does, because a delimiter follows.

use crate::document::model::{
    AnchorId, Inline, Mark, Paragraph, ParagraphStyle, PlaceholderId, UnknownInline,
};
use crate::markdown::escape::{escape_text, Position};
use std::collections::HashMap;
use std::ops::Range;
use uuid::Uuid;

/// Longest attribute block `{...}` looked for after a bracket. Bounding the search
/// keeps a hostile run of unclosed `[a]{` from costing quadratic time.
const MAX_ATTRIBUTE_LEN: usize = 256;

/// Longest link destination `(...)` looked for after a bracket, for the same reason.
const MAX_DESTINATION_LEN: usize = 2048;

/// Parses the content of one paragraph into inline nodes.
///
/// The result satisfies the invariants of [Paragraph::new]: no empty or
/// adjacent text, no reserved character in text, no empty or edge-spaced mark,
/// no mark nested in itself, no two adjacent marks of one kind. Rendering the
/// nodes with their canonical spellings (unknown nodes as raw bytes) gives
/// back `text` exactly.
///
/// Nesting is bounded: a mark never nests in itself, so the recursion is at
/// most three levels deep whatever the input.
pub(super) fn parse_inline(text: &str) -> Vec<Inline> {
    let scanner = Scanner {
        text,
        brackets: match_brackets(text),
    };
    scanner.scan(0, text.len(), &[])
}

/// Byte index of every unescaped `[` that has a matching `]`, mapped to that `]`.
/// One linear pass, so no later search has to rescan for a closing bracket.
fn match_brackets(text: &str) -> HashMap<usize, usize> {
    let mut open = Vec::new();
    let mut pairs = HashMap::new();
    let mut chars = text.char_indices();
    while let Some((index, ch)) = chars.next() {
        match ch {
            '\\' => {
                chars.next();
            }
            '[' => open.push(index),
            ']' => {
                if let Some(opener) = open.pop() {
                    pairs.insert(opener, index);
                }
            }
            _ => {}
        }
    }
    pairs
}

/// One decoded character of a text run and the source bytes that spell it.
#[derive(Clone, Copy)]
struct Token {
    start: usize,
    end: usize,
    ch: char,
}

/// The output list under construction. Unknown pieces are held as one source
/// range until a typed node or text ends them, so a long chain of unknown
/// characters is copied once instead of once per merge.
struct Nodes<'a> {
    text: &'a str,
    done: Vec<Inline>,
    unknown: Option<Range<usize>>,
}

impl<'a> Nodes<'a> {
    fn new(text: &'a str) -> Self {
        Self {
            text,
            done: Vec::new(),
            unknown: None,
        }
    }

    /// Adds source bytes that directly follow the previous piece as unknown.
    fn push_unknown(&mut self, span: Range<usize>) {
        match &mut self.unknown {
            Some(pending) => pending.end = span.end,
            None => self.unknown = Some(span),
        }
    }

    fn push_text(&mut self, text: String) {
        self.end_unknown();
        self.done.push(Inline::Text(text));
    }

    /// Adds a typed node spelled by `span`. A mark directly after a mark of the
    /// same kind is not canonical (the serialiser would merge them), so it
    /// is kept as unknown source instead.
    fn push_typed(&mut self, node: Inline, span: Range<usize>) {
        self.end_unknown();
        if let (Some(Inline::Marked(before, _)), Inline::Marked(mark, _)) =
            (self.done.last(), &node)
        {
            if before == mark {
                self.unknown = Some(span);
                return;
            }
        }
        self.done.push(node);
    }

    fn end_unknown(&mut self) {
        if let Some(span) = self.unknown.take() {
            let raw = self.text[span].to_owned();
            self.done.push(Inline::Unknown(UnknownInline::new(raw)));
        }
    }

    fn finish(mut self) -> Vec<Inline> {
        self.end_unknown();
        self.done
    }
}

struct Scanner<'a> {
    text: &'a str,
    /// See [match_brackets].
    brackets: HashMap<usize, usize>,
}

impl Scanner<'_> {
    /// Scans `text[start..end]`, the whole paragraph or the content of a mark.
    /// `ancestors` are the marks that enclose the range.
    ///
    /// Each pass of the loop consumes at least one byte: either a text token
    /// (collected into `run`) or one construct.
    fn scan(&self, start: usize, end: usize, ancestors: &[Mark]) -> Vec<Inline> {
        let mut nodes = Nodes::new(self.text);
        let mut run: Vec<Token> = Vec::new();
        let mut pos = start;
        while pos < end {
            if let Some(token) = self.text_token(pos, end) {
                pos = token.end;
                run.push(token);
                continue;
            }
            self.flush_run(&mut run, &mut nodes);
            let (len, node) = self.construct(pos, end, ancestors);
            let span = pos..pos + len;
            match node {
                Some(node) => nodes.push_typed(node, span),
                None => nodes.push_unknown(span),
            }
            pos += len;
        }
        self.flush_run(&mut run, &mut nodes);
        nodes.finish()
    }

    /// The text token at `pos`, or `None` when a construct or an unknown character
    /// starts there. A backslash takes the next character with it.
    fn text_token(&self, pos: usize, end: usize) -> Option<Token> {
        let rest = &self.text[pos..end];
        let ch = rest.chars().next()?;
        let (len, decoded) = match ch {
            '\\' => {
                let escaped = rest[1..].chars().next()?;
                (1 + escaped.len_utf8(), escaped)
            }
            '&' if rest.starts_with("&#32;") => (5, ' '),
            '&' if rest.starts_with("&#9;") => (4, '\t'),
            '*' | '_' | '[' | ']' | '<' | '\u{60}' => return None,
            '\n' | '\r' | '\0' | '\u{FFFC}' => return None,
            '~' if rest.starts_with("~~") => return None,
            '!' if self.link_len(pos + 1, end).is_some() => return None,
            _ => (ch.len_utf8(), ch),
        };
        Some(Token {
            start: pos,
            end: pos + len,
            ch: decoded,
        })
    }

    /// Turns a run of text tokens into text and unknown nodes.
    fn flush_run(&self, run: &mut Vec<Token>, nodes: &mut Nodes) {
        let canonical = self.canonical_flags(run);
        let mut first = 0;
        while first < run.len() {
            let good = canonical[first];
            let mut stop = first;
            while stop < run.len() && canonical[stop] == good {
                stop += 1;
            }
            if good {
                nodes.push_text(run[first..stop].iter().map(|token| token.ch).collect());
            } else {
                nodes.push_unknown(run[first].start..run[stop - 1].end);
            }
            first = stop;
        }
        run.clear();
    }

    /// For every token, whether it is spelled canonically. A rejected token
    /// splits its run, and the pieces change the context the table sees, so
    /// the check repeats until a pass rejects nothing. Each repeat rejects at
    /// least one more token, so the loop ends.
    fn canonical_flags(&self, run: &[Token]) -> Vec<bool> {
        let mut canonical = vec![true; run.len()];
        loop {
            let mut rejected = false;
            let mut first = 0;
            while first < run.len() {
                if !canonical[first] {
                    first += 1;
                    continue;
                }
                let mut stop = first;
                while stop < run.len() && canonical[stop] {
                    stop += 1;
                }
                rejected |= self.reject_misspelt(&run[first..stop], &mut canonical[first..stop]);
                first = stop;
            }
            if !rejected {
                return canonical;
            }
        }
    }

    /// Clears the flag of each token of one run whose source spelling differs
    /// from the table's spelling of the decoded run. Tokens and decoded
    /// characters correspond one to one, and so do the spellings in the
    /// re-escaped text, which is what lets the two be walked in step.
    fn reject_misspelt(&self, tokens: &[Token], flags: &mut [bool]) -> bool {
        let decoded: String = tokens.iter().map(|token| token.ch).collect();
        let position = Position {
            starts_paragraph: tokens[0].start == 0,
            ends_paragraph: tokens[tokens.len() - 1].end == self.text.len(),
            previous: self.text[..tokens[0].start].chars().next_back(),
            next: self.text[tokens[tokens.len() - 1].end..].chars().next(),
        };
        let expected = escape_text(&decoded, position);
        let mut rest = expected.as_str();
        let mut rejected = false;
        for (token, flag) in tokens.iter().zip(flags.iter_mut()) {
            let width = spelling_width(rest);
            if rest[..width] != self.text[token.start..token.end] {
                *flag = false;
                rejected = true;
            }
            rest = &rest[width..];
        }
        rejected
    }

    /// The construct that starts at `pos`: how many bytes it takes and its typed
    /// node, or `None` when those bytes are an unknown inline.
    fn construct(&self, pos: usize, end: usize, ancestors: &[Mark]) -> (usize, Option<Inline>) {
        let rest = &self.text[pos..end];
        let Some(ch) = rest.chars().next() else {
            return (end - pos, None);
        };
        match ch {
            '*' => self.star(pos, end, ancestors),
            '~' => self.strike(pos, end, ancestors),
            '_' => (self.underscore(pos, end), None),
            '[' => self.bracket(pos, end, ancestors),
            '!' => (self.link_len(pos + 1, end).map_or(1, |len| len + 1), None),
            '\u{60}' => (self.code_span(pos, end), None),
            '<' => (self.angle(pos, end), None),
            _ => (ch.len_utf8(), None),
        }
    }

    /// Strong (taken whole), emphasis, or an unmatched opener.
    fn star(&self, pos: usize, end: usize, ancestors: &[Mark]) -> (usize, Option<Inline>) {
        if self.text[pos..end].starts_with("**") {
            let len = self
                .find_delimiter("**", pos + 2, end)
                .map_or(end - pos, |closer| closer + 2 - pos);
            return (len, None);
        }
        match self.find_delimiter("*", pos + 1, end) {
            Some(closer) => (
                closer + 1 - pos,
                self.marked(Mark::Emphasis, pos + 1..closer, ancestors),
            ),
            None => (end - pos, None),
        }
    }

    /// Strike-through, or an unmatched opener.
    fn strike(&self, pos: usize, end: usize, ancestors: &[Mark]) -> (usize, Option<Inline>) {
        match self.find_delimiter("~~", pos + 2, end) {
            Some(closer) => (
                closer + 2 - pos,
                self.marked(Mark::Strike, pos + 2..closer, ancestors),
            ),
            None => (end - pos, None),
        }
    }

    /// Underscore emphasis or strong, taken whole; a lone underscore is one character.
    fn underscore(&self, pos: usize, end: usize) -> usize {
        let (delimiter, fallback) = if self.text[pos..end].starts_with("__") {
            ("__", 2)
        } else {
            ("_", 1)
        };
        self.find_delimiter(delimiter, pos + delimiter.len(), end)
            .map_or(fallback, |closer| closer + delimiter.len() - pos)
    }

    /// The constructs that start with `[`: footnote reference, link, placeholder,
    /// anchor, underline and unrecognised attribute spans.
    fn bracket(&self, pos: usize, end: usize, ancestors: &[Mark]) -> (usize, Option<Inline>) {
        let Some(close) = self
            .brackets
            .get(&pos)
            .copied()
            .filter(|close| *close < end)
        else {
            return (1, None);
        };
        let after = close + 1;
        if close > pos + 2 && self.text[pos + 1..].starts_with('^') {
            return (after - pos, None);
        }
        if let Some(len) = self.link_len(pos, end) {
            return (len, None);
        }
        if !self.text[after..end].starts_with('{') {
            return (1, None);
        }
        let window = self.text.as_bytes()[after + 1..end]
            .iter()
            .take(MAX_ATTRIBUTE_LEN)
            .position(|byte| *byte == b'}');
        let Some(length) = window else {
            return (1, None);
        };
        let attribute = &self.text[after + 1..after + 1 + length];
        let len = after + 1 + length + 1 - pos;
        if close == pos + 1 {
            if let Some(node) = identifier(attribute) {
                return (len, Some(node));
            }
        }
        if attribute == ".underline" {
            return (len, self.marked(Mark::Underline, pos + 1..close, ancestors));
        }
        (len, None)
    }

    /// Byte length of the link `[text](destination)` whose `[` is at `open`, or
    /// `None`. The destination ends at its first closing parenthesis.
    fn link_len(&self, open: usize, end: usize) -> Option<usize> {
        if !self.text.get(open..end)?.starts_with('[') {
            return None;
        }
        let close = self
            .brackets
            .get(&open)
            .copied()
            .filter(|close| *close < end)?;
        let destination = close + 1;
        if !self.text[destination..end].starts_with('(') {
            return None;
        }
        let length = self.text.as_bytes()[destination + 1..end]
            .iter()
            .take(MAX_DESTINATION_LEN)
            .position(|byte| *byte == b')')?;
        Some(destination + 1 + length + 1 - open)
    }

    /// A code span, taken whole. An opening backtick run with no closing run
    /// of the same length is itself the unknown piece.
    fn code_span(&self, pos: usize, end: usize) -> usize {
        let bytes = &self.text.as_bytes()[..end];
        let run_at = |from: usize| {
            bytes[from..]
                .iter()
                .take_while(|byte| **byte == b'\x60')
                .count()
        };
        let opening = run_at(pos);
        let mut index = pos + opening;
        while index < end {
            if bytes[index] != b'\x60' {
                index += 1;
                continue;
            }
            let closing = run_at(index);
            if closing == opening {
                return index + closing - pos;
            }
            index += closing;
        }
        opening
    }

    /// An autolink or inline HTML tag, taken whole: `<` followed by a letter, `/`,
    /// `!` or `?`, up to the first `>` with no `<` or line feed between.
    /// Anything else leaves the `<` as one unknown character.
    fn angle(&self, pos: usize, end: usize) -> usize {
        let bytes = &self.text.as_bytes()[..end];
        let opens_tag = bytes
            .get(pos + 1)
            .is_some_and(|byte| byte.is_ascii_alphabetic() || matches!(byte, b'/' | b'!' | b'?'));
        if !opens_tag {
            return 1;
        }
        for (offset, byte) in bytes[pos + 1..].iter().enumerate() {
            match byte {
                b'>' => return offset + 2,
                b'<' | b'\n' => return 1,
                _ => {}
            }
        }
        1
    }

    /// Byte index of the first `delimiter` in `text[from..end]` that is not escaped
    /// and not inside a matched bracket pair. Skipping brackets is what makes
    /// `*a [b* c]{.underline}` overlap rather than close.
    fn find_delimiter(&self, delimiter: &str, from: usize, end: usize) -> Option<usize> {
        let mut index = from;
        while index < end {
            let rest = &self.text[index..end];
            if rest.starts_with(delimiter) {
                return Some(index);
            }
            let ch = rest.chars().next()?;
            index += match ch {
                '\\' => 1 + rest[1..].chars().next().map_or(0, char::len_utf8),
                '[' => match self.brackets.get(&index) {
                    Some(close) if *close < end => close + 1 - index,
                    _ => 1,
                },
                _ => ch.len_utf8(),
            };
        }
        None
    }

    /// A mark over `content`, or `None` when the model would refuse it: the mark
    /// is already open around it, it is empty, or it has an edge space.
    /// The model's own validation decides, so the two cannot disagree.
    fn marked(&self, mark: Mark, content: Range<usize>, ancestors: &[Mark]) -> Option<Inline> {
        if ancestors.contains(&mark) {
            return None;
        }
        let mut enclosing = ancestors.to_vec();
        enclosing.push(mark);
        let children = self.scan(content.start, content.end, &enclosing);
        let paragraph =
            Paragraph::new(ParagraphStyle::Body, vec![Inline::Marked(mark, children)]).ok()?;
        paragraph.content().first().cloned()
    }
}

/// A placeholder or anchor for the attribute `#p-<uuid>` or `#a-<uuid>`, only when the
/// identifier is spelled as a lowercase hyphenated UUID.
fn identifier(attribute: &str) -> Option<Inline> {
    let kind = attribute.get(..3)?;
    let spelling = attribute.get(3..)?;
    let uuid = Uuid::try_parse(spelling).ok()?;
    if uuid.hyphenated().to_string() != spelling {
        return None;
    }
    match kind {
        "#p-" => Some(Inline::Placeholder(PlaceholderId::from_uuid(uuid))),
        "#a-" => Some(Inline::Anchor(AnchorId::from_uuid(uuid))),
        _ => None,
    }
}

/// Byte width of the first spelling in text produced by [escape_text]: a
/// backslash and its character, a numeric reference, or one plain character.
fn spelling_width(spelled: &str) -> usize {
    if let Some(after) = spelled.strip_prefix('\\') {
        return 1 + after.chars().next().map_or(0, char::len_utf8);
    }
    if spelled.starts_with("&#32;") {
        return 5;
    }
    if spelled.starts_with("&#9;") {
        return 4;
    }
    spelled.chars().next().map_or(0, char::len_utf8)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::model::{Paragraph, ParagraphStyle};
    use crate::markdown::escape::{escape_text, Position};
    use crate::testing::{all_strings, random_string, XorShift64, HOSTILE_ALPHABET};

    const ID: &str = "0a1b2c3d-4e5f-4a6b-8c7d-9e0f1a2b3c4d";

    fn text(s: &str) -> Inline {
        Inline::Text(s.to_owned())
    }

    fn unknown(raw: &str) -> Inline {
        Inline::Unknown(UnknownInline::new(raw.to_owned()))
    }

    fn marked(mark: Mark, children: Vec<Inline>) -> Inline {
        Inline::Marked(mark, children)
    }

    /// Spells a parsed paragraph back as source: typed nodes in canonical
    /// form, unknown nodes as their raw bytes. A text run is escaped knowing
    /// whether it begins the output and whether it is the last top-level node.
    fn render(nodes: &[Inline], after: Option<char>, out: &mut String) {
        for (index, node) in nodes.iter().enumerate() {
            let last = after.is_none() && index + 1 == nodes.len();
            match node {
                Inline::Text(run) => {
                    let next = match nodes.get(index + 1) {
                        Some(Inline::Marked(Mark::Emphasis, _)) => Some('*'),
                        Some(Inline::Marked(Mark::Strike, _)) => Some('~'),
                        Some(
                            Inline::Marked(Mark::Underline, _)
                            | Inline::Placeholder(_)
                            | Inline::Anchor(_),
                        ) => Some('['),
                        Some(Inline::Unknown(raw)) => raw.raw().chars().next(),
                        Some(Inline::Text(_)) | None => after,
                    };
                    let position = Position {
                        starts_paragraph: out.is_empty(),
                        ends_paragraph: last,
                        previous: out.chars().next_back(),
                        next,
                    };
                    out.push_str(&escape_text(run, position));
                }
                Inline::Marked(Mark::Emphasis, children) => {
                    out.push('*');
                    render(children, Some('*'), out);
                    out.push('*');
                }
                Inline::Marked(Mark::Strike, children) => {
                    out.push_str("~~");
                    render(children, Some('~'), out);
                    out.push_str("~~");
                }
                Inline::Marked(Mark::Underline, children) => {
                    out.push('[');
                    render(children, Some(']'), out);
                    out.push_str("]{.underline}");
                }
                Inline::Placeholder(id) => {
                    out.push_str(&format!("[]{{#p-{}}}", id.uuid().hyphenated()));
                }
                Inline::Anchor(id) => {
                    out.push_str(&format!("[]{{#a-{}}}", id.uuid().hyphenated()));
                }
                Inline::Unknown(raw) => out.push_str(raw.raw()),
            }
        }
    }

    fn rendered(nodes: &[Inline]) -> String {
        let mut out = String::new();
        render(nodes, None, &mut out);
        out
    }

    fn assert_well_formed(source: &str, nodes: &[Inline]) {
        let label: String = source.chars().take(60).collect();
        assert!(rendered(nodes) == source, "round trip of {label:?}");
        Paragraph::new(ParagraphStyle::Body, nodes.to_vec())
            .unwrap_or_else(|error| panic!("{label:?} gives an invalid paragraph: {error:?}"));
        for pair in nodes.windows(2) {
            assert!(
                !matches!(pair, [Inline::Unknown(_), Inline::Unknown(_)]),
                "adjacent unknown inlines for {label:?}"
            );
        }
    }

    #[test]
    fn canonical_constructs_become_typed_nodes() {
        let placeholder = format!("[]{{#p-{ID}}}");
        let anchor = format!("[]{{#a-{ID}}}");
        let uuid = uuid::Uuid::parse_str(ID).expect("fixture id");
        let rows: Vec<(String, Vec<Inline>)> = vec![
            ("*a*".into(), vec![marked(Mark::Emphasis, vec![text("a")])]),
            (
                "[a]{.underline}".into(),
                vec![marked(Mark::Underline, vec![text("a")])],
            ),
            ("~~a~~".into(), vec![marked(Mark::Strike, vec![text("a")])]),
            (
                placeholder,
                vec![Inline::Placeholder(PlaceholderId::from_uuid(uuid))],
            ),
            (anchor, vec![Inline::Anchor(AnchorId::from_uuid(uuid))]),
            (
                "*[a]{.underline}*".into(),
                vec![marked(
                    Mark::Emphasis,
                    vec![marked(Mark::Underline, vec![text("a")])],
                )],
            ),
            (
                "x *a* y".into(),
                vec![
                    text("x "),
                    marked(Mark::Emphasis, vec![text("a")]),
                    text(" y"),
                ],
            ),
            ("".into(), vec![]),
        ];
        for (source, expected) in rows {
            assert_eq!(parse_inline(&source), expected, "{source:?}");
        }
    }

    #[test]
    fn foreign_and_malformed_constructs_are_exactly_one_unknown_inline() {
        let uppercase = format!("[]{{#a-{}}}", ID.to_uppercase());
        let short_id = format!("[]{{#a-{}}}", &ID[..35]);
        let rows = [
            "*a",
            "*a [b* c]{.underline}",
            "* a*",
            "**",
            "_x_",
            "**x**",
            "[t](u)",
            "![t](u)",
            "[^x]",
            "\u{60}code\u{60}",
            "<https://example.org>",
            "<b>",
            uppercase.as_str(),
            short_id.as_str(),
        ];
        for source in rows {
            assert_eq!(parse_inline(source), vec![unknown(source)], "{source:?}");
        }
    }

    #[test]
    fn non_canonical_spellings_are_kept_as_unknown_bytes() {
        let rows: &[(&str, Vec<Inline>)] = &[
            ("a\\.b", vec![text("a"), unknown("\\."), text("b")]),
            ("a&#32;b", vec![text("a"), unknown("&#32;"), text("b")]),
            ("a\\*b", vec![text("a*b")]),
            ("&#32;a", vec![text(" a")]),
            (" a", vec![unknown(" "), text("a")]),
            ("a ", vec![text("a"), unknown(" ")]),
            ("a\tb", vec![text("a"), unknown("\t"), text("b")]),
            ("a\rb", vec![text("a"), unknown("\r"), text("b")]),
            ("a\0b", vec![text("a"), unknown("\0"), text("b")]),
            (
                "a\u{FFFC}b",
                vec![text("a"), unknown("\u{FFFC}"), text("b")],
            ),
            ("\\", vec![unknown("\\")]),
            ("_x__y_", vec![unknown("_x__y_")]),
            (
                "*a**b*",
                vec![marked(Mark::Emphasis, vec![text("a")]), unknown("*b*")],
            ),
        ];
        for (source, expected) in rows {
            assert_eq!(&parse_inline(source), expected, "{source:?}");
        }
    }

    #[test]
    fn a_mark_never_nests_in_itself() {
        for source in [
            "*a [b *c*]{.underline}*",
            "*[*a*]{.underline}*",
            "~~a ~~b~~~~",
        ] {
            let nodes = parse_inline(source);
            assert_well_formed(source, &nodes);
        }
        let nodes = parse_inline("*[*a*]{.underline}*");
        assert_eq!(
            nodes,
            vec![marked(
                Mark::Emphasis,
                vec![marked(Mark::Underline, vec![unknown("*a*")])]
            )]
        );
    }

    #[test]
    fn table_inputs_round_trip_and_stay_valid() {
        let alphabet = ['*', '_', '[', ']', '~', 'a', ' ', '\\', '&', '#', '<', '{'];
        let mut inputs = all_strings(&alphabet, 3);
        inputs.extend(
            [
                "*a* _b_ **c** ~~d~~ [e]{.underline} [f](g) ![h](i) [^j]",
                "\u{60}k\u{60} <l@m.n> <o p=\"q\"> &amp; &#9; &#32;",
                "\\* \\_ \\[ \\] \\< \\\u{60} \\\\ \\~ \\+ \\& \\# \\> \\- \\= \\| \\: \\.",
                "e\u{301}\u{1F600} *\u{1F600}* [é]{.underline}",
            ]
            .map(str::to_owned),
        );
        assert!(inputs.len() >= 200);
        for source in &inputs {
            assert_well_formed(source, &parse_inline(source));
        }
    }

    #[test]
    fn hostile_alphabet_never_fails_and_round_trips() {
        for source in all_strings(HOSTILE_ALPHABET, 3) {
            assert_well_formed(&source, &parse_inline(&source));
        }
        let mut rng = XorShift64::new(0x5eed);
        for _ in 0..20_000 {
            let source = random_string(&mut rng, 40);
            assert_well_formed(&source, &parse_inline(&source));
        }
    }

    #[test]
    fn deep_and_repetitive_input_is_handled_in_linear_stack() {
        for unit in ["*[~~", "[a](", "[a]{", "\u{60}", "<a ", "_", "*", "[", "\\"] {
            let source = unit.repeat(50_000);
            assert_well_formed(&source, &parse_inline(&source));
        }
    }
}
