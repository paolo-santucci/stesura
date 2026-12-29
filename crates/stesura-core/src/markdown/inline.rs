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
//!   reference, code span, autolink, inline HTML, `_x_` and `__x__` emphasis;
//! - a modelled construct in a non-canonical form: a mark with an edge space,
//!   an empty or same-kind-nested mark, a second adjacent mark of the same
//!   kind, an identifier that is not a lowercase hyphenated UUID, an
//!   attribute block the model does not know;
//! - an opening `*`, `**`, `***` or `~~` with no closer, together with the rest
//!   of its enclosing span (the unmatched span is kept raw), and a run of four or
//!   more `*`;
//! - any other character that is not canonical text: a reserved character
//!   (line feed, carriage return, NUL, U+FFFC), a lone delimiter, an escape or
//!   numeric reference the escape table does not prescribe, a bare character
//!   the table would escape.
//!
//! Adjacent unknown pieces merge into one node.
//!
//! # Stars
//!
//! `*x*` is emphasis, `**x**` is strong and `***x***` is strong around emphasis,
//! as Pandoc 3.15 reads them. The two marks nest each other at any position
//! (`**a *b***`, `*a **b***`, `***a* b**`, `***a** b*`), and the closer of a mark
//! is found by pairing the runs of stars after it, see [Scanner::star_closer].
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
    AnchorId, Inline, Mark, Paragraph, ParagraphStyle, PlaceholderId, SpanAttributes, UnknownInline,
};
use crate::markdown::attributes::{self, classify, AttributeKind};
use crate::markdown::escape::{escape_text, Position};
use std::collections::HashMap;
use std::ops::Range;
use uuid::Uuid;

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
/// Nesting is bounded: neither a mark, a span nor a note nests in itself, so the
/// recursion is at most ten levels deep whatever the input.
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
    /// `ancestors` are the marks and spans that enclose the range.
    ///
    /// Each pass of the loop consumes at least one byte: either a text token
    /// (collected into `run`) or one construct.
    fn scan(&self, start: usize, end: usize, ancestors: &[Open]) -> Vec<Inline> {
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
            '^' if self.footnote_close(pos, end).is_some() => return None,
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
    fn construct(&self, pos: usize, end: usize, ancestors: &[Open]) -> (usize, Option<Inline>) {
        let rest = &self.text[pos..end];
        let Some(ch) = rest.chars().next() else {
            return (end - pos, None);
        };
        match ch {
            '*' => self.star(pos, end, ancestors),
            '~' => self.strike(pos, end, ancestors),
            '_' => (self.underscore(pos, end), None),
            '[' => self.bracket(pos, end, ancestors),
            '^' => self.footnote(pos, end, ancestors),
            '!' => (self.link_len(pos + 1, end).map_or(1, |len| len + 1), None),
            '\u{60}' => (self.code_span(pos, end), None),
            '<' => (self.angle(pos, end), None),
            _ => (ch.len_utf8(), None),
        }
    }

    /// Emphasis, strong, strong around emphasis, or an unmatched opener.
    ///
    /// A run of one star opens emphasis, two open strong, and three open either
    /// strong around emphasis (`***x***`) or the nesting in which the emphasis
    /// closes last (`***a** b*`), tried in that order. A run of four or more is
    /// never a mark. When a closer exists but the model refuses the content (an
    /// edge space, say), the span up to the closer is one unknown inline.
    fn star(&self, pos: usize, end: usize, ancestors: &[Open]) -> (usize, Option<Inline>) {
        let run = self.text[pos..end]
            .bytes()
            .take_while(|byte| *byte == b'*')
            .count();
        let outers: &[Stars] = match run {
            1 => &[Stars::One],
            2 => &[Stars::Two],
            3 => &[Stars::Two, Stars::One],
            _ => return (end - pos, None),
        };
        let mut refused = None;
        for outer in outers {
            let width = outer.width();
            let Some(closer) = self.star_closer(*outer, pos + width, end) else {
                continue;
            };
            let len = closer + width - pos;
            if let Some(node) = self.marked(outer.mark(), pos + width..closer, ancestors) {
                return (len, Some(node));
            }
            refused.get_or_insert(len);
        }
        (refused.unwrap_or(end - pos), None)
    }

    /// Byte index of the closing stars of a mark whose opening stars end at `from`.
    ///
    /// The runs of stars between `from` and `end` are paired like brackets: a run
    /// that can close (a non-space character before it) ends the innermost open
    /// mark, a run that can open (a non-space character after it) opens the one
    /// mark of the two that is not open yet, and the mark in `outer` is the
    /// bottom of the stack. The first stars of a run close the innermost marks,
    /// so `***` after `**a *b` ends emphasis, then strong. A run that does
    /// neither, or that would nest a mark in itself, leaves the mark unclosed.
    /// Escapes and matched brackets are skipped, as in [Scanner::find_delimiter].
    ///
    /// The pairing runs first with runs between two non-space characters opening
    /// when they fit (see [read_run]). Only when that finds no closer is it run
    /// again with such runs closing, which keeps the earliest closer for source
    /// the serialiser never writes (`*a**b*`).
    fn star_closer(&self, outer: Stars, from: usize, end: usize) -> Option<usize> {
        [true, false]
            .into_iter()
            .find_map(|prefer_open| self.pair_stars(outer, from, end, prefer_open))
    }

    /// One pairing pass of [Scanner::star_closer].
    fn pair_stars(
        &self,
        outer: Stars,
        from: usize,
        end: usize,
        prefer_open: bool,
    ) -> Option<usize> {
        let mut open = vec![outer];
        let mut index = from;
        while index < end {
            if !self.text[index..end].starts_with('*') {
                index += self.step(index, end);
                continue;
            }
            let run = self.text[index..end]
                .bytes()
                .take_while(|byte| *byte == b'*')
                .count();
            let after = index + run;
            let can_close = index > from
                && self.text[..index]
                    .chars()
                    .next_back()
                    .is_some_and(|ch| !ch.is_whitespace());
            let can_open = self.text[after..end]
                .chars()
                .next()
                .is_some_and(|ch| !ch.is_whitespace());
            let flanks = Flanks {
                can_close,
                can_open,
                prefer_open,
            };
            match read_run(&mut open, run, flanks) {
                RunOutcome::Open => index = after,
                RunOutcome::Closer(offset) => return Some(index + offset),
                RunOutcome::Mismatch => return None,
            }
        }
        None
    }

    /// Strike-through, or an unmatched opener.
    fn strike(&self, pos: usize, end: usize, ancestors: &[Open]) -> (usize, Option<Inline>) {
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

    /// Byte index of the `]` that closes the inline note `^[words]` at `pos`, or
    /// `None` when Pandoc reads no note there: the bracket has no partner, or
    /// something that belongs to a link or a span follows it.
    fn footnote_close(&self, pos: usize, end: usize) -> Option<usize> {
        if !self.text[pos..end].starts_with("^[") {
            return None;
        }
        let close = self.brackets.get(&(pos + 1)).copied()?;
        let follows = self.text[close + 1..].chars().next();
        (close < end && !matches!(follows, Some('[' | '(' | '{'))).then_some(close)
    }

    /// An inline note, taken whole. The words of a note are a text of their own, so
    /// no mark around it counts inside. One whose words the model refuses is
    /// unknown source, and so is a note inside a note, which is not scanned: that
    /// bounds the recursion.
    fn footnote(&self, pos: usize, end: usize, ancestors: &[Open]) -> (usize, Option<Inline>) {
        let Some(close) = self.footnote_close(pos, end) else {
            return (1, None);
        };
        let len = close + 1 - pos;
        if ancestors.contains(&Open::Footnote) {
            return (len, None);
        }
        let words = self.scan(pos + 2, close, &[Open::Footnote]);
        let checked = Paragraph::new(ParagraphStyle::Body, vec![Inline::Footnote(words)]).ok();
        let node = checked.and_then(|paragraph| paragraph.content().first().cloned());
        (len, node)
    }

    /// The constructs that start with `[`: footnote reference, link, placeholder,
    /// anchor, underline, generic span and attribute blocks the model reserves.
    fn bracket(&self, pos: usize, end: usize, ancestors: &[Open]) -> (usize, Option<Inline>) {
        let Some(close) = self
            .brackets
            .get(&pos)
            .copied()
            .filter(|close| *close < end)
        else {
            return (1, None);
        };
        let after = close + 1;
        // Pandoc reads `[^ x]` as text: a footnote label has no whitespace.
        if close > pos + 2
            && self.text[pos + 1..].starts_with('^')
            // `[^[note] words]` is a bracket that opens with an inline note.
            && !self.text[pos + 2..].starts_with('[')
            && !self.text[pos + 2..close].contains(char::is_whitespace)
        {
            return (after - pos, None);
        }
        if let Some(len) = self.link_len(pos, end) {
            return (len, None);
        }
        if !self.text[after..end].starts_with('{') {
            return (1, None);
        }
        let Some(length) = attributes::list_len(&self.text[after + 1..end]) else {
            return (1, None);
        };
        let attribute = &self.text[after + 1..after + 1 + length];
        let len = after + 1 + length + 1 - pos;
        let empty = close == pos + 1;
        match classify(attribute) {
            AttributeKind::Anchor(uuid) if empty => {
                (len, Some(Inline::Anchor(AnchorId::from_uuid(uuid))))
            }
            AttributeKind::Placeholder(uuid) => (len, self.placeholder(uuid, pos + 1..close)),
            AttributeKind::Underline => {
                (len, self.marked(Mark::Underline, pos + 1..close, ancestors))
            }
            AttributeKind::Generic => (len, self.span(attribute, pos + 1..close, ancestors)),
            // Flush paragraphs and sections are read by the block parser; the rest
            // is not a construct of the model.
            _ => (len, None),
        }
    }

    /// A placeholder whose reminder is the text of `range`, or `None` when that
    /// text is not made only of canonical text tokens: a mark, a nested bracket,
    /// an unknown piece or a reserved character (so a line break) in the reminder
    /// makes the whole bracket an unknown inline. The reminder is spelled with the
    /// brackets as its neighbours, as [escape_text] spelled it. No construct is
    /// scanned inside, so nested brackets cannot deepen the recursion.
    fn placeholder(&self, uuid: Uuid, range: Range<usize>) -> Option<Inline> {
        let mut run: Vec<Token> = Vec::new();
        let mut pos = range.start;
        while pos < range.end {
            let token = self.text_token(pos, range.end)?;
            pos = token.end;
            run.push(token);
        }
        if self.canonical_flags(&run).contains(&false) {
            return None;
        }
        Some(Inline::Placeholder {
            id: PlaceholderId::from_uuid(uuid),
            reminder: run.iter().map(|token| token.ch).collect::<String>().into(),
        })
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
            if self.text[index..end].starts_with(delimiter) {
                return Some(index);
            }
            index += self.step(index, end);
        }
        None
    }

    /// Bytes to skip from `index` (before `end`) when looking for a delimiter: an
    /// escape with its character, a matched bracket pair whole, or one character.
    /// No delimiter that closes a mark can start inside the first two.
    fn step(&self, index: usize, end: usize) -> usize {
        let rest = &self.text[index..end];
        let Some(ch) = rest.chars().next() else {
            return end - index;
        };
        match ch {
            '\\' => 1 + rest[1..].chars().next().map_or(0, char::len_utf8),
            '[' => match self.brackets.get(&index) {
                Some(close) if *close < end => close + 1 - index,
                _ => 1,
            },
            _ => ch.len_utf8(),
        }
    }

    /// A mark over `content`, or `None` when the model would refuse it: the mark
    /// is already open around it, it is empty, or it has an edge space.
    /// The model's own validation decides, so the two cannot disagree.
    fn marked(&self, mark: Mark, content: Range<usize>, ancestors: &[Open]) -> Option<Inline> {
        if ancestors.contains(&Open::Mark(mark)) {
            return None;
        }
        let mut enclosing = ancestors.to_vec();
        enclosing.push(Open::Mark(mark));
        let children = self.scan(content.start, content.end, &enclosing);
        let paragraph =
            Paragraph::new(ParagraphStyle::Body, vec![Inline::Marked(mark, children)]).ok()?;
        paragraph.content().first().cloned()
    }

    /// A generic span with the attribute list `list` over `content`, or `None`
    /// when the model would refuse it: the content is empty or holds a span.
    /// The model's own validation decides, as for [Scanner::marked].
    ///
    /// Inside an open span a nested bracket with a generic list is not scanned:
    /// it is returned as a span over its raw source, which the enclosing span's
    /// validation refuses, so the outer bracket becomes unknown. Not scanning keeps
    /// the recursion depth bounded however deeply hostile input nests brackets.
    /// A nested bracket that the model would refuse for another reason refuses
    /// the outer one as well, which only keeps more source as unknown.
    fn span(&self, list: &str, content: Range<usize>, ancestors: &[Open]) -> Option<Inline> {
        let attributes = SpanAttributes::new(list.to_owned())?;
        if ancestors.contains(&Open::Span) {
            let raw = UnknownInline::new(self.text[content].to_owned());
            return Some(Inline::Span(attributes, vec![Inline::Unknown(raw)]));
        }
        let mut enclosing = ancestors.to_vec();
        enclosing.push(Open::Span);
        let children = self.scan(content.start, content.end, &enclosing);
        // Not a body paragraph, which would take a lone span with an alignment for its
        // own style.
        let paragraph = Paragraph::new(
            ParagraphStyle::Flush,
            vec![Inline::Span(attributes, children)],
        )
        .ok()?;
        paragraph.content().first().cloned()
    }
}

