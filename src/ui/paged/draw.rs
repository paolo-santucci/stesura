//! Paints the pages in the window: sheets, selection, placeholders, text and caret.

use std::ops::Range;

use gtk::prelude::*;
use gtk::subclass::prelude::*;
use gtk::{graphene, gsk};

use super::chapter::{Piece, Spot};
use super::display::Setting;
use super::geometry::{Area, Desk};
use super::typeset::{pixels, Initial, Typesetter};
use super::view::PagedView;
use crate::ui::block_caret;
use crate::ui::box_frame;
use crate::ui::break_marks;
use crate::ui::format_tags::{READING, SEARCH_CURRENT, SEARCH_HIT, SPELLING};
use crate::ui::manuscript_view::{gdk_colour, paint_sheet};
use crate::ui::page_theme::{self, Color, PageTheme, BOX_EDGE, BOX_PAD_Y};
use crate::ui::sheet_geometry::SheetRect;
use crate::ui::unit_focus::UnitRow;

/// Width of the caret, in page units, and at least one pixel.
const CARET_WIDTH: f64 = 1.0;
/// The zigzag under a misspelled word, in page units: its thickness, its height
/// and the width of one stroke of it (`mark.spelling`, bible 4.2).
const SPELLING_LINE: f32 = 1.0;
const SPELLING_HEIGHT: f64 = 2.0;
const SPELLING_STEP: f64 = 2.0;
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
    /// Paints the pages in the window and the caret.
    pub(super) fn paint_with_caret(&self, snapshot: &gtk::Snapshot) {
        let theme = self.imp().theme.get();
        let Some(cell) = self.block_area(&theme) else {
            self.paint(snapshot);
            self.paint_ghost(snapshot, &theme);
            self.paint_caret(snapshot, &theme);
            return;
        };
        let page = gtk::Snapshot::new();
        self.paint(&page);
        if let Some(page) = page.to_node() {
            snapshot.append_node(&page);
            block_caret::paint(snapshot, &page, &cell, &theme);
        }
    }

    /// The character under the block of the caret, when that is what is shown.
    fn block_cell(&self) -> Option<Range<i32>> {
        if !self.imp().block_caret.get() || !self.has_focus() {
            return None;
        }
        let (start, end) = block_caret::cell(self.buffer());
        Some(start.offset()..end.offset())
    }

    /// The place of the block, in the coordinates of the widget.
    fn block_area(&self, theme: &PageTheme) -> Option<graphene::Rect> {
        let cell = self.block_cell()?;
        let spot = |offset: i32, upstream| {
            Some(Spot {
                offset: usize::try_from(offset).ok()?,
                upstream,
            })
        };
        let start = self.area(spot(cell.start, false)?)?;
        let end = self.area(spot(cell.end, cell.end > cell.start)?)?;
        let scale = self.imp().desk.get()?.scale();
        let is_on_the_line = (end.y - start.y).abs() < 1.0;
        let across = if is_on_the_line { end.x - start.x } else { 0.0 };
        Some(rect(
            start.x.min(start.x + across),
            start.y,
            block_caret::width(across.abs(), theme, scale),
            start.height,
        ))
    }

    /// Paints what the window shows of the desk. The desk itself is the background
    /// of the page style.
    fn paint(&self, snapshot: &gtk::Snapshot) {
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
        let selection = self.painted_selection().unwrap_or(0..0);
        // Over the number goes the wash, which would leave too little of it.
        let is_dimmed = self.imp().focus.is_on();
        // A typed page has one ink (mockup 77).
        let is_typed = pages.typesetter().script().is_some();
        let number_ink = if is_dimmed || is_typed {
            theme.ink
        } else {
            theme.ink_muted
        };
        for page in visible.clone() {
            snapshot.save();
            let (x, y) = desk.body_origin(page);
            snapshot.translate(&graphene::Point::new(x as f32, y as f32));
            snapshot.scale(desk.scale() as f32, desk.scale() as f32);
            let (start, pieces) = pages.pieces(page);
            let width = pages.typesetter().page().body_width();
            for (top, bottom) in box_frames(&pieces) {
                let area = rect(0.0, top, width, bottom - top);
                box_frame::paint(snapshot, &theme, area, 1.0);
            }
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
            // Of the page, not of the text, but in its ink (mockup 77).
            for remark in pages.remarks(page) {
                let place = pages.typesetter().place_of(remark);
                paint_typed(snapshot, theme.ink, pages.typesetter(), &remark.text, place);
            }
            if let Some((own, endnotes)) = pages.endnotes(page) {
                endnotes.paint(snapshot, &theme, pages.typesetter(), own);
            }
            if let Some(number) = pages.number_of(page) {
                paint_number(snapshot, number_ink, pages.typesetter(), number);
            }
            snapshot.restore();
        }
        drop(pages);
        self.paint_focus(snapshot, &theme, &desk, &visible);
        snapshot.restore();
    }

    /// Paints the wash around the unit of Focus Mode over the pages `shown`, in the
    /// coordinates of the desk.
    fn paint_focus(
        &self,
        snapshot: &gtk::Snapshot,
        theme: &PageTheme,
        desk: &Desk,
        shown: &Range<usize>,
    ) {
        let sheet_of = |page| {
            let sheet = desk.sheet(page);
            SheetRect {
                x: sheet.x,
                top: sheet.y,
                width: sheet.width,
                bottom: sheet.y + sheet.height,
            }
        };
        let sheets: Vec<SheetRect> = shown.clone().map(sheet_of).collect();
        let rows_of = |unit: &Range<i32>| {
            let place = |offset: i32| usize::try_from(offset).unwrap_or(0);
            let unit = place(unit.start)..place(unit.end);
            let rows = shown
                .clone()
                .flat_map(|page| self.unit_rows(desk, page, &unit));
            rows.collect()
        };
        self.imp().focus.paint(snapshot, theme, &sheets, rows_of);
    }

    /// The lines of `page` that show characters of `unit`, on the desk.
    fn unit_rows(&self, desk: &Desk, page: usize, unit: &Range<usize>) -> Vec<UnitRow> {
        let pages = self.pages().borrow();
        let (column, top) = desk.body_origin(page);
        let scale = desk.scale();
        let row = |((from, to), (y, height)): ((f64, f64), (f64, f64))| UnitRow {
            x: column + from * scale,
            y: top + y * scale,
            width: (to - from) * scale,
            height: height * scale,
            column,
        };
        let (start, pieces) = pages.pieces(page);
        let mut rows = Vec::new();
        for piece in &pieces {
            let start = start + piece.start;
            let own = unit.start.saturating_sub(start)..unit.end.saturating_sub(start);
            // The large initial is the first letters of the paragraph.
            let initial = piece.set.initial.as_ref();
            let initial = initial.filter(|_| piece.lines.start == 0);
            let after = initial.map_or(0, |initial| initial.shown);
            if let Some(initial) = initial.filter(|_| unit.start <= start && own.end > 0) {
                let letters = pages.typesetter().letter_height();
                let mark = initial_mark(piece, initial, letters);
                let (x, y) = (f64::from(mark.x()), f64::from(mark.y()));
                let (width, height) = (f64::from(mark.width()), f64::from(mark.height()));
                rows.push(row(((x, x + width), (y, height))));
            }
            let own = own.start.max(after)..own.end;
            for line in piece.lines.clone() {
                let spans = piece.set.spans(line, &own);
                rows.extend(
                    spans
                        .into_iter()
                        .map(|span| row((span, piece.line_box(line)))),
                );
            }
        }
        rows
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
            if let Some(colour) = theme.break_mark_colour() {
                let letters = piece.set.letter_height(typesetter.letter_height());
                let top = y + (height - letters) / 2.0;
                let source = piece.set.lines[line].source.clone();
                let characters = piece.set.paragraph.text.chars().enumerate();
                let shown = characters.skip(source.start).take(source.len());
                for (at, _) in shown.filter(|(_, c)| break_marks::is_marked(*c)) {
                    for (from, to) in piece.set.spans(line, &(at..at + 1)) {
                        let width = (to - from).max(break_marks::TICK);
                        snapshot.append_color(&colour, &rect(from, top, width, letters));
                    }
                }
            }
            for (from, to) in selected_spans(piece, line, &selected, right) {
                snapshot.append_color(&colour, &rect(from, y, to - from, height));
            }
        }
        // The sentence being read looks selected, wherever the focus is.
        let read = page_theme::selection_colour(theme, true);
        for ((from, to), (y, height)) in self.tagged_spans(READING, piece, start, 0) {
            snapshot.append_color(&read, &rect(from, y, to - from, height));
        }
        // The large initial has a mark of its own size, not that of its first line.
        let initial = piece.set.initial.as_ref();
        let initial = initial.filter(|_| piece.lines.start == 0);
        let after = initial.map_or(0, |initial| initial.shown);
        let letters = piece.set.letter_height(typesetter.letter_height());
        let hits =
            [SEARCH_HIT, SEARCH_CURRENT].map(|tag| self.tagged_spans(tag, piece, start, after));
        let mark = initial.map(|initial| initial_mark(piece, initial, letters));
        let marked = [SEARCH_HIT, SEARCH_CURRENT]
            .map(|tag| mark.filter(|_| !self.tagged(tag, start..start + after).is_empty()));
        let behind = |&((from, to), (y, height)): &((f64, f64), (f64, f64))| {
            rect(from, y + (height - letters) / 2.0, to - from, letters)
        };
        for ((spans, initial), current) in hits.iter().zip(&marked).zip([false, true]) {
            let look = page_theme::search_hit_look(theme, current);
            if let Some(mark) = initial {
                snapshot.append_color(&look.background, mark);
            }
            for span in spans {
                snapshot.append_color(&look.background, &behind(span));
            }
        }
        // Lines of the paragraph on other pages are cut away.
        let cut = piece.lines.len() < piece.set.lines.len();
        if cut {
            let (top, _) = piece.line_box(piece.lines.start);
            let (last, height) = piece.line_box(piece.lines.end - 1);
            let (before, after) = typesetter.page().sides;
            let area = rect(-before, top, before + right + after, last + height - top);
            snapshot.push_clip(&area);
        }
        snapshot.save();
        let origin = graphene::Point::new(piece.set.inset as f32, piece.origin as f32);
        snapshot.translate(&origin);
        snapshot.append_layout(&piece.set.layout, &gdk_colour(theme.ink));
        let own_ink = page_theme::search_hit_look(theme, true).ink;
        if let Some(initial) = initial {
            let ink = own_ink.filter(|_| marked[1].is_some());
            snapshot.translate(&graphene::Point::new(0.0, initial.top as f32));
            snapshot.append_layout(&initial.layout, &ink.unwrap_or(gdk_colour(theme.ink)));
        }
        snapshot.restore();
        // The letters of the hit the author is at, once more in their own colour.
        if let Some(ink) = own_ink {
            for span in &hits[1] {
                snapshot.push_clip(&behind(span));
                snapshot.save();
                snapshot.translate(&origin);
                snapshot.append_layout(&piece.set.layout, &ink);
                snapshot.restore();
                snapshot.pop();
            }
        }
        if cut {
            snapshot.pop();
        }
        self.paint_misspellings(snapshot, theme, typesetter, piece, start);
    }

    /// Paints the lines under the misspelled words of `piece`, whose first
    /// character is `start` in the buffer.
    fn paint_misspellings(
        &self,
        snapshot: &gtk::Snapshot,
        theme: &PageTheme,
        typesetter: &Typesetter,
        piece: &Piece<'_>,
        start: usize,
    ) {
        let letters = piece.set.letter_height(typesetter.letter_height());
        // The line does not go across the large initial.
        let initial = piece.set.initial.as_ref();
        let after = initial.map_or(0, |initial| initial.shown);
        for (span, (y, height)) in self.tagged_spans(SPELLING, piece, start, after) {
            let letters_end = y + (height + letters) / 2.0;
            paint_spelling_line(snapshot, theme, span, letters_end);
        }
    }

    /// The parts of the lines of `piece` that carry the tag `name`: from and to
    /// across the line, then the top and the height of the line. The first
    /// character of the piece is `start` in the buffer; the first `after` characters
    /// of the paragraph are left out.
    fn tagged_spans(
        &self,
        name: &str,
        piece: &Piece<'_>,
        start: usize,
        after: usize,
    ) -> Vec<((f64, f64), (f64, f64))> {
        let first = piece.set.lines[piece.lines.start].source.start;
        let last = piece.set.lines[piece.lines.end - 1].source.end;
        let mut spans = Vec::new();
        for part in self.tagged(name, start + first..start + last) {
            let part = part.start.saturating_sub(start).max(after)..part.end - start;
            for line in piece.lines.clone() {
                let line_box = piece.line_box(line);
                let parts = piece.set.spans(line, &part);
                spans.extend(parts.into_iter().map(|span| (span, line_box)));
            }
        }
        spans
    }

    /// The parts of `shown` that carry the tag `name`, in buffer offsets.
    fn tagged(&self, name: &str, shown: Range<usize>) -> Vec<Range<usize>> {
        let buffer = self.buffer();
        let Some(tag) = buffer.tag_table().lookup(name) else {
            return Vec::new();
        };
        let place = |offset: usize| buffer.iter_at_offset(i32::try_from(offset).unwrap_or(-1));
        let offset = |iter: &gtk::TextIter| usize::try_from(iter.offset()).unwrap_or(0);
        let (mut from, end) = (place(shown.start), place(shown.end));
        let mut found = Vec::new();
        // From one end of a marked part to the next, up to the end of `shown`.
        while from < end {
            let mut to = from;
            to.forward_to_tag_toggle(Some(&tag));
            if from.has_tag(&tag) {
                found.push(offset(&from)..offset(&to));
            }
            from = to;
        }
        found
    }

    /// The selection without the part under the block of the caret.
    fn painted_selection(&self) -> Option<Range<usize>> {
        let Some(cell) = self.block_cell() else {
            return self.selection();
        };
        let (start, end) = self.buffer().selection_bounds()?;
        let left = block_caret::beside(start.offset()..end.offset(), cell);
        Some(usize::try_from(left.start).ok()?..usize::try_from(left.end).ok()?)
    }

    /// Paints the words that are only suggested, after the caret.
    fn paint_ghost(&self, snapshot: &gtk::Snapshot, theme: &PageTheme) {
        let words = self.imp().ghost.borrow();
        let Some(words) = words.as_deref().filter(|_| self.selection().is_none()) else {
            return;
        };
        let (Some(area), Some(desk)) = (self.area(self.caret_spot()), self.imp().desk.get()) else {
            return;
        };
        let pages = self.pages().borrow();
        snapshot.save();
        snapshot.translate(&graphene::Point::new(area.x as f32, area.y as f32));
        snapshot.scale(desk.scale() as f32, desk.scale() as f32);
        let typesetter = pages.typesetter();
        paint_typed(snapshot, theme.ink_muted, typesetter, words, (0.0, 0.0));
        snapshot.restore();
    }

    fn paint_caret(&self, snapshot: &gtk::Snapshot, theme: &PageTheme) {
        let hidden = !self.has_focus() || !self.imp().caret_on.get();
        if hidden || self.selection().is_some() {
            return;
        }
        let (Some(area), Some(desk)) = (self.area(self.caret_spot()), self.imp().desk.get()) else {
            return;
        };
        // The line is higher than its letters: the caret is as high as these. Lower
        // lines, as in a box, have smaller letters.
        let letters = {
            let pages = self.pages().borrow();
            let typesetter = pages.typesetter();
            typesetter.letter_height() / typesetter.line_height() * area.height
        };
        let height = letters.min(area.height);
        let width = (CARET_WIDTH * desk.scale()).max(1.0);
        let top = area.y + (area.height - height) / 2.0;
        snapshot.append_color(&gdk_colour(theme.ink), &rect(area.x, top, width, height));
    }
}

