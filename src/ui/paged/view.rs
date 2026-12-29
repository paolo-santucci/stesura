//! The widget that shows the book in pages: its state, its layout and its scroll.
//!
//! [`PagedView`] shows the shared buffer; it owns no text, no caret and no
//! history. The other files of the module add to it what an author does with it:
//! `draw` paints, `input` moves the caret and edits, `pointer` follows the mouse,
//! `compose` talks to the input method, `sketches` puts the sketches of the sections
//! on the pages and `accessible` answers to assistive technologies.
//!
//! # How a change reaches the screen
//!
//! An edit of the buffer marks the pages as old and asks for an idle that runs
//! before the next frame. There [`PagedView::sync`] takes the book from the session
//! and finds the chapters that changed; the allocation then sets the chapters in
//! the window and places the scroll. What needs the lines before that, such as
//! the arrow keys, calls `sync` itself.
//!
//! # The scroll
//!
//! The chapters above the window can get more or fewer pages while they are
//! counted, so the position is kept as an [`Anchor`] in the text and not as a
//! number of pixels.
//!
//! The pages are borrowed for one computation and the borrow ends before anything
//! that can call back: the adjustments, the buffer, the labels.

use std::cell::{Cell, OnceCell, RefCell};
use std::ops::Range;
use std::rc::Rc;
use std::time::Duration;

use gtk::prelude::*;
use gtk::subclass::prelude::*;
use gtk::{gdk, glib, graphene};
use uuid::Uuid;

use super::book::BookPages;
use super::chapter::Spot;
use super::display::Preedit;
use super::geometry::{reveal, Area, Desk, PageSize, Spread, SHEET_GAP};
use super::sketches::SketchWidgets;
use super::typeset::Typesetter;
use crate::ui::chapter_label::Heading;
use crate::ui::format_tags::{READING, SEARCH_CURRENT, SEARCH_HIT, SPELLING};
use crate::ui::hosts::page_host::PageText;
use crate::ui::look;
use crate::ui::page_glide::{PageGlide, Travel};
use crate::ui::page_place::REVEAL_MARGIN;
use crate::ui::page_surface::ScriptPlace;
use crate::ui::page_theme::{clamp_zoom, text_scale, PageTheme, ZOOM_DEFAULT};
use crate::ui::title_marks::{self, TitleMarks};
use crate::ui::typewriter;
use crate::ui::unit_focus::UnitFocus;

/// How often an allocation starts again because pages moved. Each time sets one
/// more chapter at least, and a window shows few.
const PLACE_ATTEMPTS: usize = 12;

/// The place in the text at the top of the window.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Anchor {
    chapter: usize,
    /// The page, from the first of the chapter.
    page: usize,
    /// From the top of its sheet to the top of the window, in page units.
    down: f64,
}

/// What the next allocation has to bring into view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Reveal {
    /// The caret, where typewriter scrolling holds its line while it is on.
    Caret,
    /// The caret, with no more scrolling than it takes to see it.
    CaretInView,
    /// The head of the page of the caret, as far as the caret is seen with it.
    Page,
    Chapter(usize),
}

/// The heading of a chapter over its first page.
struct Head {
    chapter: Rc<Cell<Uuid>>,
    heading: Option<Heading>,
    label: gtk::Label,
}

pub(super) mod imp {
    use super::*;

    #[derive(glib::Properties)]
    #[properties(wrapper_type = super::PagedView)]
    pub struct PagedView {
        #[property(name = "hadjustment", override_interface = gtk::Scrollable, get, set = Self::set_hadjustment, nullable)]
        pub(super) hadjustment: RefCell<Option<gtk::Adjustment>>,
        #[property(name = "vadjustment", override_interface = gtk::Scrollable, get, set = Self::set_vadjustment, nullable)]
        pub(super) vadjustment: RefCell<Option<gtk::Adjustment>>,
        #[property(name = "hscroll-policy", override_interface = gtk::Scrollable, get, set, builder(gtk::ScrollablePolicy::Minimum))]
        pub(super) hscroll_policy: Cell<gtk::ScrollablePolicy>,
        #[property(name = "vscroll-policy", override_interface = gtk::Scrollable, get, set, builder(gtk::ScrollablePolicy::Minimum))]
        pub(super) vscroll_policy: Cell<gtk::ScrollablePolicy>,

        pub(in crate::ui::paged) text: OnceCell<PageText>,
        pub(in crate::ui::paged) pages: OnceCell<RefCell<BookPages>>,
        pub(in crate::ui::paged) spread: Cell<Spread>,
        pub(in crate::ui::paged) zoom: Cell<f64>,
        pub(in crate::ui::paged) theme: Cell<PageTheme>,
        /// The desk of the last allocation.
        pub(in crate::ui::paged) desk: Cell<Option<Desk>>,
        /// The caret is at the end of a line that was broken in a word.
        pub(in crate::ui::paged) upstream: Cell<bool>,
        /// The horizontal place that the arrow keys keep from line to line.
        pub(in crate::ui::paged) column: Cell<Option<f64>>,
        pub(in crate::ui::paged) preedit: RefCell<Option<Preedit>>,
        pub(in crate::ui::paged) input_method: OnceCell<gtk::IMContext>,
        pub(in crate::ui::paged) caret_on: Cell<bool>,
        /// The caret is a block over a character. It does not blink.
        pub(in crate::ui::paged) block_caret: Cell<bool>,
        /// The words that are suggested after the caret and are not in the text.
        pub(in crate::ui::paged) ghost: RefCell<Option<String>>,
        pub(super) blink: RefCell<Option<glib::SourceId>>,
        /// Half periods left before the caret stops blinking.
        pub(super) blinks_left: Cell<u32>,

