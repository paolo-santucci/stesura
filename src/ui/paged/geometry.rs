//! Where the pages lie on the desk (UX-09, bible 4.4).
//!
//! Page units are the pixels of a page at zoom 1; desk units are the pixels of the
//! window, from the top left of the desk. A [`Desk`] turns one into the other.

use std::ops::Range;

use stesura_core::layout::{facing_position, Side};
use stesura_core::page_format::PageFormat;

/// Desk between two sheets, and around them, at zoom 1.
pub(super) const SHEET_GAP: f64 = 28.0;
/// Desk kept at each side of the sheets in a narrow window (`page.pad-x` there).
const SIDE_GAP: f64 = 24.0;
/// The smallest the pages get to fit in the window, relative to the zoom. A
/// narrower window scrolls to the side.
const SMALLEST_FIT: f64 = 0.5;
/// Margin of a page, on every side, as a part of the sheet's width.
const MARGIN_RATIO: f64 = 0.12;

/// How many pages are side by side.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Spread {
    /// One page under the other.
    #[default]
    Single,
    /// Two pages, as in an open book: the first is alone on the right.
    Facing,
}

/// The size of a page, in page units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct PageSize {
    pub(super) width: f64,
    pub(super) height: f64,
    /// The same on the four sides.
    pub(super) margin: f64,
}

impl PageSize {
    /// A page `width` wide, of the shape of `format`.
    pub(super) fn new(width: f64, format: PageFormat) -> Self {
        Self {
            width,
            height: width * format.height_ratio(),
            margin: width * MARGIN_RATIO,
        }
    }

    /// Width of the text.
    pub(super) fn body_width(&self) -> f64 {
        self.width - 2.0 * self.margin
    }

    /// Height of the text.
    pub(super) fn body_height(&self) -> f64 {
        self.height - 2.0 * self.margin
    }
}

/// A rectangle in desk units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Area {
    pub(super) x: f64,
    pub(super) y: f64,
    pub(super) width: f64,
    pub(super) height: f64,
}

/// The pages laid out in a window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Desk {
    spread: Spread,
    page: PageSize,
    /// Pixels of the window for one page unit.
    scale: f64,
    width: f64,
}

impl Desk {
    /// The desk of a window `viewport` wide. At zoom 1 the pages that are side by
    /// side fit in it, as long as that takes no less than half their size.
    pub(super) fn new(spread: Spread, page: PageSize, zoom: f64, viewport: f64) -> Self {
        let mut desk = Self {
            spread,
            page,
            scale: 1.0,
            width: viewport,
        };
        let fit = (viewport - 2.0 * SIDE_GAP) / desk.row_width();
        desk.scale = zoom * fit.clamp(SMALLEST_FIT, 1.0);
        desk.width = viewport.max((desk.row_width() + 2.0 * SIDE_GAP) * desk.scale);
        desk
    }

    /// Pixels of the window for one page unit.
    pub(super) fn scale(&self) -> f64 {
        self.scale
    }

    /// Width of the desk: that of the window, or more when the pages need it.
    pub(super) fn width(&self) -> f64 {
        self.width
    }

    fn row_width(&self) -> f64 {
        match self.spread {
            Spread::Single => self.page.width,
            Spread::Facing => 2.0 * self.page.width + SHEET_GAP,
        }
    }

    /// Height from the top of a row of sheets to the top of the next.
    fn pitch(&self) -> f64 {
        (self.page.height + SHEET_GAP) * self.scale
    }

    /// The row of `page`, and whether it is the right one of two.
    fn place(&self, page: usize) -> (usize, bool) {
        match self.spread {
            Spread::Single => (page, false),
            Spread::Facing => {
                let (row, side) = facing_position(page);
                (row, side == Side::Right)
            }
        }
    }

    /// The first page of `row`; the row before the pages has none.
    fn first_of_row(&self, row: usize) -> usize {
        match self.spread {
            Spread::Single => row,
            Spread::Facing => (2 * row).saturating_sub(1),
        }
    }

