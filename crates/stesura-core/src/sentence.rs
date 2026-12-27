//! The sentence of a place in a paragraph (requirement EDT-08).
//!
//! Finding where a sentence ends is a guess in every language. This one goes on when
//! it is not sure: a sentence that is too long shows the author more of their text,
//! and one that is too short would dim the words they are writing.

use crate::typing::is_abbreviation;
use std::ops::Range;

/// The sentence at `offset` of `paragraph`, in characters, with the white space after
/// it. `language` is the tag of the book's language.
///
/// The place between two sentences belongs to the second, and the end of the paragraph
/// to the last one. An `offset` past the end counts as the end.
#[must_use]
pub fn sentence_at(paragraph: &str, offset: usize, language: &str) -> Range<usize> {
    let text: Vec<char> = paragraph.chars().collect();
    let mut start = 0;
    let mut at = 0;
    // From one mark that can end a sentence to the next, until a sentence holds
    // `offset` or the last one is left.
    while at < text.len() {
        let Some(end) = end_of_sentence(&text, at, language) else {
            at += 1;
            continue;
        };
        if offset < end {
            return start..end;
        }
        start = end;
        at = end;
    }
    start..text.len()
}

/// Where the next sentence starts, when the mark at `at` ends one that another follows.
fn end_of_sentence(text: &[char], at: usize, language: &str) -> Option<usize> {
    if !is_mark(text[at]) {
        return None;
    }
    let count = |from: usize, is: fn(char) -> bool| {
        let rest = text[from..].iter();
        from + rest.take_while(|c| is(**c)).count()
    };
    let marks = count(at, is_mark);
    let mut closed = count(marks, is_closing);
    // French sets a space before the mark that closes speech.
    let spaced = count(closed, char::is_whitespace);
    if spaced > closed && text.get(spaced) == Some(&'»') {
        closed = count(spaced, is_closing);
    }
    let next = count(closed, char::is_whitespace);
    if next == closed || next == text.len() {
        return None;
    }
    // Speech and an ellipsis can be followed by the rest of the sentence.
    let first = text[next..].iter().find(|c| c.is_alphanumeric())?;
    let is_full_stop = marks == at + 1 && text[at] == '.';
    if first.is_lowercase() || is_full_stop && stops_a_word(&text[..at], language) {
        return None;
    }
    Some(next)
}

fn is_mark(c: char) -> bool {
    matches!(c, '.' | '!' | '?' | '…')
}

/// What can stand between the mark and the space after it.
fn is_closing(c: char) -> bool {
    matches!(
        c,
        '"' | '\'' | '”' | '“' | '’' | '‘' | '»' | '«' | '›' | '‹' | ')' | ']'
    )
}

/// Whether the full stop after `before` belongs to its last word: an initial or an
/// abbreviation.
fn stops_a_word(before: &[char], language: &str) -> bool {
    let word = before.rsplit(|c| c.is_whitespace()).next();
    let word: String = word.unwrap_or_default().iter().collect();
    let word = word.trim_start_matches(|c: char| !c.is_alphanumeric());
    // The last letter of `J.` and of `z.B.`; a small one is a word, such as `è`.
    let mut last = word.rsplit('.').next().unwrap_or_default().chars();
    let is_initial = last.next().is_some_and(char::is_uppercase) && last.next().is_none();
    is_initial || is_abbreviation(&word.to_lowercase(), language)
}

#[cfg(test)]
mod tests {
    use super::sentence_at;

    /// The sentences of `text`, one after the other.
    fn split(text: &str, language: &str) -> Vec<String> {
        let characters: Vec<char> = text.chars().collect();
        let mut found = Vec::new();
        let mut at = 0;
        while at < characters.len() {
            let range = sentence_at(text, at, language);
            assert_eq!(
                range.start, at,
                "the sentences of {text:?} follow each other"
            );
            found.push(characters[range.clone()].iter().collect::<String>());
            at = range.end;
        }
        found
    }

    #[test]
    fn a_mark_before_a_capital_ends_a_sentence() {
        assert_eq!(
            split("Era sera. Chi c’è? Nessuno! Poi… Il buio.", "it-IT"),
            ["Era sera. ", "Chi c’è? ", "Nessuno! ", "Poi… ", "Il buio."]
        );
        assert_eq!(split("Да. Нет.", "ru-RU"), ["Да. ", "Нет."]);
        assert_eq!(
            split("Nel 1945. Non so chi è. Poi", "it-IT"),
            ["Nel 1945. ", "Non so chi è. ", "Poi"]
        );
    }

    #[test]
    fn speech_ends_with_its_own_mark() {
        assert_eq!(
            split(
                "«Vieni.» Disse così. «Chi?» chiese lei. “No.” Rise.",
                "it-IT"
            ),
            [
                "«Vieni.» ",
                "Disse così. ",
                "«Chi?» chiese lei. ",
                "“No.” ",
                "Rise."
            ]
        );
        assert_eq!(
            split("«\u{a0}Quoi\u{202f}!\u{a0}» Il rit.", "fr-FR"),
            ["«\u{a0}Quoi\u{202f}!\u{a0}» ", "Il rit."]
        );
        assert_eq!(split("Basta. — Mai. «Oh.»", "it-IT").len(), 3);
    }

    #[test]
    fn a_sentence_goes_on_after_an_abbreviation_or_a_small_letter() {
        for (language, text) in [
            ("it-IT", "Il sig. Rossi e il dott. Bianchi."),
            ("it-IT", "La sig.ra Rossi parla."),
            ("en-US", "Mr. Smith met J. R. Doe."),
            ("de-DE", "Wie z.B. Hunde."),
            ("it-IT", "Beh... forse."),
            ("en-US", "Version 1.2 of it"),
            ("it-IT", "..."),
        ] {
            assert_eq!(split(text, language), [text], "{language}");
        }
    }

    #[test]
    fn every_place_has_a_sentence() {
        let text = "Uno. Due. ";
        assert_eq!(sentence_at(text, 0, "it-IT"), 0..5);
        assert_eq!(sentence_at(text, 4, "it-IT"), 0..5);
        assert_eq!(
            sentence_at(text, 5, "it-IT"),
            5..10,
            "the start of the second"
        );
        assert_eq!(
            sentence_at(text, 10, "it-IT"),
            5..10,
            "after the last space"
        );
        assert_eq!(sentence_at(text, 99, "it-IT"), 5..10);
        assert_eq!(sentence_at("", 0, "it-IT"), 0..0);
        assert_eq!(sentence_at("🌱 Sì. Ecco", 6, "it-IT"), 6..10);
    }
}