        /// The buffer is newer than the pages.
        pub(super) stale: Cell<bool>,
        pub(super) sync_queued: RefCell<Option<glib::SourceId>>,
        pub(super) measuring: RefCell<Option<glib::SourceId>>,
        pub(super) anchor: Cell<Anchor>,
        pub(super) reveal: Cell<Option<Reveal>>,
        /// A chapter to glide to, once the pages are those of the text.
        pub(super) destination: Cell<Option<usize>>,
        pub(super) glide: PageGlide,
        /// The part of the desk's width at the middle of the window.
        pub(super) middle: Cell<f64>,
        /// An allocation is setting the adjustments.
        pub(super) placing: Cell<bool>,
        pub(super) heads: RefCell<Vec<Head>>,
        /// The hits of a search in the titles.
        pub(super) title_marks: RefCell<TitleMarks>,
        pub(in crate::ui::paged) sketches: RefCell<Vec<SketchWidgets>>,
        /// The part of the text in full ink.
        pub(in crate::ui::paged) focus: UnitFocus,
        /// Typewriter scrolling.
        pub(super) holds_line: Cell<bool>,
        /// Handlers on objects that outlive the widget.
        pub(super) connections: RefCell<Vec<(glib::Object, glib::SignalHandlerId)>>,
    }

    impl Default for PagedView {
        fn default() -> Self {
            Self {
                hadjustment: RefCell::default(),
                vadjustment: RefCell::default(),
                hscroll_policy: Cell::new(gtk::ScrollablePolicy::Minimum),
                vscroll_policy: Cell::new(gtk::ScrollablePolicy::Minimum),
                text: OnceCell::new(),
                pages: OnceCell::new(),
                spread: Cell::default(),
                zoom: Cell::new(ZOOM_DEFAULT),
                theme: Cell::new(PageTheme::paper()),
                desk: Cell::new(None),
                upstream: Cell::new(false),
                column: Cell::new(None),
                preedit: RefCell::default(),
                input_method: OnceCell::new(),
                caret_on: Cell::new(false),
                block_caret: Cell::new(false),
                ghost: RefCell::default(),
                blink: RefCell::default(),
                blinks_left: Cell::new(0),
                stale: Cell::new(true),
                sync_queued: RefCell::default(),
                measuring: RefCell::default(),
                anchor: Cell::default(),
                reveal: Cell::new(None),
                destination: Cell::new(None),
                glide: PageGlide::default(),
                middle: Cell::new(0.5),
                placing: Cell::new(false),
                heads: RefCell::default(),
                title_marks: RefCell::default(),
                sketches: RefCell::default(),
                focus: UnitFocus::default(),
                holds_line: Cell::new(false),
                connections: RefCell::default(),
            }
        }
    }

    #[glib::object_subclass]
    impl ObjectSubclass for PagedView {
        const NAME: &'static str = "StesuraPagedView";
        type Type = super::PagedView;
        type ParentType = gtk::Widget;
        type Interfaces = (gtk::AccessibleText, gtk::Scrollable);

        fn class_init(klass: &mut Self::Class) {
            klass.set_css_name("pages");
            klass.set_accessible_role(gtk::AccessibleRole::TextBox);
            crate::ui::paged::input::install_actions(klass);
        }
    }

    #[glib::derived_properties]
    impl ObjectImpl for PagedView {
        fn constructed(&self) {
            self.parent_constructed();
            let view = self.obj();
            view.set_focusable(true);
            view.set_overflow(gtk::Overflow::Hidden);
            view.add_css_class("page-surface");
            view.set_cursor_from_name(Some("text"));
            view.update_property(&[gtk::accessible::Property::MultiLine(true)]);
        }

        fn dispose(&self) {
            for (object, handler) in self.connections.take() {
                object.disconnect(handler);
            }
            let sources = [&self.blink, &self.sync_queued, &self.measuring];
            for source in sources.into_iter().filter_map(RefCell::take) {
                source.remove();
            }
            while let Some(child) = self.obj().first_child() {
                child.unparent();
            }
        }
    }

    impl ScrollableImpl for PagedView {}

    impl WidgetImpl for PagedView {
        fn realize(&self) {
            self.parent_realize();
            if let Some(method) = self.input_method.get() {
                method.set_client_widget(Some(&*self.obj()));
            }
        }

        /// An input method such as IBus keeps its client widget alive, and this
        /// widget keeps the method: the two part when the page leaves the window.
        fn unrealize(&self) {
            if let Some(method) = self.input_method.get() {
                method.set_client_widget(None::<&gtk::Widget>);
            }
            self.parent_unrealize();
        }

        /// Any size will do: the desk is as wide as the window and scrolls.
        fn measure(&self, _: gtk::Orientation, _: i32) -> (i32, i32, i32, i32) {
            (0, 0, -1, -1)
        }

        fn size_allocate(&self, width: i32, height: i32, _: i32) {
            self.obj().lay_out(f64::from(width), f64::from(height));
        }

        fn snapshot(&self, snapshot: &gtk::Snapshot) {
            self.obj().paint_with_caret(snapshot);
            for head in self.heads.borrow().iter() {
                self.obj().snapshot_child(&head.label, snapshot);
            }
            self.obj().paint_sketches(snapshot);
        }

        fn system_setting_changed(&self, setting: &gtk::SystemSetting) {
            self.parent_system_setting_changed(setting);
            self.obj().queue_allocate();
        }
    }

