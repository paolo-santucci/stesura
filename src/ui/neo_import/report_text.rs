//! The report of an import in words. The dialog shows them and the clipboard gets
//! them, so that both say the same.

use gettextrs::{gettext, ngettext, pgettext};
use stesura_core::neo::{BookReport, DailyGoal, ImportReport, Remark, SetAside, Tally};

use crate::ui::outline_list::{number, word_count};

/// A line of the report: what it is about and what there is to say.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Line {
    pub(super) title: String,
    pub(super) detail: String,
    /// Whether the detail is a count, which has its place at the end of the row.
    pub(super) is_count: bool,
}

/// A book of the report.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct BookText {
    pub(super) title: String,
    pub(super) summary: String,
    /// Whether a number here is not the one of NEO, or a text is missing.
    pub(super) needs_care: bool,
    pub(super) lines: Vec<Line>,
}

/// The whole report.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct ReportText {
    pub(super) heading: String,
    pub(super) about: String,
    pub(super) books: Vec<BookText>,
    /// The books that are not books here, each with the reason.
    pub(super) set_aside: Vec<Line>,
    /// What belongs to the library and not to a book.
    pub(super) library: Vec<Line>,
}

/// The form of a message for `count`, with the number in it. The call to `ngettext`
/// stays with the message, where the catalog tools see it.
fn counted(message: String, count: usize) -> String {
    message.replace("{count}", &number(count))
}

fn plural(count: usize) -> u32 {
    u32::try_from(count).unwrap_or(u32::MAX)
}

pub(super) fn words_of(report: &ImportReport) -> ReportText {
    let count = report.books.len();
    let heading = counted(
        ngettext(
            "{count} Book Imported",
            "{count} Books Imported",
            plural(count),
        ),
        count,
    );
    let mut about = vec![gettext(
        "The library of NEO was only read. What Stesura has no place for is kept as it was, in the folder “imported” of each book.",
    )];
    if report.is_stopped {
        about.insert(
            0,
            gettext("You stopped the import. Import again to bring the other books."),
        );
    }
    ReportText {
        heading,
        about: about.join(" "),
        books: report.books.iter().map(book).collect(),
        set_aside: report.set_aside.iter().map(set_aside).collect(),
        library: library(report),
    }
}

/// The report as plain text, for a message or a file.
pub(super) fn as_plain_text(text: &ReportText) -> String {
    let mut lines = vec![text.heading.clone(), text.about.clone()];
    let written = |line: &Line| format!("- {}: {}", line.title, line.detail);
    for book in &text.books {
        lines.push(String::new());
        lines.push(format!("{} ({})", book.title, book.summary));
        lines.extend(book.lines.iter().map(written));
    }
    for group in [&text.set_aside, &text.library] {
        if !group.is_empty() {
            lines.push(String::new());
            lines.extend(group.iter().map(written));
        }
    }
    lines.join("\n") + "\n"
}

fn book(report: &BookReport) -> BookText {
    let inventory = &report.inventory;
    let missing = |remark: &Remark| {
        matches!(
            remark,
            Remark::MissingText { .. } | Remark::UnreadableFile(_) | Remark::KeptFormatting { .. }
        )
    };
    let tallies = [
        (gettext("Words"), inventory.words),
        (gettext("Pages"), inventory.pages),
        (gettext("Sketches"), inventory.sketches),
        (gettext("Notes"), inventory.notes),
        (gettext("Placeholders"), inventory.placeholders),
        (gettext("Darlings"), inventory.darlings),
        (gettext("Cards Set Aside"), inventory.loose_cards),
        (gettext("Snapshots"), inventory.snapshots),
    ];
    let some = |(_, tally): &(String, Tally)| *tally != Tally::default();
    let count = |(title, tally): (String, Tally)| Line {
        title,
        detail: compared(tally),
        is_count: true,
    };
    let mut lines: Vec<Line> = tallies.into_iter().filter(some).map(count).collect();
    lines.extend(report.remarks.iter().map(remark));
    BookText {
        title: report.title.clone(),
        summary: word_count(inventory.words.here),
        needs_care: !inventory.matches() || report.remarks.iter().any(missing),
        lines,
    }
}

