//! Attribute lists of bracketed spans: tokenising and classification (MR-04).
//!
//! The text between the braces of `[text]{attributes}` is one of a few exact
//! spellings the model owns (underline, flush, anchor, placeholder, section
//! marker) or a generic list it keeps verbatim. [classify] decides which; a list
//! it cannot take is [AttributeKind::Reserved], and the bracket stays an unknown
//! inline.
//!
//! The grammar of a generic list: tokens separated by exactly one space, at most
//! [MAX_LIST_LEN] bytes. A token is `.class`, `#id` or `key=value`. Names (class,
//! id and key) are non-empty runs of letters, digits, `-`, `_` and `:`. A value
//! is bare (no whitespace, quote, apostrophe, backslash, brace, bracket or `=`)
//! or double-quoted, and a quoted value holds no double quote, backslash,
//! brace, line feed, carriage return, NUL or U+FFFC.

use uuid::Uuid;

/// Longest attribute list, in bytes, between the braces.
pub(crate) const MAX_LIST_LEN: usize = 256;

/// One token of an attribute list. Borrows the list, so nothing is copied.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Token<'a> {
    /// `.name`: the name without the dot.
    Class(&'a str),
    /// `#name`: the name without the hash.
    Id(&'a str),
    /// `key=value`: the value without its quotes when it was quoted.
    Pair { key: &'a str, value: &'a str },
}

/// What an attribute list means to the model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AttributeKind {
    /// `.underline` alone.
    Underline,
    /// `.flush` alone: the paragraph span of a flush paragraph.
    Flush,
    /// `#a-<uuid>` alone, with a lowercase hyphenated UUID.
    Anchor(Uuid),
    /// `#p-<uuid> .placeholder`, in that order, with a lowercase hyphenated UUID.
    /// The reminder is the text of the bracket, which the inline scanner reads. The
    /// identifier alone, the class alone, or either with another token is
    /// [AttributeKind::Reserved].
    Placeholder(Uuid),
    /// `#s-<uuid>` alone, with a lowercase hyphenated UUID. Sections are read by
    /// the block parser; inline text never builds one.
    SectionMarker,
    /// A well-formed list with no reserved token: the model keeps it verbatim.
    Generic,
    /// Not a span: malformed, too long, or it holds a token the model reserves
    /// (an identifier starting `#s-`, `#a-` or `#p-` that is not the exact form
    /// above, the class `.placeholder`, or `.underline` / `.flush` in a longer list).
    Reserved,
}

/// Byte length of the attribute list at the start of `after_brace`, the text after
/// an opening `{`: up to the first `}` that is not inside a double-quoted value
/// (a quote opens only right after `=`). Looks at most [MAX_LIST_LEN] + 1 bytes
/// ahead, so a hostile run of unclosed `[a]{` costs linear time. When a quote
/// is left open, the first `}` ends the list, so that malformed source still
/// forms one bracket. `None` when no `}` is in reach.
pub(crate) fn list_len(after_brace: &str) -> Option<usize> {
    let window = &after_brace.as_bytes()[..after_brace.len().min(MAX_LIST_LEN + 1)];
    let mut quoted = false;
    for (index, byte) in window.iter().enumerate() {
        match byte {
            b'"' if quoted => quoted = false,
            b'"' if index > 0 && window[index - 1] == b'=' => quoted = true,
            b'}' if !quoted => return Some(index),
            _ => {}
        }
    }
    window.iter().position(|byte| *byte == b'}')
}

/// Splits `list` into tokens, or returns `None` when it does not follow the grammar.
pub(crate) fn tokens(list: &str) -> Option<Vec<Token<'_>>> {
    if list.is_empty() || list.len() > MAX_LIST_LEN {
        return None;
    }
    let mut found = Vec::new();
    let mut rest = list;
    // Each pass takes one token; what follows it is the end or exactly one space
    // and another token, so an empty token (two spaces, a trailing space) fails.
    loop {
        let (token, after) = next_token(rest)?;
        found.push(token);
        if after.is_empty() {
            return Some(found);
        }
        rest = after.strip_prefix(' ')?;
    }
}

