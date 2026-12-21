//! Strict, reversible bootstrap subset of Markdown for prose.
//! An editor newline becomes a paragraph separator. This is not a general
//! CommonMark parser. Unrecognized existing source must never be overwritten.

use crate::{Error, Result};

mod canonical;
mod escape;
mod inline;
mod parse;
#[cfg(test)]
mod performance;
#[cfg(test)]
mod properties;
mod serialise;

pub(crate) use canonical::canonical_block;
pub use parse::{parse_body, parse_chapter};
pub use serialise::{serialise_body, serialise_chapter};

pub fn encode(text: &str) -> Result<String> {
    let mut result = String::new();
    for (index, line) in text.split('\n').enumerate() {
        if index != 0 {
            result.push_str("\n\n");
        }
        let first = line.find(|ch: char| ch != ' ').unwrap_or(line.len());
        let end = line.trim_end_matches(' ').len();
        for (byte, ch) in line.char_indices() {
            match ch {
                '\r' | '\0' => return Err(Error::UnsupportedText),
                ' ' if byte < first || byte >= end => result.push_str("&#32;"),
                '\t' => result.push_str("&#9;"),
                '\\' | '*' | '_' | '#' | '[' | ']' | '<' | '>' | '&' | '~' | '|' | '-' | '+'
                | '=' | '.' | ')' | '!' | '\u{60}' => {
                    result.push('\\');
                    result.push(ch);
                }
                _ => result.push(ch),
            }
        }
    }
    Ok(result)
}

pub fn decode(source: &str) -> Result<String> {
    let mut result = String::new();
    let mut rest = source;
    while !rest.is_empty() {
        if let Some(after) = rest.strip_prefix("\n\n") {
            result.push('\n');
            rest = after;
        } else if let Some(after) = rest.strip_prefix("&#32;") {
            result.push(' ');
            rest = after;
        } else if let Some(after) = rest.strip_prefix("&#9;") {
            result.push('\t');
            rest = after;
        } else if let Some(after) = rest.strip_prefix('\\') {
            let ch = after.chars().next().ok_or(Error::UnsupportedText)?;
            result.push(ch);
            rest = &after[ch.len_utf8()..];
        } else {
            let ch = rest.chars().next().ok_or(Error::UnsupportedText)?;
            result.push(ch);
            rest = &rest[ch.len_utf8()..];
        }
    }
    if encode(&result)? != source {
        return Err(Error::UnsupportedText);
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Error;

    #[test]
    fn prose_round_trips_unicode_and_paragraphs() {
        for text in [
            "",
            "È l’alba. 🌱\ne\u{301}\n\n最後の行\n",
            "  indentation\tand trailing  ",
            "  \n\n\t",
            "# heading\n*literal* [link](https://example.org)",
            "literal &#32; and &#9; and \\",
        ] {
            assert_eq!(decode(&encode(text).unwrap()).unwrap(), text);
        }
    }

    #[test]
    fn unsupported_source_is_rejected() {
        for source in ["# Heading", "*emphasis*", "a\nb", "foo  ", "a\r\nb"] {
            let result = decode(source);
            assert!(matches!(result, Err(Error::UnsupportedText)), "{source:?}");
        }
        for text in ["a\r\nb", "a\0b"] {
            let result = encode(text);
            assert!(matches!(result, Err(Error::UnsupportedText)), "{text:?}");
        }
    }
}