    impl PagedView {
        fn set_hadjustment(&self, adjustment: Option<gtk::Adjustment>) {
            self.follow(&self.hadjustment, adjustment);
        }

        fn set_vadjustment(&self, adjustment: Option<gtk::Adjustment>) {
            self.follow(&self.vadjustment, adjustment);
        }

        /// Puts `adjustment` in `slot`. The scrolled window sets each once.
        fn follow(
            &self,
            slot: &RefCell<Option<gtk::Adjustment>>,
            adjustment: Option<gtk::Adjustment>,
        ) {
            if let Some(adjustment) = &adjustment {
                let weak = self.obj().downgrade();
                let handler = adjustment.connect_value_changed(move |_| {
                    if let Some(view) = weak.upgrade() {
                        view.scrolled();
                    }
                });
                self.connections
                    .borrow_mut()
                    .push((adjustment.clone().upcast(), handler));
            }
            slot.replace(adjustment);
        }
    }
}

glib::wrapper! {
    pub struct PagedView(ObjectSubclass<imp::PagedView>)
        @extends gtk::Widget,
        @implements gtk::Accessible, gtk::AccessibleText, gtk::Buildable, gtk::ConstraintTarget, gtk::Scrollable;
}

impl PagedView {
    /// The pages of `text`, side by side as `spread` says.
    pub(super) fn new(text: &PageText, spread: Spread) -> Self {
        let view: Self = glib::Object::new();
        let imp = view.imp();
        let theme = PageTheme::current();
        imp.theme.set(theme);
        imp.spread.set(spread);
        let page = page_size(theme, text.is_script);
        let context = view.create_pango_context();
        let typesetter = Typesetter::new(context, theme, page, &text.language);
        let pages = RefCell::new(BookPages::new(typesetter));
        let fresh = imp.pages.set(pages).is_ok() && imp.text.set(text.clone()).is_ok();
        debug_assert!(fresh, "a new view has no text");
        view.connect_theme();
        view.connect_buffer();
        view.connect_accessible();
        view.connect_input_method();
        view.connect_keys();
        view.connect_pointer();
        view.connect_wheel();
        view.sync();
        view
    }

    pub(super) fn text(&self) -> &PageText {
        self.imp().text.get().expect("new() sets the text")
    }

    pub(super) fn buffer(&self) -> &gtk::TextBuffer {
        &self.text().buffer
    }

    pub(super) fn pages(&self) -> &RefCell<BookPages> {
        self.imp().pages.get().expect("new() sets the pages")
    }

    /// Keeps a handler on an object that outlives the widget, to take it away.
    pub(super) fn own_handler(&self, object: &impl IsA<glib::Object>, id: glib::SignalHandlerId) {
        self.imp()
            .connections
            .borrow_mut()
            .push((object.clone().upcast(), id));
    }

    fn connect_theme(&self) {
        let style = adw::StyleManager::default();
        for setting in ["dark", "high-contrast", "accent-color"] {
            let weak = self.downgrade();
            let handler = style.connect_notify_local(Some(setting), move |_, _| {
                let Some(view) = weak.upgrade() else {
                    return;
                };
                view.take_look();
            });
            self.own_handler(&style, handler);
        }
        look::connect_changed(self, |view| {
            view.take_look();
            view.reveal(Reveal::Caret);
        });
        // Another text size of the system or of the interface.
        let settings = self.settings();
        let weak = self.downgrade();
        let handler = settings.connect_gtk_xft_dpi_notify(move |_| {
            if let Some(view) = weak.upgrade() {
                view.queue_allocate();
            }
        });
        self.own_handler(&settings, handler);
    }

    /// Sets the pages again in the look of the moment.
    fn take_look(&self) {
        let theme = PageTheme::current();
        self.imp().theme.set(theme);
        let page = page_size(theme, self.text().is_script);
        self.pages().borrow_mut().set_look(theme, page);
        self.forget_heads();
        self.mark_stale();
    }

    /// Has the headings set again at the next [`PagedView::sync_heads`].
    fn forget_heads(&self) {
        for head in self.imp().heads.borrow_mut().iter_mut() {
            head.heading = None;
        }
    }

    /// Leaves the characters of `unit` in full ink and dims the others; `None` dims
    /// nothing. The change fades with `fades`, which must not follow an edit.
    pub(super) fn focus_on(&self, unit: Option<Range<i32>>, fades: bool) {
        let focus = &self.imp().focus;
        let was_on = focus.is_on();
        focus.set(self, unit, fades);
        if focus.is_on() != was_on {
            self.forget_heads();
            self.sync_heads();
        }
    }

    /// Shows the caret as a block over a character, or as a line between two.
    pub(super) fn set_block_caret(&self, is_block: bool) {
        self.imp().block_caret.set(is_block);
        self.queue_draw();
    }

    /// Shows `words` after the caret as a suggestion, or none.
    pub(super) fn show_ghost(&self, words: Option<&str>) {
        if self.imp().ghost.borrow().as_deref() != words {
            self.imp().ghost.replace(words.map(str::to_owned));
            self.queue_draw();
        }
    }

    /// Where the caret is in the pages of a screenplay, once they are laid out.
    pub(super) fn script_place(&self) -> Option<ScriptPlace> {
        self.sync();
        let spot = self.caret_spot();
        let (page, pages) = self.pages().borrow_mut().script_place(spot)?;
        Some(ScriptPlace { page, pages })
    }

    /// Turns typewriter scrolling on or off. Turning it on brings the line of the
    /// caret to its place; turning it off leaves the page where it is.
    pub(super) fn hold_line(&self, holds: bool) {
        if self.imp().holds_line.replace(holds) == holds {
            return;
        }
        if holds {
            self.reveal(Reveal::Caret);
        } else {
            self.queue_allocate();
        }
    }

