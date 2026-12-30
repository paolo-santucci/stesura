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
//! - copy and cut go first to the handler set with
//!   [`ManuscriptView::set_copy_handler`], which keeps the formatting.
//!
//! Undo, Redo and Ctrl+PageUp/Down come before the text view's own bindings from
//! the [`PageArea`](super::page_area::PageArea) around the view.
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

use std::cell::{Cell, RefCell};
use std::ops::Range;
use std::rc::Rc;
use std::time::{Duration, Instant};

use adw::prelude::*;
use gtk::subclass::prelude::*;
use gtk::{gdk, gio, glib, graphene, gsk};

use super::block_caret;
use super::box_frame;
use super::break_marks;
use super::chapter_heads::head_reserve;
use super::format_tags::{
    apply_metrics, apply_search_look, box_margins, poetry_margins, TagMetrics, CHAPTER_GAP, LITRPG,
    POETRY,
};
use super::look;
use super::page_glide::{PageGlide, Travel};
use super::page_theme::{self, Color, Desk, PageTheme};
use super::selection_rows::{leading, text_rows, TextRow};
use super::sheet_fill::{self, FillSizes};
use super::sheet_geometry::{self, LineExtent, SheetMetrics, SheetRect};
use super::typewriter;
use super::unit_focus::{UnitFocus, UnitRow};

/// `page.width + 2 x 24 px` rule of bible 4.4: extra window width the sheet needs.
const NARROW_EXTRA: f64 = 48.0;
/// Width of the sheet border in high contrast (bible 4.5).
const EDGE_BORDER_PX: f32 = 1.0;
/// Blur radius and vertical offset of the sheet shadow `0 4px 30px` (bible 4.1).
const SHADOW_BLUR_PX: f32 = 30.0;
const SHADOW_DY_PX: f32 = 4.0;
/// How far from its place a sheet can be and still count as there: GTK rounds the
/// lines and the scroll on their own.
const ARRIVED_PX: f64 = 2.0;
/// How long the view goes after a chapter it was asked to show, so that it never
/// takes the scroll from the author later.
const SHOW_CHAPTER_LIMIT: Duration = Duration::from_secs(2);
/// How long a glide waits for the text to be laid out before the view goes without
/// one: longer would read as a command that did nothing.
const GLIDE_WAIT: Duration = Duration::from_millis(150);

/// The place of the window that shows a chapter.
struct ChapterPlace {
    /// The top of the window, in buffer coordinates.
    top: f64,
    /// Where that puts the first line, as a part of the window.
    align: f64,
}

/// What stands on the paper under the last line of a chapter, from the top.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum EndSpace {
    /// The frame of a LitRPG box, below its last line. The view finds it by itself.
    Box,
    /// The sketch of its last section.
    Sketch,
    /// Its footnotes.
    Footnotes,
}

impl EndSpace {
    const COUNT: usize = 3;
}

/// A chapter the view was asked to show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Wanted {
    index: usize,
    travel: Travel,
    asked: Instant,
}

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
    let sheet = sheet_geometry::sheet_rect(origin, origin, metrics, zoom, width, 0.0);
    let pad = sheet_geometry::pad_x(metrics, zoom, width);
    let left = (sheet.x + pad).round() as i32;
    let right = (width - (sheet.x + sheet.width) + pad).round() as i32;
    (left, right)
}

/// Top text margin: the reach of the first sheet above the text, and `desk_top`
/// pixels of desk above that sheet.
pub(super) fn top_margin(metrics: &SheetMetrics, desk_top: f64, zoom: f64) -> i32 {
    ((desk_top + metrics.head_above + metrics.pad_top) * zoom).round() as i32
}

/// `color` as a GDK colour for the snapshot. `PageTheme`'s own accessor for it
/// is not used here because `page_theme::tests::colour_literals_live_only_in_page_theme`
/// scans every other file for the substring of its name.
pub(super) fn gdk_colour(color: Color) -> gdk::RGBA {
    let channel = |value: u8| f32::from(value) / 255.0;
    gdk::RGBA::new(channel(color.r), channel(color.g), channel(color.b), 1.0)
}

/// Receives the clipboard text of a paste, or why it could not be read.
pub(super) type PasteHandler = Rc<dyn Fn(Result<String, glib::Error>)>;
/// Copies the selection, and cuts it for `true`. `false` leaves it to GTK.
pub(super) type CopyHandler = Rc<dyn Fn(bool) -> bool>;

/// Paints a sheet of paper on the desk, with its shadow or its border.
pub(super) fn paint_sheet(snapshot: &gtk::Snapshot, theme: &PageTheme, bounds: &graphene::Rect) {
    let shape = gsk::RoundedRect::from_rect(*bounds, 0.0);
    if let Some(alpha) = theme.sheet_edge.shadow_alpha {
        snapshot.append_outset_shadow(
            &shape,
            &gdk::RGBA::new(0.0, 0.0, 0.0, alpha),
            0.0,
            SHADOW_DY_PX,
            0.0,
            SHADOW_BLUR_PX,
        );
    }
    snapshot.append_color(&gdk_colour(theme.sheet), bounds);
    if let Some(border) = theme.sheet_edge.border {
        snapshot.append_border(&shape, &[EDGE_BORDER_PX; 4], &[gdk_colour(border); 4]);
    }
}

/// How long the scroll is held after an edit that moved the gap above the last
/// chapter: GTK lays the text out within some frames.
const HOLD_TIME: Duration = Duration::from_millis(250);

/// A scroll value to go back to when the layout moves it.
#[derive(Clone, Copy, Debug)]
struct HeldScroll {
    value: f64,
    since: Instant,
    /// Whether one allocation went back to it.
    is_kept: bool,
}