/// A construct that encloses the range being scanned.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Open {
    /// A mark, which may not open again inside itself.
    Mark(Mark),
    /// A generic span, which may not open again inside itself.
    Span,
    /// An inline note, whose words are a text of their own.
    Footnote,
}

/// The two marks spelled with stars, by the width of their delimiter.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Stars {
    /// `*`: [Mark::Emphasis].
    One,
    /// `**`: [Mark::Strong].
    Two,
}

impl Stars {
    fn width(self) -> usize {
        match self {
            Self::One => 1,
            Self::Two => 2,
        }
    }

    fn mark(self) -> Mark {
        match self {
            Self::One => Mark::Emphasis,
            Self::Two => Mark::Strong,
        }
    }
}

/// What one run of stars did to the stack of open marks.
enum RunOutcome {
    /// The marks are still open.
    Open,
    /// The mark at the bottom closed; the offset into the run of its first closing star.
    Closer(usize),
    /// The run neither closes nor opens what it must, so no closer exists.
    Mismatch,
}

/// Applies a run of `stars` stars to `open`, the marks opened so far, outermost first.
///
/// Within a run the closings come first, innermost first, then at most one
/// opening; a run that opens cannot close afterwards. Opening takes the one mark
/// of the two that is not open, so a mark never nests in itself.
///
/// A run between two non-space characters can both close and open. When
/// `prefer_open` is set and it is exactly as wide as the mark that is not open,
/// it opens that mark: `*a**b**c*` holds strong inside emphasis. A mark closed by
/// a run is not opened again by the same run, since two adjacent marks of one
/// kind have no spelling.
fn read_run(open: &mut Vec<Stars>, stars: usize, flanks: Flanks) -> RunOutcome {
    let mut can_close = flanks.can_close;
    let mut closed = None;
    let mut left = stars;
    while left > 0 {
        let Some(&top) = open.last() else {
            return RunOutcome::Mismatch;
        };
        let free = if top == Stars::One {
            Stars::Two
        } else {
            Stars::One
        };
        let fits_free =
            flanks.prefer_open && flanks.can_open && open.len() == 1 && left == free.width();
        if can_close && left >= top.width() && !fits_free {
            let offset = stars - left;
            left -= top.width();
            open.pop();
            if open.is_empty() {
                return RunOutcome::Closer(offset);
            }
            closed = Some(top);
            continue;
        }
        if !flanks.can_open || open.len() > 1 || left < free.width() || closed == Some(free) {
            return RunOutcome::Mismatch;
        }
        open.push(free);
        left -= free.width();
        can_close = false;
    }
    RunOutcome::Open
}

