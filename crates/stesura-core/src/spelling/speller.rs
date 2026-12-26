//! The checker of one language.

use std::ops::Range;

use super::language::Language;
use super::personal::PersonalWords;
use super::words::{base_form, is_apostrophe, is_hyphen, lookup_form, words};

/// How many suggestions a word gets at most: what fits a menu.
const MOST_SUGGESTIONS: usize = 5;

/// The longest word that gets suggestions, in scalars. The search grows with
/// the length, and nothing this long is a word with a typing mistake.
const LONGEST_SUGGESTED: usize = 40;

/// What Italian elides before a vowel, without the apostrophe. The dictionary
/// knows an elision only before its own words, so `l’` before a name needs
/// this list. `qual` is not in it: `qual’è` is a mistake.
const ITALIAN_ELISIONS: &[&str] = &[
    "all", "altr", "anch", "bell", "c", "ch", "coll", "com", "d", "dall", "dell", "dov", "gl",
    "gliel", "l", "m", "n", "neanch", "nell", "nessun", "null", "quell", "quest", "s", "sant",
    "sull", "t", "tutt", "un", "v",
];

/// Checks the words of one language, with the words the author added.
///
/// It holds the parsed dictionary, some tens of megabytes: keep one, and drop it
/// when the language changes.
pub struct Speller {
    language: Language,
    dictionary: spellbook::Dictionary,
    personal: PersonalWords,
}

impl Speller {
    /// Parses the dictionary of `language`: about 30 ms in a release build.
    ///
    /// # Panics
    /// When a dictionary of this build cannot be parsed: they are compiled in,
    /// and a test loads each of them.
    #[must_use]
    pub fn new(language: Language, personal_words: impl IntoIterator<Item = String>) -> Self {
        let (affixes, words) = language.files();
        // MAP lists letters that replace each other in suggestions. The library
        // tries every combination of them, which takes minutes for a word with
        // ten vowels, and has no limit of its own. Accents are found without it
        // and `suggestions` puts them first.
        let affixes: String = affixes
            .split_inclusive('\n')
            .filter(|line| !line.starts_with("MAP"))
            .collect();
        let dictionary = spellbook::Dictionary::new(&affixes, words)
            .expect("the dictionaries of this build are valid");
        Self {
            language,
            dictionary,
            personal: PersonalWords::new(personal_words),
        }
    }

    /// The language of the dictionary.
    #[must_use]
    pub fn language(&self) -> Language {
        self.language
    }

    /// Replaces the words the author added.
    pub fn set_personal_words(&mut self, words: impl IntoIterator<Item = String>) {
        self.personal = PersonalWords::new(words);
    }

    /// `word` as it is kept among the personal words, whatever its apostrophe
    /// and the encoding of its accents.
    #[must_use]
    pub fn personal_form(word: &str) -> String {
        lookup_form(&word.chars().collect::<Vec<_>>())
    }

    /// The misspelled words of `text`, in order.
    ///
    /// Only the wrong part of a word is given: `etàx` of `l’etàx`, the name of
    /// `Zefirolda’s`, one half of a hyphenated word. Words with a digit are not
    /// checked.
    #[must_use]
    pub fn misspellings(&self, text: &str) -> Vec<Range<usize>> {
        let text: Vec<char> = text.chars().collect();
        words(&text)
            .into_iter()
            .flat_map(|word| self.unknown_parts(&text, word))
            .collect()
    }

    /// The personal word that makes the word of `text` at `offset` right, as
    /// it was added; `None` when there is none. Both ends belong to a word.
    #[must_use]
    pub fn personal_word_at(&self, text: &str, offset: usize) -> Option<&str> {
        let text: Vec<char> = text.chars().collect();
        let word = words(&text)
            .into_iter()
            .find(|word| word.start <= offset && offset <= word.end)?;
        let mut parts = vec![word.clone()];
        for part in hyphen_parts(&text, word) {
            parts.extend(self.after_elision(&text, &part));
            parts.extend(self.before_possessive(&text, &part));
            parts.push(part);
        }
        parts
            .into_iter()
            .filter(|part| part.start <= offset && offset <= part.end)
            .find_map(|part| self.personal.matching(&lookup_form(&text[part])))
    }