/// The line of the caret on its way to the place typewriter scrolling holds it at.
#[derive(Clone, Copy, Debug)]
struct DueLine {
    since: Instant,
    /// Whether the scroll went there once.
    is_brought: bool,
}

mod imp {
    use super::*;

    pub struct ManuscriptView {
        /// Left-gravity marks, one per chapter, at its first character.
        pub(super) chapter_starts: RefCell<Vec<gtk::TextMark>>,
        pub(super) zoom: Cell<f64>,
        pub(super) theme: Cell<PageTheme>,
        pub(super) paste_handler: RefCell<Option<PasteHandler>>,
        pub(super) copy_handler: RefCell<Option<CopyHandler>>,
        /// The adjustment whose `value-changed` and `changed` are connected, with
        /// the two handlers.
        pub(super) vadjustment: RefCell<Option<(gtk::Adjustment, [glib::SignalHandlerId; 2])>>,
        /// Told, on an idle, that the sheets may have moved.
        pub(super) layout_listeners: RefCell<Vec<Rc<dyn Fn()>>>,
        /// The space a note takes under the text of each chapter; none past its end.
        pub(super) end_spaces: RefCell<[Vec<i32>; EndSpace::COUNT]>,
        /// The last line of the book is an empty line of a LitRPG box.
        pub(super) ends_in_open_box: Cell<bool>,
        /// True while that idle is queued, so many changes make one call.
        pub(super) layout_queued: Cell<bool>,
        /// The chapter to bring into view, until its sheet is there, and when to
        /// give up.
        pub(super) wanted_chapter: Cell<Option<Wanted>>,
        /// The scroll to that chapter, while the author watches it.
        pub(super) glide: PageGlide,
        /// Whether every sheet had its blank paper at the last layout notice.
        pub(super) sheets_settled: Cell<bool>,
        /// Whether the chapter before the last holds the gap of an empty last one.
        pub(super) last_is_empty: Cell<bool>,
        /// The scroll to keep while GTK lays out an edit that moved that gap.
        pub(super) held_scroll: Cell<Option<HeldScroll>>,
        /// Whether an edit moved that gap and GTK has not laid the text out since.
        pub(super) gap_is_moving: Cell<bool>,
        /// The part of the text in full ink.
        pub(super) focus: UnitFocus,
        /// Typewriter scrolling. Nothing below counts while it is off.
        pub(super) holds_line: Cell<bool>,
        /// Set by what moves the line, until GTK has laid the text out.
        pub(super) due_line: Cell<Option<DueLine>>,
        /// The caret is a block over a character.
        pub(super) block_caret: Cell<bool>,
        /// The last thing the author did was to point: the caret goes where they
        /// clicked, and the page must not run away under the pointer.
        pub(super) is_pointing: Cell<bool>,
    }

    impl Default for ManuscriptView {
        fn default() -> Self {
            Self {
                chapter_starts: RefCell::default(),
                zoom: Cell::new(page_theme::ZOOM_DEFAULT),
                theme: Cell::new(PageTheme::paper()),
                paste_handler: RefCell::default(),
                copy_handler: RefCell::default(),
                vadjustment: RefCell::default(),
                layout_listeners: RefCell::default(),
                end_spaces: RefCell::default(),
                ends_in_open_box: Cell::new(false),
                layout_queued: Cell::new(false),
                wanted_chapter: Cell::new(None),
                glide: PageGlide::default(),
                sheets_settled: Cell::new(false),
                last_is_empty: Cell::new(false),
                held_scroll: Cell::new(None),
                gap_is_moving: Cell::new(false),
                focus: UnitFocus::default(),
                holds_line: Cell::new(false),
                due_line: Cell::new(None),
                block_caret: Cell::new(false),
                is_pointing: Cell::new(false),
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

            // Scrolling redraws the sheets; the adjustment is replaced when the
            // view is put in a scrolled window.
            self.watch_vadjustment();
            view.connect_vadjustment_notify(|view| view.imp().watch_vadjustment());

            // The author who writes, moves the caret or scrolls does not wait for
            // the page to arrive.
            view.connect_buffer_notify(|view| view.imp().watch_caret());
            self.watch_caret();
            let wheel = gtk::EventControllerScroll::new(gtk::EventControllerScrollFlags::VERTICAL);
            wheel.set_propagation_phase(gtk::PropagationPhase::Capture);
            let weak = view.downgrade();
            wheel.connect_scroll(move |_, _, _| {
                if let Some(view) = weak.upgrade() {
                    view.imp().wanted_chapter.set(None);
                    view.imp().held_scroll.set(None);
                    view.imp().due_line.set(None);
                    view.imp().glide.stop();
                }
                glib::Propagation::Proceed
            });
            view.add_controller(wheel);
            self.tell_pointer_from_keys();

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
            let weak = view.downgrade();
            style.connect_accent_color_notify(move |_| {
                if let Some(view) = weak.upgrade() {
                    view.imp().refresh_theme();
                }
            });
            look::connect_changed(&*view, |view| view.imp().refresh_theme());
            // Another text size of the system or of the interface.
            let settings = view.settings();
            settings.connect_gtk_xft_dpi_notify(glib::clone!(
                #[weak]
                view,
                move |_| view.imp().apply_layout()
            ));
            self.refresh_theme();
        }
    }

    impl WidgetImpl for ManuscriptView {
        /// The text margins follow the allocated width, so that the column
        /// stays centred in the sheet. They are set before the parent lays the
        /// text out with them.
        fn size_allocate(&self, width: i32, height: i32, baseline: i32) {
            self.apply_column_margins(f64::from(width));
            let was_height = self.obj().height();
            self.parent_size_allocate(width, height, baseline);
            self.keep_held_scroll();
            // The gap only changed paragraph, so neither the height of the page nor
            // the scroll tells that the sheets can be measured again.
            if self.gap_is_moving.replace(false) {
                self.queue_layout_notice();
            }
            if self.holds_line.get() && height != was_height {
                self.expect_line();
            }
            self.keep_line();
        }