    /// Height of the desk with `pages` pages on it.
    pub(super) fn height(&self, pages: usize) -> f64 {
        let rows = self.place(pages.saturating_sub(1)).0 + 1;
        rows as f64 * self.pitch() + SHEET_GAP * self.scale
    }

    /// The sheet of `page`.
    pub(super) fn sheet(&self, page: usize) -> Area {
        let (row, right) = self.place(page);
        let left = (self.width - self.row_width() * self.scale) / 2.0;
        let beside = if right {
            (self.page.width + SHEET_GAP) * self.scale
        } else {
            0.0
        };
        Area {
            x: left + beside,
            y: SHEET_GAP * self.scale + row as f64 * self.pitch(),
            width: self.page.width * self.scale,
            height: self.page.height * self.scale,
        }
    }

    /// The scroll value that has the sheet of `page` in the middle of a window of
    /// `height`, or at its top, below the gap, when the sheet is taller.
    pub(super) fn top_showing(&self, page: usize, height: f64) -> f64 {
        let sheet = self.sheet(page);
        let above = (height - sheet.height) / 2.0;
        sheet.y - above.max(SHEET_GAP * self.scale)
    }

    /// The pages whose rows meet `rows`, a range of desk heights.
    pub(super) fn pages_in(&self, rows: Range<f64>, pages: usize) -> Range<usize> {
        let row_at = |y: f64| (y / self.pitch()).floor().max(0.0) as usize;
        let start = self.first_of_row(row_at(rows.start)).min(pages);
        let end = self.first_of_row(row_at(rows.end) + 1).min(pages);
        start..end.max(start)
    }

    /// The page at a point, or the nearest one.
    pub(super) fn page_at(&self, x: f64, y: f64, pages: usize) -> usize {
        let last = pages.saturating_sub(1);
        let row = self.pages_in(y..y, pages);
        let Some(first) = row.clone().next() else {
            return last;
        };
        // The right page begins at the middle of the gap between the two.
        let gap = SHEET_GAP / 2.0 * self.scale;
        row.rev()
            .find(|page| x >= self.sheet(*page).x - gap)
            .unwrap_or(first)
    }

    /// A point of the desk, in page units from the top left of the text of `page`.
    pub(super) fn body_point(&self, page: usize, x: f64, y: f64) -> (f64, f64) {
        let sheet = self.sheet(page);
        (
            (x - sheet.x) / self.scale - self.page.margin,
            (y - sheet.y) / self.scale - self.page.margin,
        )
    }

    /// The top left of the text of `page` on the desk.
    pub(super) fn body_origin(&self, page: usize) -> (f64, f64) {
        let sheet = self.sheet(page);
        let margin = self.page.margin * self.scale;
        (sheet.x + margin, sheet.y + margin)
    }
}

