//! What the PDF, the preview and their messages say (FR-29, TIT-04).
//!
//! The words are chosen from the kind of an error alone: the messages of the
//! compiler and of the system can hold paths and pieces of the book, so they are
//! never shown (FR-66). No GTK type is used, so the tests need no display.

use gettextrs::gettext;
use stesura_core::export::{ChapterHeading, ExportError};

use super::chapter_label;

/// The longest name suggested for a file, in bytes, extension not counted. File
/// systems stop at 255.
const FILE_NAME_BYTES: usize = 200;

/// The heading of each chapter of the book; `titles` holds one entry per chapter.
pub(super) fn headings(titles: &[Option<String>]) -> Vec<ChapterHeading> {
    titles
        .iter()
        .zip(1..)
        .map(|(title, number)| {
            let heading = chapter_label::heading(number, title.as_deref());
            let numbered = chapter_label::numbered(number);
            let bookmark = match &heading.title {
                Some(title) => format!("{numbered} – {title}"),
                None => numbered,
            };
            ChapterHeading {
                bookmark,
                number: heading.number,
                title: heading.title,
            }
        })
        .collect()
}

/// The name suggested for the PDF of the book `title`: the title without what a
/// file name cannot hold.
pub(super) fn file_name(title: &str) -> String {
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
        return format!("{}.pdf", gettext("Untitled book"));
    }
    format!("{name}.pdf")
}

/// Why there is no PDF or no preview, in one or two sentences.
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
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io;

    #[test]
    fn a_chapter_has_its_number_in_words_and_a_bookmark_with_the_title() {
        let found = headings(&[Some("The Ferry".to_owned()), None]);

        assert_eq!(found[0].number, "Chapter One");
        assert_eq!(found[0].title.as_deref(), Some("The Ferry"));
        assert_eq!(found[0].bookmark, "Chapter 1 – The Ferry");
        assert_eq!(found[1].number, "Chapter Two");
        assert_eq!(found[1].title, None);
        assert_eq!(found[1].bookmark, "Chapter 2");
    }

    #[test]
    fn the_file_name_is_the_title_without_what_a_name_cannot_hold() {
        assert_eq!(file_name("Il ponte"), "Il ponte.pdf");
        assert_eq!(file_name("Uno/due\ntre"), "Uno due tre.pdf");
        assert_eq!(file_name("..."), "Untitled book.pdf");
        assert_eq!(file_name(" .hidden"), "hidden.pdf");
        assert_eq!(file_name("Perché? 🌉"), "Perché? 🌉.pdf");
    }

    #[test]
    fn a_long_title_gives_a_name_the_file_system_takes() {
        let name = file_name(&"è".repeat(300));

        assert!(
            name.len() <= FILE_NAME_BYTES + ".pdf".len(),
            "{}",
            name.len()
        );
        assert!(name.starts_with('è') && name.ends_with("è.pdf"));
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
