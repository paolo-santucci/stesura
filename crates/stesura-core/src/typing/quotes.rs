//! Quotation marks and apostrophes in the language of the book, or as the book
//! writes them already.

use super::{parts, Correction, NO_BREAK_SPACE};

/// An opening mark and its closing one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Pair {
    open: char,
    close: char,
}

const fn pair(open: char, close: char) -> Pair {
    Pair { open, close }
}

const GUILLEMETS: Pair = pair('«', '»');
const REVERSED: Pair = pair('»', '«');
const ENGLISH: Pair = pair('“', '”');
const GERMAN: Pair = pair('„', '“');
const POLISH: Pair = pair('„', '”');
const NORDIC: Pair = pair('”', '”');
const STRAIGHT: Pair = pair('"', '"');
/// The marks a book can use for speech, the ones [`Habit`] looks for.
const OUTER: [Pair; 7] = [
    GUILLEMETS, REVERSED, ENGLISH, GERMAN, POLISH, NORDIC, STRAIGHT,
];

/// How often a book does something before it counts as its habit: what one Undo gave
/// back does not turn the help off.
const HABIT: usize = 3;

/// The marks of a book: those around speech, and those around a quotation in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Marks {
    outer: Pair,
    inner: Pair,
    /// The author types the inner ones with the apostrophe key, as they are single
    /// ones; otherwise with the double key, inside the outer ones.
    single: bool,
}

/// What the text of a book does already, so that new text does the same.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Habit {
    /// The marks most of its speech has; `None` before there is enough of it.
    outer: Option<Pair>,
    straight_apostrophe: bool,
}

/// Whether `c` stands before a word and belongs to it.
pub(super) fn opens(c: char) -> bool {
    matches!(
        c,
        '«' | '‹' | '“' | '‘' | '„' | '‚' | '(' | '[' | '{' | '¿' | '¡' | '"' | '\''
    )
}

impl Habit {
    /// Reads the habit from the text of the book.
    pub(crate) fn of(text: &str) -> Self {
        let mut counts = [0; OUTER.len()];
        let (mut straight, mut curly) = (0, 0);
        // The mark that opened a quotation in this paragraph and is not closed yet.
        let mut open = None;
        let mut before = None;
        let mut chars = text.chars().peekable();
        // Walks the text once and counts each pair that closes, and each apostrophe
        // inside a word.
        while let Some(c) = chars.next() {
            let next = chars.peek().copied();
            let in_word = before.is_some_and(char::is_alphabetic);
            match c {
                '\n' => open = None,
                '\'' if in_word => straight += 1,
                '’' if in_word => curly += 1,
                _ => {}
            }
            let is_mark = OUTER.iter().any(|pair| pair.open == c || pair.close == c);
            if is_mark {
                let starts = before.is_none_or(|b: char| b != NO_BREAK_SPACE && !closes_word(b))
                    && next.is_some_and(|n| !n.is_whitespace() || n == NO_BREAK_SPACE);
                let closed = open.and_then(|open| {
                    OUTER
                        .iter()
                        .position(|pair| *pair == Pair { open, close: c })
                });
                if let Some(index) = closed.filter(|_| !starts) {
                    counts[index] += 1;
                    open = None;
                } else if starts && open.is_none() {
                    open = Some(c);
                }
            }
            before = Some(c);
        }
        let most = (0..OUTER.len()).max_by_key(|index| counts[*index]);
        Self {
            outer: most
                .filter(|index| counts[*index] >= HABIT)
                .map(|index| OUTER[index]),
            straight_apostrophe: straight >= HABIT && straight > curly,
        }
    }
}

/// Whether `c` can end a word or a sentence, so that a mark after it closes.
fn closes_word(c: char) -> bool {
    !(c.is_whitespace() || opens(c) || matches!(c, '—' | '–' | '-'))
}

/// Whether `text` ends after a word, so that a mark there closes. The same mark opens
/// in one language and closes in another: what stands before it tells which it did.
fn is_after_word(text: &str) -> bool {
    let quotation =
        |c: char| matches!(c, '«' | '»' | '‹' | '›' | '“' | '”' | '„' | '‘' | '’' | '‚');
    let words = text.trim_end_matches(quotation);
    // French sets the closing guillemet apart: the space before it is its own.
    let words = if words.len() < text.len() {
        words.trim_end_matches(NO_BREAK_SPACE)
    } else {
        words
    };
    words.chars().next_back().is_some_and(closes_word)
}

