//! What the preview of an import says, in words (mockups 49, 50 and 53). No widget.

use gettextrs::{gettext, ngettext, pgettext};
use stesura_core::import::{FoundBy, FoundManuscript, Notice, Notices};
use stesura_core::manuscript::OutlineChapter;
use stesura_core::page_kind::ChapterKind;

use crate::ui::chapter_label::{list_columns, list_number, list_title, name};
use crate::ui::outline_list::{number, quoted, word_count};

/// The letters of a text shown in the place of a title, at most.
const OPENING: usize = 44;
/// The pages named in one line, at most.
const NAMED_PAGES: usize = 12;

/// Something the author should look at.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Look {
    pub(super) title: String,
    pub(super) detail: String,
}

/// A page of the list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum PageLine {
    /// The heading over the chapters of a Part.
    Part { name: String, title: Option<String> },
    Page {
        number: Option<usize>,
        title: String,
        /// Empty when there is nothing to add.
        detail: String,
        words: String,
    },
}

/// The heading of the list of pages and the line under it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct ListHeading {
    pub(super) title: String,
    pub(super) about: String,
}

/// The form of a message for `count`, with the number in it. The call to `ngettext`
/// stays with the message, where the catalog tools see it.
fn counted(message: String, count: usize) -> String {
    message.replace("{count}", &number(count))
}

fn plural(count: usize) -> u32 {
    u32::try_from(count).unwrap_or(u32::MAX)
}

/// The title proposed for the book: `found`, which can be the name of a file, with
/// spaces where such a name has other signs.
pub(super) fn proposed_title(found: &str) -> String {
    let is_file_name = !found.contains(' ') && found.contains(['-', '_']);
    if !is_file_name {
        return found.to_owned();
    }
    let words: Vec<&str> = found.split(['-', '_']).filter(|w| !w.is_empty()).collect();
    let spaced = words.join(" ");
    let mut letters = spaced.chars();
    match letters.next() {
        Some(first) => first.to_uppercase().chain(letters).collect(),
        None => found.to_owned(),
    }
}

/// `text` cut after a word when it is long.
fn shortened(text: &str) -> String {
    if text.chars().count() <= OPENING {
        return text.to_owned();
    }
    let start: String = text.chars().take(OPENING).collect();
    let whole = start
        .rsplit_once(' ')
        .map_or(start.as_str(), |(cut, _)| cut);
    format!("{}…", whole.trim_end_matches([',', ';', ':', '.', ' ']))
}

/// The first words of a page, in quotation marks; `None` for one without text.
fn opening(page: &OutlineChapter) -> Option<String> {
    let of_section = page.sections.first().map(|section| &section.opening);
    let text = Some(&page.opening)
        .filter(|text| !text.is_empty())
        .or(of_section)?;
    (!text.is_empty()).then(|| quoted(&shortened(text)))
}

fn sections(count: usize) -> String {
    counted(
        ngettext("{count} section", "{count} sections", plural(count)),
        count,
    )
}

/// One line for each page. `outline` holds the pages found, numbered as they will be.
pub(super) fn page_lines(outline: &[OutlineChapter]) -> Vec<PageLine> {
    let mut lines = Vec::with_capacity(outline.len());
    for (index, page) in outline.iter().enumerate() {
        if page.role.kind == ChapterKind::Part {
            lines.push(PageLine::Part {
                name: name(page.role),
                title: page.title.clone(),
            });
            // Words on the page of a Part are shown, or they would seem lost.
            if page.words == 0 {
                continue;
            }
        }
        let is_front =
            index == 0 && outline.len() > 1 && page.role.kind == ChapterKind::UnnumberedChapter;
        let mut detail = if page.parts > 1 {
            sections(page.parts)
        } else {
            String::new()
        };
        let is_unnamed = matches!(
            page.role.kind,
            ChapterKind::Chapter | ChapterKind::UnnumberedChapter
        );
        let title = match (&page.title, opening(page)) {
            (None, Some(opening)) if is_front => {
                detail = opening;
                Some(gettext("Text Before the First Chapter"))
            }
            (None, Some(opening)) if is_unnamed => Some(opening),
            (_, Some(opening)) if page.role.kind == ChapterKind::Part => Some(opening),
            (title, _) => title.clone(),
        };
        let (number, title) = list_columns(page.role, title.as_deref());
        lines.push(PageLine::Page {
            number,
            title,
            detail,
            words: word_count(page.words),
        });
    }
    lines
}

