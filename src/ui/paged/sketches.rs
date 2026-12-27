//! The sketches of the sections on the pages (OUT-08): widgets over the text,
//! never part of it.
//!
//! The words are a label, for assistive technologies as well, and a sketch under
//! the text has a button that closes it. The lines of the text already have room
//! for them (`typeset`); here they are only put in place.

use std::cell::Cell;
use std::rc::Rc;

use gettextrs::gettext;
use gtk::prelude::*;
use gtk::subclass::prelude::*;
use gtk::{graphene, gsk, pango};

use super::display::Sketch;
use super::geometry::Desk;
use super::typeset::units;
use super::view::PagedView;
use crate::ui::page_stand_in::{NoteKey, NoteLook};
use crate::ui::page_theme::BODY_LINE_HEIGHT;

/// Size of the words of the button, in em of the text.
const DISMISS_SIZE_EM: f64 = 0.8;

/// A sketch of the book and its name for assistive technologies.
pub(super) struct NamedSketch {
    pub(super) sketch: Sketch,
    pub(super) name: String,
}

/// The widgets of one sketch. They are used again for another.
pub(super) struct SketchWidgets {
    label: gtk::Label,
    dismiss: gtk::Button,
    key: Rc<Cell<Option<NoteKey>>>,
}

impl SketchWidgets {
    fn new(view: &PagedView) -> Self {
        // A click on the words goes to the text, as anywhere on the page.
        let label = gtk::Label::builder()
            .xalign(0.0)
            .yalign(0.0)
            .wrap(true)
            .wrap_mode(pango::WrapMode::WordChar)
            .can_target(false)
            .build();
        label.set_parent(view);
        let words = gtk::Label::new(Some(&gettext("Dismiss")));
        let dismiss = gtk::Button::builder()
            .child(&words)
            .focusable(false)
            .build();
        for class in ["flat", "page-muted", "page-dismiss"] {
            dismiss.add_css_class(class);
        }
        dismiss.set_cursor_from_name(Some("default"));
        dismiss.set_parent(view);
        let key: Rc<Cell<Option<NoteKey>>> = Rc::default();
        let (weak, clicked) = (view.downgrade(), key.clone());
        dismiss.connect_clicked(move |_| {
            if let (Some(view), Some(NoteKey::Section(section))) = (weak.upgrade(), clicked.get()) {
                (view.text().dismiss_sketch)(section);
            }
        });
        Self {
            label,
            dismiss,
            key,
        }
    }

    fn remove(&self) {
        self.label.unparent();
        self.dismiss.unparent();
    }

    fn set_visible(&self, words: bool, dismiss: bool) {
        self.label.set_child_visible(words);
        self.dismiss.set_child_visible(dismiss);
    }
}

impl PagedView {
    /// Makes the widgets of every sketch of the book.
    pub(super) fn sync_sketches(&self) {
        let pages = self.pages().borrow();
        let found = pages.named_sketches();
        let mut widgets = self.imp().sketches.borrow_mut();
        while widgets.len() > found.len() {
            if let Some(spare) = widgets.pop() {
                spare.remove();
            }
        }
        while widgets.len() < found.len() {
            widgets.push(SketchWidgets::new(self));
        }
        let small = pango::AttrList::new();
        let size = units(DISMISS_SIZE_EM * self.imp().theme.get().body_px);
        small.insert(pango::AttrSize::new_size_absolute(size));
        for (widget, NamedSketch { sketch, name }) in widgets.iter().zip(&found) {
            widget.key.set(Some(sketch.key));
            let look = pages.typesetter().sketch_attributes(sketch.look);
            let (align, justify) = match sketch.look {
                NoteLook::Prompt => (0.5, gtk::Justification::Center),
                NoteLook::Sketch | NoteLook::Contents => (0.0, gtk::Justification::Left),
            };
            widget.label.set_xalign(align);
            widget.label.set_justify(justify);
            widget
                .label
                .set_text(&pages.typesetter().sketch_words(sketch).0);
            widget.label.set_attributes(Some(&look));
            if let Some(words) = widget.dismiss.child().and_downcast::<gtk::Label>() {
                words.set_attributes(Some(&small));
            }
            widget
                .label
                .update_property(&[gtk::accessible::Property::Description(name)]);
        }
    }

    /// Puts the sketches of the chapters in the window in the room their lines
    /// have, and hides the others.
    pub(super) fn place_sketches(&self, desk: &Desk) {
        let (left, top) = self.scroll_offset();
        let pages = self.pages().borrow();
        let places = pages.sketch_places();
        let scale = desk.scale();
        let line = BODY_LINE_HEIGHT * self.imp().theme.get().body_px;
        for widget in self.imp().sketches.borrow().iter() {
            let own = places
                .iter()
                .find(|(sketch, _, _)| Some(sketch.key) == widget.key.get());
            let Some((sketch, page, down)) = own else {
                widget.set_visible(false, false);
                continue;
            };
            widget.set_visible(true, !sketch.is_blank);
            let (x, y) = desk.body_origin(*page);
            // Points of the page, from the top left of the sketch.
            let put = |child: &gtk::Widget, at: (f64, f64), width: i32, height: i32| {
                let at = graphene::Point::new(
                    (x + at.0 * scale - left) as f32,
                    (y + (down + at.1) * scale - top) as f32,
                );
                let transform = gsk::Transform::new()
                    .translate(&at)
                    .scale(scale as f32, scale as f32);
                child.allocate(width, height, -1, Some(transform));
            };
            let width = pages.typesetter().sketch_width(sketch.is_blank).round() as i32;
            let label = widget.label.upcast_ref::<gtk::Widget>();
            let (_, height, _, _) = label.measure(gtk::Orientation::Vertical, width);
            put(label, (0.0, 0.0), width, height);
            if !sketch.is_blank {
                let button = widget.dismiss.upcast_ref::<gtk::Widget>();
                let (_, width, _, _) = button.measure(gtk::Orientation::Horizontal, -1);
                let (_, height, _, _) = button.measure(gtk::Orientation::Vertical, width);
                let right = pages.typesetter().page().body_width() - f64::from(width);
                put(
                    button,
                    (right, (line - f64::from(height)) / 2.0),
                    width,
                    height,
                );
            }
        }
    }

    pub(super) fn paint_sketches(&self, snapshot: &gtk::Snapshot) {
        for widget in self.imp().sketches.borrow().iter() {
            self.snapshot_child(&widget.label, snapshot);
            self.snapshot_child(&widget.dismiss, snapshot);
        }
    }

    /// Each sketch in the window as its label and its button, for the smoke.
    pub(in crate::ui) fn sketches_shown(&self) -> Vec<(gtk::Label, gtk::Button)> {
        let widgets = self.imp().sketches.borrow();
        let shown = widgets.iter().filter(|own| own.label.is_child_visible());
        shown
            .map(|own| (own.label.clone(), own.dismiss.clone()))
            .collect()
    }
}