/// The marks of a language; `None` for one this table does not know.
fn of_language(language: &str) -> Option<Marks> {
    let (primary, region) = parts(language);
    let by_double = |outer, inner| Marks {
        outer,
        inner,
        single: false,
    };
    let by_single = |outer, inner| Marks {
        outer,
        inner,
        single: true,
    };
    Some(match (primary.as_str(), region.as_str()) {
        ("de" | "it", "CH" | "LI") => by_double(GUILLEMETS, pair('‹', '›')),
        ("pt", region) if region != "PT" => by_single(ENGLISH, pair('‘', '’')),
        ("en" | "nl" | "ko" | "vi" | "tr", _) => by_single(ENGLISH, pair('‘', '’')),
        ("it" | "fr" | "es" | "ca" | "pt" | "el", _) => by_double(GUILLEMETS, ENGLISH),
        ("ru" | "uk", _) => by_double(GUILLEMETS, GERMAN),
        ("no" | "nb" | "nn", _) => by_single(GUILLEMETS, pair('‘', '’')),
        ("de" | "cs" | "sk" | "sl", _) => by_single(GERMAN, pair('‚', '‘')),
        ("pl" | "ro", _) => by_double(POLISH, GUILLEMETS),
        ("hu", _) => by_double(POLISH, REVERSED),
        ("da", _) => by_double(REVERSED, pair('›', '‹')),
        ("sv" | "fi", _) => by_single(NORDIC, pair('’', '’')),
        _ => return None,
    })
}

/// The marks to write: those of the book when it has a habit, with the inner ones
/// that go with them, or those of its language. `None` leaves the straight ones.
fn marks(language: &str, habit: &Habit) -> Option<Marks> {
    let usual = of_language(language);
    let Some(outer) = habit.outer else {
        return usual;
    };
    if let Some(usual) = usual.filter(|marks| marks.outer == outer) {
        return Some(usual);
    }
    let (inner, single) = match outer {
        STRAIGHT => return None,
        GUILLEMETS => (ENGLISH, false),
        GERMAN => (pair('‚', '‘'), true),
        POLISH | REVERSED => (pair('›', '‹'), false),
        _ => (pair('‘', '’'), true),
    };
    Some(Marks {
        outer,
        inner,
        single,
    })
}

/// Whether `text` ends inside a quotation in the marks of `pair`.
fn is_open(text: &str, pair: Pair) -> bool {
    let count = |mark| text.chars().filter(|c| *c == mark).count();
    if pair.open == pair.close {
        count(pair.open) % 2 == 1
    } else {
        count(pair.open) > count(pair.close)
    }
}