/// How the pages were found and how many there are.
pub(super) fn list_heading(found_by: FoundBy, outline: &[OutlineChapter]) -> ListHeading {
    let about = match found_by {
        FoundBy::Nothing => {
            return ListHeading {
                title: gettext("No Chapters Found"),
                about: gettext(
                    "The file has no headings or lines such as “Chapter 1”. The whole text becomes one chapter, which you can divide while you read it.",
                ),
            }
        }
        FoundBy::Headings => gettext("From the headings: {counts}"),
        FoundBy::Lines => gettext("From lines such as “Chapter 1”: {counts}"),
        FoundBy::PageBreaks => gettext("From the page breaks: {counts}"),
    };
    let of_kind = |kind| outline.iter().filter(|page| page.role.kind == kind).count();
    let (parts, chapters) = (of_kind(ChapterKind::Part), of_kind(ChapterKind::Chapter));
    let mut counts = Vec::new();
    if parts > 0 {
        counts.push(counted(
            ngettext("{count} part", "{count} parts", plural(parts)),
            parts,
        ));
    }
    counts.push(counted(
        ngettext("{count} chapter", "{count} chapters", plural(chapters)),
        chapters,
    ));
    let is_text = |page: &&OutlineChapter| page.role.kind != ChapterKind::Part;
    counts.push(sections(
        outline.iter().filter(is_text).map(|page| page.parts).sum(),
    ));
    counts.push(word_count(outline.iter().map(|page| page.words).sum()));
    ListHeading {
        title: gettext("Pages Found"),
        about: about.replace("{counts}", &counts.join(", ")),
    }
}

/// "4, 9 and 12".
fn listed(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [only] => only.clone(),
        [first @ .., last] => pgettext("the end of a list", "{list} and {last}")
            .replace("{list}", &first.join(", "))
            .replace("{last}", last),
    }
}

/// Where the tables and the lists were: the numbers of the chapters, or the names of
/// the pages when one has no number.
fn places(found: &FoundManuscript, outline: &[OutlineChapter]) -> String {
    let pages: Vec<&OutlineChapter> = found
        .replaced
        .iter()
        .filter_map(|index| outline.get(*index))
        .collect();
    let more = pages.len().saturating_sub(NAMED_PAGES);
    let shown = &pages[..pages.len() - more];
    let numbers: Option<Vec<String>> = shown
        .iter()
        .map(|page| list_number(page.role).map(|number| number.to_string()))
        .collect();
    let is_numbered = numbers.is_some();
    let mut names = numbers.unwrap_or_else(|| {
        let named = |page: &&OutlineChapter| match list_number(page.role) {
            Some(_) => name(page.role),
            None => list_title(page.role, page.title.as_deref()),
        };
        shown.iter().map(named).collect()
    });
    if more > 0 {
        names.push(counted(
            ngettext("{count} other", "{count} others", plural(more)),
            more,
        ));
    }
    let message = if is_numbered {
        ngettext(
            "In chapter {pages}",
            "In chapters {pages}",
            plural(pages.len()),
        )
    } else {
        gettext("In {pages}")
    };
    message.replace("{pages}", &listed(&names))
}

