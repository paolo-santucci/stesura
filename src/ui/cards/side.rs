//! The cards beside the page: the chapter the author is writing and its sections
//! (OUT-08, mockup 01), in the MARGIN pane.
//!
//! They are chrome, not paper, and small: a name and the sketch, which is edited
//! in place. A click on the name goes to the text, and so does Ctrl+Enter.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gettextrs::{gettext, pgettext};
use gtk::prelude::*;
use gtk::{gdk, glib, pango};
use stesura_core::manuscript::OutlineSection;
use stesura_core::page_kind::PageRole;

use crate::ui::chapter_label;
use crate::ui::outline_list::quoted;
use crate::ui::sections_face::{Callbacks, ChapterSections, SectionsFace};
use crate::ui::sketch_field::SketchField;
use crate::ui::structure_edit::Line;
use crate::ui::structure_face::LineFields;
use crate::ui::structure_keys::{key_of, StructureKey};

/// Space between two cards.
const CARD_GAP: i32 = 6;
/// Space between the number and the title of a chapter.
const NUMBER_GAP: i32 = 6;

struct SideCard {
    line: Cell<Line>,
    root: gtk::Box,
    head: gtk::Box,
    /// The number of a chapter; hidden on a section.
    number: gtk::Label,
    name: gtk::Label,
    sketch: SketchField,
}

impl SideCard {
    fn new(line: Line, composing: &Rc<Cell<bool>>) -> Self {
        let number = gtk::Label::new(None);
        number.add_css_class("side-number");
        let name = gtk::Label::builder()
            .xalign(0.0)
            .hexpand(true)
            .wrap(true)
            .wrap_mode(pango::WrapMode::WordChar)
            .build();
        name.add_css_class("heading");
        let head = gtk::Box::builder()
            .spacing(NUMBER_GAP)
            .tooltip_text(pgettext("command", "Go to Text"))
            .build();
        head.set_cursor_from_name(Some("pointer"));
        head.append(&number);
        head.append(&name);
        let sketch = SketchField::new(composing);
        sketch.wrap_prompt();
        let root = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .accessible_role(gtk::AccessibleRole::Group)
            .build();
        for class in ["card", "side-card"] {
            root.add_css_class(class);
        }
        root.append(&head);
        root.append(sketch.widget());
        Self {
            line: Cell::new(line),
            root,
            head,
            number,
            name,
            sketch,
        }
    }

    fn show_chapter(&self, shown: &ChapterSections) {
        let chapter = &shown.chapter;
        self.line.set(Line::Chapter(chapter.id));
        let numbered = chapter_label::name(chapter.role);
        // As in NEO, a chapter without a title goes by its number.
        let title = chapter.title.as_deref().filter(|t| !t.trim().is_empty());
        let figure = chapter_label::list_number(chapter.role);
        self.number
            .set_label(&figure.map(|figure| figure.to_string()).unwrap_or_default());
        self.number.set_visible(title.is_some() && figure.is_some());
        let title = title.unwrap_or(&numbered);
        self.name.set_label(title);
        self.name.set_ellipsize(pango::EllipsizeMode::None);
        let prompt = gettext("What happens here…");
        self.sketch.load(&chapter.sketch, &prompt);
        self.speak(&numbered);
    }

    fn show_section(&self, chapter: PageRole, section: &OutlineSection) {
        self.line.set(Line::Section(section.place));
        self.number.set_visible(false);
        let name = if section.opening.is_empty() {
            chapter_label::section_alone(section.ordinal)
        } else {
            quoted(&section.opening)
        };
        self.name.set_label(&name);
        // Words of the text, not a title: as many as one line takes.
        self.name.set_ellipsize(pango::EllipsizeMode::End);
        self.name.set_lines(1);
        let prompt = gettext("What happens in this section?");
        self.sketch.load(&section.sketch, &prompt);
        self.speak(&chapter_label::section_name(chapter, section.ordinal));
    }

    fn speak(&self, name: &str) {
        self.sketch.set_name(&chapter_label::sketch_name(name));
        self.root
            .update_property(&[gtk::accessible::Property::Label(name)]);
    }

    /// Shows whether the caret is in the section of the card.
    fn set_current(&self, current: bool) {
        if current {
            self.root.add_css_class("current");
        } else {
            self.root.remove_css_class("current");
        }
        self.root
            .update_state(&[gtk::accessible::State::Selected(Some(current))]);
    }
}

