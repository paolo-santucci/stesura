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
    let Some(title) = &heading.title else {
        return;
    };
    // The title starts after the number and the line break.
    let title_start = heading.number.len() + 1;
    let byte = |scalar: usize| {
        let mut starts = title.char_indices().map(|(start, _)| start);
        title_start + starts.nth(scalar).unwrap_or(title.len())
    };
    let channel = |value: f32| (value * f32::from(u16::MAX)).round() as u16;
    for mark in marks {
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
            attribute.set_start_index(u32::try_from(byte(mark.range.start)).unwrap_or(u32::MAX));
            attribute.set_end_index(u32::try_from(byte(mark.range.end)).unwrap_or(u32::MAX));
            attributes.insert(attribute);
        }
    }
}