/// The mark for `typed`, a straight one, after `rest` of its paragraph.
pub(super) fn mark(rest: &str, typed: char, language: &str, habit: &Habit) -> Option<Correction> {
    let marks = marks(language, habit);
    if typed == '\'' {
        let quotes = marks.filter(|marks| marks.single);
        return match quotes {
            // Dutch opens words with apostrophes far more often than quotations.
            Some(marks) if !is_after_word(rest) && parts(language).0 != "nl" => {
                Correction::new(1, marks.inner.open)
            }
            Some(marks) if is_open(rest, marks.inner) => Correction::new(1, marks.inner.close),
            _ if habit.straight_apostrophe => None,
            _ => Correction::new(1, '’'),
        };
    }
    let marks = marks?;
    let outer_is_open = is_open(rest, marks.outer);
    let after_dash = rest.ends_with(['—', '–', '-']);
    let starts = !is_after_word(rest) && !(after_dash && outer_is_open);
    let pair = if marks.single || !outer_is_open || (!starts && !is_open(rest, marks.inner)) {
        marks.outer
    } else {
        marks.inner
    };
    // French sets the guillemets apart from the words.
    let is_spaced = pair == GUILLEMETS && parts(language).0 == "fr";
    match (starts, is_spaced) {
        (true, true) => Correction::new(1, format!("{}{NO_BREAK_SPACE}", pair.open)),
        (true, false) => Correction::new(1, pair.open),
        (false, true) => Correction::new(1, format!("{NO_BREAK_SPACE}{}", pair.close)),
        (false, false) => Correction::new(1, pair.close),
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{write, write_in};
    use super::*;

    #[test]
    fn speech_has_the_marks_of_the_language() {
        for (language, expected) in [
            ("it-IT", "«Ciao» “A”"),
            ("fr-FR", "«\u{A0}Ciao\u{A0}» «\u{A0}A\u{A0}»"),
            ("de-DE", "„Ciao“ „A“"),
            ("de-CH", "«Ciao» «A»"),
            ("en-US", "“Ciao” “A”"),
            ("es-ES", "«Ciao» «A»"),
            ("pt-BR", "“Ciao” “A”"),
            ("pt-PT", "«Ciao» «A»"),
            ("nl-NL", "“Ciao” “A”"),
            ("pl-PL", "„Ciao” „A”"),
            ("ro-RO", "„Ciao” „A”"),
            ("ru-RU", "«Ciao» «A»"),
            ("uk-UA", "«Ciao» «A»"),
            ("hu-HU", "„Ciao” „A”"),
            ("ko-KR", "“Ciao” “A”"),
            ("vi-VN", "“Ciao” “A”"),
            ("sv-SE", "”Ciao” ”A”"),
            ("da-DK", "»Ciao« »A«"),
            ("el-GR", "«Ciao» «A»"),
            ("xx", "\"Ciao\" \"A\""),
        ] {
            let expected = expected.replace(
                "“A”",
                if language == "it-IT" {
                    "«A»"
                } else {
                    "“A”"
                },
            );
            assert_eq!(write(language, "\"Ciao\" \"A\""), expected, "{language}");
        }
    }

    #[test]
    fn a_quotation_inside_speech_has_the_other_marks() {
        assert_eq!(write("it-IT", "\"Ha \"no\" qui\""), "«Ha “no” qui»");
        assert_eq!(write("ru-RU", "\"Ha \"no\" qui\""), "«Ha „no“ qui»");
        assert_eq!(write("en-GB", "\"He said 'No.'\""), "“He said ‘No.’”");
        assert_eq!(write("de-DE", "\"Er: 'Nein.'\""), "„Er: ‚Nein.‘“");
        assert_eq!(write("en-US", "\"But--\""), "“But—”");
        assert_eq!(write("it-IT", "(\"No\")"), "(«No»)");
    }

    #[test]
    fn an_apostrophe_is_curly_in_every_language() {
        assert_eq!(
            write("it-IT", "L'amico, un po' 'sto"),
            "L’amico, un po’ ’sto"
        );
        assert_eq!(write("fr-FR", "L'ami"), "L’ami");
        assert_eq!(write("de-DE", "Geht's"), "Geht’s");
        assert_eq!(write("nl-NL", "Om 's avonds"), "Om ’s avonds");
        assert_eq!(write("en-US", "Don't"), "Don’t");
    }

    #[test]
    fn a_book_keeps_the_marks_it_uses() {
        let speech = |open: &str, close: &str| format!("{open}Sì{close} disse.\n").repeat(3);
        let write = |book: &str| write_in("it-IT", book, "\"Ha \"no\"\"");
        assert_eq!(write(&speech("“", "”")), "“Ha “no””");
        assert_eq!(write(&speech("„", "“")), "„Ha „no““");
        assert_eq!(write(&speech("\"", "\"")), "\"Ha \"no\"\"");
        assert_eq!(write("Una volta \"sola\"."), "«Ha “no”»", "not a habit yet");
        let apostrophes = "L'uno l'altro un'ora.";
        assert_eq!(write_in("it-IT", apostrophes, "L'eco"), "L'eco");
        assert_eq!(write_in("it-IT", "L'uno", "L'eco"), "L’eco");
    }

    #[test]
    fn the_habit_of_a_long_book_is_what_most_of_it_does() {
        let mixed = "«Sì» e «no».\n".repeat(5) + &"Un “forse” qui.\n".repeat(4);
        assert_eq!(Habit::of(&mixed).outer, Some(GUILLEMETS));
        assert_eq!(
            Habit::of("«\u{A0}Oui\u{A0}» ".repeat(3).as_str()).outer,
            Some(GUILLEMETS)
        );
        assert_eq!(Habit::of(""), Habit::default());
    }
}
