//! Looking a word up in Wiktionary (requirement LNG-07, decision Q-08).
//!
//! Stesura only makes the address: the browser of the author opens it. The page is asked
//! for by a search, which goes straight to the word where there is one, also when it is
//! written with a capital at the start of a sentence, and says so where there is none.

use crate::spelling::word_at;
use std::fmt::Write;

/// The editions of Wiktionary a book can be written in the language of, by their names
/// in the address. Another language has the English one, which explains the words of all.
const EDITIONS: &[&str] = &[
    "af", "ar", "az", "be", "bg", "bn", "br", "bs", "ca", "cs", "cy", "da", "de", "el", "en", "eo",
    "es", "et", "eu", "fa", "fi", "fo", "fr", "fy", "ga", "gl", "gu", "he", "hi", "hr", "hu", "hy",
    "ia", "id", "io", "is", "it", "ja", "ka", "kk", "km", "kn", "ko", "ku", "ky", "la", "lb", "li",
    "lo", "lt", "lv", "mg", "mk", "ml", "mn", "mr", "ms", "mt", "my", "ne", "nl", "nn", "no", "oc",
    "pa", "pl", "ps", "pt", "ro", "ru", "si", "sk", "sl", "so", "sq", "sr", "sv", "sw", "ta", "te",
    "tg", "th", "tk", "tl", "tr", "tt", "ug", "uk", "ur", "uz", "vi", "wa", "yi", "zh", "zu",
];
const FALLBACK_EDITION: &str = "en";

/// Words that keep what stands before their apostrophe.
const WHOLE_WITH_APOSTROPHE: &[&str] = &["aujourd'hui", "quelqu'un", "presqu'île", "prud'homme"];

/// The word at `offset` of `paragraph`, in characters, as a dictionary has it. A place
/// at the end of a word belongs to it.
///
/// Italian, French and Catalan write a short word and the next one together: of
/// `l’età` this is `età`.
#[must_use]
pub fn word_to_look_up(paragraph: &str, offset: usize, language: &str) -> Option<String> {
    let range = word_at(paragraph, offset)?;
    let word: String = paragraph
        .chars()
        .skip(range.start)
        .take(range.len())
        // An invisible place to break the word is not part of it.
        .filter(|c| *c != '\u{AD}')
        .collect();
    let is_whole = WHOLE_WITH_APOSTROPHE.contains(&word.to_lowercase().replace('’', "'").as_str());
    if is_whole || !matches!(primary(language).as_str(), "it" | "fr" | "ca") {
        return Some(word);
    }
    let own = word.rsplit(['\'', '’']).next();
    own.map(str::to_owned)
}

/// The address that looks `word` up, in the edition of `language`, the tag of a book.
#[must_use]
pub fn wiktionary_address(word: &str, language: &str) -> String {
    let language = primary(language);
    let edition = match language.as_str() {
        "nb" => "no",
        own if EDITIONS.contains(&own) => own,
        _ => FALLBACK_EDITION,
    };
    let mut address = format!("https://{edition}.wiktionary.org/wiki/Special:Search?search=");
    for byte in word.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            address.push(char::from(byte));
        } else {
            // Writing to a string cannot fail.
            let _ = write!(address, "%{byte:02X}");
        }
    }
    address
}

/// The language of a tag without its country, in lower case.
fn primary(tag: &str) -> String {
    let language = tag.split(['-', '_']).next().unwrap_or_default();
    language.to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_word_of_a_place_is_the_one_a_dictionary_has() {
        let look = |text, at, language| word_to_look_up(text, at, language);
        let text = "Oltre il fran\u{AD}giflutti.";
        assert_eq!(look(text, 12, "it-IT").as_deref(), Some("frangiflutti"));
        assert_eq!(look("Oltre il", 5, "it-IT").as_deref(), Some("Oltre"));
        assert_eq!(look("«L’età»", 1, "it-IT").as_deref(), Some("età"));
        assert_eq!(look("dell'acqua", 0, "it-IT").as_deref(), Some("acqua"));
        assert_eq!(look("Aujourd’hui", 2, "fr").as_deref(), Some("Aujourd’hui"));
        assert_eq!(look("don't", 1, "en-GB").as_deref(), Some("don't"));
        assert_eq!(look("a — b", 2, "en"), None);
        assert_eq!(look("", 0, "en"), None);
    }

    #[test]
    fn the_address_is_that_of_the_edition_of_the_book() {
        let search = "wiktionary.org/wiki/Special:Search?search=";
        for (word, language, address) in [
            (
                "breakwater",
                "en-GB",
                format!("https://en.{search}breakwater"),
            ),
            ("età", "it-IT", format!("https://it.{search}et%C3%A0")),
            (
                "porto franco",
                "it",
                format!("https://it.{search}porto%20franco"),
            ),
            ("a&b=c#d", "de", format!("https://de.{search}a%26b%3Dc%23d")),
            ("ord", "nb-NO", format!("https://no.{search}ord")),
            // No edition of its own.
            ("xyz", "x-new", format!("https://en.{search}xyz")),
        ] {
            assert_eq!(wiktionary_address(word, language), address);
        }
    }
}