    fn connect_buffer(&self) {
        let buffer = self.buffer().clone();
        let weak = self.downgrade();
        let handler = buffer.connect_changed(move |_| {
            if let Some(view) = weak.upgrade() {
                view.imp().column.set(None);
                view.mark_stale();
                if view.has_focus() {
                    view.reveal(Reveal::Caret);
                }
            }
        });
        self.own_handler(&buffer, handler);
        let weak = self.downgrade();
        let handler = buffer.connect_mark_set(move |buffer, _, mark| {
            let Some(view) = weak.upgrade() else {
                return;
            };
            if *mark == buffer.get_insert() {
                // The author writes or moves on and does not wait for the page.
                view.imp().glide.land();
                view.imp().upstream.set(false);
                view.restart_blinking();
                view.place_input_method();
            }
            if *mark == buffer.get_insert() || *mark == buffer.selection_bound() {
                view.queue_draw();
            }
        });
        self.own_handler(&buffer, handler);
        // Every other tag follows a change of the session, which sets the pages
        // again.
        let weak = self.downgrade();
        let handler = buffer.connect_apply_tag(move |_, tag, _, _| {
            if let Some(view) = weak.upgrade().filter(|_| is_painted(tag)) {
                view.queue_draw();
            }
        });
        self.own_handler(&buffer, handler);
        let weak = self.downgrade();
        let handler = buffer.connect_remove_tag(move |_, tag, _, _| {
            if let Some(view) = weak.upgrade().filter(|_| is_painted(tag)) {
                view.queue_draw();
            }
        });
        self.own_handler(&buffer, handler);
    }

    /// The author who scrolls does not wait for a page to arrive.
    fn connect_wheel(&self) {
        let wheel = gtk::EventControllerScroll::new(gtk::EventControllerScrollFlags::VERTICAL);
        wheel.set_propagation_phase(gtk::PropagationPhase::Capture);
        let weak = self.downgrade();
        wheel.connect_scroll(move |_, _, _| {
            if let Some(view) = weak.upgrade() {
                view.imp().destination.set(None);
                view.imp().glide.stop();
            }
            glib::Propagation::Proceed
        });
        self.add_controller(wheel);
    }

    /// Notes that the text changed. The pages follow before the next frame.
    pub(super) fn mark_stale(&self) {
        let imp = self.imp();
        imp.stale.set(true);
        // It was for the text as it was.
        imp.ghost.replace(None);
        if imp.sync_queued.borrow().is_some() {
            return;
        }
        let weak = self.downgrade();
        let source = glib::idle_add_local_full(glib::Priority::HIGH_IDLE, move || {
            if let Some(view) = weak.upgrade() {
                view.imp().sync_queued.replace(None);
                view.sync();
            }
            glib::ControlFlow::Break
        });
        imp.sync_queued.replace(Some(source));
    }

    /// Takes the text from the session when it is newer than the pages. While the
    /// session cannot be read the pages stay as they are: the end of the edit tells
    /// them again.
    pub(super) fn sync(&self) {
        let imp = self.imp();
        if !imp.stale.get() {
            return;
        }
        let Some(book) = (self.text().book)() else {
            return;
        };
        imp.stale.set(false);
        if let Some(preedit) = imp.preedit.borrow_mut().as_mut() {
            preedit.at = self.caret();
        }
        let changed = {
            let preedit = imp.preedit.borrow();
            self.pages().borrow_mut().update(book, preedit.as_ref())
        };
        if changed {
            self.sync_heads();
            self.sync_sketches();
            self.queue_allocate();
            self.queue_draw();
        } else if imp.reveal.get().is_some() {
            self.queue_allocate();
        }
    }

    /// Whether the text is newer than the pages.
    pub(super) fn is_stale(&self) -> bool {
        self.imp().stale.get()
    }

    /// The offset of the caret.
    pub(super) fn caret(&self) -> usize {
        usize::try_from(self.buffer().cursor_position()).unwrap_or(0)
    }

    /// The caret and the line it is shown in.
    pub(super) fn caret_spot(&self) -> Spot {
        Spot {
            offset: self.caret(),
            upstream: self.imp().upstream.get(),
        }
    }

    /// The offsets of the two ends of the selection, when there is one.
    pub(super) fn selection(&self) -> Option<std::ops::Range<usize>> {
        let (start, end) = self.buffer().selection_bounds()?;
        Some(usize::try_from(start.offset()).ok()?..usize::try_from(end.offset()).ok()?)
    }

    // --- Layout -----------------------------------------------------------------

    /// The desk of a window `width` wide at the zoom of the moment.
    fn desk_for(&self, width: f64) -> Desk {
        let text_scale = text_scale(&self.settings());
        let page = self.pages().borrow().typesetter().page();
        let zoom = self.imp().zoom.get() * text_scale;
        Desk::new(self.imp().spread.get(), page, zoom, width)
    }

    /// The desk at the right of the pages, once they are laid out. Every page of a
    /// column has the same place, so the first one tells it.
    pub(super) fn free_desk(&self) -> Option<f64> {
        let desk = self.imp().desk.get()?;
        let sheet = desk.sheet(0);
        Some(f64::from(self.width()) - (sheet.x + sheet.width))
    }