/// One number when both sides have it, and both when they differ.
fn compared(tally: Tally) -> String {
    if tally.matches() {
        return number(tally.here);
    }
    gettext("{here} here, {neo} in NEO")
        .replace("{here}", &number(tally.here))
        .replace("{neo}", &number(tally.in_neo))
}

fn remark(remark: &Remark) -> Line {
    let kept = || gettext("Kept as in NEO. Stesura does not show it yet.");
    let (title, detail) = match remark {
        Remark::MissingText { pages } => (
            gettext("Pages Without Text"),
            gettext("NEO has no readable text for these pages: {pages}. They are empty here.")
                .replace("{pages}", &pages.join(", ")),
        ),
        Remark::UnreadableFile(name) => (
            gettext("Damaged File"),
            gettext("{file} cannot be read. It is kept as it was.").replace("{file}", name),
        ),
        Remark::KeptFormatting { texts } => (
            gettext("Formatting"),
            counted(
                ngettext(
                    "{count} text has something that Stesura cannot show. The original is kept.",
                    "{count} texts have something that Stesura cannot show. The originals are kept.",
                    plural(*texts),
                ),
                *texts,
            ),
        ),
        Remark::UnlistedPages(count) => (
            gettext("Pages Outside the Book"),
            counted(
                ngettext(
                    "{count} page is in the folder of the book and not in the book. It is kept.",
                    "{count} pages are in the folder of the book and not in the book. They are kept.",
                    plural(*count),
                ),
                *count,
            ),
        ),
        Remark::UnplacedReminders(count) => (
            gettext("Placeholders Without a Place"),
            counted(
                ngettext(
                    "{count} is no longer in the text. Its words are a note now.",
                    "{count} are no longer in the text. Their words are notes now.",
                    plural(*count),
                ),
                *count,
            ),
        ),
        Remark::ResolvedReminders(count) => (
            gettext("Completed Placeholders"),
            counted(
                ngettext(
                    "{count} was already completed in NEO. It is kept.",
                    "{count} were already completed in NEO. They are kept.",
                    plural(*count),
                ),
                *count,
            ),
        ),
        Remark::IncompleteSnapshots(count) => (
            gettext("Incomplete Snapshots"),
            counted(
                ngettext(
                    "{count} snapshot lacks some text in NEO.",
                    "{count} snapshots lack some text in NEO.",
                    plural(*count),
                ),
                *count,
            ),
        ),
        Remark::Goals => (
            gettext("Word Goal and Words of Each Day"),
            gettext("They are here too. Turn on Goals and Sprints in Preferences to see them."),
        ),
        Remark::GoalsInCharacters => (
            gettext("Word Goal and Words of Each Day"),
            gettext("NEO counted characters here and Stesura counts words. They are kept."),
        ),
        Remark::CoverPictures => (gettext("Cover Pictures"), kept()),
        Remark::SubtitleOrSeries => (gettext("Subtitle or Series"), kept()),
        Remark::PageSetup => (gettext("Print and Manuscript Setup"), kept()),
        Remark::HiddenTitles(count) => (
            gettext("Hidden Titles"),
            counted(
                ngettext(
                    "{count} page has a title that NEO does not show. It is kept.",
                    "{count} pages have a title that NEO does not show. They are kept.",
                    plural(*count),
                ),
                *count,
            ),
        ),
        Remark::PageOfBoundShelf => (
            gettext("Page of a Bound Shelf"),
            gettext("In NEO this is a page of a shelf bound into one book. Here it is a book."),
        ),
    };
    Line {
        title,
        detail,
        is_count: false,
    }
}