        /// Stops a scroll of GTK that is under way. The scroller ends it after this with
        /// a jump to its target. The text view then lays out the lines there and sets the
        /// scroll again, and GTK 4.22 lets go of the frame clock twice
        /// (`gtk_adjustment_enable_animation`), which leaves the clock miscounted.
        fn unmap(&self) {
            if let Some(scroll) = self.obj().vadjustment() {
                // Setting a value ends the animation, also when it is the same value.
                scroll.set_value(scroll.value());
            }
            self.parent_unmap();
        }

        /// A system style setting (font, icon theme, DPI) changed: redraw the
        /// sheets and re-read the margins. Theme changes of libadwaita itself
        /// arrive through the style manager handlers of `constructed`.
        /// The page once, and the block of the caret over it when there is one.
        fn snapshot(&self, snapshot: &gtk::Snapshot) {
            if !self.shows_block() {
                self.parent_snapshot(snapshot);
                return;
            }
            let page = gtk::Snapshot::new();
            self.parent_snapshot(&page);
            if let Some(page) = page.to_node() {
                snapshot.append_node(&page);
                block_caret::paint(snapshot, &page, &self.block_area(), &self.theme.get());
            }
        }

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

        fn copy_clipboard(&self) {
            if !self.copy_passage(false) {
                self.parent_copy_clipboard();
            }
        }

        fn cut_clipboard(&self) {
            if !self.obj().is_editable() || !self.copy_passage(true) {
                self.parent_cut_clipboard();
            }
        }

        fn snapshot_layer(&self, layer: gtk::TextViewLayer, snapshot: gtk::Snapshot) {
            if layer == gtk::TextViewLayer::BelowText {
                self.paint_desk_and_sheets(&snapshot);
                self.paint_boxes(&snapshot);
                self.paint_selection(&snapshot);
                if let Some(colour) = self.theme.get().break_mark_colour() {
                    break_marks::paint(self.obj().upcast_ref(), &snapshot, &colour);
                }
            }
            if layer == gtk::TextViewLayer::AboveText {
                self.paint_focus(&snapshot);
            }
            self.parent_snapshot_layer(layer, snapshot);
        }
    }

    impl ManuscriptView {
        /// Gives the copy or the cut to the handler; `false` when GTK does it.
        fn copy_passage(&self, cut: bool) -> bool {
            // The borrow ends before the handler runs: a cut writes the buffer.
            let handler = self.copy_handler.borrow().clone();
            handler.is_some_and(|handler| handler(cut))
        }

        /// Brings a chapter that is on its way at once when the caret moves.
        fn watch_caret(&self) {
            let weak = self.obj().downgrade();
            let buffer = self.obj().buffer();
            buffer.connect_cursor_position_notify(move |_| {
                if let Some(view) = weak.upgrade() {
                    let imp = view.imp();
                    imp.glide.land();
                    if imp.block_caret.get() {
                        view.queue_draw();
                    }
                    let at_once = |wanted| Wanted {
                        travel: Travel::AtOnce,
                        ..wanted
                    };
                    imp.wanted_chapter
                        .set(imp.wanted_chapter.get().map(at_once));
                    if imp.holds_line.get() && !imp.is_pointing.get() {
                        imp.expect_line();
                    }
                }
            });
        }

        /// Notes whether the author points or types, before GTK moves the caret.
        fn tell_pointer_from_keys(&self) {
            let view = self.obj();
            let press = gtk::GestureClick::new();
            press.set_button(0);
            press.set_propagation_phase(gtk::PropagationPhase::Capture);
            let weak = view.downgrade();
            press.connect_pressed(move |_, _, _, _| {
                if let Some(view) = weak.upgrade() {
                    view.imp().is_pointing.set(true);
                    view.imp().due_line.set(None);
                }
            });
            view.add_controller(press);
            let keys = gtk::EventControllerKey::new();
            keys.set_propagation_phase(gtk::PropagationPhase::Capture);
            let weak = view.downgrade();
            keys.connect_key_pressed(move |_, _, _, _| {
                if let Some(view) = weak.upgrade() {
                    view.imp().is_pointing.set(false);
                }
                glib::Propagation::Proceed
            });
            view.add_controller(keys);
        }

        /// Asks for the line of the caret at its place after the next layout. Safe in
        /// a signal of the text, where the scroll must not move.
        pub(super) fn expect_line(&self) {
            self.due_line.set(Some(DueLine {
                since: Instant::now(),
                is_brought: false,
            }));
            self.queue_layout_notice();
        }

        /// Scrolls the line of the caret to its place while it is due. GTK can take
        /// more than one allocation, so it stays due for [`HOLD_TIME`], and for one
        /// scroll at least. After that the scroll belongs to the author.
        fn keep_line(&self) {
            let Some(due) = self.due_line.get() else {
                return;
            };
            if due.is_brought && due.since.elapsed() > HOLD_TIME {
                self.due_line.set(None);
                return;
            }
            let view = self.obj();
            // A chapter on its way ends with its first line at the same place.
            let is_on_the_way = self.glide.is_running() || self.wanted_chapter.get().is_some();
            if is_on_the_way || !view.is_mapped() {
                return;
            }
            let Some(scroll) = view.vadjustment() else {
                return;
            };
            self.due_line.set(Some(DueLine {
                is_brought: true,
                ..due
            }));
            let buffer = view.buffer();
            let line = view.iter_location(&buffer.iter_at_mark(&buffer.get_insert()));
            // Buffer coordinates start below the top margin of the view.
            let above = scroll.value() - f64::from(view.visible_rect().y());
            let value = self.top_holding(&line) + above;
            if (value - scroll.value()).abs() >= 1.0 {
                scroll.set_value(value);
            }
        }