/// The top and the bottom of the frames of the LitRPG boxes among `pieces`, the parts of
/// paragraphs on one page. A box that goes on over the page has a frame on each.
fn box_frames(pieces: &[Piece<'_>]) -> Vec<(f64, f64)> {
    let pad = BOX_PAD_Y + BOX_EDGE;
    let mut frames: Vec<(f64, f64)> = Vec::new();
    let mut goes_on = false;
    // Each line of a box starts a frame or makes the one before it longer.
    for piece in pieces {
        let Setting::Litrpg { last, .. } = piece.set.paragraph.setting else {
            goes_on = false;
            continue;
        };
        let (top, _) = piece.line_box(piece.lines.start);
        let (line, height) = piece.line_box(piece.lines.end - 1);
        let bottom = line + height + pad;
        match frames.last_mut().filter(|_| goes_on) {
            Some(frame) => frame.1 = bottom,
            None => frames.push((top - pad, bottom)),
        }
        goes_on = !last;
    }
    frames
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

/// The mark of a search behind the large `initial` of `piece`: from the top of the
/// `letters` of the first line, with the same space around the ink at the bottom and
/// the left, and up to the text beside it.
fn initial_mark(piece: &Piece<'_>, initial: &Initial, letters: f64) -> graphene::Rect {
    let ink = initial.layout.pixel_extents().0;
    let (left, top) = (f64::from(ink.x()), f64::from(ink.y()));
    let (line, height) = piece.line_box(0);
    let letters_top = line + (height - letters) / 2.0;
    let ink_top = piece.origin + initial.top + top;
    let space = (ink_top - letters_top).max(0.0);
    rect(
        piece.set.inset + left - space,
        ink_top - space,
        pixels(initial.room.width()) - left + space,
        f64::from(ink.height()) + 2.0 * space,
    )
}

/// Paints the line under a misspelled word, over the bottom of its letters.
fn paint_spelling_line(
    snapshot: &gtk::Snapshot,
    theme: &PageTheme,
    (from, to): (f64, f64),
    bottom: f64,
) {
    let path = gsk::PathBuilder::new();
    let (low, high) = (bottom as f32, (bottom - SPELLING_HEIGHT) as f32);
    path.move_to(from as f32, low);
    let mut x = from + SPELLING_STEP;
    let mut is_high = true;
    while x <= to {
        path.line_to(x as f32, if is_high { high } else { low });
        is_high = !is_high;
        x += SPELLING_STEP;
    }
    let stroke = gsk::Stroke::new(SPELLING_LINE);
    snapshot.append_stroke(&path.to_path(), &stroke, &gdk_colour(theme.spelling));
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

/// Paints `text` at `(x, y)` of the page of a screenplay, in its type.
fn paint_typed(
    snapshot: &gtk::Snapshot,
    ink: Color,
    typesetter: &Typesetter,
    text: &str,
    (x, y): (f64, f64),
) {
    snapshot.save();
    snapshot.translate(&graphene::Point::new(x as f32, y as f32));
    snapshot.append_layout(&typesetter.typed(text), &gdk_colour(ink));
    snapshot.restore();
}

/// Paints the number of a page in its margin.
fn paint_number(snapshot: &gtk::Snapshot, ink: Color, typesetter: &Typesetter, number: usize) {
    let (layout, y) = typesetter.page_number(number);
    snapshot.save();
    snapshot.translate(&graphene::Point::new(0.0, y as f32));
    snapshot.append_layout(&layout, &gdk_colour(ink));
    snapshot.restore();
}
