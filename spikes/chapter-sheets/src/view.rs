//! `ChapterSheetView`: one text view that draws a desk and one sheet per
//! chapter in the layer below the text (strategy S1 of the M3 plan).
//!
//! Design, from the bible (§4.4, §6.4) and the spec:
//! - The buffer holds exactly the manuscript projection. Chapter titles never
//!   enter it (FR-08); they are overlays, see `titles.rs`.
//! - Every chapter has a left-gravity mark at its first character. The first
//!   and last line extents of a chapter come from `iter_location` at that
//!   mark and at the end of the chapter, and are re-read on every frame. The
//!   rectangle maths is the pure `sheet_geometry::sheet_rect`.
//! - The space between two sheets is blank paragraph space on the last
//!   paragraph of the earlier chapter (`pixels-below-lines`). It is the sum of
//!   the earlier sheet's bottom reach and the later sheet's top reach, so the
//!   sheets never overlap. The first chapter uses the top margin. A chapter
//!   that is empty and last has no character to carry a `pixels-above-lines`
//!   tag, which is why the space hangs on the previous paragraph instead.
//! - Zoom is a layout scale (50 to 200 %): font size, column width and gaps
//!   scale together; the narrow-width rule comes from `sheet_geometry`.
//! - Native undo is off: the editing session owns history in the product.
//!
//! <!-- CANON GAP: empty chapter. Bible §6.4 does not define the empty-chapter
//!      state. This spike draws a sheet with the chapter-head space and no text
//!      line; the owner must decide the canonical form (TASK-20). -->
//! <!-- CANON GAP: drop cap. `type.dropcap.lines` cannot be drawn by
//!      GtkTextView: a drop cap needs a floating glyph that wraps the first
//!      lines. The spike renders no drop cap (TASK-20). -->
//! <!-- CANON GAP: `page.pad-top` against the chapter head. Bible §4.4 and
//!      §4.3 do not say whether the 70 px pad is above the head (4 em above,
//!      title, 2 em below) or replaces its top space. Here the sheet reaches
//!      `pad-top` plus 4 em above the first line and the title sits 2 em above
//!      that line (TASK-20). -->

use std::ops::Range;

use gtk::prelude::*;
use gtk::subclass::prelude::*;
use gtk::{gdk, glib, graphene, gsk};
use stesura_chapter_sheets_spike::fixture::ChapterText;
use stesura_chapter_sheets_spike::sheet_geometry::{
    pad_x, sheet_rect, LineExtent, SheetRect, Tokens,
};

/// Zoom steps offered by the experiment (bible §4.4).
pub const ZOOM_STEPS: [f64; 6] = [0.5, 0.75, 1.0, 1.25, 1.5, 2.0];
/// `type.body.size` default, logical pixels at zoom 1.0.
pub const BODY_EM_PX: f64 = 17.0;
/// Regular page geometry (bible §4.4) and chapter head spacing (§4.3).
pub const TOKENS: Tokens = Tokens {
    width: 720.0,
    pad_x: 72.0,
    pad_top: 70.0,
    pad_bottom: 90.0,
    head_above_em: 4.0,
    head_below_em: 2.0,
};

// Paper profile tokens (bible §4.1). The sheet stays light on a dark desk.
const PAGE_DESK: &str = "#2a2928";
const PAGE_SHEET: &str = "#fbfaf7";
const PAGE_INK: &str = "#1c1c1c";
/// `page.sheet-edge` in Paper: shadow 0 4px 30px rgb(0 0 0 / .45).
const SHEET_EDGE_SHADOW: (f32, f32, f32, f32) = (0.0, 0.0, 0.0, 0.45);
const SHEET_EDGE_DY: f32 = 4.0;
const SHEET_EDGE_BLUR: f32 = 30.0;

mod imp {
    use std::cell::{Cell, RefCell};

    use super::*;

    #[derive(Default)]
    pub struct ChapterSheetView {
        /// Left-gravity marks, one per chapter, at its first character.
        pub starts: RefCell<Vec<gtk::TextMark>>,
        pub zoom: Cell<f64>,
        /// Test hook (TASK-12): pixels added to every drawn sheet's y.
        pub draw_offset: Cell<f64>,
        /// Rectangles drawn by the last snapshot, window coordinates.
        pub drawn: RefCell<Vec<(usize, SheetRect)>>,
        pub gap_tag: RefCell<Option<gtk::TextTag>>,
        pub font: RefCell<Option<gtk::CssProvider>>,
        pub retagging: Cell<bool>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for ChapterSheetView {
        const NAME: &'static str = "StesuraChapterSheetView";
        type Type = super::ChapterSheetView;
        type ParentType = gtk::TextView;
    }

