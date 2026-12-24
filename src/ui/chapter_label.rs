//! How a chapter is named on screen.
//!
//! A chapter is numbered by its place in the book; the number is never stored.
//! The page shows the heading `Chapter 1` for an untitled chapter and
//! `Chapter 1 - How we start` for a titled one; the side panel, the corner
//! status and the Go to list show `1 - How we start` and, for an untitled
//! chapter, `Chapter 1`.

use gettextrs::gettext;

/// A title that names the chapter: `None` and an empty title are the same.
fn named(title: Option<&str>) -> Option<&str> {
    title.filter(|text| !text.trim().is_empty())
}

/// The heading of the chapter on its sheet. `number` starts at 1.
pub(super) fn heading(number: usize, title: Option<&str>) -> String {
    match named(title) {
        Some(_) => gettext("Chapter {number} - {title}"),
        None => gettext("Chapter {number}"),
    }
    .replace("{number}", &number.to_string())
    .replace("{title}", named(title).unwrap_or_default())
}

/// The chapter in a list: `1 - Title`, or `Chapter 1` when untitled.
pub(super) fn list_label(number: usize, title: Option<&str>) -> String {
    let Some(title) = named(title) else {
        return heading(number, None);
    };
    gettext("{number} - {title}")
        .replace("{number}", &number.to_string())
        .replace("{title}", title)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_untitled_chapter_is_just_chapter_and_its_number() {
        assert_eq!(heading(1, None), "Chapter 1");
        assert_eq!(heading(2, Some("")), "Chapter 2");
        assert_eq!(heading(3, Some("   ")), "Chapter 3");
    }

    #[test]
    fn a_titled_chapter_heading_is_chapter_number_dash_title() {
        assert_eq!(heading(1, Some("How we start")), "Chapter 1 - How we start");
        assert_eq!(
            heading(2, Some("Things get messy")),
            "Chapter 2 - Things get messy"
        );
    }

    #[test]
    fn the_list_shows_number_dash_title_and_chapter_number_when_untitled() {
        assert_eq!(list_label(1, Some("How we start")), "1 - How we start");
        assert_eq!(
            list_label(2, Some("Things get messy")),
            "2 - Things get messy"
        );
        assert_eq!(list_label(3, None), "Chapter 3");
        assert_eq!(list_label(4, Some("")), "Chapter 4");
    }

    #[test]
    fn a_title_that_contains_a_placeholder_is_kept_as_typed() {
        assert_eq!(heading(1, Some("{number}")), "Chapter 1 - {number}");
    }
}
