//! The text inside a line: emphasis, notes and remarks.
//!
//! `*a*` is italic, `**a**` bold, `***a***` both and `_a_` underlined. A run of
//! asterisks opens and closes: in `**a***b*` the three in the middle close the bold
//! and open the italic. A mark opens before a character that is not a space, when
//! something closes it further on, and closes after one.
//!
//! A backslash before punctuation or a space makes it a plain character.

use super::note::{ELEMENT, IDENTITY};
use super::Identities;
use crate::document::model::{Inline, PlaceholderId, UnknownInline};
use crate::document::script::{content_of, leaves, Leaf, LeafMarks};
use uuid::Uuid;

/// A piece of a line: a character of the text, or a run of a mark.
#[derive(Debug, PartialEq)]
enum Token {
    Leaf(Leaf),
    /// So many asterisks in a row, one to three.
    Stars(usize),
    Underscore,
}

/// The content of `source`, one line or part of one.
pub(super) fn parse(source: &str) -> Vec<Inline> {
    let tokens = tokens(source);
    let mut marks = LeafMarks::default();
    let mut content = Vec::with_capacity(tokens.len());
    for (index, token) in tokens.iter().enumerate() {
        match token {
            Token::Leaf(leaf) => content.push((marks, leaf.clone())),
            Token::Stars(count) => match toggled(&tokens, index, marks) {
                Some(next) => marks = next,
                None => content.extend((0..*count).map(|_| (marks, Leaf::Char('*')))),
            },
            Token::Underscore => match toggled(&tokens, index, marks) {
                Some(next) => marks = next,
                None => content.push((marks, Leaf::Char('_'))),
            },
        }
    }
    // The characters come from one line of a text, so a paragraph can hold them.
    content_of(content).unwrap_or_default()
}

/// The marks after the run at `index`, or `None` when the run is plain text.
fn toggled(tokens: &[Token], index: usize, marks: LeafMarks) -> Option<LeafMarks> {
    let touches =
        |token: Option<&Token>| !matches!(token, None | Some(Token::Leaf(Leaf::Char(' ' | '\t'))));
    let after = index
        .checked_sub(1)
        .is_some_and(|before| touches(tokens.get(before)));
    let before = touches(tokens.get(index + 1));
    let closed_later = |holds: fn(&Token) -> bool| {
        let mut later = index + 1..tokens.len();
        later.any(|at| holds(&tokens[at]) && touches(tokens.get(at - 1)))
    };
    let next = |is_on: bool, holds: fn(&Token) -> bool| {
        let turns = if is_on {
            after
        } else {
            before && closed_later(holds)
        };
        turns.then_some(!is_on)
    };
    let mut toggled = marks;
    match tokens[index] {
        Token::Underscore => {
            toggled.underline = next(marks.underline, |token| *token == Token::Underscore)?;
        }
        Token::Stars(count) => {
            if count % 2 == 1 {
                let holds = |token: &Token| matches!(token, Token::Stars(1 | 3));
                toggled.emphasis = next(marks.emphasis, holds)?;
            }
            if count > 1 {
                let holds = |token: &Token| matches!(token, Token::Stars(2 | 3));
                toggled.strong = next(marks.strong, holds)?;
            }
        }
        Token::Leaf(_) => return None,
    }
    Some(toggled)
}

fn tokens(source: &str) -> Vec<Token> {
    let mut tokens = Vec::with_capacity(source.len());
    let mut rest = source;
    // Each step takes one token from the front of the rest.
    while let Some(first) = rest.chars().next() {
        if let Some(escaped) = rest.strip_prefix('\\').and_then(|next| next.chars().next()) {
            if is_escapable(escaped) {
                tokens.push(Token::Leaf(Leaf::Char(escaped)));
                rest = &rest[1 + escaped.len_utf8()..];
                continue;
            }
        }
        if let Some((note, after)) = note(rest) {
            tokens.push(Token::Leaf(placeholder(note)));
            rest = after;
            continue;
        }
        if let Some(end) = rest.strip_prefix("/*").and_then(|inside| inside.find("*/")) {
            let (raw, after) = rest.split_at(end + 4);
            let raw = UnknownInline::new(raw.to_owned());
            tokens.push(Token::Leaf(Leaf::Unknown(raw)));
            rest = after;
            continue;
        }
        let stars = rest.len() - rest.trim_start_matches('*').len();
        match first {
            '*' if stars <= 3 => tokens.push(Token::Stars(stars)),
            '*' => tokens.extend((0..stars).map(|_| Token::Leaf(Leaf::Char('*')))),
            '_' => tokens.push(Token::Underscore),
            other => tokens.push(Token::Leaf(Leaf::Char(other))),
        }
        rest = &rest[stars.max(first.len_utf8())..];
    }
    tokens
}

fn is_escapable(c: char) -> bool {
    c.is_ascii_punctuation() || c == ' ' || c == '\t'
}

