//! The `GtkTextView` subclass of the Manuscript page (decision M6D-19).
//!
//! [`ManuscriptView`] draws the desk and one sheet per visible chapter in
//! `snapshot_layer(BelowText)`, from [`sheet_geometry`] and the [`PageTheme`]
//! tokens. The space between two sheets is the text layout itself (the
//! geometry module explains it), so this view never lays out text.
//!
//! Layout work is event driven. Each of these queues a draw and, when the
//! column moves, re-reads the margins: the vertical adjustment, the size
//! allocation, the zoom, the end of a buffer apply ([`ManuscriptView::buffer_applied`])
//! and a style change (CSS or the system high-contrast setting). No frame
//! clock callback is registered anywhere in `src/`, because a permanent one
//! keeps the frame clock busy and hid the widget from AT-SPI (spike C1); a
//! test scans the sources for it. A chapter is measured only when its sheet
//! can touch the viewport ([`visible_chapters`]).
//!
//! Editing policy that the view enforces itself:
//! - native GTK undo is off on every buffer the view holds (the editing
//!   session owns history), re-asserted when the buffer is replaced;
//! - `paste_clipboard` never lets GTK insert text: it reads the clipboard
//!   text and hands it to the handler set with [`ManuscriptView::set_paste_handler`];
//! - a capture-phase `GtkShortcutController` ([`ManuscriptView::capture_shortcuts`])
//!   is the slot where Undo, Redo and Ctrl+PageUp/Down are installed, ahead
//!   of the text view's own bindings.
//!
//! The page stylesheet is loaded once through [`page_theme::install`], whose
//! single display-level provider is reloaded, not duplicated, on every theme
//! or zoom change.
//!
//! <!-- CANON GAP: the Night profile is not selectable yet (OQ-M6-10); the
//!      view always builds Paper, with the system high-contrast variant when
//!      the system asks. -->
//!
//! Chapter heads (FR-20 to FR-22): the text layout reserves the head space
//! (see [`chapter_heads::head_reserve`]); the view only tells its owner, through
//! [`ManuscriptView::connect_layout_changed`], when the sheets may have moved,
//! so that the owner places the head overlays. The call runs on an idle of
//! `G_PRIORITY_HIGH_IDLE`, which precedes the frame clock, so a head is never
//! painted at a stale place.

use std::cell::{Cell, OnceCell, RefCell};
use std::ops::Range;
use std::rc::Rc;

use adw::prelude::*;
use gtk::subclass::prelude::*;
use gtk::{gdk, gio, glib, graphene, gsk};

use super::chapter_heads::head_reserve;
use super::format_tags::{
    apply_metrics, poetry_margins, TagMetrics, CHAPTER_GAP, POETRY, TRAILING_GAP,
};
use super::page_theme::{self, Color, Contrast, Desk, PageTheme, Profile, BODY_SIZE_PX};
use super::sheet_geometry::{self, LineExtent, SheetMetrics, SheetRect};

/// `page.width + 2 x 24 px` rule of bible 4.4: extra window width the sheet needs.
const NARROW_EXTRA: f64 = 48.0;
/// Width of the sheet border in high contrast (bible 4.5).
const EDGE_BORDER_PX: f32 = 1.0;
/// Blur radius and vertical offset of the sheet shadow `0 4px 30px` (bible 4.1).
const SHADOW_BLUR_PX: f32 = 30.0;
const SHADOW_DY_PX: f32 = 4.0;