/// What a run of stars may do, from the characters around it.
#[derive(Clone, Copy)]
struct Flanks {
    /// A non-space character precedes it inside the content.
    can_close: bool,
    /// A non-space character follows it inside the content.
    can_open: bool,
    /// A run that can do both opens when it fits.
    prefer_open: bool,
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
    use crate::document::model::{Paragraph, ParagraphStyle, SpanAttributes};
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

    fn span(list: &str, children: Vec<Inline>) -> Inline {
        let attributes = SpanAttributes::new(list.to_owned()).expect("a generic list");
        Inline::Span(attributes, children)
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
                        Some(Inline::Marked(Mark::Emphasis | Mark::Strong, _)) => Some('*'),
                        Some(Inline::Marked(Mark::Strike, _)) => Some('~'),
                        Some(
                            Inline::Marked(Mark::Underline, _)
                            | Inline::Span(..)
                            | Inline::Placeholder { .. }
                            | Inline::Anchor(_),
                        ) => Some('['),
                        Some(Inline::Footnote(_)) => Some('^'),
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
                Inline::Marked(Mark::Strong, children) => {
                    out.push_str("**");
                    render(children, Some('*'), out);
                    out.push_str("**");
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
                Inline::Span(attributes, children) => {
                    out.push('[');
                    render(children, Some(']'), out);
                    out.push_str(&format!("]{{{}}}", attributes.as_str()));
                }
                Inline::Placeholder { id, reminder } => {
                    let position = Position {
                        starts_paragraph: false,
                        ends_paragraph: false,
                        previous: Some('['),
                        next: Some(']'),
                    };
                    out.push('[');
                    out.push_str(&escape_text(reminder, position));
                    out.push_str(&format!("]{{#p-{} .placeholder}}", id.uuid().hyphenated()));
                }
                Inline::Anchor(id) => {
                    out.push_str(&format!("[]{{#a-{}}}", id.uuid().hyphenated()));
                }
                Inline::Footnote(words) => {
                    out.push_str("^[");
                    render(words, Some(']'), out);
                    out.push(']');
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
        let placeholder = format!("[]{{#p-{ID} .placeholder}}");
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
                vec![Inline::Placeholder {
                    id: PlaceholderId::from_uuid(uuid),
                    reminder: Box::default(),
                }],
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

    fn placeholder(reminder: &str) -> Inline {
        Inline::Placeholder {
            id: PlaceholderId::from_uuid(uuid::Uuid::parse_str(ID).expect("fixture id")),
            reminder: reminder.into(),
        }
    }

    /// Pandoc 3.15 reads `[^ x]` as plain text, so a bracket whose text starts
    /// with `^` and whitespace is a span or a placeholder, not a footnote.
    #[test]
    fn a_caret_and_space_inside_brackets_is_not_a_footnote_reference() {
        let underline = "[^ x]{.underline}";
        let nodes = parse_inline(underline);
        assert_eq!(nodes, vec![marked(Mark::Underline, vec![text("^ x")])]);
        assert_well_formed(underline, &nodes);
        let source = format!("[^ x]{{#p-{ID} .placeholder}}");
        let nodes = parse_inline(&source);
        assert_eq!(nodes, vec![placeholder("^ x")]);
        assert_well_formed(&source, &nodes);
    }

    #[test]
    fn an_inline_note_is_typed_when_its_words_are_text_and_marks() {
        let note = |words: Vec<Inline>| Inline::Footnote(words);
        let rows = [
            ("a^[b]c", vec![text("a"), note(vec![text("b")]), text("c")]),
            ("^[]", vec![note(vec![])]),
            (
                "*a^[*b*]*",
                vec![marked(
                    Mark::Emphasis,
                    vec![
                        text("a"),
                        note(vec![marked(Mark::Emphasis, vec![text("b")])]),
                    ],
                )],
            ),
            (
                "[^[x]y]{.underline}",
                vec![marked(
                    Mark::Underline,
                    vec![note(vec![text("x")]), text("y")],
                )],
            ),
            ("^[b]\\(c)", vec![note(vec![text("b")]), text("(c)")]),
        ];
        for (source, expected) in rows {
            let nodes = parse_inline(source);
            assert_eq!(nodes, expected, "{source}");
            assert_well_formed(source, &nodes);
        }
    }

    #[test]
    fn a_note_the_model_does_not_hold_is_kept_whole() {
        for source in ["^[a [b](c)]", "^[a ^[b] c]", "^[a [b]{.x}]", "^[a `b`]"] {
            let kept = Inline::Unknown(UnknownInline::new(source.to_owned()));
            assert_eq!(parse_inline(source), [kept], "{source}");
        }
        // Pandoc reads no note here, and neither does the scanner.
        for source in ["a^[b](c)", "a^[b][c]", "a^[b]{.x}", "a^[b"] {
            let nodes = parse_inline(source);
            assert_well_formed(source, &nodes);
            let is_note = |node: &Inline| matches!(node, Inline::Footnote(_));
            assert!(!nodes.iter().any(is_note), "{source}");
        }
    }

    #[test]
    fn a_placeholder_holds_its_reminder_escaped_like_prose() {
        let reminder = "a*b[c]\\\u{60}d\u{ab}\u{bb}";
        let escaped = "a\\*b\\[c\\]\\\\\\\u{60}d\u{ab}\u{bb}";
        let source = format!("[{escaped}]{{#p-{ID} .placeholder}}");
        let nodes = parse_inline(&source);
        assert_eq!(nodes, vec![placeholder(reminder)]);
        assert_well_formed(&source, &nodes);
        let around = format!("x [{escaped}]{{#p-{ID} .placeholder}} y");
        let nodes = parse_inline(&around);
        assert_eq!(nodes, vec![text("x "), placeholder(reminder), text(" y")]);
        assert_well_formed(&around, &nodes);
    }

    #[test]
    fn a_placeholder_with_an_empty_reminder_is_typed_and_distinct_from_an_anchor() {
        let source = format!("[]{{#p-{ID} .placeholder}}");
        let nodes = parse_inline(&source);
        assert_eq!(nodes, vec![placeholder("")]);
        assert_well_formed(&source, &nodes);
        let anchor = format!("[]{{#a-{ID}}}");
        assert!(matches!(
            parse_inline(&anchor).as_slice(),
            [Inline::Anchor(_)]
        ));
    }

    #[test]
    fn a_placeholder_that_is_not_canonical_stays_unknown_with_its_bytes() {
        let upper = ID.to_uppercase();
        let sources = [
            format!("[x]{{#p-{upper} .placeholder}}"),
            format!("[a\nb]{{#p-{ID} .placeholder}}"),
            format!("[x]{{#p-{ID}}}"),
            format!("[x]{{.placeholder #p-{ID}}}"),
            format!("[x]{{#p-{ID} .placeholder .extra}}"),
            format!("[*x*]{{#p-{ID} .placeholder}}"),
            format!("[a_b]{{#p-{ID} .placeholder}}"),
        ];
        for source in sources {
            let nodes = parse_inline(&source);
            assert_eq!(
                nodes,
                vec![Inline::Unknown(UnknownInline::new(source.clone()))],
                "{source:?}"
            );
            assert_well_formed(&source, &nodes);
        }
    }

    #[test]
    fn bold_and_its_nestings_parse_to_the_model_of_mr_02() {
        let strong = |children: Vec<Inline>| marked(Mark::Strong, children);
        let emphasis = |children: Vec<Inline>| marked(Mark::Emphasis, children);
        let rows: Vec<(&str, Vec<Inline>)> = vec![
            ("**a**", vec![strong(vec![text("a")])]),
            ("***x***", vec![strong(vec![emphasis(vec![text("x")])])]),
            (
                "**a *b***",
                vec![strong(vec![text("a "), emphasis(vec![text("b")])])],
            ),
            (
                "*a **b***",
                vec![emphasis(vec![text("a "), strong(vec![text("b")])])],
            ),
            (
                "***a* b**",
                vec![strong(vec![emphasis(vec![text("a")]), text(" b")])],
            ),
            (
                "***a** b*",
                vec![emphasis(vec![strong(vec![text("a")]), text(" b")])],
            ),
            (
                "x **a** y *b*",
                vec![
                    text("x "),
                    strong(vec![text("a")]),
                    text(" y "),
                    emphasis(vec![text("b")]),
                ],
            ),
            (
                "**a***b*",
                vec![strong(vec![text("a")]), emphasis(vec![text("b")])],
            ),
            (
                "*a***b**",
                vec![emphasis(vec![text("a")]), strong(vec![text("b")])],
            ),
        ];
        for (source, expected) in rows {
            let nodes = parse_inline(source);
            assert_eq!(nodes, expected, "{source:?}");
            assert_eq!(rendered(&nodes), source, "{source:?}");
        }
    }

    #[test]
    fn a_generic_span_keeps_its_attribute_bytes_and_types_its_content() {
        let strong = marked(Mark::Strong, vec![text("b")]);
        let emphasis = marked(Mark::Emphasis, vec![text("i")]);
        let rows: Vec<(&str, Vec<Inline>)> = vec![
            ("[Ciao]{.nuovo}", vec![span(".nuovo", vec![text("Ciao")])]),
            ("[a]{#ref}", vec![span("#ref", vec![text("a")])]),
            (
                "[a]{.a #b k=\"due parole\"}",
                vec![span(".a #b k=\"due parole\"", vec![text("a")])],
            ),
            (
                "[**b** *i*]{.x}",
                vec![span(
                    ".x",
                    vec![strong.clone(), text(" "), emphasis.clone()],
                )],
            ),
            (
                "x [a]{.x} y",
                vec![text("x "), span(".x", vec![text("a")]), text(" y")],
            ),
            (
                "*[a]{.x}*",
                vec![marked(Mark::Emphasis, vec![span(".x", vec![text("a")])])],
            ),
            (
                "[*a*]{.x}",
                vec![span(".x", vec![marked(Mark::Emphasis, vec![text("a")])])],
            ),
            (
                "[a []{#a-0a1b2c3d-4e5f-4a6b-8c7d-9e0f1a2b3c4d}]{.x}",
                vec![span(
                    ".x",
                    vec![
                        text("a "),
                        Inline::Anchor(AnchorId::from_uuid(uuid::Uuid::parse_str(ID).unwrap())),
                    ],
                )],
            ),
            (
                "[a]{.x}[b]{.x}",
                vec![span(".x", vec![text("a")]), span(".x", vec![text("b")])],
            ),
            ("[ a ]{.x}", vec![span(".x", vec![text(" a ")])]),
        ];
        for (source, expected) in rows {
            let nodes = parse_inline(source);
            assert_eq!(nodes, expected, "{source:?}");
            assert_eq!(rendered(&nodes), source, "{source:?}");
        }
    }

    #[test]
    fn a_span_in_a_span_at_any_depth_makes_the_outer_bracket_unknown() {
        for source in [
            "[[x]{.a}]{.b}",
            "[*[x]{.a}*]{.b}",
            "[a *b ~~[x]{.a}~~*]{.b}",
            "[a [[x]{.a}]{.b}]{.c}",
            "[[]{.a}]{.b}",
        ] {
            assert_eq!(parse_inline(source), vec![unknown(source)], "{source:?}");
        }
    }

    #[test]
    fn a_list_the_model_reserves_or_cannot_take_is_not_a_span() {
        let reserved = [
            "[x]{.a .underline}".to_owned(),
            "[x]{.flush}".to_owned(),
            "[x]{.placeholder}".to_owned(),
            format!("[x]{{#s-{ID}}}"),
            format!("[x]{{#a-{ID}}}"),
            format!("[x]{{#p-{ID}}}"),
            "[x]{k=\"v}\"}".to_owned(),
            "[x]{k=\"a\\\\b\"}".to_owned(),
            "[x]{.a  .b}".to_owned(),
            "[x]{}".to_owned(),
            "[]{.a}".to_owned(),
        ];
        for source in &reserved {
            assert_eq!(parse_inline(source), vec![unknown(source)], "{source:?}");
        }
        // A list of 256 bytes is a span; one of 257 is out of reach of the brace search.
        let at_limit = format!("[x]{{.{}}}", "a".repeat(255));
        assert!(matches!(
            parse_inline(&at_limit).as_slice(),
            [Inline::Span(..)]
        ));
        let over = format!("[x]{{.{}}}", "a".repeat(256));
        let nodes = parse_inline(&over);
        assert!(!nodes.iter().any(|node| matches!(node, Inline::Span(..))));
        assert_well_formed(&over, &nodes);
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
            "__x__",
            "****x****",
            "**x*",
            "** x**",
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
                "*a* _b_ **c** __c2__ ~~d~~ [e]{.underline} [f](g) ![h](i) [^j]",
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
        for unit in [
            "*[~~", "[a](", "[a]{", "[[a]{.x}", "[a]{.x}", "\u{60}", "<a ", "_", "*", "[", "\\",
        ] {
            let source = unit.repeat(50_000);
            assert_well_formed(&source, &parse_inline(&source));
        }
        let nested = format!("{}x{}", "[".repeat(50_000), "]{.a}".repeat(50_000));
        assert_well_formed(&nested, &parse_inline(&nested));
    }
}
