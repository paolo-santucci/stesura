//! What the shell asks of the widget that shows the text of the book.
//!
//! The text is one buffer, and more than one widget can show it: the continuous
//! [`ManuscriptView`] always, and the pages of a module while the author chose
//! them. The commands that move, point at or zoom the text reach the one on screen
//! through [`PageSurface`], so none of them knows which it is.

use gtk::gdk;
use gtk::prelude::*;

use super::manuscript_view::ManuscriptView;
use super::page_place::REVEAL_MARGIN;

/// A widget that shows the shared text and lets the author edit it.
///
/// Every rectangle is in the coordinates of [`PageSurface::widget`], which fills
/// the [`PageArea`](super::page_area::PageArea) that holds it.
pub(super) trait PageSurface {
    /// The widget put in the page area.
    fn widget(&self) -> gtk::Widget;

    /// The widget inside it that takes the keyboard and holds the text.
    fn text(&self) -> gtk::Widget;

    /// The vertical scroll position.
    fn scroll(&self) -> gtk::Adjustment;

    /// The zoom, from 0.5 to 2.
    fn zoom(&self) -> f64;

    /// Sets the zoom; a value out of range takes the nearest end.
    fn set_zoom(&self, zoom: f64);

    /// Scrolls the caret into view, away from the edges when it was out of it.
    fn reveal_caret(&self);

    /// Scrolls to the top of the chapter `index`, which holds the caret.
    fn show_chapter(&self, index: usize);

    /// The area of the character at buffer `offset`, which can be out of sight.
    /// `None` when it has no place yet.
    fn character_area(&self, offset: i32) -> Option<gdk::Rectangle>;

    /// The area of the heading of chapter `index`, which can be out of sight.
    fn heading_area(&self, index: usize) -> Option<gdk::Rectangle>;

    /// The buffer offset of the character at the point `x`, `y`, or `None` where
    /// the surface has no text or cannot tell.
    fn offset_at(&self, _x: f64, _y: f64) -> Option<i32> {
        None
    }

    /// Tells the surface that a title, a note on a mark or the text may have
    /// changed. A surface that already knows does nothing.
    fn book_changed(&self) {}
}

impl PageSurface for ManuscriptView {
    fn widget(&self) -> gtk::Widget {
        // The scroller is the parent from the moment the page is built.
        self.ancestor(gtk::ScrolledWindow::static_type())
            .unwrap_or_else(|| self.clone().upcast())
    }

    fn text(&self) -> gtk::Widget {
        self.clone().upcast()
    }

    fn scroll(&self) -> gtk::Adjustment {
        self.vadjustment().unwrap_or_default()
    }

    fn zoom(&self) -> f64 {
        ManuscriptView::zoom(self)
    }

    fn set_zoom(&self, zoom: f64) {
        ManuscriptView::set_zoom(self, zoom);
    }

    fn reveal_caret(&self) {
        let caret = self.buffer().get_insert();
        self.scroll_to_mark(&caret, REVEAL_MARGIN, false, 0.0, 0.0);
    }

    /// Shows the chapter from the desk above its sheet (mockup 01). A window too
    /// low for it keeps the first line at its middle.
    fn show_chapter(&self, index: usize) {
        let (Some(sheet), Some(start)) = (self.sheet_rect_of(index), self.chapter_start(index))
        else {
            return;
        };
        let line = self.iter_location(&start);
        let desk = f64::from(self.theme().desk_top) * ManuscriptView::zoom(self);
        let room = f64::from(line.y()) - sheet.top + desk;
        // GTK aligns a point of the line with the same point of the window, so the
        // height that the fraction divides is the window's less the line's.
        let height = f64::from((self.visible_rect().height() - line.height()).max(1));
        let align = (room / height).min(0.5);
        let caret = self.buffer().get_insert();
        self.scroll_to_mark(&caret, 0.0, true, 0.0, align);
    }

    fn character_area(&self, offset: i32) -> Option<gdk::Rectangle> {
        let area = self.iter_location(&self.buffer().iter_at_offset(offset));
        let (x, y) = self.buffer_to_window_coords(gtk::TextWindowType::Widget, area.x(), area.y());
        Some(gdk::Rectangle::new(x, y, area.width(), area.height()))
    }

    fn offset_at(&self, x: f64, y: f64) -> Option<i32> {
        let (x, y) = self.window_to_buffer_coords(gtk::TextWindowType::Widget, x as i32, y as i32);
        self.iter_at_location(x, y).map(|at| at.offset())
    }

    fn heading_area(&self, index: usize) -> Option<gdk::Rectangle> {
        let sheet = self.sheet_rect_of(index)?;
        let (x, y) = self.buffer_to_window_coords(
            gtk::TextWindowType::Widget,
            sheet.x as i32,
            sheet.top as i32,
        );
        Some(gdk::Rectangle::new(x, y, sheet.width as i32, 1))
    }
}
