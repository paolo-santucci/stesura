//! Words that a paperback never divides at the end of a line: those with a capital
//! letter, which are names or stand at the start of a sentence (EXP-06).
//!
//! They are marked in the source. A rule of Typst that looks for them fails on a
//! paragraph with some hundreds of them.

use super::literal;

/// `text` as Typst markup in which each of those words is whole.
pub(super) fn whole(text: &str) -> String {
    let mut markup = String::new();
    // What stands between two such words is one literal.
    let mut plain = String::new();
    // Each part is a word, or one character that belongs to none.
    for part in parts(text) {
        if !starts_a_name(part) {
            plain.push_str(part);
            continue;
        }
        push_literal(&mut markup, &plain);
        plain.clear();
        markup.push_str(&format!("#name({})", literal(part)));
    }
    push_literal(&mut markup, &plain);
    markup
}

/// Whether the word that `markup` prints has a capital letter first, whatever quote
/// stands before it. Its text is in literals.
pub(super) fn is_name(markup: &str) -> bool {
    let text = markup.split('"').nth(1).unwrap_or_default();
    let mut letters = text.chars().filter(|character| character.is_alphabetic());
    letters.next().is_some_and(char::is_uppercase)
}

fn starts_a_name(part: &str) -> bool {
    let mut characters = part.chars();
    characters.next().is_some_and(char::is_uppercase) && characters.next().is_some()
}

fn parts(text: &str) -> impl Iterator<Item = &str> {
    let mut rest = text;
    std::iter::from_fn(move || {
        let first = rest.chars().next()?;
        let word = rest.find(|character| !is_in_word(character));
        let end = word.unwrap_or(rest.len()).max(first.len_utf8());
        let (part, after) = rest.split_at(end);
        rest = after;
        Some(part)
    })
}

/// A letter, or an accent that is a character of its own.
fn is_in_word(character: char) -> bool {
    character.is_alphabetic() || ('\u{300}'..='\u{36F}').contains(&character)
}

fn push_literal(markup: &mut String, text: &str) {
    if !text.is_empty() {
        markup.push('#');
        markup.push_str(&literal(text));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_word_with_a_capital_letter_is_apart() {
        assert_eq!(
            whole("«Vide l'Etna, e \"O\" E\u{300}va».\n"),
            "#\"«\"#name(\"Vide\")#\" l'\"#name(\"Etna\")#\", e \\\"O\\\" \"\
             #name(\"E\u{300}va\")#\"».\\u{a}\""
        );
        assert_eq!(whole("il mare"), "#\"il mare\"");
        assert_eq!(whole(""), "");
    }

    #[test]
    fn a_quote_before_the_name_does_not_hide_it() {
        assert!(is_name("#emph[#\"«Tomaso,\"]"));
        assert!(!is_name("#\"mare\"") && !is_name(""));
    }
}