    /// Sets the chapters in the window, and moves the scroll to where it belongs.
    fn lay_out(&self, width: f64, height: f64) {
        let imp = self.imp();
        let desk = self.desk_for(width);
        let is_first = imp.desk.replace(Some(desk)).is_none();
        let caret = self.caret_spot();
        if is_first {
            self.start_at_page_of(caret);
            if imp.holds_line.get() && imp.reveal.get().is_none() {
                imp.reveal.set(Some(Reveal::Caret));
            }
        }
        // Old pages do not know the place of the new caret: at the end of a chapter
        // it would be taken for the start of the next. `sync` asks again.
        let wanted = if imp.stale.get() {
            None
        } else if let Some(index) = imp.destination.take() {
            // The author watches the way there: the window stays for this frame.
            imp.reveal.set(None);
            self.queue_glide(index);
            None
        } else {
            imp.reveal.take()
        };
        let (top, pages) = self.place_window(&desk, height, wanted, caret);
        let left = self.place_across(&desk, width, wanted, caret);

        // Noted before the listeners of the scroll run: they ask for places, and
        // that can set a chapter and move the pages.
        self.keep_anchor(left, top);
        imp.placing.set(true);
        configure(
            &imp.vadjustment,
            top,
            self.desk_height(&desk, pages, height),
            height,
        );
        configure(&imp.hadjustment, left, desk.width(), width);
        imp.placing.set(false);
        self.place_heads(&desk);
        self.place_sketches(&desk);
        self.place_input_method();
        self.queue_measuring();
        self.queue_draw();
    }

    /// Starts at the head of the page the caret is in, where the eye looks for
    /// the page and not for a line of it.
    fn start_at_page_of(&self, caret: Spot) {
        let mut pages = self.pages().borrow_mut();
        let Some(place) = pages.place(caret) else {
            return;
        };
        let chapter = pages.chapter_of_page(place.page);
        self.imp().anchor.set(Anchor {
            chapter,
            page: place.page - pages.first_page(chapter),
            down: -SHEET_GAP,
        });
    }

    /// How far the window can scroll: to the end of the desk, and with typewriter
    /// scrolling as far as the last line needs to reach its place.
    fn desk_height(&self, desk: &Desk, pages: usize, height: f64) -> f64 {
        let below = if self.imp().holds_line.get() {
            typewriter::room_below(height)
        } else {
            0.0
        };
        desk.height(pages) + below
    }

    /// The top of the window that shows chapter `index`, whose pages are set: its
    /// first page, or its first line at the place where the line is held.
    fn top_of_chapter(&self, desk: &Desk, pages: &mut BookPages, index: usize, height: f64) -> f64 {
        let first = pages.first_page(index);
        let start = Spot {
            offset: pages.pieces(first).0,
            upstream: false,
        };
        let line = self.imp().holds_line.get().then(|| pages.place(start));
        match line.flatten() {
            Some(line) => top_holding(&self.area_of(desk, line), height),
            None => desk.top_showing(first, height),
        }
    }

    /// The scroll value of the window and the number of pages, once the chapters
    /// it shows are set.
    fn place_window(
        &self,
        desk: &Desk,
        height: f64,
        wanted: Option<Reveal>,
        caret: Spot,
    ) -> (f64, usize) {
        let anchor = self.imp().anchor.get();
        let mut pages = self.pages().borrow_mut();
        let mut shown = (0.0, 0..0);
        // Setting a chapter can move the ones after it, and so what is in the
        // window: ends when everything in the window was set already.
        for _ in 0..PLACE_ATTEMPTS {
            let chapter = anchor.chapter.min(pages.chapter_count().saturating_sub(1));
            let mut moved = pages.set(chapter);
            let kept = Self::top_of(desk, &pages, anchor);
            let value = match wanted {
                None => kept,
                Some(Reveal::Chapter(index)) => {
                    moved |= pages.set(index);
                    self.top_of_chapter(desk, &mut pages, index, height)
                }
                Some(shows @ (Reveal::Caret | Reveal::CaretInView | Reveal::Page)) => {
                    match pages.place(caret) {
                        Some(place) => {
                            let area = self.area_of(desk, place);
                            let from = if shows == Reveal::Page {
                                desk.sheet(place.page).y - SHEET_GAP * desk.scale()
                            } else {
                                kept
                            };
                            if shows != Reveal::CaretInView && self.imp().holds_line.get() {
                                top_holding(&area, height)
                            } else {
                                reveal(from, height, area.y, area.y + area.height, REVEAL_MARGIN)
                            }
                        }
                        None => kept,
                    }
                }
            };
            let last = self.desk_height(desk, pages.page_count(), height) - height;
            let last = last.max(0.0);
            let value = value.clamp(0.0, last);
            let visible = desk.pages_in(value..value + height, pages.page_count());
            let end = visible.end.max(visible.start + 1) - 1;
            let chapters = pages.chapter_of_page(visible.start)..pages.chapter_of_page(end) + 1;
            for chapter in chapters.clone() {
                moved |= pages.set(chapter);
            }
            shown = (value, chapters);
            if !moved {
                break;
            }
        }
        // The chapter of the caret is needed at the next key.
        let (at_caret, _) = pages.locate(caret.offset);
        let from = shown.1.start.min(at_caret);
        let to = shown.1.end.max(at_caret + 1);
        if to - from <= shown.1.len() + 1 {
            pages.keep_only(&(from..to));
        } else {
            pages.keep_only(&shown.1);
        }
        (shown.0, pages.page_count())
    }

