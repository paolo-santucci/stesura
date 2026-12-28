//! What the exported files, the preview and their messages say (FR-29, TIT-04).
//!
//! The words are chosen from the kind of an error alone: the messages of the
//! compiler and of the system can hold paths and pieces of the book, so they are
//! never shown (FR-66). No GTK type is used, so the tests need no display.

use gettextrs::gettext;
use stesura_core::export::{ChapterHeading, ExportError};
use stesura_core::page_kind::PageRole;

use super::chapter_label;

/// The longest name suggested for a file, in bytes, extension not counted. File
/// systems stop at 255.
const FILE_NAME_BYTES: usize = 200;

/// The heading of each page of the book; `titles` holds one entry per page, in
/// the order of `roles`.
///
/// A page that shows nothing over its text has no bookmark.
pub(super) fn headings(roles: &[PageRole], titles: &[Option<String>]) -> Vec<ChapterHeading> {
    roles
        .iter()
        .zip(titles)
        .map(|(role, title)| {
            let heading = chapter_label::heading(*role, title.as_deref());
            ChapterHeading {
                bookmark: chapter_label::entry(*role, title.as_deref()),
                number: heading.number,
                title: heading.title,
            }
        })
        .collect()
}

/// What the file of one chapter is called, extension not counted: the book, then the
/// chapter by its place in it. `role` and `title` are those of the chapter.
pub(super) fn chapter_file_title(book: &str, role: PageRole, title: Option<&str>) -> String {
    let page = chapter_label::entry(role, title).unwrap_or_else(|| chapter_label::name(role));
    format!("{book} – {page}")
}

/// The name suggested for the file of the text called `title`: the title without what
/// a file name cannot hold, and the `extension` of its format.
pub(super) fn file_name(title: &str, extension: &str) -> String {
    let mut name = String::new();
    // Copies the title until the name is full.
    for character in title.chars() {
        let kept = if character == '/' || character.is_control() {
            ' '
        } else {
            character
        };
        if name.len() + kept.len_utf8() > FILE_NAME_BYTES {
            break;
        }
        name.push(kept);
    }
    // A leading dot would hide the file.
    let name = name.trim().trim_start_matches('.').trim_start();
    if name.is_empty() {
        return format!("{}.{extension}", gettext("Untitled book"));
    }
    format!("{name}.{extension}")
}