        /// The top of the window that has `line` at its place, in the coordinates of
        /// the line and in whole pixels.
        fn top_holding(&self, line: &gdk::Rectangle) -> f64 {
            let middle = f64::from(line.y()) + f64::from(line.height()) / 2.0;
            let height = f64::from(self.obj().visible_rect().height());
            typewriter::top_holding(middle, height).round()
        }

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
            let theme = PageTheme::current();
            self.theme.set(theme);
            page_theme::install(&theme, self.zoom.get());
            apply_search_look(&self.obj().buffer().tag_table(), &theme);
            self.apply_layout();
        }

        /// From the pixels of the page tokens to those of the screen: the zoom times
        /// the text scale. The type follows the latter by itself, so the sheet and
        /// the space around the text must follow it too.
        pub(super) fn scale(&self) -> f64 {
            self.zoom.get() * page_theme::text_scale(&self.obj().settings())
        }

        pub(super) fn metrics(&self) -> SheetMetrics {
            sheet_metrics(&self.theme.get(), head_reserve(self.theme.get().body_px))
        }

        /// Re-reads every margin and the sizes of the paragraph tags for the
        /// current theme, zoom and width, then redraws.
        pub(super) fn apply_layout(&self) {
            let view = self.obj();
            apply_metrics(
                &view.buffer().tag_table(),
                &self.theme.get(),
                TagMetrics::new(self.theme.get().body_px, self.scale()),
            );
            let desk_top = f64::from(self.theme.get().desk_top);
            view.set_top_margin(top_margin(&self.metrics(), desk_top, self.scale()));
            self.apply_column_margins(f64::from(view.width()));
            view.queue_resize();
            view.queue_draw();
            self.queue_layout_notice();
        }

        /// Asks for one call of the layout listeners on an idle that runs before
        /// the next frame; does nothing without a listener or while one is queued.
        pub(super) fn queue_layout_notice(&self) {
            if self.layout_listeners.borrow().is_empty() || self.layout_queued.replace(true) {
                return;
            }
            let weak = self.obj().downgrade();
            glib::idle_add_local_full(glib::Priority::HIGH_IDLE, move || {
                if let Some(view) = weak.upgrade() {
                    let imp = view.imp();
                    imp.layout_queued.set(false);
                    if !view.has_measured_sheets() {
                        // The allocation to come queues the next notice.
                        return glib::ControlFlow::Break;
                    }
                    imp.sync_sheet_fill();
                    imp.follow_wanted_chapter();
                    imp.keep_line();
                    // The borrow ends before a listener runs: it may reach back.
                    let listeners = imp.layout_listeners.borrow().clone();
                    for listener in listeners {
                        listener();
                    }
                }
                glib::ControlFlow::Break
            });
        }

        /// Least height of a sheet: the viewport less the desk above and below.
        pub(super) fn min_sheet_height(&self) -> f64 {
            let desk = f64::from(self.theme.get().desk_top) * self.scale();
            f64::from(self.obj().height()) - 2.0 * desk
        }

        fn start_iters(&self) -> Vec<gtk::TextIter> {
            let buffer = self.obj().buffer();
            let marks = self.chapter_starts.borrow();
            marks.iter().map(|mark| buffer.iter_at_mark(mark)).collect()
        }

        /// Keeps the page still when an edit of the last chapter changes what holds
        /// the gap above it ([`sheet_fill::pass_last_gap`]).
        ///
        /// Every line stays at its place in the text, but GTK holds the scroll by the
        /// top of a paragraph, and the gap goes from one paragraph to the next: the
        /// page would go down by the gap. So the scroll value is put back.
        pub(super) fn pass_last_gap(&self) {
            let view = self.obj();
            let scroll = view.vadjustment().map(|scroll| scroll.value());
            let zoom = self.scale();
            let gap =
                TagMetrics::new(self.theme.get().body_px, zoom).chapter_gap_px(&self.theme.get());
            let starts = self.start_iters();
            let was_empty = self.last_is_empty.get();
            let is_empty = sheet_fill::pass_last_gap(&view.buffer(), &starts, was_empty, gap);
            self.last_is_empty.set(is_empty);
            if is_empty == was_empty || !view.is_mapped() {
                return;
            }
            self.gap_is_moving.set(true);
            if self.glide.is_running() {
                // The page is still on its way: its place is the end of the way.
                self.wanted_chapter.set(Some(Wanted {
                    index: starts.len() - 1,
                    travel: Travel::AtOnce,
                    asked: Instant::now(),
                }));
            } else {
                self.held_scroll.set(scroll.map(|value| HeldScroll {
                    value,
                    since: Instant::now(),
                    is_kept: false,
                }));
            }
        }

        /// Puts the scroll back after a layout that [`Self::pass_last_gap`] started,
        /// unless GTK went to a caret that is out of sight from there. GTK can take
        /// more than one allocation, so the scroll is held for [`HOLD_TIME`], and for
        /// one allocation at least, however late it comes.
        fn keep_held_scroll(&self) {
            // Typewriter scrolling has a place of its own for the line.
            if self.holds_line.get() {
                self.held_scroll.set(None);
            }
            let Some(held) = self.held_scroll.get() else {
                return;
            };
            if held.is_kept && held.since.elapsed() > HOLD_TIME {
                self.held_scroll.set(None);
                return;
            }
            let view = self.obj();
            let Some(scroll) = view.vadjustment() else {
                return;
            };
            self.held_scroll.set(Some(HeldScroll {
                is_kept: true,
                ..held
            }));
            let buffer = view.buffer();
            let caret = view.iter_location(&buffer.iter_at_mark(&buffer.get_insert()));
            // Buffer coordinates start below the top margin of the view.
            let above = scroll.value() - f64::from(view.visible_rect().y());
            let top = f64::from(caret.y()) + above;
            let bottom = top + f64::from(caret.height());
            if top >= held.value && bottom <= held.value + scroll.page_size() {
                scroll.set_value(held.value);
            }
        }

