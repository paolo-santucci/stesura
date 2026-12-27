//! Placing measured lines on pages, one after the other.

use std::ops::Range;

/// One visual line, as its caller measured it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    /// The text of the line, in the caller's offsets, delimiters included. An
    /// empty range is a line with no text that still needs a place for the caret.
    pub source: Range<usize>,
    /// Height in the caller's unit, with the space above and below the line.
    pub height: i32,
    /// The room the line needs on its page: its height, or more when the lines after
    /// it have to be on the same page. More than a page has counts as a page.
    pub room: i32,
}

impl Line {
    /// A line that needs no more room than its height.
    #[must_use]
    pub fn new(source: Range<usize>, height: i32) -> Self {
        Self {
            source,
            height,
            room: height,
        }
    }
}

/// One line on its page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlacedLine {
    /// The text of the line, as in [`Line::source`].
    pub source: Range<usize>,
    /// Zero-based page.
    pub page: usize,
    /// Distance of the top of the line from the top of the text area.
    pub y: i32,
    /// Height, as in [`Line::height`].
    pub height: i32,
    /// Room, as in [`Line::room`].
    pub room: i32,
}

/// Why a list of lines has no layout.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LayoutError {
    /// The text area of the page has no height.
    EmptyPage,
    /// A line has no height, or more than a page has.
    LineHeight,
    /// The lines leave out, repeat or run past some of the text.
    Coverage,
}

impl std::fmt::Display for LayoutError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::EmptyPage => "the page has no room for text",
            Self::LineHeight => "a line does not fit on a page",
            Self::Coverage => "the lines do not cover the text exactly",
        })
    }
}

impl std::error::Error for LayoutError {}

/// Checks that `lines` cover a text of `text_len` in order and that each fits on
/// a page whose text area is `body` high.
pub(super) fn check(lines: &[Line], text_len: usize, body: i32) -> Result<(), LayoutError> {
    if body <= 0 {
        return Err(LayoutError::EmptyPage);
    }
    let mut covered = 0;
    for line in lines {
        if line.source.start != covered || line.source.end < covered {
            return Err(LayoutError::Coverage);
        }
        if line.height <= 0 || line.height > body {
            return Err(LayoutError::LineHeight);
        }
        covered = line.source.end;
    }
    if covered != text_len {
        return Err(LayoutError::Coverage);
    }
    Ok(())
}

/// Where the next line goes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Pen {
    pub(super) page: usize,
    pub(super) y: i32,
}

impl Pen {
    /// The place just under `line`.
    pub(super) fn after(line: &PlacedLine) -> Self {
        Self {
            page: line.page,
            y: line.y + line.height,
        }
    }

    /// This place, or the top of the next page when the room of `line` is not here.
    pub(super) fn with_room_for(self, line: &Line, body: i32) -> Self {
        let room = line.room.max(line.height).min(body);
        if self.y > body - room {
            return Self {
                page: self.page + 1,
                y: 0,
            };
        }
        self
    }

    /// `line` at this place.
    pub(super) fn place(self, line: &Line) -> PlacedLine {
        PlacedLine {
            source: line.source.clone(),
            page: self.page,
            y: self.y,
            height: line.height,
            room: line.room,
        }
    }
}

/// The side of an open book.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    /// The left page.
    Left,
    /// The right page.
    Right,
}

/// The spread and the side of a zero-based `page`. The first page is alone on
/// the right, as in a printed book.
#[must_use]
pub fn facing_position(page: usize) -> (usize, Side) {
    let side = if page.is_multiple_of(2) {
        Side::Right
    } else {
        Side::Left
    };
    (page.div_ceil(2), side)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn facing_pages_follow_book_order() {
        assert_eq!(facing_position(0), (0, Side::Right));
        assert_eq!(facing_position(1), (1, Side::Left));
        assert_eq!(facing_position(2), (1, Side::Right));
        assert_eq!(facing_position(3), (2, Side::Left));
    }

    #[test]
    fn lines_that_do_not_fit_or_leave_gaps_are_refused() {
        let line = |source: Range<usize>, height| Line::new(source, height);
        assert_eq!(
            check(&[line(0..2, 41)], 2, 40),
            Err(LayoutError::LineHeight)
        );
        assert_eq!(check(&[line(0..2, 0)], 2, 40), Err(LayoutError::LineHeight));
        assert_eq!(check(&[line(1..2, 20)], 2, 40), Err(LayoutError::Coverage));
        assert_eq!(check(&[line(0..3, 20)], 2, 40), Err(LayoutError::Coverage));
        assert_eq!(check(&[], 2, 40), Err(LayoutError::Coverage));
        assert_eq!(check(&[], 0, 0), Err(LayoutError::EmptyPage));
        assert_eq!(check(&[], 0, 40), Ok(()));
    }
}