    /// Spellings the author may have meant by `word`, the likeliest first: at
    /// most five, in the capitals of `word`. Words that differ from it only by
    /// an accent come first. An apostrophe is typographic, unless `word` has
    /// the one of the keyboard.
    ///
    /// It takes some tens of milliseconds, so ask for one word at a time.
    #[must_use]
    pub fn suggestions(&self, word: &str) -> Vec<String> {
        if word.chars().count() > LONGEST_SUGGESTED {
            return Vec::new();
        }
        let form = Self::personal_form(word);
        let mut found = Vec::new();
        self.dictionary.suggest(&form, &mut found);
        // Two words written as one are offered with a space and with a hyphen;
        // the space is enough.
        let spaced: Vec<String> = found.iter().filter(|s| s.contains(' ')).cloned().collect();
        found.retain(|s| !spaced.contains(&s.replace('-', " ")) || s.contains(' '));
        let base = base_form(&form);
        found.sort_by_key(|suggestion| base_form(suggestion) != base);
        found.truncate(MOST_SUGGESTIONS);
        // The dictionaries differ in which of the two they write.
        let apostrophe = if word.contains('\'') { "'" } else { "\u{2019}" };
        for suggestion in &mut found {
            *suggestion = suggestion.replace(is_apostrophe, apostrophe);
        }
        found
    }

    /// The parts of `word` that no dictionary has; empty when it is right.
    fn unknown_parts(&self, text: &[char], word: Range<usize>) -> Vec<Range<usize>> {
        if text[word.clone()].iter().any(|c| c.is_numeric()) || self.is_known(text, &word) {
            return Vec::new();
        }
        hyphen_parts(text, word)
            .into_iter()
            .filter_map(|part| self.unknown_core(text, part))
            .collect()
    }

    /// `part` without the elisions before it and the possessive after it; `None`
    /// when what is left, or any step before it, is a known word.
    fn unknown_core(&self, text: &[char], part: Range<usize>) -> Option<Range<usize>> {
        let mut core = part;
        // Takes one elision or possessive off at a time, as in `l’altr’anno`,
        // until a known word shows or nothing is left to take off.
        while !self.is_known(text, &core) {
            let inner = self
                .after_elision(text, &core)
                .or_else(|| self.before_possessive(text, &core));
            match inner {
                Some(inner) => core = inner,
                None => return Some(core),
            }
        }
        None
    }

    /// Whether a dictionary has `part`, alone or with an apostrophe that
    /// touches it (`po’`, `’ndrangheta`).
    fn is_known(&self, text: &[char], part: &Range<usize>) -> bool {
        let knows = |range: Range<usize>| {
            let form = lookup_form(&text[range]);
            self.dictionary.check(&form) || self.personal.accepts(&form)
        };
        let opened = part.start > 0 && is_apostrophe(text[part.start - 1]);
        let closed = text.get(part.end).copied().is_some_and(is_apostrophe);
        knows(part.clone())
            || (closed && knows(part.start..part.end + 1))
            || (opened && knows(part.start - 1..part.end))
    }

    /// What follows an Italian elision at the start of `part`. Nothing is elided
    /// before a word of the dictionary that begins with a consonant, so `l’casa`
    /// has none; before a name of the author's it is their choice.
    fn after_elision(&self, text: &[char], part: &Range<usize>) -> Option<Range<usize>> {
        if self.language != Language::Italian {
            return None;
        }
        let apostrophe = part.clone().find(|at| is_apostrophe(text[*at]))?;
        let elided = lookup_form(&text[part.start..apostrophe]).to_lowercase();
        let rest = apostrophe + 1..part.end;
        let first = base_form(&lookup_form(&text[rest.start..=rest.start]));
        let elides = ITALIAN_ELISIONS.contains(&elided.as_str())
            && (matches!(first.as_str(), "a" | "e" | "i" | "o" | "u" | "h")
                || !self.dictionary.check(&lookup_form(&text[rest.clone()])));
        elides.then_some(rest)
    }

