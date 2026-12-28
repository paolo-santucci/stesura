//! What the shell asks of the widget that shows the text of the book.
//!
//! The text is one buffer, and more than one widget can show it: the continuous
//! [`ManuscriptView`] always, and the pages of a module while the author chose
//! them. The commands that move, point at or zoom the text reach the one on screen
//! through [`PageSurface`], so none of them knows which it is.

use std::ops::Range;

use gtk::gdk;
use gtk::prelude::*;

use super::display_lines;
use super::manuscript_view::ManuscriptView;
use super::page_glide::Travel;
use super::page_place::REVEAL_MARGIN;
use super::title_marks::TitleMarks;

/// Where the caret is in the pages of a screenplay.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(
    not(feature = "screenplay"),
    allow(dead_code, reason = "only a screenplay has typed pages")
)]
pub(super) struct ScriptPlace {
    /// The number of the page; `None` on the title page.
    pub(super) page: Option<usize>,
    /// How many numbered pages there are.
    pub(super) pages: usize,
}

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

    /// Scrolls to the head of the page the caret is in, or to the caret where that page
    /// does not show it. A surface without pages brings the caret into view.
    #[cfg_attr(
        not(feature = "screenplay"),
        allow(
            dead_code,
            reason = "only the scenes of a screenplay are gone to by page"
        )
    )]
    fn reveal_page(&self) {
        self.reveal_caret();
    }

    /// Brings the first page of chapter `index` to the middle of the window, or
    /// its top into view when the page is taller. The chapter can be a new one.
    fn show_chapter(&self, index: usize, travel: Travel);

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

    /// Shows these hits of a search in the headings and no others. The continuous
    /// view does nothing: its headings are those of `chapter_heads`.
    fn mark_titles(&self, _marks: TitleMarks) {}

    /// Leaves the characters of `unit` in full ink and dims the rest of the page;
    /// `None` dims nothing. The change fades with `fades`, which must not follow an
    /// edit.
    fn focus_on(&self, unit: Option<Range<i32>>, fades: bool);

    /// Keeps the line of the caret at one height of the window while the author
    /// writes and moves with the keys, or stops.
    fn hold_line(&self, holds: bool);

    /// Shows the caret as a block over a character, or as a line between two.
    fn set_block_caret(&self, is_block: bool);

    /// The buffer offset `by` lines of the page under `from`, or over it for a negative
    /// number, as near as can be to `column`, and the column that was kept: that of
    /// `from` for `None`. The column has a meaning only for the next call. A step past
    /// the first or the last line of the book ends on it.
    #[cfg_attr(
        not(feature = "vim-keys"),
        allow(dead_code, reason = "only the Vim keys move by the lines of the page")
    )]
    fn step_lines(&self, from: i32, by: i32, column: Option<f64>) -> (i32, f64);

    /// How many lines of the text the window holds, and at least one.
    #[cfg_attr(
        not(feature = "vim-keys"),
        allow(dead_code, reason = "only the Vim keys move by the lines of the page")
    )]
    fn window_lines(&self) -> i32;

    /// Tells the surface that a title, a note on a mark or the text may have
    /// changed. A surface that already knows does nothing.
    fn book_changed(&self) {}

    /// The desk that is free at the right of the pages, in pixels. `None` for a surface
    /// that tells it when its layout changes.
    fn free_desk(&self) -> Option<f64> {
        None
    }

    /// Shows `words` after the caret in the ink of a hint, or none. They are no part of
    /// the text. The continuous view shows none.
    #[cfg_attr(
        not(feature = "screenplay"),
        allow(dead_code, reason = "only a screenplay suggests words")
    )]
    fn show_ghost(&self, _words: Option<&str>) {}

    /// Where the caret is in the pages of a screenplay, when they are shown.
    #[cfg_attr(
        not(feature = "screenplay"),
        allow(dead_code, reason = "only a screenplay has typed pages")
    )]
    fn script_place(&self) -> Option<ScriptPlace> {
        None
    }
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
        if self.is_line_held() {
            self.bring_line();
            return;
        }
        let caret = self.buffer().get_insert();
        self.scroll_to_mark(&caret, REVEAL_MARGIN, false, 0.0, 0.0);
    }

    fn show_chapter(&self, index: usize, travel: Travel) {
        ManuscriptView::show_chapter(self, index, travel);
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

    fn focus_on(&self, unit: Option<Range<i32>>, fades: bool) {
        ManuscriptView::focus_on(self, unit, fades);
    }

    fn hold_line(&self, holds: bool) {
        ManuscriptView::hold_line(self, holds);
    }

    fn set_block_caret(&self, is_block: bool) {
        ManuscriptView::set_block_caret(self, is_block);
    }

    fn step_lines(&self, from: i32, by: i32, column: Option<f64>) -> (i32, f64) {
        display_lines::step(self.upcast_ref(), from, by, column)
    }

    fn window_lines(&self) -> i32 {
        display_lines::in_window(self.upcast_ref())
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
