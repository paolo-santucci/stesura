//! The blank paper below a short chapter (bible 4.4 `page.min-height`).
//!
//! A sheet is at least as tall as the window less the desk above and below it.
//! The space between two sheets is the text layout itself (`sheet_geometry`
//! explains it), so the paper a short chapter leaves blank is space below its
//! last paragraph: one tag per short chapter, because a tag holds one size. The
//! last chapter has nothing below it, and an empty one has no character to tag:
//! its blank is the bottom margin of the view, which the caller sets. The same
//! tag carries the chapter gap of an empty last chapter, for the same reason.
//!
//! Two traps shape the measuring. GTK keeps the old height of a paragraph until
//! it lays it out again, so a height read right after a tag changed still holds
//! the old blank: the text is measured from its first and last cursor boxes,
//! which never contain it. And a paragraph that was never laid out has no height
//! at all: such a chapter is left alone until the view reports a new range.

use gtk::prelude::*;

use super::format_tags::line_space;
use super::paragraph_space;
use super::selection_rows::leading;

/// Name of the tag of one chapter; the number is its place in the book.
const TAG_PREFIX: &str = "sheet-fill-";

/// The sizes one pass works with, in pixels at the current zoom.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct FillSizes {
    /// Least height of a sheet.
    pub(super) min_height: f64,
    /// What a sheet adds to the height of its text, above and below together.
    pub(super) padding: f64,
    /// Space between the text of two chapters (`TagMetrics::chapter_gap_px`).
    pub(super) chapter_gap: f64,
}

/// What one pass found and did.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Filled {
    /// The blank below the last chapter, or `None` while that is not known.
    pub(super) below_last: Option<f64>,
    /// Whether every chapter was measured and had its blank already, so that no
    /// sheet moves after this pass.
    pub(super) is_settled: bool,
}

/// Blank paper below a text of `text_height`, or 0 when the sheet is tall enough.
pub(super) fn blank_below(text_height: f64, sizes: &FillSizes) -> f64 {
    (sizes.min_height - sizes.padding - text_height).max(0.0)
}

/// The tag that holds the blank at `iter`, if its paragraph has one.
pub(super) fn tag_at(iter: &gtk::TextIter) -> Option<gtk::TextTag> {
    iter.tags()
        .into_iter()
        .rev()
        .find(|tag| tag.name().is_some_and(|name| name.starts_with(TAG_PREFIX)))
}

/// Height of the text from `start` to `end`, the first and last places of a
/// chapter whose first paragraph carries `gap` pixels of space above it.
///
/// The end is a cursor box widened by the space the line height adds around a line. `None` while GTK has not laid the
/// chapter out.
pub(super) fn text_height(
    view: &gtk::TextView,
    start: &gtk::TextIter,
    end: &gtk::TextIter,
    gap: i32,
) -> Option<f64> {
    let (first_y, first_height) = view.line_yrange(start);
    if first_height == 0 || view.line_yrange(end).1 == 0 {
        return None;
    }
    let last = view.iter_location(end);
    let bottom = last.y() + last.height() + leading(view, end);
    Some(f64::from(bottom - (first_y + gap)))
}

/// Moves the chapter gap of the last chapter to where it belongs, after an edit of
/// text wrote its first character or took its last: under the chapter before, or
/// off it when the first paragraph has the gap itself.
///
/// [`sync`] would do it too, but only on an idle. Until then the gap would be there
/// twice or not at all, and GTK would scroll the page to make up for it.
///
/// `starts` are those of the last [`sync`]; `was_empty` tells whether the last
/// chapter was empty then. Returns whether it is empty now.
pub(super) fn pass_last_gap(
    buffer: &gtk::TextBuffer,
    starts: &[gtk::TextIter],
    was_empty: bool,
    chapter_gap: f64,
) -> bool {
    let [.., _, last] = starts else {
        return false;
    };
    let is_empty = *last == buffer.end_iter();
    if is_empty == was_empty {
        return is_empty;
    }
    let mut paragraph = *last;
    paragraph.backward_char();
    paragraph.set_line_offset(0);
    let name = format!("{TAG_PREFIX}{}", starts.len() - 2);
    let held = tag_at(&paragraph).map_or(0, |tag| tag.pixels_below_lines());
    let gap = chapter_gap.round() as i32;
    let pixels = if is_empty { held + gap } else { held - gap };
    paragraph_space::set_below(buffer, &name, &paragraph, last, pixels.max(0));
    is_empty
}