/// The cards of the pane.
pub(super) struct SideCards {
    root: gtk::Box,
    callbacks: Rc<Callbacks>,
    composing: Rc<Cell<bool>>,
    /// The chapter first, then its sections in order.
    cards: RefCell<Vec<Rc<SideCard>>>,
}

impl SideCards {
    pub(super) fn new(callbacks: Callbacks) -> Self {
        Self {
            root: gtk::Box::new(gtk::Orientation::Vertical, CARD_GAP),
            callbacks: Rc::new(callbacks),
            composing: Rc::new(Cell::new(false)),
            cards: RefCell::new(Vec::new()),
        }
    }

    fn card(&self, line: Line) -> Rc<SideCard> {
        let card = Rc::new(SideCard::new(line, &self.composing));
        let (callbacks, of) = (self.callbacks.clone(), Rc::downgrade(&card));
        card.sketch.connect_edited(move |text| {
            if let Some(card) = of.upgrade() {
                (callbacks.on_sketch)(card.line.get(), text);
            }
        });
        let (callbacks, of) = (self.callbacks.clone(), Rc::downgrade(&card));
        let focus = gtk::EventControllerFocus::new();
        focus.connect_enter(move |_| {
            if let Some(card) = of.upgrade() {
                (callbacks.on_line)(card.line.get());
            }
        });
        card.root.add_controller(focus);
        let (callbacks, of) = (self.callbacks.clone(), Rc::downgrade(&card));
        let click = gtk::GestureClick::new();
        click.connect_released(move |_, _, _, _| {
            if let Some(card) = of.upgrade() {
                (callbacks.on_open)(card.line.get());
            }
        });
        card.head.add_controller(click);
        let (callbacks, of) = (self.callbacks.clone(), Rc::downgrade(&card));
        let composing = self.composing.clone();
        let keys = gtk::EventControllerKey::new();
        // Before the field, which has a meaning of its own for Enter.
        keys.set_propagation_phase(gtk::PropagationPhase::Capture);
        keys.connect_key_pressed(move |_, key, _, state| {
            let is_open = matches!(key, gdk::Key::Return | gdk::Key::KP_Enter)
                && key_of(key, state) == Some(StructureKey::Open);
            match of.upgrade() {
                Some(card) if is_open && !composing.get() => {
                    (callbacks.on_open)(card.line.get());
                    glib::Propagation::Stop
                }
                _ => glib::Propagation::Proceed,
            }
        });
        card.root.add_controller(keys);
        card
    }

    /// Makes one card for each of `lines`. A card stays while the chapter grows or
    /// shrinks, so that the caret and the input method in it are left alone.
    fn build(&self, lines: &[Line]) {
        let mut cards = self.cards.borrow_mut();
        let kept = lines.len().min(cards.len());
        for gone in cards.drain(kept..) {
            self.root.remove(&gone.root);
        }
        for line in &lines[cards.len()..] {
            let card = self.card(*line);
            self.root.append(&card.root);
            cards.push(card);
        }
    }
}

impl SectionsFace for SideCards {
    fn widget(&self) -> gtk::Widget {
        self.root.clone().upcast()
    }

    fn show(&self, sections: &ChapterSections) {
        let chapter = &sections.chapter;
        let own = chapter.sections.iter().map(|s| Line::Section(s.place));
        let lines: Vec<Line> = std::iter::once(Line::Chapter(chapter.id))
            .chain(own)
            .collect();
        self.build(&lines);
        let cards = self.cards.borrow().clone();
        cards[0].show_chapter(sections);
        for (section, card) in chapter.sections.iter().zip(&cards[1..]) {
            card.show_section(sections.chapter.role, section);
            card.set_current(sections.current == Some(section.place.index));
        }
    }

    fn focus_line(&self, line: Line, offset: Option<usize>) -> bool {
        let card = {
            let cards = self.cards.borrow();
            cards.iter().find(|card| card.line.get() == line).cloned()
        };
        let Some(card) = card.filter(|card| card.root.is_mapped()) else {
            return false;
        };
        card.sketch.focus_at(offset);
        true
    }

    fn fields(&self) -> Vec<LineFields> {
        let field = |card: &Rc<SideCard>| (card.line.get(), None, card.sketch.text().clone());
        self.cards.borrow().iter().map(field).collect()
    }
}