/// The token at the start of `rest` and the text after it.
fn next_token(rest: &str) -> Option<(Token<'_>, &str)> {
    if let Some(after) = rest.strip_prefix('.') {
        let (name, tail) = split_name(after)?;
        return Some((Token::Class(name), tail));
    }
    if let Some(after) = rest.strip_prefix('#') {
        let (name, tail) = split_name(after)?;
        return Some((Token::Id(name), tail));
    }
    let (key, after) = split_name(rest)?;
    let after = after.strip_prefix('=')?;
    let (value, tail) = split_value(after)?;
    Some((Token::Pair { key, value }, tail))
}

fn is_name_char(ch: char) -> bool {
    ch.is_alphanumeric() || matches!(ch, '-' | '_' | ':')
}

/// A non-empty name at the start of `text` and the rest.
fn split_name(text: &str) -> Option<(&str, &str)> {
    let end = text
        .char_indices()
        .find(|(_, ch)| !is_name_char(*ch))
        .map_or(text.len(), |(index, _)| index);
    (end > 0).then(|| text.split_at(end))
}

/// A bare or double-quoted value at the start of `text` and the rest.
fn split_value(text: &str) -> Option<(&str, &str)> {
    if let Some(quoted) = text.strip_prefix('"') {
        let close = quoted.find('"')?;
        let value = &quoted[..close];
        let forbidden = |ch: char| matches!(ch, '\\' | '{' | '}' | '\n' | '\r' | '\0' | '\u{FFFC}');
        if value.contains(forbidden) {
            return None;
        }
        return Some((value, &quoted[close + 1..]));
    }
    let forbidden = |ch: char| {
        ch.is_whitespace()
            || ch.is_control()
            || matches!(
                ch,
                '"' | '\'' | '\\' | '{' | '}' | '[' | ']' | '=' | '\u{FFFC}'
            )
    };
    let end = text.find(forbidden).unwrap_or(text.len());
    (end > 0).then(|| text.split_at(end))
}

/// The UUID of `spelling`, only when it is spelled as a lowercase hyphenated UUID.
fn canonical_uuid(spelling: &str) -> Option<Uuid> {
    let uuid = Uuid::try_parse(spelling).ok()?;
    (uuid.hyphenated().to_string() == spelling).then_some(uuid)
}

