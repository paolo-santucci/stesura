//! Page views: the book in pages, one under the other or two side by side
//! (FR-27, FR-28, PAG-01 to PAG-03). An optional module, off by default.
//!
//! The module offers two layouts to the page host and three entries to the main
//! menu, and nothing else of the application knows it. The Screenplay feature has a
//! third layout here, the typed pages of a script, which are there without the other
//! two (MOD-07). Both layouts are one
//! widget, [`PagedView`], on the buffer that the continuous view has too: the
//! text, the caret, the selection and the history are the same, and only the lines
//! and the pages are its own.
//!
//! | File | What it owns |
//! |---|---|
//! | `geometry` | where the pages lie on the desk |
//! | `display` | what a paragraph shows for each character of the text |
//! | `typeset` | the lines of a paragraph, set with Pango |
//! | `footnotes` | the footnotes after the last line of a chapter |
//! | `chapter`, `book` | the pages of a chapter and of the book |
//! | `script` | the lines and the pages of a screenplay |
//! | `view` | the widget: its state, layout, scroll and headings |
//! | `sketches` | the sketches of the sections, over the text |
//! | `draw`, `input`, `pointer`, `compose`, `accessible` | what the widget does |

mod accessible;
mod book;
mod chapter;
mod compose;
mod display;
mod draw;
mod footnotes;
mod geometry;
mod input;
mod pointer;
mod script;
mod sketches;
mod typeset;
mod view;

use std::ops::Range;
use std::rc::Rc;

use gettextrs::gettext;
use gtk::gdk;
use gtk::prelude::*;

use super::feature_modules::ModuleUi;
use super::hosts::menu_host::MenuEntry;
use super::hosts::page_host::{PageItem, PageText, CONTINUOUS};
use super::hosts::{BookHosts, Books, HostError, HostItem, Owner};
use super::page_glide::Travel;
use super::page_surface::{PageSurface, ScriptPlace};
use super::title_marks::TitleMarks;
use chapter::Spot;
use geometry::Spread;
pub(super) use view::PagedView;

/// The registry id of the feature and the owner of what it registers.
const FEATURE_ID: &str = "page-views";
const OWNER: Owner = Owner::Feature(FEATURE_ID);
/// The id of the layout of a screenplay.
#[cfg(feature = "screenplay")]
pub(super) const TYPED: &str = "typed-pages";
/// The ids of the two layouts.
pub(super) const SINGLE: &str = "single-page";
pub(super) const FACING: &str = "facing-pages";

/// The entry of this module in `MODULES`.
pub(super) const UI: ModuleUi = ModuleUi {
    feature_id: FEATURE_ID,
    install,
};

fn install(hosts: &BookHosts) -> Result<(), HostError> {
    let layout = |id, order, build| {
        HostItem::Page(PageItem {
            id,
            owner: OWNER,
            order,
            for_scripts: false,
            build,
        })
    };
    let single = layout(SINGLE, 0, |text| surface(text, Spread::Single));
    hosts.register("page", single)?;
    let facing = layout(FACING, 1, |text| surface(text, Spread::Facing));
    hosts.register("page", facing)?;

    let entry = |id, order, target, label| {
        HostItem::Menu(MenuEntry {
            id,
            owner: OWNER,
            order,
            label,
            action: "win.page-layout",
            target: Some(target),
            accelerator: None,
            hide_when_disabled: false,
            books: Books::Prose,
        })
    };
    let slot = "main-menu.layout";
    let continuous = entry("page-continuous", 0, CONTINUOUS, || gettext("Continuous"));
    hosts.register(slot, continuous)?;
    let single = entry("page-single", 1, SINGLE, || gettext("Single Page"));
    hosts.register(slot, single)?;
    let facing = entry("page-facing", 2, FACING, || gettext("Facing Pages"));
    hosts.register(slot, facing)
}