fn set_aside((title, reason): &(String, SetAside)) -> Line {
    let detail = match reason {
        SetAside::AlreadyHere => gettext("Already here. It was not changed."),
        SetAside::Unreadable => gettext("Its folder is missing or cannot be read."),
        SetAside::NotConverted => gettext(
            "It could not be converted. It is kept in the folder “imported” of the library.",
        ),
        SetAside::Screenplay => gettext(
            "It is kept in the folder “imported” of the library. To write on it here, export it from NEO as Fountain and import that file.",
        ),
        SetAside::CoverOfBoundShelf => gettext(
            "The cover of a bound shelf. It is kept in the folder “imported” of the library.",
        ),
    };
    Line {
        title: title.clone(),
        detail,
        is_count: false,
    }
}

fn library(report: &ImportReport) -> Vec<Line> {
    let mut lines = Vec::new();
    if report.personal_words > 0 {
        lines.push(Line {
            title: gettext("Words Added to the Spelling"),
            detail: number(report.personal_words),
            is_count: true,
        });
    }
    let kept = gettext("Kept in the folder “imported” of the library.");
    if report.pen_names > 0 {
        lines.push(Line {
            title: gettext("Pen Names"),
            detail: format!("{}. {kept}", number(report.pen_names)),
            is_count: false,
        });
    }
    if let Some(goal) = report.daily_goal {
        lines.push(Line {
            title: gettext("Words a Day"),
            detail: match goal {
                DailyGoal::Taken(words) => number(usize::try_from(words).unwrap_or(usize::MAX)),
                DailyGoal::Kept => kept.clone(),
            },
            is_count: matches!(goal, DailyGoal::Taken(_)),
        });
    }
    if !report.bound_shelves.is_empty() {
        lines.push(Line {
            title: pgettext("import", "Bound Shelves"),
            detail: gettext("{names}. Their books are here, one by one.")
                .replace("{names}", &report.bound_shelves.join(", ")),
            is_count: false,
        });
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;
    use stesura_core::neo::Inventory;

    fn report() -> ImportReport {
        let same = Tally {
            in_neo: 1240,
            here: 1240,
        };
        ImportReport {
            books: vec![BookReport {
                id: uuid::Uuid::nil(),
                title: "La notte".into(),
                inventory: Inventory {
                    words: same,
                    ..Inventory::default()
                },
                remarks: vec![Remark::Goals],
            }],
            set_aside: vec![("Il film".into(), SetAside::Screenplay)],
            personal_words: 2,
            ..ImportReport::default()
        }
    }

    #[test]
    fn a_book_that_arrived_whole_needs_no_care() {
        let text = words_of(&report());
        assert_eq!(text.heading, "1 Book Imported");
        assert_eq!(text.books[0].summary, "1,240 words");
        assert!(!text.books[0].needs_care);
        let titles: Vec<&str> = text.books[0]
            .lines
            .iter()
            .map(|l| l.title.as_str())
            .collect();
        assert_eq!(titles, ["Words", "Word Goal and Words of Each Day"]);
    }

    #[test]
    fn a_daily_goal_is_a_number_or_was_kept() {
        let mut report = report();
        report.daily_goal = Some(DailyGoal::Taken(1500));
        let line = |report: &ImportReport| words_of(report).library.pop().unwrap();
        assert_eq!(line(&report).title, "Words a Day");
        assert_eq!(line(&report).detail, "1,500");
        report.daily_goal = Some(DailyGoal::Kept);
        assert!(!line(&report).is_count);
    }

    #[test]
    fn a_number_that_differs_shows_both_sides() {
        let mut report = report();
        report.books[0].inventory.words.here = 1239;
        let text = words_of(&report);
        assert!(text.books[0].needs_care);
        assert_eq!(text.books[0].lines[0].detail, "1,239 here, 1,240 in NEO");
    }

    #[test]
    fn the_plain_text_has_every_line() {
        let mut report = report();
        report.is_stopped = true;
        let text = words_of(&report);
        let plain = as_plain_text(&text);
        assert!(plain.contains("You stopped the import."));
        assert!(plain.contains("\nLa notte (1,240 words)\n- Words: 1,240\n"));
        assert!(plain.contains("- Il film: It is kept in the folder “imported” of the library."));
        assert!(plain.contains("- Words Added to the Spelling: 2\n"));
    }
}
