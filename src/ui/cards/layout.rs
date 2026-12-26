//! The GTK layout of the board: it measures the cards and puts them where
//! [`geometry`](super::geometry) says.

use gtk::glib;
use gtk::prelude::*;
use gtk::subclass::prelude::*;

use super::geometry::{Rect, Slot};

/// How many cards the board asks room for in a row.
const NATURAL_COLUMNS: i32 = 4;
/// The least width the board asks for; its cards are narrower then.
const MIN_WIDTH: i32 = 160;

mod imp {
    use super::super::geometry::{arrange, slots, Measures};
    use super::*;
    use std::cell::{Cell, RefCell};

    pub struct CardLayout {
        /// The number of sections of each chapter. The children of the board are
        /// the card of a chapter, then those of its sections.
        pub(super) sections: RefCell<Vec<usize>>,
        pub(super) zoom: Cell<f64>,
        /// The places as last allocated.
        pub(super) placed: RefCell<(Vec<Slot>, Vec<Rect>)>,
    }

    impl Default for CardLayout {
        fn default() -> Self {
            Self {
                sections: RefCell::default(),
                zoom: Cell::new(1.0),
                placed: RefCell::default(),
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
            let height = self.place(widget, width).2;
            (height, height, -1, -1)
        }

        fn allocate(&self, widget: &gtk::Widget, width: i32, _height: i32, _baseline: i32) {
            let (slots, rects, _) = self.place(widget, width);
            for (child, rect) in children(widget).zip(&rects) {
                let place = gtk::Allocation::new(rect.x, rect.y, rect.width, rect.height);
                child.size_allocate(&place, -1);
            }
            self.placed.replace((slots, rects));
        }
    }

    impl CardLayout {
        /// The slots, the rectangles and the height of the board at `width`.
        fn place(&self, widget: &gtk::Widget, width: i32) -> (Vec<Slot>, Vec<Rect>, i32) {
            let measures = Measures::new(width, self.zoom.get());
            let slots = slots(&self.sections.borrow(), measures.columns);
            let height = |(child, slot): (gtk::Widget, &Slot)| {
                let for_width = measures.width_in(*slot);
                let (least, _, _, _) = child.measure(gtk::Orientation::Horizontal, -1);
                let vertical = gtk::Orientation::Vertical;
                child.measure(vertical, for_width.max(least)).1
            };
            let heights: Vec<i32> = children(widget).zip(&slots).map(height).collect();
            let (rects, height) = arrange(&slots, &heights, measures);
            (slots, rects, height)
        }
    }

    /// The cards of the board, in order.
    fn children(widget: &gtk::Widget) -> impl Iterator<Item = gtk::Widget> {
        std::iter::successors(widget.first_child(), gtk::Widget::next_sibling)
    }
}

glib::wrapper! {
    /// The layout manager of the board.
    pub struct CardLayout(ObjectSubclass<imp::CardLayout>)
        @extends gtk::LayoutManager;
}

impl CardLayout {
    pub(super) fn new() -> Self {
        glib::Object::new()
    }

    /// Lays out chapters with these numbers of sections.
    pub(super) fn set_sections(&self, sections: Vec<usize>) {
        self.imp().sections.replace(sections);
        self.layout_changed();
    }

    pub(super) fn set_zoom(&self, zoom: f64) {
        if self.imp().zoom.replace(zoom) != zoom {
            self.layout_changed();
        }
    }

    /// The place of each card as it is on screen.
    pub(super) fn placed(&self) -> (Vec<Slot>, Vec<Rect>) {
        self.imp().placed.borrow().clone()
    }
}
