//! The caret of Vim's Normal and Visual modes: a block over a character, with the
//! character in the colour of the paper (EDT-09; bible 6.10, mockups 38 and 39).
//!
//! Between two letters the thin caret says where the next word goes. In these modes a
//! key acts on a character, and the block says on which.
//!
//! The surface paints the page once and this module paints the cell of the character
//! again over it, with ink and paper swapped. So the letter keeps its font, whatever
//! formatting it has, and no tag is written in the text.

use std::ops::Range;

use gtk::prelude::*;
use gtk::{graphene, gsk};

use super::manuscript_view::gdk_colour;
use super::page_theme::PageTheme;

/// The width of the block where there is no character, in ems of the text: about that
/// of a letter.
const EMPTY_EM: f64 = 0.5;

/// The character under the block: its two ends, which are one place at the end of a
/// line. The end of a selection is after its last character, and the block is on it.
pub(super) fn cell(buffer: &gtk::TextBuffer) -> (gtk::TextIter, gtk::TextIter) {
    let mut start = buffer.iter_at_mark(&buffer.get_insert());
    let selected = buffer.selection_bounds();
    if selected.is_some_and(|(_, end)| end == start) {
        start.backward_cursor_position();
    }
    let mut end = start;
    if !end.ends_line() {
        end.forward_cursor_position();
    }
    (start, end)
}

/// What is left to paint of the selection `selected` beside the block over `cell`,
/// which is at one of its ends.
pub(super) fn beside(selected: Range<i32>, cell: Range<i32>) -> Range<i32> {
    if cell.start <= selected.start {
        cell.end.max(selected.start)..selected.end
    } else {
        selected.start..cell.start
    }
}

/// The width of the block over a character `width` wide, at `scale` times the size of
/// the page.
pub(super) fn width(width: f64, theme: &PageTheme, scale: f64) -> f64 {
    if width >= 1.0 {
        width
    } else {
        EMPTY_EM * theme.body_px * scale
    }
}

/// Paints `page` again inside `cell`, with the ink and the paper of `theme` swapped.
pub(super) fn paint(
    snapshot: &gtk::Snapshot,
    page: &gsk::RenderNode,
    cell: &graphene::Rect,
    theme: &PageTheme,
) {
    // Each part of a colour becomes the sum of the two less itself, so ink becomes
    // paper, paper becomes ink, and the soft edge of a letter stays as soft.
    let swap = graphene::Matrix::from_float([
        -1.0, 0.0, 0.0, 0.0, //
        0.0, -1.0, 0.0, 0.0, //
        0.0, 0.0, -1.0, 0.0, //
        0.0, 0.0, 0.0, 1.0,
    ]);
    let (ink, sheet) = (gdk_colour(theme.ink), gdk_colour(theme.sheet));
    let sum = graphene::Vec4::new(
        ink.red() + sheet.red(),
        ink.green() + sheet.green(),
        ink.blue() + sheet.blue(),
        0.0,
    );
    snapshot.push_clip(cell);
    snapshot.push_color_matrix(&swap, &sum);
    snapshot.append_node(page);
    snapshot.pop();
    snapshot.pop();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_block_takes_the_end_of_the_selection_it_stands_on() {
        assert_eq!(beside(10..20, 19..20), 10..19);
        assert_eq!(beside(10..20, 10..11), 11..20);
        assert_eq!(beside(10..11, 10..11), 11..11);
        // The line feed of an empty line: the block has no character.
        assert_eq!(beside(10..11, 10..10), 10..11);
    }

    #[test]
    fn a_place_with_no_character_has_a_block_too() {
        let theme = PageTheme::paper();
        assert_eq!(width(9.0, &theme, 1.0), 9.0);
        assert_eq!(width(0.0, &theme, 2.0), theme.body_px);
    }
}