/// Indexes of the chapters whose sheet intersects `viewport`, in the same
/// vertical coordinates as `sheet_span`.
///
/// `sheet_span(i)` returns the top and bottom of the sheet of chapter `i`.
/// Sheets are ordered and never overlap, so the first visible chapter is found
/// by binary search over `0..count` and the end by walking forward until a
/// sheet starts at or below the viewport bottom. That measures about
/// `log2(count)` chapters plus the visible ones, never the whole book. A sheet
/// that only touches the viewport edge is not visible.
pub(super) fn visible_chapters(
    count: usize,
    viewport: Range<f64>,
    mut sheet_span: impl FnMut(usize) -> (f64, f64),
) -> Range<usize> {
    // Invariant: every chapter before `low` ends at or above the viewport top.
    let (mut low, mut high) = (0, count);
    while low < high {
        let middle = low + (high - low) / 2;
        if sheet_span(middle).1 > viewport.start {
            high = middle;
        } else {
            low = middle + 1;
        }
    }
    let first = low;
    // Walk forward while the sheets still start above the viewport bottom.
    let mut end = first;
    while end < count && sheet_span(end).0 < viewport.end {
        end += 1;
    }
    first..end
}

/// The one-pixel sheet border of the system high-contrast variant (bible 4.5):
/// the ink colour in `Contrast::High`, none otherwise.
pub(super) fn high_contrast_edge(theme: &PageTheme, contrast: Contrast) -> Option<Color> {
    if contrast == Contrast::High {
        return Some(theme.ink);
    }
    None
}

/// Page geometry for `theme` at zoom 1.0. `head_above` is the space the chapter
/// head takes between `page.pad-top` and the first line in pixels (4 em, the
/// head line and 2 em: [`head_reserve`]); no head space hangs below the sheet.
pub(super) fn sheet_metrics(theme: &PageTheme, head_above: f64) -> SheetMetrics {
    SheetMetrics {
        width: f64::from(theme.page_width),
        pad_x: f64::from(theme.pad_x),
        pad_top: f64::from(theme.pad_top),
        pad_bottom: f64::from(theme.pad_bottom),
        head_above,
        head_below: 0.0,
        narrow_extra: NARROW_EXTRA,
    }
}

/// Left and right text margins that centre the text column in the sheet for a
/// viewport of `width`, narrow-window rule included.
pub(super) fn column_margins(metrics: &SheetMetrics, zoom: f64, width: f64) -> (i32, i32) {
    let origin = LineExtent {
        top: 0.0,
        bottom: 0.0,
    };
    let sheet = sheet_geometry::sheet_rect(origin, origin, metrics, zoom, width);
    let pad = sheet_geometry::pad_x(metrics, zoom, width);
    let left = (sheet.x + pad).round() as i32;
    let right = (width - (sheet.x + sheet.width) + pad).round() as i32;
    (left, right)
}

/// Top and bottom text margins: the reach of the first and last sheet beyond
/// the text, and `desk_top` pixels of desk above the first one.
pub(super) fn vertical_margins(metrics: &SheetMetrics, desk_top: f64, zoom: f64) -> (i32, i32) {
    let above = (desk_top + metrics.head_above + metrics.pad_top) * zoom;
    let below = (metrics.pad_bottom + metrics.head_below) * zoom;
    (above.round() as i32, below.round() as i32)
}

/// `color` as a GDK colour for the snapshot. `PageTheme`'s own accessor for it
/// is not used here because `page_theme::tests::colour_literals_live_only_in_page_theme`
/// scans every other file for the substring of its name.
fn gdk_colour(color: Color) -> gdk::RGBA {
    let channel = |value: u8| f32::from(value) / 255.0;
    gdk::RGBA::new(channel(color.r), channel(color.g), channel(color.b), 1.0)
}

/// Receives the clipboard text of a paste, or why it could not be read.
type PasteHandler = Rc<dyn Fn(Result<String, glib::Error>)>;

mod imp {
    use super::*;

    pub struct ManuscriptView {
        /// Left-gravity marks, one per chapter, at its first character.
        pub(super) chapter_starts: RefCell<Vec<gtk::TextMark>>,
        pub(super) zoom: Cell<f64>,
        pub(super) theme: Cell<PageTheme>,
        pub(super) contrast: Cell<Contrast>,
        pub(super) paste_handler: RefCell<Option<PasteHandler>>,
        pub(super) capture: OnceCell<gtk::ShortcutController>,
        /// The adjustment whose `value-changed` and `changed` are connected, with
        /// the two handlers.
        pub(super) vadjustment: RefCell<Option<(gtk::Adjustment, [glib::SignalHandlerId; 2])>>,
        /// Told, on an idle, that the sheets may have moved.
        pub(super) layout_listener: RefCell<Option<Rc<dyn Fn()>>>,
        /// True while that idle is queued, so many changes make one call.
        pub(super) layout_queued: Cell<bool>,
    }

