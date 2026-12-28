//! The words that Stesura adds to a paperback, and the names of its two files (EXP-05,
//! EXP-06). No GTK type is used, so the tests need no display.

use std::path::{Path, PathBuf};

use gettextrs::gettext;
use stesura_core::export::BackPage;

use super::export_page::file_title;
use super::output_text::file_name;

/// The whole notice, of which the page of the dialog shows the start.
pub(super) fn fiction_notice() -> String {
    gettext(
        "This is a work of fiction. Names, characters, places and events are imagined or used fictitiously. Any resemblance to real people, living or dead, or to real events is a coincidence.",
    )
}

/// The page after the story that asks the reader for a review of `title`.
pub(super) fn review_page(title: &str) -> BackPage {
    BackPage {
        title: None,
        lines: vec![
            gettext("Thank you for reading “{title}”.").replace("{title}", title),
            gettext("If you liked it, write a few lines about it where you bought it: a review helps other readers to find it."),
        ],
    }
}

/// The last page, with the other titles and the links of `author`; `None` when there is
/// nothing to say.
pub(super) fn author_page(author: Option<&str>, also_by: &str, links: &str) -> Option<BackPage> {
    let titles = titles(also_by);
    let links: Vec<String> = links
        .split(|c: char| c.is_whitespace() || c == ',' || c == ';')
        .filter(|link| !link.is_empty())
        .map(str::to_owned)
        .collect();
    let author = author.filter(|author| !author.is_empty());
    let title = match (author, titles.is_empty()) {
        (Some(author), false) => Some(gettext("Also by {author}").replace("{author}", author)),
        (Some(author), true) => Some(author.to_owned()),
        (None, false) => Some(gettext("Other Books")),
        (None, true) => None,
    };
    if titles.is_empty() && links.is_empty() {
        return None;
    }
    let mut lines = titles;
    if !lines.is_empty() && !links.is_empty() {
        // An empty line between the two, which a space alone would not make.
        lines.push("\u{a0}".to_owned());
    }
    lines.extend(links);
    Some(BackPage { title, lines })
}

/// The titles in one line, as [`titles`] reads them again: between commas, or between
/// semicolons when a title has a comma of its own.
pub(super) fn one_line(titles: &[String]) -> String {
    let has_comma = titles.iter().any(|title| title.contains(','));
    titles.join(if has_comma { "; " } else { ", " })
}

fn titles(line: &str) -> Vec<String> {
    let mark = if line.contains(';') { ';' } else { ',' };
    line.split(mark)
        .map(str::trim)
        .filter(|title| !title.is_empty())
        .map(str::to_owned)
        .collect()
}

/// Where the inside pages and the cover of `title` go in `folder`: two names that belong
/// together and that nothing there has.
pub(super) fn free_places(folder: &Path, title: &str) -> [PathBuf; 2] {
    let parts = [gettext("Inside Pages"), gettext("Cover")];
    let mut number = 1;
    // Ends at the first number that neither file has; a folder has finitely many.
    loop {
        let places = parts.each_ref().map(|part| {
            let part = if number == 1 {
                part.clone()
            } else {
                format!("{part} {number}")
            };
            folder.join(file_name(&file_title(title, &part), "pdf"))
        });
        // A link that leads nowhere is something that is there too.
        let is_free = |place: &PathBuf| place.symlink_metadata().is_err();
        if places.iter().all(is_free) {
            return places;
        }
        number += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn the_titles_and_the_links_are_a_line_each() {
        let page = author_page(
            Some("E. Marini"),
            "Winter Orchard, A Map of Small Hours",
            "emarini.example.org  @emarini",
        );
        let page = page.unwrap();
        assert_eq!(page.title.as_deref(), Some("Also by E. Marini"));
        assert_eq!(
            page.lines,
            [
                "Winter Orchard",
                "A Map of Small Hours",
                "\u{a0}",
                "emarini.example.org",
                "@emarini"
            ]
        );
    }

    #[test]
    fn an_author_with_links_alone_names_the_page() {
        let title = |author| author_page(author, " , ", "a.example").unwrap().title;
        assert_eq!(title(Some("E. Marini")).as_deref(), Some("E. Marini"));
        assert_eq!(title(None), None);
        assert_eq!(author_page(Some("E. Marini"), "", " "), None);
    }

    #[test]
    fn a_title_with_a_comma_comes_back_whole() {
        let own = ["Night, Again".to_owned(), "Salt".to_owned()];
        assert_eq!(one_line(&own), "Night, Again; Salt");
        assert_eq!(titles(&one_line(&own)), own);
        assert_eq!(one_line(&own[1..]), "Salt");
    }

    #[test]
    fn the_two_files_never_take_a_name_that_is_there() {
        let root = tempfile::tempdir().unwrap();
        let names =
            || free_places(root.path(), "A/B").map(|path| path.file_name().unwrap().to_owned());
        assert_eq!(names(), ["A B – Inside Pages.pdf", "A B – Cover.pdf"]);
        fs::write(root.path().join("A B – Cover.pdf"), "old").unwrap();
        assert_eq!(names(), ["A B – Inside Pages 2.pdf", "A B – Cover 2.pdf"]);
    }
}
