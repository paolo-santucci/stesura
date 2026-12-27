//! Dims the page around the paragraph or the sentence of the caret (EDT-08).
//!
//! The text is not coloured again: a wash of the sheet's own colour goes over it,
//! except over the lines of the unit. Half of it turns `page.ink` into
//! `page.ink-dim` exactly, and every other colour of the page fades with it. Nothing
//! is laid out again, so the page cannot move.
//!
//! In high contrast there is no wash: a bar stands beside the unit (bible 4.5).

use std::cell::{Cell, RefCell};
use std::ops::Range;
use std::rc::Rc;

use adw::prelude::*;
use gtk::cairo::{RectangleInt, Region};
use gtk::{gdk, graphene};

use super::manuscript_view::gdk_colour;
use super::page_theme::PageTheme;
use super::sheet_geometry::SheetRect;

/// How much of the sheet's colour goes over the ink: `page.ink-dim`.
const WASH: f32 = 0.5;
/// `motion.fast`.
const FADE_MS: u32 = 150;
/// The bar of high contrast, and the space between it and the text.
const BAR_WIDTH: i32 = 3;
const BAR_GAP: i32 = 12;
/// Free of the wash at the two ends of a line: the caret, and a slanted letter.
const EDGE: f64 = 2.0;

/// A part of a line that belongs to the unit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct UnitRow {
    pub(super) x: f64,
    pub(super) y: f64,
    pub(super) width: f64,
    pub(super) height: f64,
    /// The left edge of the column of text the line is in.
    pub(super) column: f64,
}

/// The unit of one surface, and the one it fades from.
#[derive(Default)]
pub(super) struct UnitFocus {
    unit: RefCell<Option<Range<i32>>>,
    before: RefCell<Option<Range<i32>>>,
    /// From 0, where `before` is still the one in ink, to 1.
    progress: Rc<Cell<f64>>,
    fade: RefCell<Option<adw::TimedAnimation>>,
}

impl UnitFocus {
    /// Whether the text around a unit is dimmed.
    pub(super) fn is_on(&self) -> bool {
        self.unit.borrow().is_some()
    }

    /// Leaves the characters of `unit` in full ink and dims the others; `None` dims
    /// nothing. With `fades` the change takes `motion.fast`. It must not after an
    /// edit: nothing moves while the author types, and the unit before is no longer
    /// where it was.
    pub(super) fn set(
        &self,
        widget: &impl IsA<gtk::Widget>,
        unit: Option<Range<i32>>,
        fades: bool,
    ) {
        if *self.unit.borrow() == unit {
            return;
        }
        if let Some(fade) = self.fade.take() {
            fade.pause();
        }
        let before = self.unit.replace(unit);
        self.before.replace(before);
        self.progress.set(if fades { 0.0 } else { 1.0 });
        widget.queue_draw();
        if !fades {
            return;
        }
        let (progress, weak) = (self.progress.clone(), widget.as_ref().downgrade());
        let step = adw::CallbackAnimationTarget::new(move |value| {
            progress.set(value);
            if let Some(widget) = weak.upgrade() {
                widget.queue_draw();
            }
        });
        let fade = adw::TimedAnimation::new(widget, 0.0, 1.0, FADE_MS, step);
        fade.set_easing(adw::Easing::EaseOut);
        // The borrow ends before the first frame. With animations turned off, playing
        // goes to the end at once.
        self.fade.replace(Some(fade.clone()));
        fade.play();
    }

    /// Paints the wash over `sheets`, or the bar. `rows_of` answers with the lines in
    /// the window of a range of characters. Everything is in the coordinates of the
    /// snapshot.
    pub(super) fn paint(
        &self,
        snapshot: &gtk::Snapshot,
        theme: &PageTheme,
        sheets: &[SheetRect],
        rows_of: impl Fn(&Range<i32>) -> Vec<UnitRow>,
    ) {
        let unit = self.unit.borrow();
        let progress = self.progress.get() as f32;
        let is_fading = progress < 1.0;
        if unit.is_none() && !is_fading {
            return;
        }
        let rows = unit.as_ref().map(&rows_of);
        if theme.is_high_contrast() {
            let ink = gdk_colour(theme.ink);
            fill(snapshot, &region(rows.iter().flatten().map(bar)), &ink);
            return;
        }
        let paper = region(sheets.iter().map(inside));
        let in_ink = |rows: Option<Vec<UnitRow>>| match rows {
            Some(rows) => {
                let lines = region(rows.iter().map(around));
                changed(&lines, |lines| lines.intersect(&paper))
            }
            // Without a unit all of the paper is in ink.
            None => paper.clone(),
        };
        let now = in_ink(rows);
        let before = if is_fading {
            in_ink(self.before.borrow().as_ref().map(&rows_of))
        } else {
            now.clone()
        };
        let wash = |part: f32| gdk_colour(theme.sheet).with_alpha(WASH * part);
        let either = changed(&now, |region| region.union(&before));
        let dimmed = changed(&paper, |region| region.subtract(&either));
        fill(snapshot, &dimmed, &wash(1.0));
        if is_fading {
            let leaves = changed(&before, |region| region.subtract(&now));
            let comes = changed(&now, |region| region.subtract(&before));
            fill(snapshot, &leaves, &wash(progress));
            fill(snapshot, &comes, &wash(1.0 - progress));
        }
    }
}