/// What needs a look, the changes of the text first and then what was left out.
/// `outline` holds the pages found, numbered as they will be.
pub(super) fn looks(found: &FoundManuscript, outline: &[OutlineChapter]) -> Vec<Look> {
    let count = |wanted: Notice| {
        let mut notices = found.notices.iter();
        let kept = notices.find(|(notice, _)| *notice == wanted);
        kept.map_or(0, |(_, count)| count)
    };
    let mut looks = Vec::new();
    let mut add = |title: String, detail: String| looks.push(Look { title, detail });
    let source_stays = || gettext("The file you chose stays as it is");

    if count(Notice::OldEncoding) > 0 {
        let Look { title, detail } = letters_look();
        add(title, detail);
    }
    let (tables, lists) = (count(Notice::Tables), count(Notice::Lists));
    let became = match (tables, lists) {
        (0, 0) => None,
        (tables, 0) => Some(counted(
            ngettext(
                "{count} table became plain paragraphs",
                "{count} tables became plain paragraphs",
                plural(tables),
            ),
            tables,
        )),
        (0, lists) => Some(counted(
            ngettext(
                "{count} list became plain paragraphs",
                "{count} lists became plain paragraphs",
                plural(lists),
            ),
            lists,
        )),
        (tables, lists) => Some(
            gettext("{tables} and {lists} became plain paragraphs")
                .replace(
                    "{tables}",
                    &counted(
                        ngettext("{count} table", "{count} tables", plural(tables)),
                        tables,
                    ),
                )
                .replace(
                    "{lists}",
                    &counted(
                        ngettext("{count} list", "{count} lists", plural(lists)),
                        lists,
                    ),
                ),
        ),
    };
    if let Some(title) = became {
        add(title, places(found, outline));
    }
    let tracked = count(Notice::TrackedChanges);
    if tracked > 0 {
        add(
            counted(
                ngettext(
                    "{count} tracked change was accepted",
                    "{count} tracked changes were accepted",
                    plural(tracked),
                ),
                tracked,
            ),
            gettext("The text is the one with the changes"),
        );
    }
    let (pictures, comments) = (count(Notice::Pictures), count(Notice::Comments));
    let left_out = match (pictures, comments) {
        (0, 0) => None,
        (pictures, 0) => Some(counted(
            ngettext(
                "{count} picture was left out",
                "{count} pictures were left out",
                plural(pictures),
            ),
            pictures,
        )),
        (0, comments) => Some(comments_left_out(comments)),
        (pictures, comments) => Some(
            gettext("{pictures} and {comments} were left out")
                .replace(
                    "{pictures}",
                    &counted(
                        ngettext("{count} picture", "{count} pictures", plural(pictures)),
                        pictures,
                    ),
                )
                .replace(
                    "{comments}",
                    &counted(
                        ngettext("{count} comment", "{count} comments", plural(comments)),
                        comments,
                    ),
                ),
        ),
    };
    if let Some(title) = left_out {
        add(title, source_stays());
    }
    for (notice, count) in found.notices.iter() {
        if let Some((title, detail)) = rarer(notice, count) {
            add(counted(title, count), detail.unwrap_or_else(source_stays));
        }
    }
    looks
}

/// The letters of a file that does not say what they are.
fn letters_look() -> Look {
    Look {
        title: gettext("The accented letters need a check"),
        detail: gettext("The file does not say which letters it uses"),
    }
}

fn comments_left_out(count: usize) -> String {
    counted(
        ngettext(
            "{count} comment was left out",
            "{count} comments were left out",
            plural(count),
        ),
        count,
    )
}

/// What needs a look in a screenplay, from the `notices` of its import.
pub(super) fn script_looks(notices: &Notices) -> Vec<Look> {
    let look = |(notice, count)| match notice {
        Notice::OldEncoding => Some(letters_look()),
        Notice::Comments => Some(Look {
            title: comments_left_out(count),
            detail: gettext("The file you chose stays as it is"),
        }),
        // The files of screenplays have none of the others.
        _ => None,
    };
    notices.iter().filter_map(look).collect()
}

