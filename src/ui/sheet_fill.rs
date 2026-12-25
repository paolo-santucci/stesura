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
/// Both ends are cursor boxes widened by the space the line height adds around
/// a line, which is read above the first one. `None` while GTK has not laid the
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
    let top = first_y + gap;
    let leading = view.iter_location(start).y() - top;
    Some(f64::from(last.y() + last.height() + leading - top))
}

/// Gives every chapter but the last the space its blank paper needs, and
/// returns the blank below the last one, or `None` while that is not known.
///
/// `starts` holds the first character of every chapter, in order, and
/// `gap_above` answers the space above the paragraph at an iterator. Only what
/// changed is written, so a pass over a settled page starts no new layout.
pub(super) fn sync(
    view: &gtk::TextView,
    starts: &[gtk::TextIter],
    sizes: &FillSizes,
    gap_above: impl Fn(&gtk::TextIter) -> i32,
) -> Option<f64> {
    let buffer = view.buffer();
    let buffer_end = buffer.end_iter();
    let last_is_empty = starts.len() > 1 && starts.last() == Some(&buffer_end);
    let mut below_last = None;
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
        let blank = if f64::from(tops) >= sizes.min_height + sizes.chapter_gap {
            Some(0.0)
        } else {
            text_height(view, start, &end, gap_above(start))
                .map(|height| blank_below(height, sizes))
        };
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
        set_space_below(
            &buffer,
            index,
            &paragraph,
            next,
            (blank + gap).round() as i32,
        );
    }
    // Tags of chapters the book no longer has, and of the one that is now last.
    let mut index = starts.len().saturating_sub(1);
    while let Some(tag) = buffer.tag_table().lookup(&format!("{TAG_PREFIX}{index}")) {
        clear(&buffer, &tag);
        index += 1;
    }
    below_last
}

/// Puts the tag of chapter `index` on the paragraph from `from` to `to`, and
/// nowhere else, with `pixels` of space; no tag at all for no space.
fn set_space_below(
    buffer: &gtk::TextBuffer,
    index: usize,
    from: &gtk::TextIter,
    to: &gtk::TextIter,
    pixels: i32,
) {
    let table = buffer.tag_table();
    let name = format!("{TAG_PREFIX}{index}");
    let tag = match table.lookup(&name) {
        Some(tag) => tag,
        None if pixels == 0 => return,
        None => {
            // Added last, so it wins over the space of a scene break.
            let tag = gtk::TextTag::builder().name(&name).build();
            table.add(&tag);
            tag
        }
    };
    if pixels == 0 {
        clear(buffer, &tag);
        return;
    }
    if tag.pixels_below_lines() != pixels {
        tag.set_pixels_below_lines(pixels);
    }
    // Typing at the end of a paragraph spreads its tags over the new one.
    if !(from.starts_tag(Some(&tag)) && to.ends_tag(Some(&tag))) {
        clear(buffer, &tag);
        buffer.apply_tag(&tag, from, to);
    }
}

/// Takes `tag` off the buffer, one tagged run at a time: removing it from the
/// whole buffer at once would make GTK lay the whole book out again.
fn clear(buffer: &gtk::TextBuffer, tag: &gtk::TextTag) {
    let mut from = buffer.start_iter();
    // Each turn removes the first run left, so the search ends when none is.
    while from.has_tag(tag) || from.forward_to_tag_toggle(Some(tag)) {
        let mut to = from;
        to.forward_to_tag_toggle(Some(tag));
        buffer.remove_tag(tag, &from, &to);
        from = buffer.start_iter();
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