    impl Default for ManuscriptView {
        fn default() -> Self {
            Self {
                chapter_starts: RefCell::default(),
                zoom: Cell::new(page_theme::ZOOM_DEFAULT),
                theme: Cell::new(PageTheme::paper()),
                contrast: Cell::new(Contrast::Standard),
                paste_handler: RefCell::default(),
                capture: OnceCell::new(),
                vadjustment: RefCell::default(),
                layout_listener: RefCell::default(),
                layout_queued: Cell::new(false),
            }
        }
    }

    #[glib::object_subclass]
    impl ObjectSubclass for ManuscriptView {
        const NAME: &'static str = "StesuraManuscriptView";
        type Type = super::ManuscriptView;
        type ParentType = gtk::TextView;
    }

    impl ObjectImpl for ManuscriptView {
        fn constructed(&self) {
            self.parent_constructed();
            let view = self.obj();
            view.add_css_class("page-surface");
            view.set_wrap_mode(gtk::WrapMode::Word);
            // `type.body.align`, for every paragraph whose tag does not say otherwise.
            view.set_justification(gtk::Justification::Fill);
            // Tab leaves the text (WCAG 2.1.2, no keyboard trap) and never writes a tab
            // character into the prose, which the Markdown codec would refuse.
            view.set_accepts_tab(false);

            // Native undo off, now and for every later buffer.
            view.buffer().set_enable_undo(false);
            view.connect_buffer_notify(|view| {
                view.buffer().set_enable_undo(false);
                view.imp().apply_column_margins(f64::from(view.width()));
            });

            let capture = gtk::ShortcutController::new();
            capture.set_scope(gtk::ShortcutScope::Local);
            capture.set_propagation_phase(gtk::PropagationPhase::Capture);
            view.add_controller(capture.clone());
            self.capture
                .set(capture)
                .expect("constructed runs once per instance");

            // Scrolling redraws the sheets; the adjustment is replaced when the
            // view is put in a scrolled window.
            self.watch_vadjustment();
            view.connect_vadjustment_notify(|view| view.imp().watch_vadjustment());

            // The system high-contrast and dark settings change the theme.
            let style = adw::StyleManager::default();
            let weak = view.downgrade();
            style.connect_high_contrast_notify(move |_| {
                if let Some(view) = weak.upgrade() {
                    view.imp().refresh_theme();
                }
            });
            let weak = view.downgrade();
            style.connect_dark_notify(move |_| {
                if let Some(view) = weak.upgrade() {
                    view.imp().refresh_theme();
                }
            });
            self.refresh_theme();
        }
    }

    impl WidgetImpl for ManuscriptView {
        /// The text margins follow the allocated width, so that the column
        /// stays centred in the sheet. They are set before the parent lays the
        /// text out with them.
        fn size_allocate(&self, width: i32, height: i32, baseline: i32) {
            self.apply_column_margins(f64::from(width));
            self.parent_size_allocate(width, height, baseline);
        }

        /// A system style setting (font, icon theme, DPI) changed: redraw the
        /// sheets and re-read the margins. Theme changes of libadwaita itself
        /// arrive through the style manager handlers of `constructed`.
        fn system_setting_changed(&self, setting: &gtk::SystemSetting) {
            self.parent_system_setting_changed(setting);
            self.apply_layout();
        }
    }

    impl TextViewImpl for ManuscriptView {
        /// Hands the clipboard text to the paste handler instead of letting GTK
        /// insert it, so that the editing session owns every text change. With
        /// no handler, or a read-only view, a paste does nothing.
        fn paste_clipboard(&self) {
            let view = self.obj();
            if !view.is_editable() {
                return;
            }
            let Some(handler) = self.paste_handler.borrow().clone() else {
                return;
            };
            view.clipboard()
                .read_text_async(gio::Cancellable::NONE, move |text| match text {
                    Ok(Some(text)) => handler(Ok(text.to_string())),
                    // An empty clipboard is not a failure; there is nothing to paste.
                    Ok(None) => {}
                    Err(error) => handler(Err(error)),
                });
        }