    impl ObjectImpl for ChapterSheetView {
        fn constructed(&self) {
            self.parent_constructed();
            let view = self.obj();
            self.zoom.set(1.0);
            view.add_css_class("chapter-sheet");
            view.set_wrap_mode(gtk::WrapMode::Word);
            view.set_top_margin(0);
            view.set_bottom_margin(0);
            let buffer = view.buffer();
            buffer.set_enable_undo(false);
            let tag = buffer
                .create_tag(Some("chapter-gap"), &[])
                .expect("fresh buffer has no such tag");
            self.gap_tag.replace(Some(tag));
            let weak = view.downgrade();
            buffer.connect_changed(move |_| {
                if let Some(view) = weak.upgrade() {
                    view.imp().retag();
                }
            });
            let provider = gtk::CssProvider::new();
            if let Some(display) = gdk::Display::default() {
                gtk::style_context_add_provider_for_display(
                    &display,
                    &provider,
                    gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
                );
            }
            self.font.replace(Some(provider));
            view.apply_zoom();
            view.add_tick_callback(|view, _clock| {
                if let Ok(view) = view.clone().downcast::<super::ChapterSheetView>() {
                    view.sync_column();
                }
                glib::ControlFlow::Continue
            });
        }
    }

    impl WidgetImpl for ChapterSheetView {}

    impl TextViewImpl for ChapterSheetView {
        /// A paste over a selection that spans chapters. GtkTextBuffer's paste
        /// handler deletes the selection and then inserts at an iterator it
        /// took before the deletion; the boundary guard deletes such a
        /// selection per chapter and stops GTK's own deletion, which leaves
        /// that iterator invalid (it reads as offset 0 and the text lands in
        /// chapter 1). Deleting the selection first, then pasting at the
        /// cursor, gives the paste handler nothing stale to hold.
        fn paste_clipboard(&self) {
            let view = self.obj();
            let buffer = view.buffer();
            if view.is_editable() && buffer.has_selection() {
                buffer.delete_selection(true, true);
            }
            self.parent_paste_clipboard();
        }

        fn snapshot_layer(&self, layer: gtk::TextViewLayer, snapshot: gtk::Snapshot) {
            if layer == gtk::TextViewLayer::BelowText {
                self.obj().paint_desk_and_sheets(&snapshot);
            }
            self.parent_snapshot_layer(layer, snapshot);
        }
    }

    impl ChapterSheetView {
        /// Re-applies the inter-chapter space after any text change. Tag
        /// application does not change text, but the flag guards against
        /// re-entry through `changed`.
        pub fn retag(&self) {
            if self.retagging.replace(true) {
                return;
            }
            let view = self.obj();
            let buffer = view.buffer();
            let starts = self.starts.borrow();
            let tag = self.gap_tag.borrow().clone();
            if let (Some(tag), false) = (tag, starts.is_empty()) {
                buffer.remove_tag(&tag, &buffer.start_iter(), &buffer.end_iter());
                // The space after chapter i hangs on the last paragraph of
                // chapter i, which ends at the virtual newline before chapter i+1.
                for next in starts.iter().skip(1) {
                    let mut separator = buffer.iter_at_mark(next);
                    separator.backward_char();
                    let mut paragraph_start = separator;
                    paragraph_start.set_line_offset(0);
                    let mut after = separator;
                    after.forward_char();
                    buffer.apply_tag(&tag, &paragraph_start, &after);
                }
            }
            self.retagging.set(false);
        }
    }
}

glib::wrapper! {
    pub struct ChapterSheetView(ObjectSubclass<imp::ChapterSheetView>)
        @extends gtk::TextView, gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget, gtk::Scrollable;
}

impl Default for ChapterSheetView {
    fn default() -> Self {
        Self::new()
    }
}

impl ChapterSheetView {
    pub fn new() -> Self {
        glib::Object::new()
    }