    /// The horizontal scroll value: the middle stays the middle.
    fn place_across(&self, desk: &Desk, width: f64, wanted: Option<Reveal>, caret: Spot) -> f64 {
        let last = (desk.width() - width).max(0.0);
        let kept = (self.imp().middle.get() * desk.width() - width / 2.0).clamp(0.0, last);
        if last == 0.0
            || !matches!(
                wanted,
                Some(Reveal::Caret | Reveal::CaretInView | Reveal::Page)
            )
        {
            return kept;
        }
        let Some(place) = self.pages().borrow_mut().place(caret) else {
            return kept;
        };
        let area = self.area_of(desk, place);
        reveal(kept, width, area.x, area.x + 1.0, REVEAL_MARGIN).clamp(0.0, last)
    }

    /// The area of a caret place on the desk.
    fn area_of(&self, desk: &Desk, place: super::chapter::Place) -> Area {
        let (x, y) = desk.body_origin(place.page);
        Area {
            x: x + place.x * desk.scale(),
            y: y + place.y * desk.scale(),
            width: 0.0,
            height: place.height * desk.scale(),
        }
    }

    /// What the scroll values are now.
    pub(super) fn scroll_offset(&self) -> (f64, f64) {
        let value = |slot: &RefCell<Option<gtk::Adjustment>>| {
            slot.borrow().as_ref().map_or(0.0, |scroll| scroll.value())
        };
        let imp = self.imp();
        (value(&imp.hadjustment), value(&imp.vadjustment))
    }

    pub(super) fn vertical(&self) -> gtk::Adjustment {
        self.imp().vadjustment.borrow().clone().unwrap_or_default()
    }

    /// The author, or a command, moved the scroll.
    fn scrolled(&self) {
        if self.imp().placing.get() {
            return;
        }
        let (left, top) = self.scroll_offset();
        self.keep_anchor(left, top);
        self.queue_allocate();
        self.queue_draw();
    }

    /// The scroll value that has `anchor` at the top of the window.
    fn top_of(desk: &Desk, pages: &BookPages, anchor: Anchor) -> f64 {
        let chapter = anchor.chapter.min(pages.chapter_count().saturating_sub(1));
        let last = pages.first_page(chapter + 1).max(1) - 1;
        let page = (pages.first_page(chapter) + anchor.page).min(last);
        desk.sheet(page).y + anchor.down * desk.scale()
    }

    /// Where the caret at `spot` is on the desk. Setting its chapter can move the
    /// pages in the window: the scroll follows at once, so that what is asked next
    /// finds the desk and the scroll in agreement.
    fn place_on_desk(&self, desk: &Desk, spot: Spot) -> Option<Area> {
        let imp = self.imp();
        let anchor = imp.anchor.get();
        let window = f64::from(self.height());
        let (area, moved) = {
            let mut pages = self.pages().borrow_mut();
            let before = Self::top_of(desk, &pages, anchor);
            let place = pages.place(spot);
            let after = Self::top_of(desk, &pages, anchor);
            let height = self.desk_height(desk, pages.page_count(), window);
            let moved = (before != after).then_some((after, height));
            (place.map(|place| self.area_of(desk, place)), moved)
        };
        if let Some((top, height)) = moved {
            let placing = imp.placing.replace(true);
            configure(&imp.vadjustment, top, height, window);
            imp.placing.set(placing);
            self.queue_allocate();
        }
        area
    }

    /// Notes which place of the text is at the top of the window, for these values
    /// of the scroll.
    fn keep_anchor(&self, left: f64, top: f64) {
        let imp = self.imp();
        let Some(desk) = imp.desk.get() else {
            return;
        };
        let pages = self.pages().borrow();
        // The first page to be seen: at the head of a page the one before is out of
        // the window, and its chapter can still get more pages.
        let first = top + SHEET_GAP * desk.scale();
        let visible = desk.pages_in(first..first, pages.page_count());
        let page = visible.start.min(pages.page_count() - 1);
        let chapter = pages.chapter_of_page(page);
        imp.anchor.set(Anchor {
            chapter,
            page: page - pages.first_page(chapter),
            down: (top - desk.sheet(page).y) / desk.scale(),
        });
        let width = f64::from(self.width());
        if desk.width() > width {
            imp.middle.set((left + width / 2.0) / desk.width());
        }
    }

    fn reveal(&self, what: Reveal) {
        self.imp().reveal.set(Some(what));
        self.queue_allocate();
    }

    /// Brings the caret into view.
    pub(super) fn show_caret(&self) {
        self.reveal(Reveal::Caret);
    }

    /// Brings the head of the page of the caret to the top of the window.
    pub(super) fn show_page(&self) {
        self.reveal(Reveal::Page);
    }

    /// Brings the caret into view when it is out of it, and holds no line.
    pub(super) fn keep_caret_in_view(&self) {
        self.reveal(Reveal::CaretInView);
    }

    /// Brings the first page of chapter `index` to the middle of the window, or to
    /// its top when the page is taller.
    ///
    /// A second chapter asked for while the first is on its way comes at once: the
    /// author is not waiting for either.
    pub(super) fn show_chapter(&self, index: usize, travel: Travel) {
        let imp = self.imp();
        let is_on_the_way = imp.glide.is_running() || imp.destination.get().is_some();
        imp.glide.stop();
        // The first allocation has no place to leave from.
        if travel == Travel::Glide && !is_on_the_way && self.is_mapped() && imp.desk.get().is_some()
        {
            imp.destination.set(Some(index));
            self.queue_allocate();
        } else {
            imp.destination.set(None);
            self.reveal(Reveal::Chapter(index));
        }
    }

    /// Glides to chapter `index` after the allocation, which must not scroll.
    fn queue_glide(&self, index: usize) {
        let weak = self.downgrade();
        glib::idle_add_local_full(glib::Priority::HIGH_IDLE, move || {
            if let Some(view) = weak.upgrade() {
                view.glide_to_chapter(index);
            }
            glib::ControlFlow::Break
        });
    }

