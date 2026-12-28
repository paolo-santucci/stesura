//! Where the words of a text are, and the form a word is looked up in.

use std::ops::Range;

use unicode_normalization::char::is_combining_mark;
use unicode_normalization::UnicodeNormalization;

const SOFT_HYPHEN: char = '\u{AD}';

pub(super) fn is_apostrophe(c: char) -> bool {
    matches!(c, '\'' | '\u{2019}')
}

/// The hyphen of the keyboard, the Unicode one and the non-breaking one. A dash
/// is not a hyphen: it separates words.
pub(super) fn is_hyphen(c: char) -> bool {
    matches!(c, '-' | '\u{2010}' | '\u{2011}')
}

/// The words of `text`, in order. A word begins with a letter or a digit and
/// goes on over letters, digits, combining accents and soft hyphens; one
/// apostrophe or hyphen between two letters belongs to it (`l’età`,
/// `italo-americano`). An apostrophe at either end does not, because it may be
/// a quotation mark.
pub(super) fn words(text: &[char]) -> Vec<Range<usize>> {
    let continues = |c: char| c.is_alphanumeric() || is_combining_mark(c) || c == SOFT_HYPHEN;
    let mut found = Vec::new();
    let mut at = 0;
    // Each turn skips to the next start of a word, then runs to its end.
    while at < text.len() {
        if !text[at].is_alphanumeric() {
            at += 1;
            continue;
        }
        let start = at;
        while at < text.len() {
            let joins = (is_apostrophe(text[at]) || is_hyphen(text[at]))
                && text.get(at + 1).is_some_and(|next| next.is_alphanumeric());
            if !continues(text[at]) && !joins {
                break;
            }
            at += 1;
        }
        found.push(start..at);
    }
    found
}

/// The word of `text` at `offset`, in characters. A place at the end of a word belongs
/// to it.
#[cfg(feature = "read-aloud")]
pub(crate) fn word_at(text: &str, offset: usize) -> Option<Range<usize>> {
    let text: Vec<char> = text.chars().collect();
    let mut words = words(&text).into_iter();
    words.find(|word| word.start <= offset && offset <= word.end)
}

/// `word` as the dictionaries spell it: composed accents, the apostrophe and
/// the hyphen of the keyboard, no soft hyphens. The text itself is not changed.
pub(super) fn lookup_form(word: &[char]) -> String {
    word.iter()
        .filter(|c| **c != SOFT_HYPHEN)
        .map(|c| match *c {
            c if is_apostrophe(c) => '\'',
            c if is_hyphen(c) => '-',
            c => c,
        })
        .nfc()
        .collect()
}

/// `word` without accents and capitals, to compare words that differ by them.
pub(super) fn base_form(word: &str) -> String {
    word.nfd()
        .filter(|c| !is_combining_mark(*c))
        .flat_map(char::to_lowercase)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{base_form, lookup_form, words};

    fn found(text: &str) -> Vec<String> {
        let text: Vec<char> = text.chars().collect();
        words(&text)
            .into_iter()
            .map(|range| text[range].iter().collect())
            .collect()
    }

    #[test]
    fn words_keep_inner_apostrophes_and_hyphens_and_leave_the_rest() {
        assert_eq!(
            found("«L’età», disse l'italo-americano — un po' 'così' -- 🌱."),
            ["L’età", "disse", "l'italo-americano", "un", "po", "così"]
        );
        assert_eq!(found("e\u{300} citta\u{300}"), ["e\u{300}", "citta\u{300}"]);
        assert_eq!(found("a\u{FFFC}b 3D"), ["a", "b", "3D"]);
        for text in ["", " \n\t", "’ - … \u{FFFC}", "\u{300}"] {
            assert!(found(text).is_empty(), "{text:?}");
        }
    }

    #[test]
    fn the_lookup_form_composes_accents_and_drops_soft_hyphens() {
        let form = |word: &str| lookup_form(&word.chars().collect::<Vec<_>>());
        assert_eq!(form("l’eta\u{300}"), "l'età");
        assert_eq!(form("can\u{AD}cello"), "cancello");
        assert_eq!(form("ben\u{2011}noto"), "ben-noto");
    }

    #[test]
    fn the_base_form_has_no_accents_and_no_capitals() {
        assert_eq!(base_form("Perché"), "perche");
        assert_eq!(base_form("CITTÀ"), "citta");
    }
}