    /// What an English possessive `’s` at the end of `part` belongs to.
    fn before_possessive(&self, text: &[char], part: &Range<usize>) -> Option<Range<usize>> {
        let end = part.end.checked_sub(2).filter(|end| *end > part.start)?;
        let possessive = self.language.is_english()
            && is_apostrophe(text[end])
            && matches!(text[end + 1], 's' | 'S');
        possessive.then_some(part.start..end)
    }
}

/// `word` cut at its hyphens.
fn hyphen_parts(text: &[char], word: Range<usize>) -> Vec<Range<usize>> {
    let mut parts = Vec::new();
    let mut start = word.start;
    for at in word.clone().filter(|at| is_hyphen(text[*at])) {
        parts.push(start..at);
        start = at + 1;
    }
    parts.push(start..word.end);
    parts
}

#[cfg(test)]
mod tests {
    use super::{Language, Speller};
    use std::sync::LazyLock;

    static ITALIAN: LazyLock<Speller> = LazyLock::new(|| {
        let words = ["Zefirolda", "grammofonare", "vocia"].map(str::to_owned);
        Speller::new(Language::Italian, words)
    });
    static BRITISH: LazyLock<Speller> = LazyLock::new(|| {
        let words = ["Zefirolda".to_owned()];
        Speller::new(Language::EnglishUnitedKingdom, words)
    });

    /// The words flagged in `text`.
    fn flagged(speller: &Speller, text: &str) -> Vec<String> {
        let scalars: Vec<char> = text.chars().collect();
        let found = speller.misspellings(text).into_iter();
        found.map(|range| scalars[range].iter().collect()).collect()
    }

    #[test]
    fn every_dictionary_loads_and_tells_right_from_wrong() {
        let samples = [
            (Language::Italian, "cancello", "cancelo"),
            (Language::EnglishUnitedStates, "color", "colour"),
            (Language::EnglishUnitedKingdom, "colour", "color"),
            (Language::EnglishCanada, "colour", "color"),
            (Language::EnglishAustralia, "colour", "color"),
        ];
        assert_eq!(samples.map(|(language, ..)| language), Language::ALL);
        for (language, right, wrong) in samples {
            let speller = Speller::new(language, []);
            assert_eq!(speller.language(), language);
            assert_eq!(flagged(&speller, &format!("{right} {wrong}")), [wrong]);
        }
    }

    #[test]
    fn right_italian_is_not_flagged() {
        for text in [
            "«Perché l’età?», disse. C’era un po’ d’aria all'improvviso.",
            "Va’ da’ lui, fa' presto, di’ 'grazie': è così. PERCHÉ NO?",
            "L’altr’anno gliel’ho detto; vent’anni, quell’uomo, dell’Italia.",
            "un italo-americano, l’italo-americano",
            "perche\u{301} la citta\u{300} e\u{300} can\u{AD}cello",
            "il 3D, 1990, 5º",
            "",
        ] {
            assert_eq!(flagged(&ITALIAN, text), [""; 0], "{text}");
        }
    }