/// Gives every chapter but the last the space its blank paper needs, and
/// returns the blank below the last one, which the caller sets.
///
/// `starts` holds the first character of every chapter, in order, `gap_above`
/// answers the space above the paragraph at an iterator and `note_below` the space
/// a note takes under the text of a chapter, which is paper that is not blank.
/// Only what changed is written, so a pass over a settled page starts no new layout.
pub(super) fn sync(
    view: &gtk::TextView,
    starts: &[gtk::TextIter],
    sizes: &FillSizes,
    gap_above: impl Fn(&gtk::TextIter) -> i32,
    note_below: impl Fn(usize) -> i32,
) -> Filled {
    let buffer = view.buffer();
    let buffer_end = buffer.end_iter();
    let last_is_empty = starts.len() > 1 && starts.last() == Some(&buffer_end);
    let mut below_last = None;
    let mut is_settled = true;
    // One pass over the chapters: measure each, then set the tag it owns.
    for (index, start) in starts.iter().enumerate() {
        let next = starts.get(index + 1);
        let end = next.map_or(buffer_end, |next| {
            let mut end = *next;
            end.backward_char();
            end
        });
        // The tops of the first and last paragraphs hold no blank, so a long
        // chapter is told from them alone, without laying out a line.
        let tops = view.line_yrange(&end).0 - view.line_yrange(start).0;
        let note = f64::from(note_below(index));
        let blank = if f64::from(tops) >= sizes.min_height + sizes.chapter_gap {
            Some(0.0)
        } else {
            text_height(view, start, &end, gap_above(start))
                .map(|height| blank_below(height + note, sizes))
        };
        is_settled &= blank.is_some();
        let Some(next) = next else {
            below_last = blank;
            continue;
        };
        let Some(blank) = blank else {
            continue;
        };
        let above_empty_last = last_is_empty && index + 2 == starts.len();
        let gap = if above_empty_last {
            sizes.chapter_gap
        } else {
            0.0
        };
        let mut paragraph = end;
        paragraph.set_line_offset(0);
        let space = (blank + gap + note).round() as i32;
        // The tag takes the place of the one that has the space of the line itself.
        let space = if space == 0 {
            0
        } else {
            space + line_space(&end)
        };
        let is_written = paragraph_space::set_below(
            &buffer,
            &format!("{TAG_PREFIX}{index}"),
            &paragraph,
            next,
            space,
        );
        is_settled &= !is_written;
    }
    // Tags of chapters the book no longer has, and of the one that is now last.
    let mut index = starts.len().saturating_sub(1);
    while let Some(tag) = buffer.tag_table().lookup(&format!("{TAG_PREFIX}{index}")) {
        is_settled &= !paragraph_space::clear(&buffer, &tag);
        index += 1;
    }
    Filled {
        below_last,
        is_settled,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZES: FillSizes = FillSizes {
        min_height: 700.0,
        padding: 300.0,
        chapter_gap: 350.0,
    };

    #[test]
    fn a_short_text_leaves_the_rest_of_the_least_height_blank() {
        assert_eq!(blank_below(30.0, &SIZES), 370.0);
    }

    #[test]
    fn a_text_as_tall_as_the_sheet_or_taller_leaves_no_blank() {
        assert_eq!(blank_below(400.0, &SIZES), 0.0);
        assert_eq!(blank_below(4000.0, &SIZES), 0.0);
    }

    #[test]
    fn a_window_lower_than_the_paddings_asks_for_nothing() {
        let low = FillSizes {
            min_height: -20.0,
            ..SIZES
        };
        assert_eq!(blank_below(30.0, &low), 0.0);
    }
}
