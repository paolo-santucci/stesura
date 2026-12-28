//! The sketches that stand on the page (OUT-08): widgets over the text, never
//! part of it.
//!
//! A section without text shows its sketch in the place of the text. Once the
//! author writes, the sketch goes under the last paragraph of the section, with a
//! button that closes it. The text makes room with space under a paragraph
//! ([`paragraph_space`]) or, at the end of a chapter, where the blank paper of the
//! sheet already is, with [`ManuscriptView::set_end_spaces`].
//!
//! This module knows widgets and places. Which sketches there are, and what
//! closing one does, is the business of its owner.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gettextrs::gettext;
use gtk::pango;
use gtk::prelude::*;
use stesura_core::manuscript::SectionId;

use super::format_tags::line_space;
use super::manuscript_view::{EndSpace, ManuscriptView};
use super::page_stand_in::{NoteKey, NoteLook};
use super::page_theme::BODY_LINE_HEIGHT;
use super::paragraph_space;

/// Name of the tags that make room inside a chapter; the number is the note's.
const TAG_PREFIX: &str = "sketch-note-";
/// Space between the text and the sketch under it, in em of the body font.
const GAP_EM: f64 = 0.5;
/// Where a note is parked while its place is not measured, far above the text.
/// GTK cannot take an overlay child out of a text view (see `chapter_heads`).
const PARKED: (i32, i32) = (0, -10_000);

/// One sketch, or the words in the place of a page, and where it is in characters
/// of the buffer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct PageNote {
    pub(super) key: NoteKey,
    pub(super) look: NoteLook,
    /// The chapter by its place in the book.
    pub(super) chapter: usize,
    /// The end of the text of the section; the place of the text in a blank one.
    pub(super) end: i32,
    pub(super) is_blank: bool,
    /// The section is the last one of its chapter.
    pub(super) ends_chapter: bool,
    pub(super) text: String,
    /// What it is, for assistive technology.
    pub(super) name: String,
}

/// The vertical sizes of a note, in pixels at the current zoom.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Sizes {
    /// Height of a line of the body.
    line: f64,
    gap: f64,
}

impl Sizes {
    /// The sizes for a body of `body_px` pixels at `zoom`.
    fn at(body_px: f64, zoom: f64) -> Self {
        Self {
            line: BODY_LINE_HEIGHT * body_px * zoom,
            gap: GAP_EM * body_px * zoom,
        }
    }

    /// Top of a note whose section ends in a line with its middle at `middle`: on
    /// that line in a blank section, under it in another.
    fn top(self, middle: f64, is_blank: bool) -> f64 {
        let line_top = middle - self.line / 2.0;
        if is_blank {
            line_top
        } else {
            line_top + self.line + self.gap
        }
    }

    /// The room a note of `height` needs below the line its section ends in.
    fn space_below(self, height: f64, is_blank: bool) -> i32 {
        let space = if is_blank {
            height - self.line
        } else {
            height + self.gap
        };
        space.max(0.0).round() as i32
    }
}

/// Called with the section whose sketch the author closes.
type Dismissed = Rc<dyn Fn(SectionId)>;

/// The widgets of one note. They are used again for another note.
struct NoteWidget {
    root: gtk::Box,
    label: gtk::Label,
    dismiss: gtk::Button,
    key: Rc<Cell<Option<NoteKey>>>,
    /// The place last given to the view, to move it only on change.
    at: Cell<(i32, i32)>,
}