    /// Glides to the first page of chapter `index`. The pages before it can still be
    /// counted meanwhile, so the end is asked for once more by its name.
    fn glide_to_chapter(&self, index: usize) {
        let weak = self.downgrade();
        let target = move || {
            let view = weak.upgrade()?;
            let desk = view.imp().desk.get()?;
            let height = f64::from(view.height());
            let mut pages = view.pages().borrow_mut();
            let top = view.top_of_chapter(&desk, &mut pages, index, height);
            let last = view.desk_height(&desk, pages.page_count(), height) - height;
            let last = last.max(0.0);
            Some(top.clamp(0.0, last))
        };
        let weak = self.downgrade();
        let done = move || {
            if let Some(view) = weak.upgrade() {
                view.reveal(Reveal::Chapter(index));
            }
        };
        self.imp().glide.start(self, &self.vertical(), target, done);
    }

    pub(super) fn zoom(&self) -> f64 {
        self.imp().zoom.get()
    }

    /// Sets the zoom, 50 % to 200 %. The lines stay as they are.
    pub(super) fn set_zoom(&self, zoom: f64) {
        self.imp().zoom.set(clamp_zoom(zoom));
        self.queue_allocate();
    }

    /// Counts the pages of one chapter at a time while nothing else runs, until
    /// all are known.
    fn queue_measuring(&self) {
        let imp = self.imp();
        if imp.measuring.borrow().is_some() || self.pages().borrow().is_counted() {
            return;
        }
        let weak = self.downgrade();
        let source = glib::idle_add_local_full(glib::Priority::LOW, move || {
            let Some(view) = weak.upgrade() else {
                return glib::ControlFlow::Break;
            };
            let moved = view.pages().borrow_mut().measure_next();
            if moved == Some(false) {
                return glib::ControlFlow::Continue;
            }
            // Pages moved, or all are counted: the numbers and the scroll follow,
            // and the allocation asks for the next one.
            view.imp().measuring.replace(None);
            view.queue_allocate();
            glib::ControlFlow::Break
        });
        imp.measuring.replace(Some(source));
    }

    // --- Places -----------------------------------------------------------------

    /// The area of the caret at `spot`, in the coordinates of the widget.
    pub(super) fn area(&self, spot: Spot) -> Option<Area> {
        self.sync();
        let desk = self.imp().desk.get()?;
        let area = self.place_on_desk(&desk, spot)?;
        let (left, top) = self.scroll_offset();
        Some(Area {
            x: area.x - left,
            y: area.y - top,
            ..area
        })
    }

    /// The place for the caret nearest to a point of the widget.
    pub(super) fn spot_at(&self, x: f64, y: f64) -> Option<Spot> {
        let (page, x, y) = self.page_point(x, y)?;
        self.pages().borrow_mut().spot_at(page, x, y)
    }

    /// The page nearest to a point of the widget, and the point in page units from the
    /// top left of its text.
    pub(super) fn page_point(&self, x: f64, y: f64) -> Option<(usize, f64, f64)> {
        self.sync();
        let desk = self.imp().desk.get()?;
        let (left, top) = self.scroll_offset();
        let (x, y) = (x + left, y + top);
        let page = desk.page_at(x, y, self.pages().borrow().page_count());
        let (x, y) = desk.body_point(page, x, y);
        Some((page, x, y))
    }

    /// The area of the heading of chapter `index`, in the coordinates of the widget.
    pub(super) fn heading_area(&self, index: usize) -> Option<gdk::Rectangle> {
        let heads = self.imp().heads.borrow();
        let label = &heads.get(index)?.label;
        if label.is_visible() {
            return Some(rectangle(&label.compute_bounds(self)?));
        }
        // A page without a heading: the top of its text.
        let desk = self.imp().desk.get()?;
        let (left, top) = self.scroll_offset();
        let pages = self.pages().borrow();
        let (x, y) = desk.body_origin(pages.first_page(index));
        let width = pages.typesetter().page().body_width() * desk.scale();
        let (x, y) = ((x - left).round() as i32, (y - top).round() as i32);
        Some(gdk::Rectangle::new(x, y, width.round() as i32, 1))
    }

    // --- Headings ---------------------------------------------------------------

    /// Makes one label for each chapter. All of them are there at any time, so that
    /// assistive technologies can go from heading to heading.
    fn sync_heads(&self) {
        let pages = self.pages().borrow();
        let mut heads = self.imp().heads.borrow_mut();
        while heads.len() > pages.chapter_count() {
            if let Some(head) = heads.pop() {
                head.label.unparent();
            }
        }
        while heads.len() < pages.chapter_count() {
            heads.push(self.new_head());
        }
        for (index, head) in heads.iter_mut().enumerate() {
            let Some((chapter, heading)) = pages.chapter(index) else {
                continue;
            };
            head.chapter.set(chapter);
            if head.heading.as_ref() == Some(heading) {
                continue;
            }
            head.label.set_visible(!heading.is_empty());
            head.label.set_text(&heading.text());
            let ink = self.imp().theme.get().head_ink(self.imp().focus.is_on());
            let look = pages.typesetter().head_attributes(heading, ink);
            if let Some(marks) = self.imp().title_marks.borrow().get(&chapter) {
                title_marks::add_to(&look, heading, marks, &self.imp().theme.get());
            }
            head.label.set_attributes(Some(&look));
            head.heading = Some(heading.clone());
        }
    }