/// Offers the typed pages of a screenplay to the page host, for `owner`.
#[cfg(feature = "screenplay")]
pub(super) fn install_typed(hosts: &BookHosts, owner: Owner) -> Result<(), HostError> {
    let typed = PageItem {
        id: TYPED,
        owner,
        order: 2,
        for_scripts: true,
        build: |text| surface(text, Spread::Single),
    };
    hosts.register("page", HostItem::Page(typed))
}

/// The pages in the window, in a scroller of their own.
struct PagedSurface {
    scroller: gtk::ScrolledWindow,
    view: PagedView,
}

fn surface(text: &PageText, spread: Spread) -> Rc<dyn PageSurface> {
    let view = PagedView::new(text, spread);
    // The name the keyboard smoke reports for the focus of the page.
    view.set_widget_name("pages");
    let scroller = gtk::ScrolledWindow::builder()
        .child(&view)
        .hexpand(true)
        .vexpand(true)
        .build();
    Rc::new(PagedSurface { scroller, view })
}

impl PageSurface for PagedSurface {
    fn widget(&self) -> gtk::Widget {
        self.scroller.clone().upcast()
    }

    fn text(&self) -> gtk::Widget {
        self.view.clone().upcast()
    }

    fn scroll(&self) -> gtk::Adjustment {
        self.scroller.vadjustment()
    }

    fn zoom(&self) -> f64 {
        self.view.zoom()
    }

    fn set_zoom(&self, zoom: f64) {
        self.view.set_zoom(zoom);
    }

    fn reveal_caret(&self) {
        self.view.show_caret();
    }

    fn reveal_page(&self) {
        self.view.show_page();
    }

    fn free_desk(&self) -> Option<f64> {
        self.view.free_desk()
    }

    fn focus_on(&self, unit: Option<Range<i32>>, fades: bool) {
        self.view.focus_on(unit, fades);
    }

    fn hold_line(&self, holds: bool) {
        self.view.hold_line(holds);
    }

    fn set_block_caret(&self, is_block: bool) {
        self.view.set_block_caret(is_block);
    }

    fn step_lines(&self, from: i32, by: i32, column: Option<f64>) -> (i32, f64) {
        self.view.step_lines(from, by, column)
    }

    fn window_lines(&self) -> i32 {
        let line = self.view.area(self.view.caret_spot());
        let height = self.scroll().page_size();
        line.map_or(1, |line| ((height / line.height) as i32).max(1))
    }

    fn show_chapter(&self, index: usize, travel: Travel) {
        self.view.show_chapter(index, travel);
    }

    fn character_area(&self, offset: i32) -> Option<gdk::Rectangle> {
        let spot = |offset: i32| Spot {
            offset: usize::try_from(offset).unwrap_or(0),
            upstream: false,
        };
        let start = self.view.area(spot(offset))?;
        let end = self.view.area(spot(offset + 1))?;
        // The character after a line break is on another line.
        let width = if end.y > start.y {
            1.0
        } else {
            end.x - start.x
        };
        Some(gdk::Rectangle::new(
            // The nearest pixel: a line can fall a hair short of a whole one.
            start.x.round() as i32,
            start.y.round() as i32,
            width.max(1.0) as i32,
            start.height as i32,
        ))
    }

    /// A point beside a line or between two is not on the text.
    fn offset_at(&self, x: f64, y: f64) -> Option<i32> {
        let spot = self.view.spot_at(x, y)?;
        let line = self.view.area(spot)?;
        let is_on_text =
            (x - line.x).abs() <= line.height && (line.y..line.y + line.height).contains(&y);
        i32::try_from(spot.offset).ok().filter(|_| is_on_text)
    }

    fn heading_area(&self, index: usize) -> Option<gdk::Rectangle> {
        self.view.heading_area(index)
    }

    fn mark_titles(&self, marks: TitleMarks) {
        self.view.mark_titles(marks);
    }

    fn book_changed(&self) {
        self.view.mark_stale();
    }

    fn show_ghost(&self, words: Option<&str>) {
        self.view.show_ghost(words);
    }

    fn script_place(&self) -> Option<ScriptPlace> {
        self.view.script_place()
    }
}