/// Decides what the attribute list `list` (the bytes between the braces) means.
pub(crate) fn classify(list: &str) -> AttributeKind {
    let Some(found) = tokens(list) else {
        return AttributeKind::Reserved;
    };
    if let [Token::Id(id), Token::Class("placeholder")] = found.as_slice() {
        if let Some(uuid) = id.strip_prefix("p-").and_then(canonical_uuid) {
            return AttributeKind::Placeholder(uuid);
        }
    }
    if let [only] = found.as_slice() {
        match only {
            Token::Class("underline") => return AttributeKind::Underline,
            Token::Class("flush") => return AttributeKind::Flush,
            Token::Id(id) => {
                if let Some(uuid) = id.strip_prefix("a-").and_then(canonical_uuid) {
                    return AttributeKind::Anchor(uuid);
                }
                if id.strip_prefix("s-").and_then(canonical_uuid).is_some() {
                    return AttributeKind::SectionMarker;
                }
            }
            Token::Class(_) | Token::Pair { .. } => {}
        }
    }
    let reserved = found.iter().any(|token| match token {
        Token::Class(name) => matches!(*name, "placeholder" | "underline" | "flush"),
        Token::Id(id) => ["s-", "a-", "p-"]
            .iter()
            .any(|prefix| id.starts_with(prefix)),
        Token::Pair { .. } => false,
    });
    if reserved {
        AttributeKind::Reserved
    } else {
        AttributeKind::Generic
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "0a1b2c3d-4e5f-4a6b-8c7d-9e0f1a2b3c4d";

    fn generic(list: &str) -> bool {
        classify(list) == AttributeKind::Generic
    }

    #[test]
    fn a_generic_list_is_accepted_and_tokenised_verbatim() {
        for list in [
            ".nuovo",
            "#ref",
            "k=v",
            "k=\"two words\"",
            ".a #b k=v",
            ".a .b",
            "k=\"\"",
            "data-x=1 .\u{e8}",
        ] {
            assert!(generic(list), "{list:?}");
        }
        assert_eq!(
            tokens(".a #b k=v k2=\"two words\""),
            Some(vec![
                Token::Class("a"),
                Token::Id("b"),
                Token::Pair {
                    key: "k",
                    value: "v"
                },
                Token::Pair {
                    key: "k2",
                    value: "two words"
                },
            ])
        );
    }

    #[test]
    fn reserved_and_malformed_lists_are_not_a_generic_span() {
        let section = format!("#s-{ID}");
        let anchor_and_class = format!("#a-{ID} .x");
        let placeholder_bare = format!("#p-{ID}");
        let placeholder_extra = format!("#p-{ID} .placeholder .x");
        let placeholder_reversed = format!(".placeholder #p-{ID}");
        let placeholder_upper = format!("#p-{} .placeholder", ID.to_uppercase());
        let upper = format!("#a-{}", ID.to_uppercase());
        for list in [
            "",
            section.as_str(),
            anchor_and_class.as_str(),
            placeholder_bare.as_str(),
            placeholder_extra.as_str(),
            placeholder_reversed.as_str(),
            placeholder_upper.as_str(),
            upper.as_str(),
            "#a-nope",
            "#p-",
            ".placeholder",
            ".x .placeholder",
            ".underline .x",
            ".x .underline",
            ".flush .x",
            "#x .flush",
            "k=\"v}\"",
            "k=\"v{\"",
            "k=\"a\\b\"",
            "k=\"a\nb\"",
            "k=\"open",
            "k=\"a\"b",
            ".a  .b",
            " .a",
            ".a ",
            ".a\n.b",
            ".a\t.b",
            ".",
            "#",
            "=v",
            "k=",
            "k=a=b",
            "k=v}",
        ] {
            assert!(!generic(list), "{list:?}");
        }
    }

    #[test]
    fn the_end_of_a_list_skips_braces_inside_quotes() {
        assert_eq!(list_len(".a}x"), Some(2));
        assert_eq!(list_len("k=\"v}\"} tail"), Some(6));
        assert_eq!(list_len("k=\"two words\" .a}"), Some(16));
        // An open quote falls back to the first brace; a quote not after = is plain.
        assert_eq!(list_len("k=\"v}x"), Some(4));
        assert_eq!(list_len("a\"b}"), Some(3));
        assert_eq!(list_len(".a"), None);
        let long = format!("{}}}", "a".repeat(256));
        assert_eq!(list_len(&long), Some(256));
        let too_long = format!("{}}}", "a".repeat(257));
        assert_eq!(list_len(&too_long), None);
    }

    #[test]
    fn the_list_is_bounded_at_256_bytes() {
        let at_limit = format!(".{}", "a".repeat(255));
        let over = format!(".{}", "a".repeat(256));
        assert_eq!(at_limit.len(), 256);
        assert!(generic(&at_limit));
        assert!(!generic(&over));
    }

    #[test]
    fn the_exact_forms_of_the_model_are_classified() {
        assert_eq!(classify(".underline"), AttributeKind::Underline);
        assert_eq!(classify(".flush"), AttributeKind::Flush);
        let id = Uuid::parse_str(ID).unwrap();
        assert_eq!(classify(&format!("#a-{ID}")), AttributeKind::Anchor(id));
        assert_eq!(
            classify(&format!("#p-{ID} .placeholder")),
            AttributeKind::Placeholder(id)
        );
        assert_eq!(classify(&format!("#s-{ID}")), AttributeKind::SectionMarker);
    }
}