/// The scroll value nearest to `value` that shows `from`..`to` in a window of
/// `height`. A place that was out of it keeps `margin` of the window free at the
/// edge it came from.
pub(super) fn reveal(value: f64, height: f64, from: f64, to: f64, margin: f64) -> f64 {
    if from >= value && to <= value + height {
        return value;
    }
    // A window too low for the margins shows the place alone.
    let room = (margin * height).min((height - (to - from)).max(0.0) / 2.0);
    if from < value {
        from - room
    } else {
        to + room - height
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE: PageSize = PageSize {
        width: 100.0,
        height: 150.0,
        margin: 10.0,
    };

    #[test]
    fn pages_have_the_shape_of_the_format_and_the_margins_of_the_bible() {
        let page = PageSize::new(720.0, PageFormat::In6x9);
        assert!((page.height - 1080.0).abs() < 1e-9);
        let page = PageSize::new(720.0, PageFormat::Cm135x215);
        assert!((page.height - 1146.7).abs() < 0.1);
        assert!((page.margin - 86.4).abs() < 1e-9);
        assert!((page.body_width() - 547.2).abs() < 1e-9);
        assert!((page.body_height() - 973.9).abs() < 0.1);
    }

    #[test]
    fn single_pages_are_centred_one_under_the_other() {
        let desk = Desk::new(Spread::Single, PAGE, 1.0, 300.0);
        let first = desk.sheet(0);
        assert_eq!((first.x, first.y), (100.0, 28.0));
        assert_eq!(desk.sheet(2).y, 28.0 + 2.0 * 178.0);
        assert_eq!(desk.height(3), 3.0 * 178.0 + 28.0);
    }

    #[test]
    fn the_first_facing_page_is_alone_on_the_right() {
        let desk = Desk::new(Spread::Facing, PAGE, 1.0, 500.0);
        let left = (500.0 - 228.0) / 2.0;
        assert_eq!((desk.sheet(0).x, desk.sheet(0).y), (left + 128.0, 28.0));
        assert_eq!((desk.sheet(1).x, desk.sheet(1).y), (left, 206.0));
        assert_eq!(desk.sheet(2).y, 206.0);
        assert_eq!(desk.height(1), 178.0 + 28.0);
        assert_eq!(desk.height(3), 2.0 * 178.0 + 28.0);
        assert_eq!(desk.height(4), 3.0 * 178.0 + 28.0);
    }

    #[test]
    fn a_narrow_window_makes_the_pages_smaller_down_to_half() {
        let fitted = Desk::new(Spread::Facing, PAGE, 1.0, 48.0 + 171.0);
        assert!((fitted.scale() - 0.75).abs() < 1e-9);
        assert_eq!(fitted.width(), 219.0);
        let narrow = Desk::new(Spread::Facing, PAGE, 1.0, 60.0);
        assert_eq!(narrow.scale(), 0.5);
        assert_eq!(narrow.width(), (228.0 + 48.0) * 0.5);
        // The zoom counts from the size that fits.
        assert_eq!(Desk::new(Spread::Single, PAGE, 2.0, 300.0).scale(), 2.0);
    }

    #[test]
    fn the_pages_in_a_window_are_those_whose_rows_meet_it() {
        let single = Desk::new(Spread::Single, PAGE, 1.0, 300.0);
        assert_eq!(single.pages_in(0.0..100.0, 5), 0..1);
        assert_eq!(single.pages_in(170.0..400.0, 5), 0..3);
        assert_eq!(single.pages_in(5000.0..5100.0, 5), 5..5);
        let facing = Desk::new(Spread::Facing, PAGE, 1.0, 500.0);
        assert_eq!(facing.pages_in(0.0..100.0, 5), 0..1);
        assert_eq!(facing.pages_in(0.0..200.0, 5), 0..3);
        assert_eq!(facing.pages_in(200.0..400.0, 4), 1..4);
    }

    #[test]
    fn a_point_finds_its_page_or_the_nearest() {
        let facing = Desk::new(Spread::Facing, PAGE, 1.0, 500.0);
        assert_eq!(facing.page_at(0.0, 0.0, 4), 0);
        assert_eq!(facing.page_at(0.0, 210.0, 4), 1);
        assert_eq!(facing.page_at(499.0, 210.0, 4), 2);
        assert_eq!(facing.page_at(499.0, 400.0, 4), 3);
        assert_eq!(facing.page_at(0.0, 9000.0, 4), 3);
        let (x, y) = facing.body_origin(2);
        assert_eq!(facing.body_point(2, x, y), (0.0, 0.0));
    }

    #[test]
    fn a_page_is_shown_in_the_middle_or_from_its_top_when_it_is_taller() {
        let desk = Desk::new(Spread::Single, PAGE, 1.0, 300.0);
        let sheet = desk.sheet(2);
        for (window, above) in [(250.0, 50.0), (150.0, SHEET_GAP), (80.0, SHEET_GAP)] {
            assert_eq!(sheet.y - desk.top_showing(2, window), above);
        }
    }

    #[test]
    fn a_place_in_sight_does_not_scroll_and_another_gets_a_margin() {
        assert_eq!(reveal(100.0, 200.0, 150.0, 170.0, 0.2), 100.0);
        assert_eq!(reveal(100.0, 200.0, 50.0, 70.0, 0.2), 10.0);
        assert_eq!(reveal(100.0, 200.0, 400.0, 420.0, 0.2), 260.0);
        assert_eq!(reveal(100.0, 20.0, 400.0, 420.0, 0.2), 400.0);
    }
}