        /// Gives short chapters their blank paper ([`sheet_fill`]). The last
        /// one's is the bottom margin, with the desk below its sheet.
        fn sync_sheet_fill(&self) {
            let view = self.obj();
            let (theme, zoom) = (self.theme.get(), self.scale());
            let metrics = self.metrics();
            let above = (metrics.head_above + metrics.pad_top) * zoom;
            let below = (metrics.pad_bottom + metrics.head_below) * zoom;
            let sizes = FillSizes {
                min_height: self.min_sheet_height(),
                padding: above + below,
                chapter_gap: TagMetrics::new(self.theme.get().body_px, zoom).chapter_gap_px(&theme),
            };
            // The iterators stay valid: tags do not change the text.
            let starts = self.start_iters();
            self.sync_box_spaces(&starts);
            let last_is_empty =
                starts.len() > 1 && starts.last() == Some(&view.buffer().end_iter());
            self.last_is_empty.set(last_is_empty);
            let gap_above = |iter: &gtk::TextIter| view.chapter_gap_at(iter);
            let note_below = |index| view.end_space(index);
            let filled =
                sheet_fill::sync(view.upcast_ref(), &starts, &sizes, gap_above, note_below);
            let mut is_settled = filled.is_settled;
            if let Some(blank) = filled.below_last {
                let note = f64::from(view.end_space(starts.len().saturating_sub(1)));
                let desk = f64::from(theme.desk_top) * zoom;
                let mut margin = (below + desk + blank + note).round() as i32;
                if self.holds_line.get() {
                    let room = typewriter::room_below(f64::from(view.height()));
                    margin = margin.max(room.ceil() as i32);
                }
                if view.bottom_margin() != margin {
                    view.set_bottom_margin(margin);
                    is_settled = false;
                }
            }
            self.sheets_settled.set(is_settled);
        }

        /// Keeps the paper under each chapter that a LitRPG box ends free for its frame.
        /// Set in place: the sheets of this very pass count with it.
        fn sync_box_spaces(&self, starts: &[gtk::TextIter]) {
            let pad = self.tag_metrics().box_pad_px().round() as i32;
            let ends_open = self.ends_in_open_box.get();
            let buffer_end = self.obj().buffer().end_iter();
            let ends = (1..=starts.len()).map(|next| {
                let mut end = starts.get(next).copied().unwrap_or(buffer_end);
                if next < starts.len() {
                    end.backward_char();
                }
                end
            });
            let spaces = ends
                .map(|end| {
                    if box_frame::ends_chapter(&end, ends_open) {
                        pad
                    } else {
                        0
                    }
                })
                .collect();
            self.end_spaces.borrow_mut()[EndSpace::Box as usize] = spaces;
        }

        pub(super) fn tag_metrics(&self) -> TagMetrics {
            TagMetrics::new(self.theme.get().body_px, self.scale())
        }

        /// Scrolls to the chapter that is wanted on screen, and again until its sheet
        /// is there. One scroll is not enough: the paper of a new chapter and of the
        /// one before it is known only after GTK laid their text out, and in a long
        /// book the text above still grows while the scroll is under way.
        ///
        /// A glide waits for the paper first, or the page would set off for a place
        /// that moves away.
        fn follow_wanted_chapter(&self) {
            let Some(wanted) = self.wanted_chapter.get() else {
                return;
            };
            if wanted.asked.elapsed() > SHOW_CHAPTER_LIMIT {
                self.wanted_chapter.set(None);
                return;
            }
            let view = self.obj();
            // A view off screen is not laid out, so it gets one scroll and no more.
            if !view.is_mapped() {
                self.wanted_chapter.set(None);
                self.scroll_to_chapter(wanted.index);
                return;
            }
            let glides = wanted.travel == Travel::Glide && wanted.asked.elapsed() < GLIDE_WAIT;
            if !glides {
                self.scroll_to_chapter(wanted.index);
            }
            // GTK lays text out on idles of a higher priority than this one, so only
            // here is the place of the sheet the last one.
            let weak = view.downgrade();
            glib::idle_add_local_once(move || {
                let Some(view) = weak.upgrade() else {
                    return;
                };
                let imp = view.imp();
                if imp.wanted_chapter.get() != Some(wanted) {
                    return;
                }
                if !imp.sheets_settled.get() {
                    imp.queue_layout_notice();
                } else if glides {
                    imp.wanted_chapter.set(None);
                    imp.glide_to_chapter(wanted.index);
                } else if imp.scroll_to_chapter(wanted.index) {
                    imp.wanted_chapter.set(None);
                    imp.keep_line();
                }
                // A scroll under way queues the next notice itself.
            });
        }

        /// Glides to chapter `index`, and then sets right what the layout moved after
        /// the last frame.
        fn glide_to_chapter(&self, index: usize) {
            let view = self.obj();
            let Some(scroll) = view.vadjustment() else {
                return;
            };
            let weak = view.downgrade();
            let target = move || {
                let view = weak.upgrade()?;
                let scroll = view.vadjustment()?;
                // Buffer coordinates start below the top margin of the view.
                let shown = f64::from(view.visible_rect().y());
                let value = scroll.value() + view.imp().chapter_place(index)?.top - shown;
                let last = (scroll.upper() - scroll.page_size()).max(0.0);
                Some(value.clamp(0.0, last))
            };
            let weak = view.downgrade();
            let done = move || {
                if let Some(view) = weak.upgrade() {
                    view.imp().wanted_chapter.set(Some(Wanted {
                        index,
                        travel: Travel::AtOnce,
                        asked: Instant::now(),
                    }));
                    view.imp().queue_layout_notice();
                }
            };
            self.glide.start(&*view, &scroll, target, done);
        }

