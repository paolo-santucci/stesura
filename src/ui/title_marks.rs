//! The hits of a search in the titles of the chapters (`mark.search-hit`).
//!
//! A title is a label over the page and no part of the text buffer, so its hits
//! cannot be text tags: they are attributes of the label. The continuous view and
//! the page views both draw them with [`add_to`].

use std::collections::HashMap;
use std::ops::Range;

use gtk::pango;
use uuid::Uuid;

use super::chapter_label::Heading;
use super::page_theme::{search_hit_look, PageTheme};

/// One hit in a title.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct TitleMark {
    /// In Unicode scalars of the title.
    pub(super) range: Range<usize>,
    /// The hit the author is at.
    pub(super) current: bool,
}

/// The hits of each chapter that has some in its title.
pub(super) type TitleMarks = HashMap<Uuid, Vec<TitleMark>>;

/// Adds `marks` to the attributes of the label that shows [`Heading::text`].
pub(super) fn add_to(
    attributes: &pango::AttrList,
    heading: &Heading,
    marks: &[TitleMark],
    theme: &PageTheme,
) {
    let channel = |value: f32| (value * f32::from(u16::MAX)).round() as u16;
    for mark in marks {
        let Some(bytes) = title_bytes(heading, &mark.range) else {
            continue;
        };
        let look = search_hit_look(theme, mark.current);
        let colour = look.background;
        let (red, green, blue) = (
            channel(colour.red()),
            channel(colour.green()),
            channel(colour.blue()),
        );
        let mut added: Vec<pango::Attribute> = vec![
            pango::AttrColor::new_background(red, green, blue).into(),
            pango::AttrInt::new_background_alpha(channel(colour.alpha())).into(),
        ];
        if let Some(ink) = look.ink {
            let (red, green, blue) = (
                channel(ink.red()),
                channel(ink.green()),
                channel(ink.blue()),
            );
            added.push(pango::AttrColor::new_foreground(red, green, blue).into());
        }
        for mut attribute in added {
            attribute.set_start_index(u32::try_from(bytes.start).unwrap_or(u32::MAX));
            attribute.set_end_index(u32::try_from(bytes.end).unwrap_or(u32::MAX));
            attributes.insert(attribute);
        }
    }
}

/// Where the scalars `range` of the title are in the bytes of [`Heading::text`].
/// `None` for a page that shows no title.
fn title_bytes(heading: &Heading, range: &Range<usize>) -> Option<Range<usize>> {
    let title = heading.title.as_ref()?;
    // The title is the last line, after the number of the pages that have one.
    let first = heading.text().len() - title.len();
    let byte = |scalar: usize| {
        let mut starts = title.char_indices().map(|(start, _)| start);
        first + starts.nth(scalar).unwrap_or(title.len())
    };
    Some(byte(range.start)..byte(range.end))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn marked(number: Option<&str>, title: &str, range: Range<usize>) -> String {
        let heading = Heading {
            number: number.map(str::to_owned),
            title: Some(title.to_owned()),
        };
        let bytes = title_bytes(&heading, &range).expect("a title");
        heading.text()[bytes].to_owned()
    }

    #[test]
    fn a_hit_in_a_title_is_marked_with_and_without_a_number_over_it() {
        assert_eq!(marked(Some("Chapter One"), "Perché no", 7..9), "no");
        // The only chapter of a story, or an unnumbered one, has its title alone.
        assert_eq!(marked(None, "Perché no", 7..9), "no");
    }

    #[test]
    fn a_page_without_a_title_has_no_place_for_a_mark() {
        assert_eq!(title_bytes(&Heading::default(), &(0..2)), None);
    }
}