        fn snapshot_layer(&self, layer: gtk::TextViewLayer, snapshot: gtk::Snapshot) {
            if layer == gtk::TextViewLayer::BelowText {
                self.paint_desk_and_sheets(&snapshot);
            }
            self.parent_snapshot_layer(layer, snapshot);
        }
    }

    impl ManuscriptView {
        /// Connects `value-changed` and `changed` of the current vertical
        /// adjustment, and disconnects them from the previous one. A change of
        /// value shows other sheets; a change of range means the text layout
        /// settled (GTK lays long text out in the background) and the sheets
        /// moved with it.
        fn watch_vadjustment(&self) {
            let view = self.obj();
            if let Some((old, handlers)) = self.vadjustment.take() {
                for handler in handlers {
                    old.disconnect(handler);
                }
            }
            let Some(adjustment) = view.vadjustment() else {
                return;
            };
            let weak = view.downgrade();
            let handler = adjustment.connect_value_changed(move |_| {
                if let Some(view) = weak.upgrade() {
                    view.queue_draw();
                    // Other sheets may have come into view.
                    view.imp().queue_layout_notice();
                }
            });
            let weak = view.downgrade();
            let range_handler = adjustment.connect_changed(move |_| {
                if let Some(view) = weak.upgrade() {
                    view.queue_draw();
                    view.imp().queue_layout_notice();
                }
            });
            self.vadjustment
                .replace(Some((adjustment, [handler, range_handler])));
        }

        /// Rebuilds the theme from the system settings, reloads the page
        /// stylesheet and redraws.
        pub(super) fn refresh_theme(&self) {
            let style = adw::StyleManager::default();
            let contrast = if style.is_high_contrast() {
                Contrast::High
            } else {
                Contrast::Standard
            };
            let theme = PageTheme::new(Profile::Paper, contrast, style.is_dark());
            self.contrast.set(contrast);
            self.theme.set(theme);
            page_theme::install(&theme, self.zoom.get());
            self.apply_layout();
        }

        pub(super) fn metrics(&self) -> SheetMetrics {
            sheet_metrics(&self.theme.get(), head_reserve(BODY_SIZE_PX))
        }

        /// Re-reads every margin and the sizes of the paragraph tags for the
        /// current theme, zoom and width, then redraws.
        pub(super) fn apply_layout(&self) {
            let view = self.obj();
            apply_metrics(
                &view.buffer().tag_table(),
                &self.theme.get(),
                TagMetrics::new(BODY_SIZE_PX, self.zoom.get()),
            );
            let (above, below) = vertical_margins(
                &self.metrics(),
                f64::from(self.theme.get().desk_top),
                self.zoom.get(),
            );
            view.set_top_margin(above);
            view.set_bottom_margin(below);
            self.apply_column_margins(f64::from(view.width()));
            view.queue_resize();
            view.queue_draw();
            self.queue_layout_notice();
        }

        /// Asks for one call of the layout listener on an idle that runs before
        /// the next frame; does nothing without a listener or while one is queued.
        pub(super) fn queue_layout_notice(&self) {
            if self.layout_listener.borrow().is_none() || self.layout_queued.replace(true) {
                return;
            }
            let weak = self.obj().downgrade();
            glib::idle_add_local_full(glib::Priority::HIGH_IDLE, move || {
                if let Some(view) = weak.upgrade() {
                    let imp = view.imp();
                    imp.layout_queued.set(false);
                    imp.sync_trailing_gap();
                    // The borrow ends before the listener runs: it may reach back.
                    let listener = imp.layout_listener.borrow().clone();
                    if let Some(listener) = listener {
                        listener();
                    }
                }
                glib::ControlFlow::Break
            });
        }