        /// Where the window goes to show chapter `index`: at the desk above its sheet
        /// (mockup 01). A window too low for it keeps the first line at its middle.
        fn chapter_place(&self, index: usize) -> Option<ChapterPlace> {
            let view = self.obj();
            let sheet = view.sheet_rect_of(index)?;
            let line = view.iter_location(&view.chapter_start(index)?);
            if self.holds_line.get() {
                let top = self.top_holding(&line).max(-f64::from(view.top_margin()));
                let height = f64::from((view.visible_rect().height() - line.height()).max(1));
                let align = (f64::from(line.y()) - top) / height;
                return Some(ChapterPlace { top, align });
            }
            let desk = f64::from(self.theme.get().desk_top) * self.scale();
            let room = f64::from(line.y()) - sheet.top + desk;
            // GTK aligns a point of the line with the same point of the window, so
            // the height that the fraction divides is the window's less the line's.
            let height = f64::from((view.visible_rect().height() - line.height()).max(1));
            let align = (room / height).min(0.5);
            Some(ChapterPlace {
                top: f64::from(line.y()) - align * height,
                align,
            })
        }

        /// Scrolls to chapter `index`, and returns whether the view was there already.
        fn scroll_to_chapter(&self, index: usize) -> bool {
            let Some(place) = self.chapter_place(index) else {
                return false;
            };
            let view = self.obj();
            let shown = f64::from(view.visible_rect().y());
            if (shown - place.top).abs() <= ARRIVED_PX {
                return true;
            }
            let mark = self.chapter_starts.borrow()[index].clone();
            view.scroll_to_mark(&mark, 0.0, true, 0.0, place.align);
            false
        }

        /// Sets the side margins for `width`; does nothing before the first
        /// allocation, and changes the margins only when they differ.
        fn apply_column_margins(&self, width: f64) {
            if width <= 0.0 {
                return;
            }
            let view = self.obj();
            let (left, right) = column_margins(&self.metrics(), self.scale(), width);
            // The tag of a stanza or of a box replaces the view's side margins, so it
            // carries them too.
            let metrics = self.tag_metrics();
            for (name, (tag_left, tag_right)) in [
                (POETRY, poetry_margins(metrics, left, right)),
                (LITRPG, box_margins(metrics, left, right)),
            ] {
                if let Some(tag) = view.buffer().tag_table().lookup(name) {
                    tag.set_left_margin(tag_left);
                    tag.set_right_margin(tag_right);
                }
            }
            if view.left_margin() == left && view.right_margin() == right {
                return;
            }
            view.set_left_margin(left);
            view.set_right_margin(right);
            view.queue_draw();
            self.queue_layout_notice();
        }

        /// BelowText layer, over the sheets: the frames of the LitRPG boxes.
        fn paint_boxes(&self, snapshot: &gtk::Snapshot) {
            let view = self.obj();
            let (theme, scale) = (self.theme.get(), self.scale());
            let left = f64::from(view.left_margin());
            let width = f64::from(view.width() - view.right_margin()) - left;
            let ends_open = self.ends_in_open_box.get();
            for (top, bottom) in box_frame::frames(view.upcast_ref(), self.tag_metrics(), ends_open)
            {
                let area = graphene::Rect::new(
                    left as f32,
                    top as f32,
                    width as f32,
                    (bottom - top) as f32,
                );
                box_frame::paint(snapshot, &theme, area, scale);
            }
        }

        /// BelowText layer, over the boxes: the selection, line by line.
        fn paint_selection(&self, snapshot: &gtk::Snapshot) {
            let view = self.obj();
            let colour = page_theme::selection_colour(&self.theme.get(), view.has_focus());
            let Some((start, end)) = view.buffer().selection_bounds() else {
                return;
            };
            let (mut start, mut end) = (start, end);
            if self.shows_block() {
                let cell = block_caret::cell(&view.buffer());
                let left = block_caret::beside(
                    start.offset()..end.offset(),
                    cell.0.offset()..cell.1.offset(),
                );
                start.set_offset(left.start);
                end.set_offset(left.end);
                if start == end {
                    return;
                }
            }
            for row in text_rows(view.upcast_ref(), start, end) {
                let area = graphene::Rect::new(
                    row.x as f32,
                    row.y as f32,
                    row.width as f32,
                    row.height as f32,
                );
                snapshot.append_color(&colour, &area);
            }
        }

        /// The block shows where the thin caret would: only with the focus.
        fn shows_block(&self) -> bool {
            self.block_caret.get() && self.obj().has_focus()
        }

        /// The place of the block, in the coordinates of the widget.
        fn block_area(&self) -> graphene::Rect {
            let view = self.obj();
            let (at, _) = block_caret::cell(&view.buffer());
            let letter = view.iter_location(&at);
            let space = leading(view.upcast_ref(), &at);
            let left = letter.x().min(letter.x() + letter.width());
            let (x, y) =
                view.buffer_to_window_coords(gtk::TextWindowType::Widget, left, letter.y() - space);
            let width = f64::from(letter.width().abs());
            graphene::Rect::new(
                x as f32,
                y as f32,
                block_caret::width(width, &self.theme.get(), self.scale()) as f32,
                (letter.height() + 2 * space) as f32,
            )
        }