/// The words of the note `source` begins with, as they are spelled, and what follows.
pub(super) fn note(source: &str) -> Option<(&str, &str)> {
    let inside = source.strip_prefix("[[")?;
    let mut escaped = false;
    // Looks for two closing brackets, the first of them not escaped.
    for (at, c) in inside.char_indices() {
        if !escaped && inside[at..].starts_with("]]") {
            return Some((&inside[..at], &inside[at + 2..]));
        }
        escaped = c == '\\' && !escaped;
    }
    None
}

/// The placeholder a note stands for.
fn placeholder(note: &str) -> Leaf {
    let named = note.strip_prefix(IDENTITY).and_then(|named| {
        let (id, words) = named.split_once(' ').unwrap_or((named, ""));
        Some((Uuid::try_parse(id).ok()?, words))
    });
    let (id, words) = match named {
        Some((id, words)) => (PlaceholderId::from_uuid(id), words),
        None => (PlaceholderId::new(), note),
    };
    Leaf::Placeholder(id, unescaped(trimmed(words)).into())
}

/// `text` without the spaces around it that are not escaped.
pub(super) fn trimmed(text: &str) -> &str {
    let is_space = |c| c == ' ' || c == '\t';
    let text = text.trim_start_matches(is_space);
    let end = text.trim_end_matches(is_space);
    let kept = usize::from(ends_escaped(end) && end.len() < text.len());
    &text[..end.len() + kept]
}

/// Whether a backslash at the end of `text` escapes what comes after it: one that is
/// not escaped itself.
pub(super) fn ends_escaped(text: &str) -> bool {
    (text.len() - text.trim_end_matches('\\').len()) % 2 == 1
}

fn unescaped(text: &str) -> String {
    let mut plain = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        let escaped = chars.next_if(|next| c == '\\' && is_escapable(*next));
        plain.push(escaped.unwrap_or(c));
    }
    plain
}

/// How the text of a line is spelled where its ends are cut.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Edges {
    /// Spaces at the ends of the line are part of it.
    Kept,
    /// They are not, so those of the text are escaped.
    Trimmed,
}

/// The source of `content`.
pub(super) fn write(content: &[Inline], edges: Edges, identities: Identities) -> String {
    // A screenplay holds nothing that has no leaf: see `canonical_paragraph`.
    let leaves = leaves(content).unwrap_or_default();
    let mut source = String::new();
    let mut open = LeafMarks::default();
    let last = leaves.len().saturating_sub(1);
    for (index, (marks, leaf)) in leaves.iter().enumerate() {
        source.push_str(&turn(open, *marks));
        open = *marks;
        let next = leaves.get(index + 1);
        match leaf {
            Leaf::Unknown(unknown) => source.push_str(unknown.raw()),
            Leaf::Placeholder(id, reminder) => {
                source.push_str("[[");
                if identities == Identities::InText {
                    source.push_str(&format!("{IDENTITY}{} ", id.uuid()));
                }
                source.push_str(&reminder_source(reminder));
                source.push_str("]]");
            }
            Leaf::Char(c) => {
                let is_edge = index == 0 || index == last;
                let escapes = match c {
                    '\\' | '*' | '_' => true,
                    '[' => matches!(next, Some((_, Leaf::Char('[') | Leaf::Placeholder(..)))),
                    // It would open a remark with the asterisk of a mark, or with one.
                    '/' => matches!(next, Some((after, _)) if after != marks),
                    ' ' | '\t' => is_edge && edges == Edges::Trimmed,
                    _ => false,
                };
                if escapes {
                    source.push('\\');
                }
                source.push(*c);
            }
        }
    }
    source.push_str(&turn(open, LeafMarks::default()));
    source
}

/// What turns the marks `from` into `to`. The underline is outside when one closes
/// and the other opens, which reads the same.
fn turn(from: LeafMarks, to: LeafMarks) -> String {
    let stars =
        usize::from(from.emphasis != to.emphasis) + 2 * usize::from(from.strong != to.strong);
    let line = if from.underline == to.underline {
        ""
    } else {
        "_"
    };
    let stars = "*".repeat(stars);
    if from.underline {
        format!("{stars}{line}")
    } else {
        format!("{line}{stars}")
    }
}

/// The words of a note. The first ones of a note that says something else are escaped.
fn reminder_source(reminder: &str) -> String {
    let start = reminder.trim_start().get(..ELEMENT.len());
    let says_element = start.is_some_and(|start| start.eq_ignore_ascii_case(ELEMENT));
    let last = reminder.chars().count().saturating_sub(1);
    let mut source = String::with_capacity(reminder.len());
    for (index, c) in reminder.chars().enumerate() {
        let escapes = match c {
            '\\' | ']' => true,
            IDENTITY => index == 0,
            ':' => says_element,
            ' ' | '\t' => index == 0 || index == last,
            _ => false,
        };
        if escapes {
            source.push('\\');
        }
        source.push(c);
    }
    source
}
