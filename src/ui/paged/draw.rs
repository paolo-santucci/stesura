//! Paints the pages in the window: sheets, selection, placeholders, text and caret.

use std::ops::Range;

use gtk::prelude::*;
use gtk::subclass::prelude::*;
use gtk::{graphene, gsk};

use super::chapter::Piece;
use super::geometry::{Area, Desk};
use super::typeset::{pixels, Typesetter};
use super::view::PagedView;
use crate::ui::manuscript_view::{gdk_colour, paint_sheet};
use crate::ui::page_theme::{self, PageTheme};

/// Width of the caret, in page units, and at least one pixel.
const CARET_WIDTH: f64 = 1.0;
/// The line at the bottom of a placeholder and the border it has in high
/// contrast (bible 4.2).
const CHIP_EDGE: f64 = 2.0;
const CHIP_BORDER: f32 = 1.0;
/// Corner radius of a placeholder (bible 4.2).
const CHIP_RADIUS: f32 = 2.0;

fn rect(x: f64, y: f64, width: f64, height: f64) -> graphene::Rect {
    graphene::Rect::new(x as f32, y as f32, width as f32, height as f32)
}

impl PagedView {
    /// Paints what the window shows of the desk. The desk itself is the background
    /// of the page style.
    pub(super) fn paint(&self, snapshot: &gtk::Snapshot) {
        let Some(desk) = self.imp().desk.get() else {
            return;
        };
        let (left, top) = self.scroll_offset();
        let theme = self.imp().theme.get();
        let pages = self.pages().borrow();
        let height = f64::from(self.height());
        // The shadow of a sheet reaches out of its row.
        let visible = desk.pages_in(top..top + height, pages.page_count());
        snapshot.save();
        snapshot.translate(&graphene::Point::new(-left as f32, -top as f32));
        for page in visible.clone() {
            let Area {
                x,
                y,
                width,
                height,
            } = desk.sheet(page);
            paint_sheet(snapshot, &theme, &rect(x, y, width, height));
        }
        let selection = self.selection().unwrap_or(0..0);
        for page in visible {
            snapshot.save();
            let (x, y) = desk.body_origin(page);
            snapshot.translate(&graphene::Point::new(x as f32, y as f32));
            snapshot.scale(desk.scale() as f32, desk.scale() as f32);
            let (start, pieces) = pages.pieces(page);
            for piece in &pieces {
                self.paint_piece(
                    snapshot,
                    &theme,
                    pages.typesetter(),
                    piece,
                    start,
                    &selection,
                );
            }
            if let Some(number) = pages.number_of(page) {
                paint_number(snapshot, &theme, pages.typesetter(), number);
            }
            snapshot.restore();
        }
        drop(pages);
        snapshot.restore();
        self.paint_caret(snapshot, &theme, &desk);
    }

    /// Paints a part of a paragraph: `start` is the first character of its chapter.
    fn paint_piece(
        &self,
        snapshot: &gtk::Snapshot,
        theme: &PageTheme,
        typesetter: &Typesetter,
        piece: &Piece<'_>,
        start: usize,
        selection: &Range<usize>,
    ) {
        let right = typesetter.page().body_width();
        let colour = page_theme::selection_colour(theme, self.has_focus());
        let start = start + piece.start;
        let selected = selection.start.saturating_sub(start)..selection.end.saturating_sub(start);
        for line in piece.lines.clone() {
            let (y, height) = piece.line_box(line);
            for chip in &piece.set.paragraph.chips {
                for (from, to) in piece.set.spans(line, &(chip.at..chip.at + 1)) {
                    paint_chip(snapshot, theme, typesetter, (from, to), (y, height));
                }
            }
            for (from, to) in selected_spans(piece, line, &selected, right) {
                snapshot.append_color(&colour, &rect(from, y, to - from, height));
            }
        }
        // Lines of the paragraph on other pages are cut away.
        let cut = piece.lines.len() < piece.set.lines.len();
        if cut {
            let (top, _) = piece.line_box(piece.lines.start);
            let (last, height) = piece.line_box(piece.lines.end - 1);
            let margin = typesetter.page().margin;
            let area = rect(-margin, top, right + 2.0 * margin, last + height - top);
            snapshot.push_clip(&area);
        }
        snapshot.save();
        let origin = graphene::Point::new(piece.set.inset as f32, piece.origin as f32);
        snapshot.translate(&origin);
        snapshot.append_layout(&piece.set.layout, &gdk_colour(theme.ink));
        snapshot.restore();
        if cut {
            snapshot.pop();
        }
    }

    fn paint_caret(&self, snapshot: &gtk::Snapshot, theme: &PageTheme, desk: &Desk) {
        let hidden = !self.has_focus() || !self.imp().caret_on.get();
        if hidden || self.selection().is_some() {
            return;
        }
        let Some(area) = self.area(self.caret_spot()) else {
            return;
        };
        // The line is higher than its letters: the caret is as high as these.
        let letters = self.pages().borrow().typesetter().letter_height() * desk.scale();
        let height = letters.min(area.height);
        let width = (CARET_WIDTH * desk.scale()).max(1.0);
        let top = area.y + (area.height - height) / 2.0;
        snapshot.append_color(&gdk_colour(theme.ink), &rect(area.x, top, width, height));
    }
}

/// The selected parts of `line`. When the selection goes on after the line, the
/// last part reaches the edge of the text.
fn selected_spans(
    piece: &Piece<'_>,
    line: usize,
    selected: &Range<usize>,
    right: f64,
) -> Vec<(f64, f64)> {
    let source = &piece.set.lines[line].source;
    if selected.start >= source.end || selected.end <= source.start {
        return Vec::new();
    }
    let mut spans = piece.set.spans(line, selected);
    if selected.end >= source.end {
        let from = piece.set.right_edge(line);
        spans.push((from, right.max(from)));
    }
    spans
}

fn paint_chip(
    snapshot: &gtk::Snapshot,
    theme: &PageTheme,
    typesetter: &Typesetter,
    (from, to): (f64, f64),
    (y, height): (f64, f64),
) {
    let letters = typesetter.letter_height();
    let top = y + (height - letters) / 2.0;
    let area = rect(from, top, to - from, letters + CHIP_EDGE);
    let mark = theme.placeholder;
    let shape = gsk::RoundedRect::from_rect(area, CHIP_RADIUS);
    snapshot.push_rounded_clip(&shape);
    snapshot.append_color(&gdk_colour(mark.background), &area);
    if !mark.bordered {
        let edge = rect(from, top + letters, to - from, CHIP_EDGE);
        snapshot.append_color(&gdk_colour(mark.edge), &edge);
    }
    snapshot.pop();
    if mark.bordered {
        snapshot.append_border(&shape, &[CHIP_BORDER; 4], &[gdk_colour(mark.edge); 4]);
    }
}

/// Paints the number of a page in the middle of its bottom margin.
fn paint_number(
    snapshot: &gtk::Snapshot,
    theme: &PageTheme,
    typesetter: &Typesetter,
    number: usize,
) {
    let layout = typesetter.page_number(number);
    let page = typesetter.page();
    let y = page.body_height() + (page.margin - pixels(layout.size().1)) / 2.0;
    snapshot.save();
    snapshot.translate(&graphene::Point::new(0.0, y as f32));
    snapshot.append_layout(&layout, &gdk_colour(theme.ink_muted));
    snapshot.restore();
}
