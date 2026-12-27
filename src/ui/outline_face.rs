//! The Outline (Scaletta) as a face of the structure view: the list on a sheet of
//! the page layer (mockup 16).

use std::rc::Rc;

use gettextrs::gettext;
use gtk::prelude::*;
use stesura_core::manuscript::OutlineChapter;

use super::hosts::slots::{order_of, FACE_ORDER};
use super::hosts::Owner;
use super::outline_list::OutlineList;
use super::page_layer::PageLayer;
use super::structure_edit::Line;
use super::structure_face::{Callbacks, FaceItem, LineFields, Menus, StructureFace};

/// The id of the face.
const LIST: &str = "list";

struct OutlineFace {
    layer: PageLayer,
    list: Rc<OutlineList>,
}

/// The offer of the face; it belongs to the shell, so it is always there.
pub(super) fn item() -> FaceItem {
    FaceItem {
        id: LIST,
        owner: Owner::Shell,
        order: order_of(FACE_ORDER, LIST),
        title: || gettext("Outline"),
        build: |callbacks, menus| Rc::new(OutlineFace::new(callbacks, menus)),
        shortcuts: Vec::new,
    }
}

impl OutlineFace {
    fn new(callbacks: Callbacks, menus: Menus) -> Self {
        let layer = PageLayer::new();
        layer.hide_heading(&gettext("Outline"));
        // The view takes the focus for the face and gives it to a line.
        layer.sheet().set_focusable(false);
        let list = OutlineList::new(callbacks, menus);
        let hint = gtk::Label::builder()
            .label(gettext(
                "Enter: new chapter · Tab: make it a section · Shift+Tab: make it a chapter",
            ))
            .wrap(true)
            .justify(gtk::Justification::Center)
            .build();
        for class in ["caption", "page-muted"] {
            hint.add_css_class(class);
        }
        let content = layer.content();
        content.append(list.widget());
        content.append(&hint);
        Self { layer, list }
    }
}

impl StructureFace for OutlineFace {
    fn widget(&self) -> gtk::Widget {
        self.layer.widget().clone().upcast()
    }

    fn show(&self, outline: &[OutlineChapter]) {
        self.list.show(outline);
    }

    fn set_zoom(&self, zoom: f64) {
        self.layer.set_zoom(zoom);
    }

    fn offers_zoom(&self) -> bool {
        false
    }

    fn focus_line(&self, line: Line, offset: Option<usize>) -> bool {
        self.list.focus_line(line, offset)
    }

    fn commit_title(&self) {
        self.list.commit_title();
    }

    fn fields(&self) -> Vec<LineFields> {
        self.list.fields()
    }
}