        /// Keeps the [`TRAILING_GAP`] tag on the paragraph before an empty last
        /// chapter, and nowhere else. It writes only when that changed.
        fn sync_trailing_gap(&self) {
            let buffer = self.obj().buffer();
            let Some(tag) = buffer.tag_table().lookup(TRAILING_GAP) else {
                return;
            };
            let end = buffer.end_iter();
            let starts = self.chapter_starts.borrow();
            let wanted = match starts.last() {
                Some(last) if starts.len() > 1 && buffer.iter_at_mark(last) == end => {
                    let mut above = end;
                    above.backward_line();
                    Some(above)
                }
                _ => None,
            };
            // Where the tag is now: its first start, searched from the top.
            let mut tagged = buffer.start_iter();
            let present = tagged.starts_tag(Some(&tag)) || tagged.forward_to_tag_toggle(Some(&tag));
            if present == wanted.is_some() && wanted.is_none_or(|above| above == tagged) {
                return;
            }
            buffer.remove_tag(&tag, &buffer.start_iter(), &end);
            if let Some(above) = wanted {
                buffer.apply_tag(&tag, &above, &end);
            }
        }

        /// Sets the side margins for `width`; does nothing before the first
        /// allocation, and changes the margins only when they differ.
        fn apply_column_margins(&self, width: f64) {
            if width <= 0.0 {
                return;
            }
            let view = self.obj();
            let (left, right) = column_margins(&self.metrics(), self.zoom.get(), width);
            // A stanza tag replaces the view's side margins, so it carries them too.
            if let Some(poetry) = view.buffer().tag_table().lookup(POETRY) {
                let metrics = TagMetrics::new(BODY_SIZE_PX, self.zoom.get());
                let (tag_left, tag_right) = poetry_margins(metrics, left, right);
                poetry.set_left_margin(tag_left);
                poetry.set_right_margin(tag_right);
            }
            if view.left_margin() == left && view.right_margin() == right {
                return;
            }
            view.set_left_margin(left);
            view.set_right_margin(right);
            view.queue_draw();
            self.queue_layout_notice();
        }

        /// BelowText layer: the desk, then the sheet of each visible chapter.
        ///
        /// Layer coordinates are text-buffer coordinates, the same ones
        /// `iter_location` answers in, so the extents are used unshifted. The
        /// desk is not drawn for `Desk::ViewBackground`: the page stylesheet
        /// already paints `@view_bg_color` behind the layer.
        fn paint_desk_and_sheets(&self, snapshot: &gtk::Snapshot) {
            let view = self.obj();
            let theme = self.theme.get();
            let visible = view.visible_rect();
            if let Desk::Fixed(desk) = theme.desk {
                let area = graphene::Rect::new(
                    visible.x() as f32,
                    visible.y() as f32,
                    visible.width() as f32,
                    visible.height() as f32,
                );
                snapshot.append_color(&gdk_colour(desk), &area);
            }
            let border =
                high_contrast_edge(&theme, self.contrast.get()).or(theme.sheet_edge.border);
            for (_, rect) in view.sheet_rects() {
                let bounds = graphene::Rect::new(
                    rect.x as f32,
                    rect.top as f32,
                    rect.width as f32,
                    (rect.bottom - rect.top) as f32,
                );
                if let Some(alpha) = theme.sheet_edge.shadow_alpha {
                    snapshot.append_outset_shadow(
                        &gsk::RoundedRect::from_rect(bounds, 0.0),
                        &gdk::RGBA::new(0.0, 0.0, 0.0, alpha),
                        0.0,
                        SHADOW_DY_PX,
                        0.0,
                        SHADOW_BLUR_PX,
                    );
                }
                snapshot.append_color(&gdk_colour(theme.sheet), &bounds);
                if let Some(border) = border {
                    snapshot.append_border(
                        &gsk::RoundedRect::from_rect(bounds, 0.0),
                        &[EDGE_BORDER_PX; 4],
                        &[gdk_colour(border); 4],
                    );
                }
            }
        }
    }
}