impl NoteWidget {
    fn new(dismissed: &Dismissed) -> Self {
        let label = gtk::Label::builder()
            .xalign(0.0)
            .yalign(0.0)
            .hexpand(true)
            .valign(gtk::Align::Start)
            .wrap(true)
            .wrap_mode(pango::WrapMode::WordChar)
            .can_target(false)
            .build();
        for class in ["page-note", "page-muted"] {
            label.add_css_class(class);
        }
        // The key of the button is that of the action, which the shortcuts list.
        let dismiss = gtk::Button::builder()
            .label(gettext("Dismiss"))
            .valign(gtk::Align::Start)
            .focusable(false)
            .build();
        for class in ["flat", "page-muted", "page-dismiss"] {
            dismiss.add_css_class(class);
        }
        dismiss.set_cursor_from_name(Some("default"));
        let root = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        root.append(&label);
        root.append(&dismiss);
        let key: Rc<Cell<Option<NoteKey>>> = Rc::default();
        dismiss.connect_clicked({
            let (key, dismissed) = (key.clone(), dismissed.clone());
            move |_| {
                if let Some(NoteKey::Section(section)) = key.get() {
                    dismissed(section);
                }
            }
        });
        Self {
            root,
            label,
            dismiss,
            key,
            at: Cell::new(PARKED),
        }
    }

    fn show(&self, note: &PageNote) {
        self.key.set(Some(note.key));
        let (align, justify) = match note.look {
            NoteLook::Prompt => (0.5, gtk::Justification::Center),
            NoteLook::Sketch | NoteLook::Contents => (0.0, gtk::Justification::Left),
        };
        self.label.set_xalign(align);
        self.label.set_justify(justify);
        if note.look == NoteLook::Contents {
            self.label.add_css_class("page-contents");
        } else {
            self.label.remove_css_class("page-contents");
        }
        self.label.set_label(&note.text);
        self.label
            .update_property(&[gtk::accessible::Property::Description(&note.name)]);
        self.dismiss.set_visible(!note.is_blank);
        // A click on words that stand for the text goes to the text.
        self.root.set_can_target(!note.is_blank);
        self.root.set_visible(true);
    }

    fn move_to(&self, view: &ManuscriptView, at: (i32, i32)) -> bool {
        if self.at.replace(at) == at {
            return false;
        }
        view.move_overlay(&self.root, at.0, at.1);
        true
    }
}

/// The notes of one manuscript view.
pub(super) struct SketchNotes {
    view: ManuscriptView,
    dismissed: Dismissed,
    notes: RefCell<Vec<PageNote>>,
    /// One for each note, in order, and the hidden ones that wait after them.
    widgets: RefCell<Vec<NoteWidget>>,
}

impl SketchNotes {
    pub(super) fn new(view: &ManuscriptView, dismissed: impl Fn(SectionId) + 'static) -> Self {
        Self {
            view: view.clone(),
            dismissed: Rc::new(dismissed),
            notes: RefCell::default(),
            widgets: RefCell::default(),
        }
    }

    /// Shows `notes`, in book order. Call [`SketchNotes::place`] afterwards.
    pub(super) fn show(&self, notes: Vec<PageNote>) {
        let mut widgets = self.widgets.borrow_mut();
        while widgets.len() < notes.len() {
            let widget = NoteWidget::new(&self.dismissed);
            self.view.add_overlay(&widget.root, PARKED.0, PARKED.1);
            widgets.push(widget);
        }
        for (widget, note) in widgets.iter().zip(&notes) {
            widget.show(note);
        }
        for spare in &widgets[notes.len()..] {
            spare.root.set_visible(false);
            spare.key.set(None);
            spare.move_to(&self.view, PARKED);
        }
        self.notes.replace(notes);
    }

