//! The GTK layout of the board: it measures the cards and puts them where
//! [`geometry`](super::geometry) says.

use gtk::glib;
use gtk::prelude::*;
use gtk::subclass::prelude::*;

use super::drop::Hit;
use super::geometry::{BoardKind, Rect, Slot};
use super::surface::CardSurface;

/// How many cards the board asks room for in a row.
const NATURAL_COLUMNS: i32 = 4;
/// The least width the board asks for; its cards are narrower then.
const MIN_WIDTH: i32 = 160;

mod imp {
    use super::super::drop::line;
    use super::super::geometry::{arrange, enlarged, slots, BoardKind, Measures};
    use super::*;
    use std::cell::{Cell, RefCell};
    use std::collections::HashMap;

    pub struct CardLayout {
        /// The number of sections of each chapter. The cards of the board are that
        /// of a chapter, then those of its sections.
        pub(super) sections: RefCell<Vec<usize>>,
        pub(super) kind: Cell<BoardKind>,
        pub(super) zoom: Cell<f64>,
        /// The places as last allocated.
        pub(super) placed: RefCell<(Vec<Slot>, Vec<Rect>)>,
        /// The card that is written on.
        pub(super) open: RefCell<Option<gtk::Widget>>,
        /// Whether the open card is still to be brought into view, which needs its place.
        pub(super) unseen: Cell<bool>,
        /// The height each card asked for when it was last at rest: the place of
        /// the open one stays as it was, whatever is typed.
        pub(super) at_rest: RefCell<HashMap<gtk::Widget, i32>>,
        /// The place to drop that the line shows.
        pub(super) marked: Cell<Option<Hit>>,
        /// The rectangle the author draws.
        pub(super) lasso: Cell<Option<Rect>>,
    }

    impl Default for CardLayout {
        fn default() -> Self {
            Self {
                sections: RefCell::default(),
                kind: Cell::default(),
                zoom: Cell::new(1.0),
                placed: RefCell::default(),
                open: RefCell::default(),
                unseen: Cell::default(),
                at_rest: RefCell::default(),
                marked: Cell::default(),
                lasso: Cell::default(),
            }
        }
    }

    #[glib::object_subclass]
    impl ObjectSubclass for CardLayout {
        const NAME: &'static str = "StesuraCardLayout";
        type Type = super::CardLayout;
        type ParentType = gtk::LayoutManager;
    }

    impl ObjectImpl for CardLayout {}

    impl LayoutManagerImpl for CardLayout {
        fn request_mode(&self, _widget: &gtk::Widget) -> gtk::SizeRequestMode {
            gtk::SizeRequestMode::HeightForWidth
        }

        fn measure(
            &self,
            widget: &gtk::Widget,
            orientation: gtk::Orientation,
            for_size: i32,
        ) -> (i32, i32, i32, i32) {
            let natural = Measures::width_of(NATURAL_COLUMNS, self.zoom.get());
            if orientation == gtk::Orientation::Horizontal {
                return (MIN_WIDTH, natural, -1, -1);
            }
            let width = if for_size < 0 { natural } else { for_size };
            let places = self.place(&surface_of(widget), width);
            let open = places.open.map_or(0, |(_, rect)| rect.bottom());
            let height = places.height.max(open);
            (height, height, -1, -1)
        }

        fn allocate(&self, widget: &gtk::Widget, width: i32, _height: i32, _baseline: i32) {
            let surface = surface_of(widget);
            let places = self.place(&surface, width);
            let open = places.open;
            for (index, (card, rect)) in surface.cards().iter().zip(&places.rects).enumerate() {
                let rect = open
                    .filter(|(at, _)| *at == index)
                    .map_or(*rect, |(_, r)| r);
                card.size_allocate(&allocation(rect), -1);
            }
            let line_at = self.marked.get();
            let line_at = line_at.and_then(|hit| line(&places.rects, hit, places.measures));
            if let Some(rect) = line_at.filter(|_| surface.line().is_visible()) {
                // GTK wants every child measured before it has a place.
                surface.line().measure(gtk::Orientation::Horizontal, -1);
                surface.line().size_allocate(&allocation(rect), -1);
            }
            if let Some(rect) = self.lasso.get().filter(|_| surface.lasso().is_visible()) {
                surface.lasso().measure(gtk::Orientation::Horizontal, -1);
                surface.lasso().size_allocate(&allocation(rect), -1);
            }
            self.placed.replace((places.slots, places.rects));
            let raised = self.open.borrow().clone();
            if let Some(card) = raised.filter(|_| self.unseen.take()) {
                // After the layout that is running: scrolling asks for another.
                glib::idle_add_local_once(move || {
                    let viewport = card.ancestor(gtk::Viewport::static_type());
                    if let Some(viewport) = viewport.and_downcast::<gtk::Viewport>() {
                        viewport.scroll_to(&card, None);
                    }
                });
            }
        }
    }