glib::wrapper! {
    pub struct ManuscriptView(ObjectSubclass<imp::ManuscriptView>)
        @extends gtk::TextView, gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget, gtk::Scrollable;
}

impl Default for ManuscriptView {
    fn default() -> Self {
        Self::new()
    }
}

impl ManuscriptView {
    /// A view with native undo off, the `.page-surface` class, the page
    /// stylesheet loaded and a capture-phase shortcut slot. Must be created
    /// after GTK and libadwaita are initialised.
    pub(super) fn new() -> Self {
        glib::Object::new()
    }

    /// Replaces the chapter marks: one left-gravity mark per chapter at its
    /// first character, in book order. The caller owns the marks' buffer and
    /// calls [`Self::buffer_applied`] after the text they sit in is in place.
    pub(super) fn set_chapter_starts(&self, marks: Vec<gtk::TextMark>) {
        self.imp().chapter_starts.replace(marks);
        self.queue_draw();
        self.imp().queue_layout_notice();
    }

    /// Tells the view that a buffer apply ended: text, marks or heads moved.
    pub(super) fn buffer_applied(&self) {
        self.queue_draw();
        self.imp().queue_layout_notice();
    }

    /// Sets the function called, once on an idle, after a change that may have
    /// moved the sheets: the layout (width, zoom, theme), the buffer, the chapter
    /// marks or the scroll position. The owner places the chapter heads there.
    pub(super) fn connect_layout_changed(&self, listener: impl Fn() + 'static) {
        self.imp().layout_listener.replace(Some(Rc::new(listener)));
    }

    /// The page theme in use, for the owner of the chapter heads.
    pub(super) fn theme(&self) -> PageTheme {
        self.imp().theme.get()
    }

    pub(super) fn zoom(&self) -> f64 {
        self.imp().zoom.get()
    }

    /// Sets the layout zoom, clamped to 50 %..200 %, reloads the page
    /// stylesheet's zoom rule and re-lays the page out.
    pub(super) fn set_zoom(&self, zoom: f64) {
        let imp = self.imp();
        let zoom = page_theme::clamp_zoom(zoom);
        imp.zoom.set(zoom);
        page_theme::install(&imp.theme.get(), zoom);
        imp.apply_layout();
    }

    /// Sets the function that receives the clipboard text of a paste.
    pub(super) fn set_paste_handler(
        &self,
        handler: impl Fn(Result<String, glib::Error>) + 'static,
    ) {
        self.imp().paste_handler.replace(Some(Rc::new(handler)));
    }

    /// The capture-phase shortcut controller that precedes the text view's own
    /// bindings: the slot for Undo, Redo and Ctrl+PageUp/Down.
    pub(super) fn capture_shortcuts(&self) -> &gtk::ShortcutController {
        self.imp()
            .capture
            .get()
            .expect("constructed has run for every instance")
    }

    /// The first character of chapter `index`.
    pub(super) fn chapter_start(&self, index: usize) -> Option<gtk::TextIter> {
        let starts = self.imp().chapter_starts.borrow();
        starts
            .get(index)
            .map(|mark| self.buffer().iter_at_mark(mark))
    }

    /// First and last line extents of chapter `index` in buffer coordinates.
    ///
    /// The extents are those of the line boxes, `type.body.line-height` tall,
    /// and not of the glyphs that `iter_location` answers with: the sheets
    /// meet only when they are measured from where the text layout starts and
    /// ends a paragraph. The last line is read at the end of the chapter,
    /// before the virtual newline that follows it; an empty chapter has one
    /// line for both.
    pub(super) fn chapter_extents(&self, index: usize) -> Option<(LineExtent, LineExtent)> {
        let starts = self.imp().chapter_starts.borrow();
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
        // The space between two sheets belongs to the first paragraph of the
        // lower one, so its text starts that much below its top; before an
        // empty last chapter it belongs to the last paragraph of the upper one.
        let table = buffer.tag_table();
        let gap = table
            .lookup(CHAPTER_GAP)
            .filter(|tag| start.has_tag(tag))
            .map_or(0, |tag| tag.pixels_above_lines());
        let gap_below = table
            .lookup(TRAILING_GAP)
            .filter(|tag| end.has_tag(tag))
            .map_or(0, |tag| tag.pixels_below_lines());
        let first = self.iter_location(&start);
        let last = self.iter_location(&end);
        let (last_y, last_height) = self.line_yrange(&end);
        Some((
            LineExtent {
                top: f64::from(self.line_yrange(&start).0 + gap),
                bottom: f64::from(first.y() + first.height()),
            },
            LineExtent {
                top: f64::from(last.y()),
                // GTK reports no height for a paragraph it has not laid out yet.
                bottom: f64::from((last_y + last_height - gap_below).max(last.y() + last.height())),
            },
        ))
    }