    /// Replaces the buffer with the projection of `chapters` and places one
    /// mark per chapter.
    ///
    /// # Errors
    /// The core error when the chapters are not a valid manuscript; the view
    /// is left as it was.
    pub fn load(&self, chapters: Vec<ChapterText>) -> Result<(), stesura_core::Error> {
        let projection = stesura_chapter_sheets_spike::fixture::manuscript(&chapters)?.project();
        let imp = self.imp();
        let buffer = self.buffer();
        let old: Vec<gtk::TextMark> = imp.starts.take();
        for mark in &old {
            buffer.delete_mark(mark);
        }
        buffer.set_text(&projection.text);
        let marks: Vec<gtk::TextMark> = projection
            .spans
            .iter()
            .map(|span| {
                let at = buffer.iter_at_offset(span.characters.start as i32);
                buffer.create_mark(None, &at, true)
            })
            .collect();
        imp.starts.replace(marks);
        imp.retag();
        Ok(())
    }

    pub fn chapter_count(&self) -> usize {
        self.imp().starts.borrow().len()
    }

    /// The whole buffer text.
    pub fn text(&self) -> String {
        let buffer = self.buffer();
        buffer
            .text(&buffer.start_iter(), &buffer.end_iter(), true)
            .to_string()
    }

    pub fn zoom(&self) -> f64 {
        self.imp().zoom.get()
    }

    /// Sets the layout zoom, clamped to the offered range.
    pub fn set_zoom(&self, zoom: f64) {
        let (min, max) = stesura_chapter_sheets_spike::sheet_geometry::ZOOM_RANGE;
        self.imp().zoom.set(zoom.clamp(min, max));
        self.apply_zoom();
    }

    /// Test hook: shifts every drawn sheet by `pixels` vertically.
    pub fn set_draw_offset(&self, pixels: f64) {
        self.imp().draw_offset.set(pixels);
        self.queue_draw();
    }

    /// Rectangles drawn by the most recent snapshot, in window coordinates.
    pub fn drawn_rects(&self) -> Vec<(usize, SheetRect)> {
        self.imp().drawn.borrow().clone()
    }

    /// First and last line extents of chapter `index`, buffer coordinates.
    ///
    /// The last line is read at the end of the chapter, before the virtual
    /// newline that follows it. For an empty chapter both extents coincide.
    pub fn chapter_extents(&self, index: usize) -> Option<(LineExtent, LineExtent)> {
        let starts = self.imp().starts.borrow();
        let buffer = self.buffer();
        let start = buffer.iter_at_mark(starts.get(index)?);
        let end = match starts.get(index + 1) {
            Some(next) => {
                let mut iter = buffer.iter_at_mark(next);
                iter.backward_char();
                iter
            }
            None => buffer.end_iter(),
        };
        let extent = |at: &gtk::TextIter| {
            let rect = self.iter_location(at);
            LineExtent {
                top: f64::from(rect.y()),
                bottom: f64::from(rect.y() + rect.height()),
            }
        };
        Some((extent(&start), extent(&end)))
    }

    /// Sheet rectangle of chapter `index` from the current layout, window
    /// coordinates (before the draw-offset hook).
    pub fn sheet_rect_of(&self, index: usize) -> Option<SheetRect> {
        let (first, last) = self.chapter_extents(index)?;
        let scroll = f64::from(self.visible_rect().y());
        let shift = |e: LineExtent| LineExtent {
            top: e.top - scroll,
            bottom: e.bottom - scroll,
        };
        Some(sheet_rect(
            shift(first),
            shift(last),
            &TOKENS,
            BODY_EM_PX,
            self.zoom(),
            f64::from(self.width()),
        ))
    }

    /// Chapters whose sheet can touch the viewport: the chapter under the top
    /// edge (and the one before it, whose bottom reach may still be visible)
    /// up to the first sheet that starts below the viewport.
    pub fn visible_chapters(&self) -> Range<usize> {
        let count = self.chapter_count();
        let visible = self.visible_rect();
        // `iter_at_location(0, y)` is None for x = 0, which lies in the left
        // margin and is not over text; `line_at_y` answers for any y.
        let top_chapter = {
            let (iter, _line_top) = self.line_at_y(visible.y());
            let buffer = self.buffer();
            let starts = self.imp().starts.borrow();
            let at = iter.offset();
            starts
                .partition_point(|mark| buffer.iter_at_mark(mark).offset() <= at)
                .saturating_sub(1)
        };
        let first = top_chapter.saturating_sub(1);
        let bottom = f64::from(visible.height());
        let mut end = first;
        // Walk forward until a sheet starts below the viewport; each step
        // validates only the lines it measures.
        while end < count {
            let below = self.sheet_rect_of(end).is_none_or(|rect| rect.top > bottom);
            if below && end > first {
                break;
            }
            end += 1;
        }
        first..end
    }