/// Why there is no file or no preview, in one or two sentences.
pub(super) fn failure(error: &ExportError) -> String {
    match error {
        ExportError::Cancelled => gettext("The work was stopped."),
        ExportError::TimedOut => gettext("Composing the pages took too long and was stopped."),
        ExportError::Start(_) => {
            gettext("The part of Stesura that composes the pages could not start.")
        }
        ExportError::Compiler(_) => gettext("The pages of this book could not be composed."),
        ExportError::Working(_) => gettext(
            "The temporary files could not be written or read. Check that the disk is not full.",
        ),
        ExportError::DestinationExists => gettext(
            "A file with this name appeared after you chose it. It was left as it is. Choose the name again to replace it.",
        ),
        ExportError::Destination(_) => gettext(
            "The file could not be written there. Check that the folder still exists, that you can write in it and that the disk is not full.",
        ),
        ExportError::PageCount { pages, least, .. } if pages < least => gettext(
            "The printer takes a paperback of at least {least} pages, and this book has {pages}.",
        )
        .replace("{least}", &least.to_string())
        .replace("{pages}", &pages.to_string()),
        ExportError::PageCount { pages, most, .. } => gettext(
            "The printer takes at most {most} pages on this paper, and this book has {pages}. Choose a larger size or the other paper.",
        )
        .replace("{most}", &most.to_string())
        .replace("{pages}", &pages.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io;
    use stesura_core::page_kind::{page_roles, ChapterKind};

    #[test]
    fn a_chapter_has_its_number_in_words_and_a_bookmark_with_the_title() {
        let roles = page_roles([ChapterKind::Chapter; 2], false);
        let found = headings(&roles, &[Some("The Ferry".to_owned()), None]);

        assert_eq!(found[0].number.as_deref(), Some("Chapter One"));
        assert_eq!(found[0].title.as_deref(), Some("The Ferry"));
        assert_eq!(found[0].bookmark.as_deref(), Some("Chapter 1 – The Ferry"));
        assert_eq!(found[1].number.as_deref(), Some("Chapter Two"));
        assert_eq!(found[1].title, None);
        assert_eq!(found[1].bookmark.as_deref(), Some("Chapter 2"));
    }

    #[test]
    fn a_page_without_a_heading_has_no_bookmark() {
        let kinds = [ChapterKind::Dedication, ChapterKind::Contents];
        let roles = page_roles(kinds.into_iter().chain([ChapterKind::Chapter]), false);
        let found = headings(&roles, &[None, None, None]);

        assert_eq!(found[0].bookmark, None);
        assert_eq!(found[1].bookmark.as_deref(), Some("Contents"));
        // The only chapter of the story, without a title.
        assert_eq!((&found[2].bookmark, &found[2].number), (&None, &None));
    }

    #[test]
    fn the_file_name_is_the_title_without_what_a_name_cannot_hold() {
        assert_eq!(file_name("Il ponte", "pdf"), "Il ponte.pdf");
        assert_eq!(file_name("Uno/due\ntre", "epub"), "Uno due tre.epub");
        assert_eq!(file_name("...", "pdf"), "Untitled book.pdf");
        assert_eq!(file_name(" .hidden", "pdf"), "hidden.pdf");
        assert_eq!(file_name("Perché? 🌉", "pdf"), "Perché? 🌉.pdf");
    }

    #[test]
    fn the_file_of_a_chapter_names_the_book_and_the_chapter() {
        let kinds = [
            ChapterKind::Prologue,
            ChapterKind::Chapter,
            ChapterKind::Chapter,
        ];
        let roles = page_roles(kinds, false);
        let name = |index: usize, title| chapter_file_title("Il ponte", roles[index], title);

        assert_eq!(name(0, None), "Il ponte – Prologue");
        assert_eq!(name(1, None), "Il ponte – Chapter 1");
        assert_eq!(
            name(2, Some("The Ferry")),
            "Il ponte – Chapter 2 – The Ferry"
        );
        // The only chapter of a story has no number on its page.
        let alone = page_roles([ChapterKind::Chapter], false)[0];
        assert_eq!(
            chapter_file_title("Il ponte", alone, None),
            "Il ponte – Chapter 1"
        );
    }

    #[test]
    fn a_long_title_gives_a_name_the_file_system_takes() {
        let name = file_name(&"è".repeat(300), "pdf");

        assert!(
            name.len() <= FILE_NAME_BYTES + ".pdf".len(),
            "{}",
            name.len()
        );
        assert!(name.starts_with('è') && name.ends_with("è.pdf"));
    }

    #[test]
    fn a_paperback_too_short_or_too_long_says_by_how_much() {
        let text = |pages| {
            failure(&ExportError::PageCount {
                pages,
                least: 24,
                most: 776,
            })
        };
        assert!(text(18).contains("at least 24 pages, and this book has 18"));
        assert!(text(800).contains("at most 776 pages on this paper, and this book has 800"));
    }

    #[test]
    fn a_failure_never_repeats_the_words_of_the_system_or_the_compiler() {
        let secret = "/home/someone/book.typ: secret";
        for error in [
            ExportError::Start(io::Error::other(secret)),
            ExportError::Compiler(secret.to_owned()),
            ExportError::Working(io::Error::other(secret)),
            ExportError::Destination(io::Error::other(secret)),
            ExportError::DestinationExists,
            ExportError::TimedOut,
            ExportError::Cancelled,
        ] {
            let text = failure(&error);
            assert!(!text.is_empty() && !text.contains("secret"), "{text}");
        }
    }
}