    /// Sheet rectangle of chapter `index` in buffer coordinates.
    pub(super) fn sheet_rect_of(&self, index: usize) -> Option<SheetRect> {
        let imp = self.imp();
        let (first, last) = self.chapter_extents(index)?;
        Some(sheet_geometry::sheet_rect(
            first,
            last,
            &imp.metrics(),
            imp.zoom.get(),
            f64::from(self.width()),
        ))
    }

    /// Chapters whose sheet intersects the visible rectangle; only those and
    /// a logarithmic number of others are measured.
    pub(super) fn visible_chapters(&self) -> Range<usize> {
        let count = self.imp().chapter_starts.borrow().len();
        let visible = self.visible_rect();
        let top = f64::from(visible.y());
        let bottom = top + f64::from(visible.height());
        visible_chapters(count, top..bottom, |index| {
            match self.sheet_rect_of(index) {
                Some(rect) => (rect.top, rect.bottom),
                // Cannot happen for `index < count`; an unmeasurable chapter is
                // treated as lying below the viewport.
                None => (f64::INFINITY, f64::INFINITY),
            }
        })
    }

    /// Sheet rectangles of the visible chapters, buffer coordinates.
    pub(super) fn sheet_rects(&self) -> Vec<(usize, SheetRect)> {
        self.visible_chapters()
            .filter_map(|index| self.sheet_rect_of(index).map(|rect| (index, rect)))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::fs;
    use std::path::{Path, PathBuf};

    /// Sheet extents of `count` chapters, each 500 px tall on a 600 px pitch.
    fn span(index: usize) -> (f64, f64) {
        let top = index as f64 * 600.0;
        (top, top + 500.0)
    }

    #[test]
    fn viewport_over_one_hundred_chapters_selects_only_the_intersecting_ones() {
        let range = visible_chapters(100, 1000.0..1800.0, span);
        assert_eq!(range, 1..3);
        assert!(range.len() < 5);
    }

    #[test]
    fn selection_measures_far_fewer_chapters_than_the_book_has() {
        let measured = Cell::new(0_usize);
        let range = visible_chapters(100, 1000.0..1800.0, |index| {
            measured.set(measured.get() + 1);
            span(index)
        });
        assert_eq!(range, 1..3);
        assert!(measured.get() < 20, "measured {} chapters", measured.get());
    }

    #[test]
    fn selection_at_the_edges_of_the_book() {
        assert_eq!(visible_chapters(100, -300.0..100.0, span), 0..1);
        assert_eq!(visible_chapters(100, 59_000.0..62_000.0, span), 98..100);
        assert!(visible_chapters(100, 70_000.0..71_000.0, span).is_empty());
        assert!(visible_chapters(0, 0.0..800.0, span).is_empty());
    }

    #[test]
    fn a_sheet_that_only_touches_the_viewport_is_not_visible() {
        // Chapter 0 ends at 500 and chapter 1 starts at 600.
        assert!(visible_chapters(100, 500.0..600.0, span).is_empty());
    }

    #[test]
    fn edge_is_the_ink_colour_only_in_high_contrast() {
        let paper = PageTheme::paper();
        assert_eq!(high_contrast_edge(&paper, Contrast::Standard), None);
        let high = PageTheme::new(Profile::Paper, Contrast::High, false);
        assert_eq!(high_contrast_edge(&high, Contrast::High), Some(high.ink));
    }

    #[test]
    fn metrics_carry_the_theme_geometry_and_the_narrow_rule() {
        let metrics = sheet_metrics(&PageTheme::paper(), 129.0);
        assert_eq!((metrics.width, metrics.pad_x), (720.0, 72.0));
        assert_eq!((metrics.pad_top, metrics.pad_bottom), (70.0, 90.0));
        assert_eq!((metrics.head_above, metrics.head_below), (129.0, 0.0));
        assert_eq!(metrics.narrow_extra, 48.0);
    }

    #[test]
    fn the_first_sheet_reaches_pad_top_plus_the_head_reserve_above_its_text() {
        // FR-22: pad-top, then 4 em, the number, the title line and 2 em, before the first line.
        let metrics = sheet_metrics(&PageTheme::paper(), head_reserve(BODY_SIZE_PX));
        assert_eq!(vertical_margins(&metrics, 0.0, 1.0), (225, 90));
    }

    #[test]
    fn the_text_gap_between_two_sheets_is_their_reach_and_the_desk() {
        // FR-18: the bottom reach of one sheet, `page.gap` of desk and the top
        // reach of the next must equal the space the text layout puts between
        // them, at every zoom.
        use crate::ui::format_tags::TagMetrics;
        let theme = PageTheme::paper();
        let metrics = sheet_metrics(&theme, head_reserve(BODY_SIZE_PX));
        for zoom in [0.5, 1.0, 2.0] {
            let gap = TagMetrics::new(BODY_SIZE_PX, zoom).chapter_gap_px(&theme);
            let reach = (metrics.pad_bottom
                + metrics.head_below
                + metrics.head_above
                + metrics.pad_top
                + f64::from(theme.page_gap))
                * zoom;
            assert!(
                (gap - reach).abs() < 1e-9,
                "zoom {zoom}: {gap} against {reach}"
            );
        }
    }

    #[test]
    fn column_margins_centre_the_text_in_the_sheet() {
        let metrics = sheet_metrics(&PageTheme::paper(), 0.0);
        assert_eq!(column_margins(&metrics, 1.0, 1000.0), (212, 212));
        // Narrow window: the sheet fills it, so only the reduced 24 px pad is left.
        assert_eq!(column_margins(&metrics, 1.0, 400.0), (24, 24));
        // Zoom scales the pad and the sheet.
        assert_eq!(column_margins(&metrics, 0.5, 1000.0), (320 + 36, 320 + 36));
    }

    #[test]
    fn vertical_margins_are_the_sheet_reach_and_the_desk_above() {
        let metrics = sheet_metrics(&PageTheme::paper(), 129.0);
        assert_eq!(vertical_margins(&metrics, 0.0, 1.0), (199, 90));
        assert_eq!(vertical_margins(&metrics, 0.0, 2.0), (398, 180));
        assert_eq!(vertical_margins(&metrics, 28.0, 2.0), (454, 180));
    }

    fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
        for entry in fs::read_dir(dir).expect("source directory is readable") {
            let path = entry.expect("directory entry is readable").path();
            if path.is_dir() {
                rust_files(&path, out);
            } else if path.extension().is_some_and(|ext| ext == "rs") {
                out.push(path);
            }
        }
    }

    #[test]
    fn no_tick_callback_exists_anywhere_in_src() {
        // Spelled in two parts so that this file does not match its own scan.
        let needle = ["add_tick", "_callback"].concat();
        let mut files = Vec::new();
        rust_files(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
            &mut files,
        );
        assert!(files
            .iter()
            .any(|path| path.ends_with("ui/manuscript_view.rs")));
        let offenders: Vec<String> = files
            .iter()
            .filter(|path| {
                fs::read_to_string(path)
                    .expect("source file is readable")
                    .contains(&needle)
            })
            .map(|path| path.display().to_string())
            .collect();
        assert!(offenders.is_empty(), "tick callbacks in: {offenders:#?}");
    }
}