        /// AboveText layer: the wash around the unit of Focus Mode.
        fn paint_focus(&self, snapshot: &gtk::Snapshot) {
            let view = self.obj();
            let sheets: Vec<SheetRect> = view
                .sheet_rects()
                .into_iter()
                .map(|(_, rect)| rect)
                .collect();
            let (buffer, column) = (view.buffer(), f64::from(view.left_margin()));
            self.focus
                .paint(snapshot, &self.theme.get(), &sheets, |unit| {
                    let place = |offset| buffer.iter_at_offset(offset);
                    let rows = text_rows(view.upcast_ref(), place(unit.start), place(unit.end));
                    let row = |row: TextRow| UnitRow {
                        x: row.x,
                        y: row.y,
                        width: row.width,
                        height: row.height,
                        column,
                    };
                    rows.into_iter().map(row).collect()
                });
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
            for (_, rect) in view.sheet_rects() {
                let bounds = graphene::Rect::new(
                    rect.x as f32,
                    rect.top as f32,
                    rect.width as f32,
                    (rect.bottom - rect.top) as f32,
                );
                paint_sheet(snapshot, &theme, &bounds);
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
    /// stylesheet loaded. Must be created after GTK and libadwaita are
    /// initialised.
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

    /// Tells the view that the text of chapters changed, and nothing else. Called
    /// inside the edit, before GTK lays the text out and scrolls to the caret.
    pub(super) fn text_applied(&self) {
        self.imp().is_pointing.set(false);
        if self.is_line_held() {
            self.imp().expect_line();
        }
        self.imp().pass_last_gap();
        self.buffer_applied();
    }

    /// Tells the view that a buffer apply ended: text, marks or heads moved.
    pub(super) fn buffer_applied(&self) {
        self.queue_draw();
        self.imp().queue_layout_notice();
    }

    /// Brings the sheet of chapter `index` into view, from the desk above it.
    ///
    /// The scroll waits for the next layout notice: a chapter that was just made has
    /// no mark here before that.
    ///
    /// A second chapter asked for while the first is on its way comes at once: the
    /// author is not waiting for either.
    pub(super) fn show_chapter(&self, index: usize, travel: Travel) {
        let imp = self.imp();
        imp.held_scroll.set(None);
        let is_on_the_way = imp.glide.is_running() || imp.wanted_chapter.get().is_some();
        imp.glide.stop();
        imp.wanted_chapter.set(Some(Wanted {
            index,
            travel: if is_on_the_way {
                Travel::AtOnce
            } else {
                travel
            },
            asked: Instant::now(),
        }));
        imp.queue_layout_notice();
    }

    /// Calls `listener`, once on an idle, after a change that may have
    /// moved the sheets: the layout (width, zoom, theme), the buffer, the chapter
    /// marks or the scroll position. What stands on the page is placed there.
    pub(super) fn connect_layout_changed(&self, listener: impl Fn() + 'static) {
        let listeners = &self.imp().layout_listeners;
        listeners.borrow_mut().push(Rc::new(listener));
    }

    /// Keeps `spaces` pixels of paper free under the text of each chapter, in book
    /// order, for what `owner` stands there. A chapter past the end has none.
    pub(super) fn set_end_spaces(&self, owner: EndSpace, spaces: Vec<i32>) {
        let own = owner as usize;
        if self.imp().end_spaces.borrow()[own] != spaces {
            self.imp().end_spaces.borrow_mut()[own] = spaces;
            self.buffer_applied();
        }
    }

    fn end_space(&self, chapter: usize) -> i32 {
        let spaces = self.imp().end_spaces.borrow();
        let own = spaces.iter().filter_map(|spaces| spaces.get(chapter));
        own.sum()
    }

    /// Says whether the last line of the book is an empty line of a LitRPG box, which no
    /// tag can say.
    pub(super) fn set_ends_in_open_box(&self, ends: bool) {
        if self.imp().ends_in_open_box.replace(ends) != ends {
            self.buffer_applied();
        }
    }

    /// Whether the line of `iter` is one of a LitRPG box.
    #[cfg_attr(
        not(feature = "litrpg"),
        allow(dead_code, reason = "only the LitRPG boxes ask for it")
    )]
    pub(super) fn is_in_box(&self, iter: &gtk::TextIter) -> bool {
        box_frame::is_line_of_box(iter, self.imp().ends_in_open_box.get())
    }

    /// The room the frame of a LitRPG box takes under the line of `iter`, when that is
    /// the last of one.
    pub(super) fn box_room_below(&self, iter: &gtk::TextIter) -> i32 {
        let imp = self.imp();
        let is_last = box_frame::is_last_line(iter)
            || box_frame::ends_chapter(iter, imp.ends_in_open_box.get());
        if is_last {
            imp.tag_metrics().box_pad_px().round() as i32
        } else {
            0
        }
    }

    /// The part of [`ManuscriptView::end_space`] that belongs to `owner`.
    pub(super) fn end_space_of(&self, owner: EndSpace, chapter: usize) -> i32 {
        let spaces = self.imp().end_spaces.borrow();
        spaces[owner as usize].get(chapter).copied().unwrap_or(0)
    }

    /// The page theme in use.
    pub(super) fn theme(&self) -> PageTheme {
        self.imp().theme.get()
    }

    /// The colour of the chapter heads, which stand over the page and so over the
    /// wash of Focus Mode too.
    pub(super) fn head_ink(&self) -> Color {
        self.theme().head_ink(self.imp().focus.is_on())
    }

