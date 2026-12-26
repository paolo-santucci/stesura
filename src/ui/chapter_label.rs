//! How a chapter is named on screen.
//!
//! A chapter is numbered by its place in the book; the number is never stored.
//! Its page shows the number in words above the title (`Chapter Three`, then
//! `The Night Ferry`); the lists show the number and the title in two columns;
//! the MARGIN heading and the corner status show the number alone. An untitled
//! chapter has only its number on the page and `Untitled chapter` in the lists.
//!
//! The capitals of the page and pane headings are drawn, not written, so
//! assistive technology and the translators meet ordinary words.

use gettextrs::{gettext, pgettext};

/// The heading of a chapter on its sheet.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct Heading {
    /// The small line: the word for chapter and the number.
    pub(super) number: String,
    /// The title under it, when the chapter has one.
    pub(super) title: Option<String>,
}

impl Heading {
    /// Both lines as one label holds them, the number first.
    pub(super) fn text(&self) -> String {
        match &self.title {
            Some(title) => format!("{}\n{title}", self.number),
            None => self.number.clone(),
        }
    }

    /// The heading as it is spoken, on one line.
    pub(super) fn spoken(&self) -> String {
        match &self.title {
            Some(title) => pgettext("chapter heading, spoken", "{chapter}: {title}")
                .replace("{chapter}", &self.number)
                .replace("{title}", title),
            None => self.number.clone(),
        }
    }
}

/// The heading of the chapter on its sheet. `number` starts at 1. A line break
/// in a title is shown as a space: the break separates the two lines.
pub(super) fn heading(number: usize, title: Option<&str>) -> Heading {
    Heading {
        number: gettext("Chapter {number}").replace("{number}", &in_words(number)),
        title: named(title).map(|title| title.replace(['\n', '\r'], " ")),
    }
}

/// The chapter by its number in figures, such as `Chapter 3`.
pub(super) fn numbered(number: usize) -> String {
    gettext("Chapter {number}").replace("{number}", &number.to_string())
}

/// The letter of the section at `index`, which starts at 0: A to Z as in NEO,
/// then AA, AB, so that no two sections of a chapter share one.
pub(super) fn section_letter(index: usize) -> String {
    let mut letters = Vec::new();
    // From the last letter to the first; past Z each place counts from A again.
    let mut rest = Some(index);
    while let Some(value) = rest {
        letters.extend(char::from_digit((value % 26) as u32 + 10, 36));
        rest = (value / 26).checked_sub(1);
    }
    letters.iter().rev().map(char::to_ascii_uppercase).collect()
}

/// "Section B".
#[cfg_attr(
    not(feature = "cards"),
    allow(
        dead_code,
        reason = "only the cards name a section without its chapter"
    )
)]
pub(super) fn section_alone(index: usize) -> String {
    gettext("Section {letter}").replace("{letter}", &section_letter(index))
}

/// "Section B of Chapter 3".
pub(super) fn section_name(chapter: usize, index: usize) -> String {
    gettext("Section {section} of {chapter}")
        .replace("{section}", &section_letter(index))
        .replace("{chapter}", &numbered(chapter))
}

/// The name of the sketch of `place`, such as "Chapter 3".
pub(super) fn sketch_name(place: &str) -> String {
    pgettext("the note on a chapter or a section", "Sketch: {place}").replace("{place}", place)
}

/// The title in a list, or `Untitled chapter`.
pub(super) fn list_title(title: Option<&str>) -> String {
    named(title).map_or_else(|| gettext("Untitled chapter"), str::to_owned)
}

/// A title that names the chapter: `None` and a blank title are the same.
fn named(title: Option<&str>) -> Option<&str> {
    title.filter(|text| !text.trim().is_empty())
}

/// `number` in words, or in figures past the end of the translated list.
fn in_words(number: usize) -> String {
    // One message holds the whole list: numbers above twenty are not built from
    // parts the same way in every language (English twenty-one, Italian ventuno).
    let words = pgettext(
        "the numbers from 1 to 99 in words, separated by spaces",
        "One Two Three Four Five Six Seven Eight Nine Ten Eleven Twelve Thirteen Fourteen Fifteen Sixteen Seventeen Eighteen Nineteen Twenty Twenty-One Twenty-Two Twenty-Three Twenty-Four Twenty-Five Twenty-Six Twenty-Seven Twenty-Eight Twenty-Nine Thirty Thirty-One Thirty-Two Thirty-Three Thirty-Four Thirty-Five Thirty-Six Thirty-Seven Thirty-Eight Thirty-Nine Forty Forty-One Forty-Two Forty-Three Forty-Four Forty-Five Forty-Six Forty-Seven Forty-Eight Forty-Nine Fifty Fifty-One Fifty-Two Fifty-Three Fifty-Four Fifty-Five Fifty-Six Fifty-Seven Fifty-Eight Fifty-Nine Sixty Sixty-One Sixty-Two Sixty-Three Sixty-Four Sixty-Five Sixty-Six Sixty-Seven Sixty-Eight Sixty-Nine Seventy Seventy-One Seventy-Two Seventy-Three Seventy-Four Seventy-Five Seventy-Six Seventy-Seven Seventy-Eight Seventy-Nine Eighty Eighty-One Eighty-Two Eighty-Three Eighty-Four Eighty-Five Eighty-Six Eighty-Seven Eighty-Eight Eighty-Nine Ninety Ninety-One Ninety-Two Ninety-Three Ninety-Four Ninety-Five Ninety-Six Ninety-Seven Ninety-Eight Ninety-Nine",
    );
    number
        .checked_sub(1)
        .and_then(|index| words.split_whitespace().nth(index))
        .map_or_else(|| number.to_string(), str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_titled_chapter_has_its_number_in_words_above_the_title() {
        let heading = heading(3, Some("The Night Ferry"));
        assert_eq!(heading.text(), "Chapter Three\nThe Night Ferry");
        assert_eq!(heading.spoken(), "Chapter Three: The Night Ferry");
    }

    #[test]
    fn an_untitled_chapter_is_just_chapter_and_its_number() {
        for title in [None, Some(""), Some("   ")] {
            let heading = heading(1, title);
            assert_eq!(heading.text(), "Chapter One");
            assert_eq!(heading.spoken(), "Chapter One");
        }
    }

    #[test]
    fn the_words_reach_ninety_nine_and_figures_follow() {
        assert_eq!(in_words(21), "Twenty-One");
        assert_eq!(in_words(40), "Forty");
        assert_eq!(in_words(99), "Ninety-Nine");
        assert_eq!(in_words(100), "100");
    }

    #[test]
    fn a_title_never_adds_a_line_and_keeps_a_placeholder_as_typed() {
        assert_eq!(heading(1, Some("a\nb")).text(), "Chapter One\na b");
        let odd = heading(1, Some("{chapter}"));
        assert_eq!(odd.spoken(), "Chapter One: {chapter}");
    }

    #[test]
    fn the_sections_have_letters_that_never_repeat_in_a_chapter() {
        let letters = [0, 1, 25, 26, 27, 51, 52, 701, 702].map(section_letter);
        assert_eq!(
            letters,
            ["A", "B", "Z", "AA", "AB", "AZ", "BA", "ZZ", "AAA"]
        );
        assert_eq!(section_name(3, 1), "Section B of Chapter 3");
    }

    #[test]
    fn the_lists_show_the_title_or_untitled() {
        assert_eq!(list_title(Some("Arrival")), "Arrival");
        assert_eq!(list_title(None), "Untitled chapter");
        assert_eq!(list_title(Some(" ")), "Untitled chapter");
        assert_eq!(numbered(3), "Chapter 3");
    }
}
