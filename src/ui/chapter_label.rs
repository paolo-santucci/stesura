//! How a page of the book is named on screen.
//!
//! A chapter and a Part are numbered by their place in the book; the number is
//! never stored. The page of a chapter shows the number in words above the title
//! (`Chapter Three`, then `The Night Ferry`), a Part shows it in Roman figures,
//! and the other pages show what their kind needs: see [`heading`]. The lists show
//! the number and the title in two columns: see [`list_columns`]; the MARGIN heading
//! and the corner status show the short [`name`].
//!
//! No words say that a title is missing (owner decision, 2026-12-30): a chapter
//! without one goes by its short name, or by nothing where its number is beside it.
//!
//! No kind ever hides a title the author wrote: a page that has no heading of its
//! own shows the title when there is one (DOC-04).
//!
//! The capitals of the page and pane headings are drawn, not written, so
//! assistive technology and the translators meet ordinary words.

use gettextrs::{gettext, pgettext};
use stesura_core::page_kind::{ChapterKind, PageRole};

/// The heading of a page on its sheet. A page can have neither line.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(super) struct Heading {
    /// The small line: the word for the page and its number.
    pub(super) number: Option<String>,
    /// The title under it.
    pub(super) title: Option<String>,
}

impl Heading {
    /// Both lines as one label holds them, the number first.
    pub(super) fn text(&self) -> String {
        let lines: Vec<&str> = [&self.number, &self.title]
            .into_iter()
            .flatten()
            .map(String::as_str)
            .collect();
        lines.join("\n")
    }

    /// The heading as it is spoken, on one line.
    pub(super) fn spoken(&self) -> String {
        match (&self.number, &self.title) {
            (Some(number), Some(title)) => {
                pgettext("chapter heading, spoken", "{chapter}: {title}")
                    .replace("{chapter}", number)
                    .replace("{title}", title)
            }
            (Some(line), None) | (None, Some(line)) => line.clone(),
            (None, None) => String::new(),
        }
    }

    /// The page starts with its text.
    pub(super) fn is_empty(&self) -> bool {
        self.number.is_none() && self.title.is_none()
    }
}

/// The heading of the page `role` on its sheet. A line break in a title is shown
/// as a space: the break separates the two lines.
///
/// The one chapter of a story is not called `Chapter One` (DOC-05): it has its
/// title, if any. The front pages but for the Contents have no heading.
pub(super) fn heading(role: PageRole, title: Option<&str>) -> Heading {
    let title = named(title).map(|title| title.replace(['\n', '\r'], " "));
    let number = match (role.kind, role.number) {
        (ChapterKind::Chapter, Some(number)) if !role.is_alone => {
            Some(gettext("Chapter {number}").replace("{number}", &in_words(number)))
        }
        (ChapterKind::Part | ChapterKind::Prologue | ChapterKind::Epilogue, _) => Some(name(role)),
        _ => None,
    };
    let title = title.or_else(|| match role.kind {
        ChapterKind::Contents | ChapterKind::Acknowledgments | ChapterKind::AboutTheAuthor => {
            Some(kind_name(role.kind))
        }
        _ => None,
    });
    Heading { number, title }
}

/// The page as one line of a list of contents, such as `Chapter 3 – The Ferry`.
/// `None` for a page without a heading.
pub(super) fn entry(role: PageRole, title: Option<&str>) -> Option<String> {
    let heading = heading(role, title);
    match (heading.number, heading.title) {
        (Some(_), Some(title)) => Some(format!("{} – {title}", name(role))),
        (Some(_), None) => Some(name(role)),
        (None, title) => title,
    }
}

/// The short name of a page: `Chapter 3`, `Part II`, `Prologue`.
pub(super) fn name(role: PageRole) -> String {
    let Some(number) = role.number else {
        return kind_name(role.kind);
    };
    match role.kind {
        ChapterKind::Part => gettext("Part {number}").replace("{number}", &roman(number)),
        _ => gettext("Chapter {number}").replace("{number}", &number.to_string()),
    }
}

/// The name of a kind of page, as the menus show it.
pub(super) fn kind_name(kind: ChapterKind) -> String {
    match kind {
        ChapterKind::Chapter => pgettext("kind of page", "Chapter"),
        ChapterKind::UnnumberedChapter => pgettext("kind of page", "Unnumbered Chapter"),
        ChapterKind::Part => pgettext("kind of page", "Part"),
        ChapterKind::Prologue => pgettext("kind of page", "Prologue"),
        ChapterKind::Epilogue => pgettext("kind of page", "Epilogue"),
        ChapterKind::Copyright => pgettext("kind of page", "Copyright"),
        ChapterKind::Dedication => pgettext("kind of page", "Dedication"),
        ChapterKind::Epigraph => pgettext("kind of page", "Epigraph"),
        ChapterKind::Contents => pgettext("kind of page", "Contents"),
        ChapterKind::Acknowledgments => pgettext("kind of page", "Acknowledgments"),
        ChapterKind::AboutTheAuthor => pgettext("kind of page", "About the Author"),
        ChapterKind::Screenplay => gettext("Screenplay"),
    }
}