    /// Sheet rectangles of the visible chapters, window coordinates.
    pub fn sheet_rects(&self) -> Vec<(usize, SheetRect)> {
        self.visible_chapters()
            .filter_map(|index| self.sheet_rect_of(index).map(|rect| (index, rect)))
            .collect()
    }

    /// Centres the text column in the sheet: margins follow the sheet's
    /// horizontal position and the narrow-width rule.
    fn sync_column(&self) {
        let width = f64::from(self.width());
        if width <= 0.0 {
            return;
        }
        let zero = LineExtent {
            top: 0.0,
            bottom: 0.0,
        };
        let sheet = sheet_rect(zero, zero, &TOKENS, BODY_EM_PX, self.zoom(), width);
        let pad = pad_x(&TOKENS, self.zoom(), width);
        let left = (sheet.x + pad).round() as i32;
        let right = (width - (sheet.x + sheet.width) + pad).round() as i32;
        if self.left_margin() != left || self.right_margin() != right {
            self.set_left_margin(left);
            self.set_right_margin(right);
            self.queue_draw();
        }
    }

    fn apply_zoom(&self) {
        let imp = self.imp();
        let zoom = self.zoom();
        let above = TOKENS.head_above_em * BODY_EM_PX + TOKENS.pad_top;
        let below = TOKENS.pad_bottom + TOKENS.head_below_em * BODY_EM_PX;
        if let Some(tag) = imp.gap_tag.borrow().as_ref() {
            tag.set_pixels_below_lines(((above + below) * zoom).round() as i32);
        }
        self.set_top_margin((above * zoom).round() as i32);
        self.set_bottom_margin((below * zoom).round() as i32);
        if let Some(provider) = imp.font.borrow().as_ref() {
            provider.load_from_string(&format!(
                "textview.chapter-sheet {{ font-family: Gelasio, Georgia, serif; \
                 font-size: {}px; line-height: 1.75; caret-color: {PAGE_INK}; }}\n\
                 textview.chapter-sheet text {{ background: none; color: {PAGE_INK}; }}",
                BODY_EM_PX * zoom
            ));
        }
        self.queue_resize();
    }

    /// BelowText layer: the desk, then each visible sheet with its edge.
    fn paint_desk_and_sheets(&self, snapshot: &gtk::Snapshot) {
        let imp = self.imp();
        let desk = gdk::RGBA::parse(PAGE_DESK).expect("constant colour");
        let sheet_colour = gdk::RGBA::parse(PAGE_SHEET).expect("constant colour");
        let (r, g, b, a) = SHEET_EDGE_SHADOW;
        let shadow = gdk::RGBA::new(r, g, b, a);
        // Layer coordinates are text-buffer coordinates: the origin sits at
        // window (-visible.x, -visible.y), which holds the margins and the scroll
        // position (the top margin alone is 138 px). Sheet rectangles are in window
        // coordinates, so the layer is translated back to the window origin.
        let visible = self.visible_rect();
        snapshot.save();
        snapshot.translate(&graphene::Point::new(
            visible.x() as f32,
            visible.y() as f32,
        ));
        let area = graphene::Rect::new(0.0, 0.0, self.width() as f32, self.height() as f32);
        snapshot.append_color(&desk, &area);
        let offset = imp.draw_offset.get();
        let mut drawn = Vec::new();
        let viewport_height = f64::from(self.height());
        for (index, rect) in self.sheet_rects() {
            if rect.bottom + offset < 0.0 || rect.top + offset > viewport_height {
                continue;
            }
            let rect = SheetRect {
                top: rect.top + offset,
                bottom: rect.bottom + offset,
                ..rect
            };
            let bounds = graphene::Rect::new(
                rect.x as f32,
                rect.top as f32,
                rect.width as f32,
                (rect.bottom - rect.top) as f32,
            );
            snapshot.append_outset_shadow(
                &gsk::RoundedRect::from_rect(bounds, 0.0),
                &shadow,
                0.0,
                SHEET_EDGE_DY,
                0.0,
                SHEET_EDGE_BLUR,
            );
            snapshot.append_color(&sheet_colour, &bounds);
            drawn.push((index, rect));
        }
        snapshot.restore();
        imp.drawn.replace(drawn);
    }
}
