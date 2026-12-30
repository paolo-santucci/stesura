//! The sheet of the views that are not the manuscript: Notes and Darlings are set
//! in the page layer too (bible 6.7), on the same desk, sheet and body type.

use std::cell::Cell;
use std::rc::Rc;

use adw::prelude::*;
use gtk::pango;

use super::look;
use super::page_theme::{PageTheme, PANE_PAGE};

/// Space between the small heading and the title.
const TITLE_GAP: i32 = 12;

/// One scrolling sheet with a small line and a title over its content.
pub(super) struct PageLayer {
    scroller: gtk::ScrolledWindow,
    sheet: gtk::Box,
    kicker: gtk::Label,
    title: gtk::Label,
    content: gtk::Box,
    measures: Rc<Measures>,
}

/// The parts whose size follows the zoom and the look.
struct Measures {
    clamp: adw::Clamp,
    /// The content of the sheet, inside its padding.
    paper: gtk::Box,
    title: gtk::Label,
    content: gtk::Box,
    zoom: Cell<f64>,
}

impl Measures {
    fn apply(&self) {
        let theme = PageTheme::current();
        let scaled = |px: i32| (f64::from(px) * self.zoom.get()).round() as i32;
        let width = scaled(theme.page_width);
        self.clamp.set_maximum_size(width);
        self.clamp.set_tightening_threshold(width);
        self.paper.set_margin_start(scaled(theme.pad_x));
        self.paper.set_margin_end(scaled(theme.pad_x));
        self.paper.set_margin_top(scaled(theme.pad_top));
        self.paper.set_margin_bottom(scaled(theme.pad_bottom));
        let under_heading = if self.title.is_visible() {
            theme.pad_top / 2
        } else {
            0
        };
        self.content.set_margin_top(scaled(under_heading));
        self.clamp.set_margin_top(scaled(theme.desk_top));
        self.clamp.set_margin_bottom(scaled(theme.desk_top));
    }
}

impl PageLayer {
    pub(super) fn new() -> Self {
        let capitals = pango::AttrList::new();
        capitals.insert(pango::AttrInt::new_text_transform(
            pango::TextTransform::Uppercase,
        ));
        let kicker = gtk::Label::builder().attributes(&capitals).build();
        for class in ["caption-heading", "page-muted"] {
            kicker.add_css_class(class);
        }
        let title = gtk::Label::builder()
            .wrap(true)
            .justify(gtk::Justification::Center)
            .accessible_role(gtk::AccessibleRole::Heading)
            .build();
        title.update_property(&[gtk::accessible::Property::Level(1)]);
        title.add_css_class("page-title");
        let content = gtk::Box::new(gtk::Orientation::Vertical, 0);
        content.set_vexpand(true);
        // The sheet takes the focus itself, so that the keys scroll a view that
        // holds nothing else to focus.
        let sheet = gtk::Box::new(gtk::Orientation::Vertical, 0);
        sheet.set_focusable(true);
        sheet.add_css_class("page-sheet");
        sheet.add_css_class(PANE_PAGE);
        let paper = gtk::Box::new(gtk::Orientation::Vertical, 0);
        paper.append(&kicker);
        title.set_margin_top(TITLE_GAP);
        paper.append(&title);
        paper.append(&content);
        sheet.append(&paper);
        let clamp = adw::Clamp::builder().child(&sheet).build();
        let scroller = gtk::ScrolledWindow::builder()
            .child(&clamp)
            .hscrollbar_policy(gtk::PolicyType::Never)
            .build();
        let measures = Rc::new(Measures {
            clamp,
            paper,
            title: title.clone(),
            content: content.clone(),
            zoom: Cell::new(1.0),
        });
        measures.apply();
        let follower = Rc::clone(&measures);
        look::connect_changed(&scroller, move |_| follower.apply());
        Self {
            scroller,
            sheet,
            kicker,
            title,
            content,
            measures,
        }
    }

    /// The widget of the view.
    pub(super) fn widget(&self) -> &gtk::ScrolledWindow {
        &self.scroller
    }

    /// The sheet, which can hold the focus.
    pub(super) fn sheet(&self) -> &gtk::Box {
        &self.sheet
    }

    /// Where the view puts what it shows, under the title.
    pub(super) fn content(&self) -> &gtk::Box {
        &self.content
    }

    /// Sets the small line and the title. An empty title takes no place, and the small
    /// line names the sheet for assistive technology.
    pub(super) fn set_heading(&self, kicker: &str, title: &str) {
        self.kicker.set_label(kicker);
        self.title.set_label(title);
        self.title.set_visible(!title.is_empty());
        let name = if title.is_empty() { kicker } else { title };
        self.sheet
            .update_property(&[gtk::accessible::Property::Label(name)]);
    }

    /// Leaves the small line and the title out, for a view whose content has
    /// headings of its own. `name` names the sheet for assistive technology.
    pub(super) fn hide_heading(&self, name: &str) {
        self.kicker.set_visible(false);
        self.title.set_visible(false);
        self.sheet
            .update_property(&[gtk::accessible::Property::Label(name)]);
    }

    /// Follows the zoom of the page: the type sizes come with the page
    /// stylesheet, the sheet, its padding and the desk around it are set here.
    pub(super) fn set_zoom(&self, zoom: f64) {
        self.measures.zoom.set(zoom);
        self.measures.apply();
    }
}