    /// Shows the hits of a search in the headings, in place of those before.
    pub(super) fn mark_titles(&self, marks: TitleMarks) {
        let before = self.imp().title_marks.replace(marks);
        let marks = self.imp().title_marks.borrow();
        for head in self.imp().heads.borrow_mut().iter_mut() {
            let chapter = head.chapter.get();
            // A heading that is not known is set again.
            if before.get(&chapter) != marks.get(&chapter) {
                head.heading = None;
            }
        }
        drop(marks);
        self.sync_heads();
    }

    fn new_head(&self) -> Head {
        let label = crate::ui::chapter_heads::heading_label();
        // As wide as the text, so that its words are centred over it.
        label.set_halign(gtk::Align::Fill);
        label.set_parent(self);
        let chapter = Rc::new(Cell::new(Uuid::nil()));
        let click = gtk::GestureClick::new();
        click.connect_pressed(|click, _, _, _| {
            // The page would move the caret to the first line of the chapter.
            click.set_state(gtk::EventSequenceState::Claimed);
        });
        let (weak, clicked) = (self.downgrade(), chapter.clone());
        click.connect_released(move |click, _, x, y| {
            let (Some(label), Some(view)) = (click.widget(), weak.upgrade()) else {
                return;
            };
            // Released outside: the author changed their mind.
            if !label.contains(x, y) {
                return;
            }
            if let Some(bounds) = label.compute_bounds(&view) {
                (view.text().rename)(clicked.get(), rectangle(&bounds));
            }
        });
        label.add_controller(click);
        Head {
            chapter,
            heading: None,
            label,
        }
    }

    /// Puts each heading over the text of the first page of its chapter.
    fn place_heads(&self, desk: &Desk) {
        let (left, top) = self.scroll_offset();
        let pages = self.pages().borrow();
        let width = pages.typesetter().page().body_width();
        let above = crate::ui::chapter_heads::HEAD_ABOVE_EM * self.imp().theme.get().body_px;
        for (index, head) in self.imp().heads.borrow().iter().enumerate() {
            let (x, y) = desk.body_origin(pages.first_page(index));
            let at =
                graphene::Point::new((x - left) as f32, (y + above * desk.scale() - top) as f32);
            let (_, height, _, _) = head
                .label
                .measure(gtk::Orientation::Vertical, width.round() as i32);
            let scale = desk.scale() as f32;
            let transform = gtk::gsk::Transform::new()
                .translate(&at)
                .scale(scale, scale);
            let width = width.round() as i32;
            head.label.allocate(width, height, -1, Some(transform));
        }
    }

    // --- Caret ------------------------------------------------------------------

    /// Shows the caret, and starts its blinking again when the system wants it.
    pub(super) fn restart_blinking(&self) {
        let imp = self.imp();
        imp.caret_on.set(true);
        if let Some(source) = imp.blink.take() {
            source.remove();
        }
        self.queue_draw();
        let settings = self.settings();
        let period = u64::try_from(settings.gtk_cursor_blink_time()).unwrap_or(0);
        if !self.has_focus() || !settings.is_gtk_cursor_blink() || period < 2 {
            return;
        }
        // The system stops the blinking some seconds after the last key.
        let seconds = u64::try_from(settings.gtk_cursor_blink_timeout()).unwrap_or(0);
        let half = Duration::from_millis(period / 2);
        let halves = u32::try_from(seconds * 1000 / (period / 2)).unwrap_or(u32::MAX);
        imp.blinks_left.set(halves);
        let weak = self.downgrade();
        let source = glib::timeout_add_local(half, move || {
            let Some(view) = weak.upgrade() else {
                return glib::ControlFlow::Break;
            };
            let imp = view.imp();
            let left = imp.blinks_left.get();
            imp.caret_on.set(left == 0 || !imp.caret_on.get());
            view.queue_draw();
            if left == 0 {
                imp.blink.replace(None);
                return glib::ControlFlow::Break;
            }
            imp.blinks_left.set(left - 1);
            glib::ControlFlow::Continue
        });
        imp.blink.replace(Some(source));
    }
}

/// The page of the text in the look of the moment: of the shape the author chose, or of
/// US Letter paper for a screenplay.
fn page_size(theme: PageTheme, is_script: bool) -> PageSize {
    let settings = look::current().library;
    let width = f64::from(theme.page_width);
    if is_script {
        PageSize::typed(width, settings.script)
    } else {
        PageSize::new(width, settings.format)
    }
}

/// The top of the window that has the middle of `line` where typewriter scrolling
/// holds it, in whole pixels.
fn top_holding(line: &Area, height: f64) -> f64 {
    typewriter::top_holding(line.y + line.height / 2.0, height).round()
}

/// Gives `slot` the range and the value of one direction of the window.
fn configure(slot: &RefCell<Option<gtk::Adjustment>>, value: f64, upper: f64, page: f64) {
    // The borrow ends before the listeners of the adjustment run.
    let adjustment = slot.borrow().clone();
    if let Some(adjustment) = adjustment {
        adjustment.configure(value, 0.0, upper.max(page), page * 0.1, page * 0.9, page);
    }
}

/// Whether `tag` is one that the pages paint from the buffer: a misspelled word or
/// a hit of a search.
fn is_painted(tag: &gtk::TextTag) -> bool {
    let painted = [READING, SPELLING, SEARCH_HIT, SEARCH_CURRENT];
    tag.name()
        .is_some_and(|name| painted.contains(&name.as_str()))
}

fn rectangle(bounds: &graphene::Rect) -> gdk::Rectangle {
    gdk::Rectangle::new(
        bounds.x() as i32,
        bounds.y() as i32,
        bounds.width() as i32,
        bounds.height() as i32,
    )
}