    /// Makes room for every note and puts those of the chapters on screen in
    /// place. Runs again when the text has made the room.
    pub(super) fn place(&self) {
        let view = &self.view;
        let width = view.width() - view.left_margin() - view.right_margin();
        if width <= 0 {
            return;
        }
        let sizes = Sizes::at(view.theme().body_px, view.scale());
        let buffer = view.buffer();
        let on_screen = view.visible_chapters();
        let (notes, widgets) = (self.notes.borrow(), self.widgets.borrow());
        let mut end_spaces = vec![0; notes.last().map_or(0, |note| note.chapter + 1)];
        let mut moved = false;
        for (index, (note, widget)) in notes.iter().zip(widgets.iter()).enumerate() {
            widget.root.set_width_request(width);
            let (_, height, _, _) = widget.root.measure(gtk::Orientation::Vertical, width);
            let space = sizes.space_below(f64::from(height), note.is_blank);
            let end = buffer.iter_at_offset(note.end);
            let mut from = end;
            from.set_line_offset(0);
            let mut to = end;
            to.forward_line();
            // A box above the note has its frame between the two.
            let frame = view.box_room_below(&end);
            // The space at the end of a chapter is one with its blank paper, and the view
            // keeps the room of the frame there.
            let own_space = match (note.ends_chapter, space) {
                (true, _) | (false, 0) => 0,
                (false, space) => space + frame + line_space(&end),
            };
            if note.ends_chapter {
                end_spaces[note.chapter] = space;
            }
            let name = format!("{TAG_PREFIX}{index}");
            paragraph_space::set_below(&buffer, &name, &from, &to, own_space);
            let place = on_screen.contains(&note.chapter).then(|| {
                let line = view.iter_location(&end);
                let middle = f64::from(line.y()) + f64::from(line.height()) / 2.0;
                let top = sizes.top(middle, note.is_blank).round() as i32 + frame;
                (view.left_margin(), top)
            });
            moved |= widget.move_to(view, place.unwrap_or(PARKED));
        }
        // The tags of notes the page no longer has.
        let mut index = notes.len();
        while let Some(tag) = buffer.tag_table().lookup(&format!("{TAG_PREFIX}{index}")) {
            paragraph_space::clear(&buffer, &tag);
            index += 1;
        }
        drop((notes, widgets));
        view.set_end_spaces(EndSpace::Sketch, end_spaces);
        // The view allocates a moved child only when it lays out again.
        if moved {
            view.queue_resize();
        }
    }

    /// The notes shown.
    pub(super) fn notes(&self) -> Vec<PageNote> {
        self.notes.borrow().clone()
    }

    /// Hides the words in place of the text at `caret` while the input method
    /// shows there what it composes.
    pub(super) fn set_composing(&self, caret: i32, composing: bool) {
        for (note, widget) in self.notes.borrow().iter().zip(self.widgets.borrow().iter()) {
            let is_under = composing && note.is_blank && note.end == caret;
            widget.root.set_opacity(if is_under { 0.0 } else { 1.0 });
        }
    }

    /// Each note on the page as its text, its area and its button, for the smoke.
    pub(super) fn shown(&self) -> Vec<(String, gtk::Box, gtk::Button)> {
        let notes = self.notes.borrow();
        let widgets = self.widgets.borrow();
        let of = |(note, widget): (&PageNote, &NoteWidget)| {
            (
                note.text.clone(),
                widget.root.clone(),
                widget.dismiss.clone(),
            )
        };
        notes.iter().zip(widgets.iter()).map(of).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZES: Sizes = Sizes {
        line: 30.0,
        gap: 8.0,
    };

    #[test]
    fn a_blank_section_has_the_sketch_on_its_line_and_room_for_the_rest() {
        assert_eq!(SIZES.top(115.0, true), 100.0);
        assert_eq!(SIZES.space_below(30.0, true), 0);
        assert_eq!(SIZES.space_below(90.0, true), 60);
    }

    #[test]
    fn a_written_section_has_it_under_the_last_line() {
        assert_eq!(SIZES.top(115.0, false), 138.0);
        assert_eq!(SIZES.space_below(30.0, false), 38);
    }

    #[test]
    fn the_sizes_follow_the_zoom() {
        let (one, two) = (Sizes::at(17.0, 1.0), Sizes::at(17.0, 2.0));
        assert_eq!((two.line, two.gap), (2.0 * one.line, 2.0 * one.gap));
    }
}