    /// Leaves the characters of `unit` in full ink and dims the others; `None` dims
    /// nothing. The change fades with `fades`, which must not follow an edit.
    pub(super) fn focus_on(&self, unit: Option<Range<i32>>, fades: bool) {
        let was_on = self.imp().focus.is_on();
        self.imp().focus.set(self, unit, fades);
        let is_on = self.imp().focus.is_on();
        if is_on != was_on {
            // The scene breaks are labels, over the wash: the stylesheet dims them.
            if is_on {
                self.add_css_class("page-focused");
            } else {
                self.remove_css_class("page-focused");
            }
            // The heads take their colour when they are placed.
            self.imp().queue_layout_notice();
        }
    }

    /// Turns typewriter scrolling on or off. Turning it on brings the line of the
    /// caret to its place; turning it off leaves the page where it is.
    pub(super) fn hold_line(&self, holds: bool) {
        let imp = self.imp();
        if imp.holds_line.replace(holds) == holds {
            return;
        }
        imp.due_line.set(None);
        imp.queue_layout_notice();
        if holds {
            imp.expect_line();
        }
    }

    /// Shows the caret as a block over a character, or as a line between two.
    pub(super) fn set_block_caret(&self, is_block: bool) {
        self.imp().block_caret.set(is_block);
        self.set_cursor_visible(!is_block);
        self.queue_draw();
    }

    pub(super) fn is_line_held(&self) -> bool {
        self.imp().holds_line.get()
    }

    /// Brings the line of the caret to the place where it is held.
    pub(super) fn bring_line(&self) {
        self.imp().is_pointing.set(false);
        self.imp().expect_line();
    }

    pub(super) fn zoom(&self) -> f64 {
        self.imp().zoom.get()
    }

    /// From the pixels of the page tokens to those of the screen: the zoom times the
    /// text scale.
    pub(super) fn scale(&self) -> f64 {
        self.imp().scale()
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
    pub(super) fn set_paste_handler(&self, handler: PasteHandler) {
        self.imp().paste_handler.replace(Some(handler));
    }

    /// Sets the function that copies the selection, and cuts it for `true`. It
    /// answers `false` to leave the selection to GTK.
    pub(super) fn set_copy_handler(&self, handler: CopyHandler) {
        self.imp().copy_handler.replace(Some(handler));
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
        // lower one, so its text starts that much below its top; the blank
        // paper of a short chapter belongs to its last paragraph.
        let gap = self.chapter_gap_at(&start);
        let first = self.iter_location(&start);
        let last = self.iter_location(&end);
        let (last_y, last_height) = self.line_yrange(&end);
        let text_bottom = if sheet_fill::tag_at(&end).is_some() {
            // The height of the paragraph may still hold an older blank.
            sheet_fill::text_height(self.upcast_ref(), &start, &end, gap)
                .map(|height| f64::from(self.line_yrange(&start).0 + gap) + height)
        } else {
            Some(f64::from(last_y + last_height))
        };
        Some((
            LineExtent {
                top: f64::from(self.line_yrange(&start).0 + gap),
                bottom: f64::from(first.y() + first.height()),
            },
            LineExtent {
                top: f64::from(last.y()),
                // GTK reports no height for a paragraph it has not laid out yet.
                bottom: text_bottom
                    .unwrap_or_default()
                    .max(f64::from(last.y() + last.height()))
                    + f64::from(self.end_space(index)),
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
            imp.scale(),
            f64::from(self.width()),
            imp.min_sheet_height(),
        ))
    }

    /// Space above the paragraph at `iter` when it opens a chapter after the first.
    fn chapter_gap_at(&self, iter: &gtk::TextIter) -> i32 {
        self.buffer()
            .tag_table()
            .lookup(CHAPTER_GAP)
            .filter(|tag| iter.has_tag(tag))
            .map_or(0, |tag| tag.pixels_above_lines())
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

    /// Whether the sheets can be measured. Between an edit that moved the gap above
    /// the last chapter and the layout that follows, GTK answers with the old place
    /// of the paragraph while its tag has the gap already: the sheet would be found
    /// lower by the whole gap. What stands on the page keeps its place meanwhile.
    pub(super) fn has_measured_sheets(&self) -> bool {
        !(self.imp().gap_is_moving.get() && self.is_mapped())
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
    use crate::ui::page_theme::Contrast;
    use std::cell::Cell;
    use std::fs;
    use std::path::{Path, PathBuf};
    use stesura_core::page_look::PageProfile as Profile;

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
        assert_eq!(paper.sheet_edge.border, None);
        let high = PageTheme::new(Profile::Paper, Contrast::High, false);
        assert_eq!(high.sheet_edge.border, Some(high.ink));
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
        let metrics = sheet_metrics(
            &PageTheme::paper(),
            head_reserve(PageTheme::paper().body_px),
        );
        assert_eq!(top_margin(&metrics, 0.0, 1.0), 225);
    }

    #[test]
    fn the_text_gap_between_two_sheets_is_their_reach_and_the_desk() {
        // FR-18: the bottom reach of one sheet, `page.gap` of desk and the top
        // reach of the next must equal the space the text layout puts between
        // them, at every zoom.
        use crate::ui::format_tags::TagMetrics;
        let theme = PageTheme::paper();
        let metrics = sheet_metrics(&theme, head_reserve(PageTheme::paper().body_px));
        for zoom in [0.5, 1.0, 2.0] {
            let gap = TagMetrics::new(PageTheme::paper().body_px, zoom).chapter_gap_px(&theme);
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
    fn the_top_margin_is_the_sheet_reach_and_the_desk_above() {
        let metrics = sheet_metrics(&PageTheme::paper(), 129.0);
        assert_eq!(top_margin(&metrics, 0.0, 1.0), 199);
        assert_eq!(top_margin(&metrics, 0.0, 2.0), 398);
        assert_eq!(top_margin(&metrics, 28.0, 2.0), 454);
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