/// The words for the notices that have a line of their own, without the number; the
/// detail is `None` for what was left out. `None` for those that [`looks`] words.
fn rarer(notice: Notice, count: usize) -> Option<(String, Option<String>)> {
    let count = plural(count);
    let words = match notice {
        Notice::OldEncoding
        | Notice::Tables
        | Notice::Lists
        | Notice::TrackedChanges
        | Notice::Pictures
        | Notice::Comments => return None,
        Notice::Subheadings => (
            ngettext(
                "{count} smaller heading became a bold line",
                "{count} smaller headings became bold lines",
                count,
            ),
            Some(gettext("Stesura has headings for parts and chapters only")),
        ),
        Notice::Endnotes => (
            ngettext(
                "{count} endnote became a footnote",
                "{count} endnotes became footnotes",
                count,
            ),
            Some(gettext("Stesura has one kind of note in the text")),
        ),
        Notice::TitleNotes => (
            ngettext(
                "{count} footnote of a title became a paragraph",
                "{count} footnotes of titles became paragraphs",
                count,
            ),
            Some(gettext("The paragraph is below the title")),
        ),
        Notice::RaisedLetters => (
            ngettext(
                "{count} raised or lowered text is on the line now",
                "{count} raised or lowered texts are on the line now",
                count,
            ),
            Some(gettext("The letters are the same")),
        ),
        Notice::Links => (
            ngettext(
                "{count} link lost its address",
                "{count} links lost their addresses",
                count,
            ),
            Some(gettext("The words of the text are the same")),
        ),
        Notice::HiddenText => (
            ngettext(
                "{count} hidden text was left out",
                "{count} hidden texts were left out",
                count,
            ),
            None,
        ),
        Notice::Formulas => (
            ngettext(
                "{count} formula was left out",
                "{count} formulas were left out",
                count,
            ),
            None,
        ),
        Notice::Symbols => (
            ngettext(
                "{count} sign of a symbol font was left out",
                "{count} signs of a symbol font were left out",
                count,
            ),
            None,
        ),
        Notice::Contents => (
            gettext("The list of the chapters was left out"),
            Some(gettext("Stesura makes its own from the titles")),
        ),
        Notice::Tags => (
            ngettext(
                "{count} web page tag was left out",
                "{count} web page tags were left out",
                count,
            ),
            Some(gettext("The words of the text are the same")),
        ),
    };
    Some(words)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What the reader finds in a Markdown file with this text.
    fn found(text: &str) -> FoundManuscript {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("low-water.md");
        std::fs::write(&path, text).unwrap();
        FoundManuscript::read(&path).unwrap()
    }

    fn page(number: Option<usize>, title: &str, detail: &str, words: &str) -> PageLine {
        PageLine::Page {
            number,
            title: title.into(),
            detail: detail.into(),
            words: words.into(),
        }
    }

    const NOVEL: &str = "A novel by E. Marini\n\n# Prologue\n\nFog.\n\n***\n\nMore fog.\n\n# Part One: The Coast\n\n## Chapter 1: The Customs Shed\n\nOne two three.\n\n- a\n- b\n\n## Chapter 2\n\nThe snow came early that year, and with it the first of the wolves.\n";

    #[test]
    fn the_pages_have_their_number_sections_and_words() {
        let found = found(NOVEL);
        let outline = found.pages.outline();
        assert_eq!(
            page_lines(&outline),
            [
                page(
                    None,
                    "Text Before the First Chapter",
                    "“A novel by E. Marini”",
                    "5 words"
                ),
                page(None, "Prologue", "2 sections", "3 words"),
                PageLine::Part {
                    name: "Part I".into(),
                    title: Some("The Coast".into())
                },
                page(Some(1), "The Customs Shed", "", "5 words"),
                page(
                    Some(2),
                    "“The snow came early that year, and with it…”",
                    "",
                    "14 words"
                ),
            ]
        );
        let heading = list_heading(found.found_by, &outline);
        assert_eq!(heading.title, "Pages Found");
        assert_eq!(
            heading.about,
            "From the headings: 1 part, 2 chapters, 5 sections, 27 words"
        );
    }

    #[test]
    fn a_text_that_is_not_divided_says_so() {
        let found = found("The snow.\n\n***\n\nIt melted.\n");
        let outline = found.pages.outline();
        let heading = list_heading(found.found_by, &outline);
        assert_eq!(heading.title, "No Chapters Found");
        assert_eq!(
            page_lines(&outline),
            [page(Some(1), "“The snow.”", "2 sections", "4 words")]
        );
        assert!(looks(&found, &outline).is_empty());
    }

    #[test]
    fn what_changed_says_where_and_what_was_left_out_reassures() {
        let table = "|a|b|\n|-|-|\n|c|d|\n";
        let text = format!(
            "# One\n\n{table}\n# Two\n\n- a\n\n![x](y.png)\n\n# Three\n\nx [y](https://example.org)\n\n# Four\n\n{table}"
        );
        let found = found(&text);
        let shown: Vec<(String, String)> = looks(&found, &found.pages.outline())
            .into_iter()
            .map(|look| (look.title, look.detail))
            .collect();
        let expected = [
            (
                "2 tables and 1 list became plain paragraphs",
                "In chapters 1, 2 and 4",
            ),
            (
                "1 picture was left out",
                "The file you chose stays as it is",
            ),
            (
                "1 link lost its address",
                "The words of the text are the same",
            ),
        ];
        assert_eq!(
            shown,
            expected.map(|(title, detail)| (title.to_owned(), detail.to_owned()))
        );
    }

    #[test]
    fn a_place_without_a_number_goes_by_its_name() {
        let found = found("# Prologue\n\n- a\n\n# One\n\n- b\n");
        let looks = looks(&found, &found.pages.outline());
        assert_eq!(looks[0].title, "2 lists became plain paragraphs");
        assert_eq!(looks[0].detail, "In Prologue and Chapter 1");
    }

    #[test]
    fn the_name_of_a_file_becomes_a_title() {
        assert_eq!(proposed_title("winter-notebook"), "Winter notebook");
        assert_eq!(proposed_title("il_faro__2"), "Il faro 2");
        assert_eq!(proposed_title("Low Water - draft"), "Low Water - draft");
        assert_eq!(proposed_title("Faro"), "Faro");
        assert_eq!(proposed_title("--"), "--");
    }

    #[test]
    fn a_long_opening_is_cut_after_a_word() {
        assert_eq!(shortened("Fog."), "Fog.");
        let long = "è".repeat(100);
        assert_eq!(shortened(&long).chars().count(), OPENING + 1);
    }
}