fn region(areas: impl Iterator<Item = RectangleInt>) -> Region {
    let areas: Vec<RectangleInt> = areas.collect();
    Region::create_rectangles(&areas)
}

/// A copy of `region` after `change`. Cairo fails only when it has no memory left,
/// and then the copy is empty.
fn changed(region: &Region, change: impl Fn(&Region) -> Result<(), gtk::cairo::Error>) -> Region {
    let copy = region.copy();
    // An error is kept by the region itself, which then has no rectangles.
    let _ = change(&copy);
    copy
}

fn fill(snapshot: &gtk::Snapshot, region: &Region, colour: &gdk::RGBA) {
    for index in 0..region.num_rectangles() {
        let area = region.rectangle(index);
        let area = graphene::Rect::new(
            area.x() as f32,
            area.y() as f32,
            area.width() as f32,
            area.height() as f32,
        );
        snapshot.append_color(colour, &area);
    }
}

fn from_edges(left: f64, top: f64, right: f64, bottom: f64) -> RectangleInt {
    let (left, top) = (left as i32, top as i32);
    RectangleInt::new(
        left,
        top,
        (right as i32 - left).max(0),
        (bottom as i32 - top).max(0),
    )
}

/// The whole pixels of a sheet: the wash never reaches the desk.
fn inside(sheet: &SheetRect) -> RectangleInt {
    from_edges(
        sheet.x.ceil(),
        sheet.top.ceil(),
        (sheet.x + sheet.width).floor(),
        sheet.bottom.floor(),
    )
}

/// The pixels of a row, with [`EDGE`] at its ends.
fn around(row: &UnitRow) -> RectangleInt {
    from_edges(
        (row.x - EDGE).floor(),
        row.y.floor(),
        (row.x + row.width + EDGE).ceil(),
        (row.y + row.height).ceil(),
    )
}

/// The bar beside `row`, in the margin of the page.
fn bar(row: &UnitRow) -> RectangleInt {
    let left = row.column.round() - f64::from(BAR_GAP + BAR_WIDTH);
    from_edges(
        left,
        row.y.floor(),
        left + f64::from(BAR_WIDTH),
        (row.y + row.height).ceil(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::look::Look;
    use crate::ui::page_theme::Contrast;
    use stesura_core::page_look::PageProfile;

    const ROW: UnitRow = UnitRow {
        x: 140.4,
        y: 50.0,
        width: 60.0,
        height: 30.5,
        column: 100.0,
    };

    fn edges(area: RectangleInt) -> [i32; 4] {
        let (x, y) = (area.x(), area.y());
        [x, y, x + area.width(), y + area.height()]
    }

    #[test]
    fn a_row_leaves_room_for_the_caret_at_its_ends() {
        assert_eq!(edges(around(&ROW)), [138, 50, 203, 81]);
    }

    #[test]
    fn the_bar_stands_in_the_margin_whatever_part_of_the_line_is_active() {
        assert_eq!(edges(bar(&ROW)), [85, 50, 88, 81]);
    }

    #[test]
    fn the_wash_stays_on_the_paper() {
        let sheet = SheetRect {
            x: 10.5,
            top: 20.2,
            width: 100.0,
            bottom: 90.7,
        };
        assert_eq!(edges(inside(&sheet)), [11, 21, 110, 90]);
    }

    #[test]
    fn half_of_the_sheet_over_the_ink_is_the_dimmed_ink_of_every_profile() {
        for profile in PageProfile::ALL {
            let mut look = Look::default();
            look.device.profile = Some(profile);
            let theme = PageTheme::of(&look, Contrast::Standard, false);
            let blend = |ink: u8, sheet: u8| {
                (f32::from(ink) * (1.0 - WASH) + f32::from(sheet) * WASH).round() as i32
            };
            let (ink, sheet, dim) = (theme.ink, theme.sheet, theme.ink_dim);
            for (ink, sheet, dim) in [
                (ink.r, sheet.r, dim.r),
                (ink.g, sheet.g, dim.g),
                (ink.b, sheet.b, dim.b),
            ] {
                assert!((blend(ink, sheet) - i32::from(dim)).abs() <= 1);
            }
        }
    }
}