/// The number in the first column of a list. Only a chapter has one there: the
/// number of a Part is in its name.
pub(super) fn list_number(role: PageRole) -> Option<usize> {
    role.number.filter(|_| role.kind == ChapterKind::Chapter)
}

/// What stands for the page where a list is only one figure wide: its number, or a
/// dot for a page that has none.
pub(super) fn list_mark(role: PageRole) -> String {
    match (role.kind, role.number) {
        (ChapterKind::Part, Some(number)) => roman(number),
        (_, Some(number)) => number.to_string(),
        (_, None) => "•".to_owned(),
    }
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
pub(super) fn section_name(chapter: PageRole, index: usize) -> String {
    gettext("Section {section} of {chapter}")
        .replace("{section}", &section_letter(index))
        .replace("{chapter}", &name(chapter))
}

/// The name of the scene at `index`, which starts at 0.
pub(super) fn scene_name(index: usize) -> String {
    gettext("Scene {number}").replace("{number}", &(index + 1).to_string())
}

/// The name of the sketch of `place`, such as "Chapter 3".
pub(super) fn sketch_name(place: &str) -> String {
    pgettext("the note on a chapter or a section", "Sketch: {place}").replace("{place}", place)
}

/// The title in a list, or the short name of a page without one.
pub(super) fn list_title(role: PageRole, title: Option<&str>) -> String {
    named(title).map_or_else(|| name(role), str::to_owned)
}

/// The two columns of a list: the number and the title. A chapter without a title
/// goes by its short name, as in NEO, and the number is not repeated before it.
pub(super) fn list_columns(role: PageRole, title: Option<&str>) -> (Option<usize>, String) {
    let number = list_number(role).filter(|_| named(title).is_some());
    (number, list_title(role, title))
}

/// The title where the number or the name of a chapter is beside it: `None` for a
/// chapter without one. Any other page goes by its short name.
pub(super) fn known_title(role: PageRole, title: Option<&str>) -> Option<String> {
    let is_chapter = matches!(
        role.kind,
        ChapterKind::Chapter | ChapterKind::UnnumberedChapter
    );
    let title = named(title).map(str::to_owned);
    title.or_else(|| (!is_chapter).then(|| name(role)))
}

/// The page as the subject of a dialog: `3 · The Ferry`, or `Chapter 3` without a title.
/// A page without a number goes by its title, or by its short name.
pub(super) fn subject(role: PageRole, title: Option<&str>) -> String {
    match (list_number(role), named(title)) {
        (Some(number), Some(title)) => format!("{number} \u{b7} {title}"),
        (None, Some(title)) => title.to_owned(),
        (_, None) => name(role),
    }
}

/// A title that names the chapter: `None` and a blank title are the same.
fn named(title: Option<&str>) -> Option<&str> {
    title.filter(|text| !text.trim().is_empty())
}

/// `number` in Roman figures.
fn roman(mut number: usize) -> String {
    const FIGURES: [(usize, &str); 13] = [
        (1000, "M"),
        (900, "CM"),
        (500, "D"),
        (400, "CD"),
        (100, "C"),
        (90, "XC"),
        (50, "L"),
        (40, "XL"),
        (10, "X"),
        (9, "IX"),
        (5, "V"),
        (4, "IV"),
        (1, "I"),
    ];
    let mut figures = String::new();
    // From the greatest value down, each as many times as it fits.
    for (value, figure) in FIGURES {
        figures.push_str(&figure.repeat(number / value));
        number %= value;
    }
    figures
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

    fn role(kind: ChapterKind, number: Option<usize>) -> PageRole {
        PageRole {
            kind,
            number,
            is_alone: false,
        }
    }

    fn chapter(number: usize) -> PageRole {
        role(ChapterKind::Chapter, Some(number))
    }

    #[test]
    fn a_titled_chapter_has_its_number_in_words_above_the_title() {
        let heading = heading(chapter(3), Some("The Night Ferry"));
        assert_eq!(heading.text(), "Chapter Three\nThe Night Ferry");
        assert_eq!(heading.spoken(), "Chapter Three: The Night Ferry");
    }

    #[test]
    fn an_untitled_chapter_is_just_chapter_and_its_number() {
        for title in [None, Some(""), Some("   ")] {
            let heading = heading(chapter(1), title);
            assert_eq!(heading.text(), "Chapter One");
            assert_eq!(heading.spoken(), "Chapter One");
        }
    }

    #[test]
    fn the_only_chapter_of_a_story_has_its_title_or_nothing() {
        let alone = PageRole {
            is_alone: true,
            ..chapter(1)
        };
        assert!(heading(alone, None).is_empty());
        assert_eq!(heading(alone, None).spoken(), "");
        assert_eq!(heading(alone, Some("The Ferry")).text(), "The Ferry");
        assert_eq!(name(alone), "Chapter 1");
    }

    #[test]
    fn each_kind_of_page_has_the_heading_it_needs() {
        use ChapterKind::*;
        let text = |kind, title| heading(role(kind, None), title).text();
        assert_eq!(heading(role(Part, Some(2)), None).text(), "Part II");
        let part = heading(role(Part, Some(4)), Some("The Harbour"));
        assert_eq!(part.text(), "Part IV\nThe Harbour");
        assert_eq!(text(UnnumberedChapter, Some("Interlude")), "Interlude");
        assert_eq!(text(UnnumberedChapter, None), "");
        assert_eq!(text(Prologue, None), "Prologue");
        assert_eq!(text(Epilogue, Some("Home")), "Epilogue\nHome");
        assert_eq!(text(Contents, None), "Contents");
        assert_eq!(text(Acknowledgments, Some("Thanks")), "Thanks");
        assert_eq!(text(AboutTheAuthor, None), "About the Author");
    }

    #[test]
    fn a_title_is_shown_whatever_the_page_becomes() {
        for kind in ChapterKind::ALL {
            let shown = heading(role(kind, None), Some("Kept"));
            assert_eq!(shown.title.as_deref(), Some("Kept"), "{kind:?}");
        }
        assert!(heading(role(ChapterKind::Dedication, None), None).is_empty());
    }

    #[test]
    fn the_words_reach_ninety_nine_and_figures_follow() {
        assert_eq!(in_words(21), "Twenty-One");
        assert_eq!(in_words(40), "Forty");
        assert_eq!(in_words(99), "Ninety-Nine");
        assert_eq!(in_words(100), "100");
    }

    #[test]
    fn a_part_is_counted_in_roman_figures() {
        let found = [1, 4, 9, 14, 40, 99].map(roman);
        assert_eq!(found, ["I", "IV", "IX", "XIV", "XL", "XCIX"]);
    }

    #[test]
    fn a_title_never_adds_a_line_and_keeps_a_placeholder_as_typed() {
        assert_eq!(heading(chapter(1), Some("a\nb")).text(), "Chapter One\na b");
        let odd = heading(chapter(1), Some("{chapter}"));
        assert_eq!(odd.spoken(), "Chapter One: {chapter}");
    }

    #[test]
    fn the_sections_have_letters_that_never_repeat_in_a_chapter() {
        let letters = [0, 1, 25, 26, 27, 51, 52, 701, 702].map(section_letter);
        assert_eq!(
            letters,
            ["A", "B", "Z", "AA", "AB", "AZ", "BA", "ZZ", "AAA"]
        );
        assert_eq!(section_name(chapter(3), 1), "Section B of Chapter 3");
        let prologue = role(ChapterKind::Prologue, None);
        assert_eq!(section_name(prologue, 0), "Section A of Prologue");
    }

    #[test]
    fn the_lists_show_the_title_or_what_the_page_is() {
        assert_eq!(list_title(chapter(1), Some("Arrival")), "Arrival");
        assert_eq!(list_title(chapter(1), None), "Chapter 1");
        assert_eq!(list_title(chapter(1), Some(" ")), "Chapter 1");
        assert_eq!(known_title(chapter(1), Some("Arrival")).unwrap(), "Arrival");
        assert_eq!(known_title(chapter(1), Some(" ")), None);
        let interlude = role(ChapterKind::UnnumberedChapter, None);
        assert_eq!(known_title(interlude, None), None);
        assert_eq!(list_title(interlude, None), "Unnumbered Chapter");
        let prologue = role(ChapterKind::Prologue, None);
        assert_eq!(known_title(prologue, None).unwrap(), "Prologue");
        let dedication = role(ChapterKind::Dedication, None);
        assert_eq!(list_title(dedication, None), "Dedication");
        let part = role(ChapterKind::Part, Some(1));
        assert_eq!(list_title(part, None), "Part I");
        assert_eq!(
            (list_number(part), list_number(chapter(3))),
            (None, Some(3))
        );
        assert_eq!(name(chapter(3)), "Chapter 3");
    }

    #[test]
    fn a_list_says_the_number_of_a_chapter_once() {
        let columns = |title| list_columns(chapter(3), title);
        assert_eq!(columns(Some("Arrival")), (Some(3), "Arrival".to_owned()));
        assert_eq!(columns(None), (None, "Chapter 3".to_owned()));
        assert_eq!(columns(Some(" ")), (None, "Chapter 3".to_owned()));
        let prologue = role(ChapterKind::Prologue, None);
        assert_eq!(list_columns(prologue, None), (None, "Prologue".to_owned()));
    }
}
