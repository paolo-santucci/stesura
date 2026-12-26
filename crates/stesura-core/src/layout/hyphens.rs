//! Where a word can be divided at the end of a line.
//!
//! The places are those of the TeX patterns of the language, which `hypher` holds.
//! A language it does not know has none, and its text is justified by the spaces
//! alone.

pub use hypher::Lang as HyphenationLanguage;
use hypher::Lang;

/// Letters of the shortest word that is divided. TeX divides shorter ones too, but
/// they leave little on either line.
const SHORTEST_WORD: usize = 5;

/// The language of `tag`, such as `it-IT`, when its patterns are known.
#[must_use]
pub fn language(tag: &str) -> Option<Lang> {
    let code = tag.split(['-', '_']).next()?;
    let code: [u8; 2] = code.to_ascii_lowercase().as_bytes().try_into().ok()?;
    Lang::from_iso(code)
}

/// The places of `text`, in scalars and in order, before which a hyphen can end a
/// line. A word is a run of letters: an apostrophe or a hyphen ends it.
#[must_use]
pub fn hyphenation(text: &str, language: Lang) -> Vec<usize> {
    let mut places = Vec::new();
    let mut at = 0;
    // Each piece is a word and the one scalar that ends it, if any.
    for piece in text.split_inclusive(|scalar: char| !scalar.is_alphabetic()) {
        let word = piece.trim_end_matches(|scalar: char| !scalar.is_alphabetic());
        if word.chars().count() >= SHORTEST_WORD {
            let mut place = at;
            let mut syllables = hypher::hyphenate(word, language).peekable();
            while let Some(syllable) = syllables.next() {
                place += syllable.chars().count();
                if syllables.peek().is_some() {
                    places.push(place);
                }
            }
        }
        at += piece.chars().count();
    }
    places
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn italian_words_are_divided_and_places_are_scalars() {
        let italian = language("it-IT").expect("Italian");
        // "perché" has six scalars and seven bytes.
        let text = "perché camminavano";
        let parts = hyphenation(text, italian);
        let scalars: Vec<char> = text.chars().collect();
        let mut shown = String::new();
        for (at, scalar) in scalars.iter().enumerate() {
            if parts.contains(&at) {
                shown.push('-');
            }
            shown.push(*scalar);
        }
        assert_eq!(shown, "per-ché cam-mi-na-va-no");
    }

    #[test]
    fn short_words_and_what_is_not_a_letter_stay_whole() {
        let italian = language("it").expect("Italian");
        assert!(hyphenation("casa 12345678 \u{fffc}", italian).is_empty());
        assert!(hyphenation("", italian).is_empty());
    }

    #[test]
    fn a_language_without_patterns_has_no_places() {
        assert!(language("en_GB").is_some());
        assert_eq!(language("zz-ZZ"), None);
        assert_eq!(language("ita"), None);
        assert_eq!(language(""), None);
    }
}