    #[test]
    fn only_the_wrong_part_of_a_word_is_flagged() {
        assert_eq!(
            flagged(&ITALIAN, "🌱 «l’etàx» e il cancelo"),
            ["etàx", "cancelo"]
        );
        assert_eq!(flagged(&ITALIAN, "italo-amerixano"), ["amerixano"]);
        assert_eq!(flagged(&ITALIAN, "l’altr’annx l’altr’Zefirolda"), ["annx"]);
        assert_eq!(flagged(&ITALIAN, "qual’è"), ["qual’è"]);
        assert_eq!(flagged(&ITALIAN, "l’casa"), ["l’casa"]);
        assert_eq!(flagged(&ITALIAN, "perche citta"), ["perche", "citta"]);
        assert_eq!(flagged(&BRITISH, "Marxo’s don’t"), ["Marxo"]);
        let ranges = ITALIAN.misspellings("🌱 l’etàx xqzwk");
        assert_eq!(ranges, [4..8, 9..14]);
    }

    #[test]
    fn personal_words_are_right_with_what_the_language_puts_around_them() {
        let text = "Zefirolda, ZEFIROLDA, l’Zefirolda; Grammofonare! 'vocia'";
        assert_eq!(flagged(&ITALIAN, text), [""; 0]);
        assert_eq!(flagged(&ITALIAN, "zefirolda"), ["zefirolda"]);
        assert_eq!(flagged(&BRITISH, "Zefirolda’s Zefirolda's"), [""; 0]);

        let mut speller = Speller::new(Language::Italian, []);
        assert_eq!(flagged(&speller, "Zefirolda"), ["Zefirolda"]);
        speller.set_personal_words(["Zefirolda".to_owned()]);
        assert_eq!(flagged(&speller, "Zefirolda"), [""; 0]);
    }

    #[test]
    fn the_personal_word_at_a_place_is_found_as_it_was_added() {
        let text = "e l’Zefirolda, Grammofonare";
        assert_eq!(ITALIAN.personal_word_at(text, 1), None);
        for offset in [4, 8, 13] {
            assert_eq!(ITALIAN.personal_word_at(text, offset), Some("Zefirolda"));
        }
        assert_eq!(ITALIAN.personal_word_at(text, 20), Some("grammofonare"));
        assert_eq!(ITALIAN.personal_word_at(text, 99), None);
        assert_eq!(
            BRITISH.personal_word_at("Zefirolda’s", 3),
            Some("Zefirolda")
        );
    }

    #[test]
    fn the_personal_form_is_the_one_that_is_looked_up() {
        assert_eq!(Speller::personal_form("D’Ange\u{300}"), "D'Angè");
        let form = Speller::personal_form("Mare\u{300}l");
        let speller = Speller::new(Language::Italian, [form]);
        assert_eq!(flagged(&speller, "Mare\u{300}l Marèl"), [""; 0]);
    }

    #[test]
    fn suggestions_put_the_missing_accent_first_and_fit_a_menu() {
        assert_eq!(ITALIAN.suggestions("perche")[0], "perché");
        assert_eq!(ITALIAN.suggestions("Citta")[0], "Città");
        assert_eq!(ITALIAN.suggestions("cancelo")[0], "cancello");
        assert_eq!(ITALIAN.suggestions("eta\u{300}x")[0], "età");
        for word in ["perche", "citta", "bellisimo"] {
            let found = ITALIAN.suggestions(word);
            assert!(found.len() <= 5, "{found:?}");
            assert!(!found.iter().any(|s| s.contains('-')), "{found:?}");
        }
        assert_eq!(ITALIAN.suggestions("xqzwk"), [""; 0]);
    }

    #[test]
    fn suggestions_take_the_apostrophe_of_the_page() {
        assert!(BRITISH.suggestions("dont").contains(&"don’t".to_owned()));
        assert!(BRITISH.suggestions("do'nt").contains(&"don't".to_owned()));
        assert!(BRITISH.suggestions("do’nt").contains(&"don’t".to_owned()));
    }

    /// With the MAP table of the dictionary this does not end.
    #[test]
    fn suggestions_for_a_long_word_end() {
        let found = ITALIAN.suggestions("precipitevolissimevolmentee");
        assert_eq!(found[0], "precipitevolissimevolmente");
        assert_eq!(ITALIAN.suggestions(&"a".repeat(41)), [""; 0]);
    }
}