    /// The places of the cards on a board of one width.
    struct Places {
        measures: Measures,
        slots: Vec<Slot>,
        /// Where each card is at rest.
        rects: Vec<Rect>,
        height: i32,
        /// The index of the card that is written on, and where it is meanwhile.
        open: Option<(usize, Rect)>,
    }

    impl CardLayout {
        fn place(&self, surface: &CardSurface, width: i32) -> Places {
            let measures = Measures::new(width, self.zoom.get(), self.kind.get());
            let slots = slots(&self.sections.borrow(), measures.columns, self.kind.get());
            let cards = surface.cards();
            let open = self.open.borrow().clone();
            let mut at_rest = self.at_rest.borrow_mut();
            let mut heights = Vec::with_capacity(cards.len());
            // The height of every card at rest; the open one keeps its last.
            for (card, slot) in cards.iter().zip(&slots) {
                if open.as_ref() == Some(card) {
                    heights.push(at_rest.get(card).copied().unwrap_or(0));
                    continue;
                }
                let height = height_for(card, measures.width_in(*slot));
                at_rest.insert(card.clone(), height);
                heights.push(height);
            }
            let (rects, height) = arrange(&slots, &heights, measures);
            let index = open.and_then(|open| cards.iter().position(|card| *card == open));
            let open = index.and_then(|index| {
                let needed = |width| height_for(&cards[index], width);
                let rect = enlarged(*rects.get(index)?, measures, width, needed);
                Some((index, rect))
            });
            Places {
                measures,
                slots,
                rects,
                height,
                open,
            }
        }
    }

    fn surface_of(widget: &gtk::Widget) -> CardSurface {
        let surface = widget.clone().downcast();
        surface.expect("only the surface of the cards has this layout")
    }

    /// The height `card` needs at `width`, or at its least width if that is more.
    fn height_for(card: &gtk::Widget, width: i32) -> i32 {
        let (least, _, _, _) = card.measure(gtk::Orientation::Horizontal, -1);
        card.measure(gtk::Orientation::Vertical, width.max(least)).1
    }

    fn allocation(rect: Rect) -> gtk::Allocation {
        gtk::Allocation::new(rect.x, rect.y, rect.width, rect.height)
    }
}

glib::wrapper! {
    /// The layout manager of the board.
    pub struct CardLayout(ObjectSubclass<imp::CardLayout>)
        @extends gtk::LayoutManager;
}

impl CardLayout {
    /// Lays out chapters with these numbers of sections. For the cards that the
    /// surface has by now.
    pub(super) fn set_sections(&self, surface: &CardSurface, sections: Vec<usize>) {
        let cards = surface.cards();
        let mut at_rest = self.imp().at_rest.borrow_mut();
        at_rest.retain(|card, _| cards.contains(card));
        drop(at_rest);
        self.imp().sections.replace(sections);
        self.layout_changed();
    }

    /// Says what the cards are; for a new board.
    pub(super) fn set_kind(&self, kind: BoardKind) {
        self.imp().kind.set(kind);
        self.layout_changed();
    }

    pub(super) fn set_zoom(&self, zoom: f64) {
        if self.imp().zoom.replace(zoom) != zoom {
            self.layout_changed();
        }
    }

    /// Enlarges `card` and brings it into view, or enlarges none.
    pub(super) fn set_open(&self, card: Option<gtk::Widget>) {
        self.imp().unseen.set(card.is_some());
        self.imp().open.replace(card);
        self.layout_changed();
    }

    /// Puts the line at the place to drop `hit`.
    pub(super) fn set_marked(&self, hit: Option<Hit>) {
        self.imp().marked.set(hit);
        self.layout_changed();
    }

    /// Puts the rectangle that selects cards.
    pub(super) fn set_lasso(&self, rect: Option<Rect>) {
        self.imp().lasso.set(rect);
        self.layout_changed();
    }

    /// The place of each card on the board at rest.
    pub(super) fn placed(&self) -> (Vec<Slot>, Vec<Rect>) {
        self.imp().placed.borrow().clone()
    }
}
