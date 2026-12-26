//! The board: the cards of the book, their keys and their drag and drop.
//!
//! The keys are those of the Outline, except two that OUT-03 gives the cards: Tab
//! goes to the next one, and Enter on a section opens the next section, until one
//! is left blank.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gettextrs::gettext;
use gtk::prelude::*;
use gtk::{gdk, glib};
use stesura_core::manuscript::OutlineChapter;

use super::card::Card;
use super::drop::{edit, hit, Hit};
use super::geometry::{card_zoom, neighbour};
use super::layout::CardLayout;
use crate::ui::structure_edit::{section_of, Command, Edit, Line};
use crate::ui::structure_face::{Callbacks, LineFields, Menus, StructureFace};
use crate::ui::structure_keys::{key_of, StructureKey};

/// Space around the cards; the switch of the view is in the one above.
const SIDE_SPACE: i32 = 30;
const TOP_SPACE: i32 = 62;

/// The cards and what they show.
struct Cards {
    callbacks: Callbacks,
    menus: Menus,
    root: gtk::Box,
    layout: CardLayout,
    cards: RefCell<Vec<Rc<Card>>>,
    outline: RefCell<Vec<OutlineChapter>>,
    composing: Rc<Cell<bool>>,
    /// The card that is dragged.
    dragged: Cell<Option<Line>>,
    /// The place to drop that is shown.
    marked: Cell<Option<Hit>>,
}

/// The Corkboard as a face of the structure view.
pub(super) struct Board {
    scroller: gtk::ScrolledWindow,
    cards: Rc<Cards>,
}

impl Board {
    pub(super) fn new(callbacks: Callbacks, menus: Menus) -> Self {
        let layout = CardLayout::new();
        let root = gtk::Box::builder()
            .margin_start(SIDE_SPACE)
            .margin_end(SIDE_SPACE)
            .margin_top(TOP_SPACE)
            .margin_bottom(SIDE_SPACE)
            .valign(gtk::Align::Start)
            .build();
        root.set_layout_manager(Some(layout.clone()));
        root.add_css_class("page-cards");
        root.update_property(&[gtk::accessible::Property::Label(&gettext("Corkboard"))]);
        let cards = Rc::new(Cards {
            callbacks,
            menus,
            root,
            layout,
            cards: RefCell::new(Vec::new()),
            outline: RefCell::new(Vec::new()),
            composing: Rc::new(Cell::new(false)),
            dragged: Cell::new(None),
            marked: Cell::new(None),
        });
        cards.connect_keys();
        cards.connect_drop();
        let scroller = gtk::ScrolledWindow::builder()
            .child(&cards.root)
            .hscrollbar_policy(gtk::PolicyType::Never)
            .build();
        Self { scroller, cards }
    }
}

impl StructureFace for Board {
    fn widget(&self) -> gtk::Widget {
        self.scroller.clone().upcast()
    }

    fn show(&self, outline: &[OutlineChapter]) {
        self.cards.show(outline);
    }

    fn set_zoom(&self, zoom: f64) {
        self.cards.layout.set_zoom(card_zoom(zoom));
    }

    fn offers_zoom(&self) -> bool {
        true
    }

    fn focus_line(&self, line: Line, offset: Option<usize>) -> bool {
        let card = {
            let cards = self.cards.cards.borrow();
            cards.iter().find(|card| card.line() == line).cloned()
        };
        let Some(card) = card else {
            return false;
        };
        match (card.title(), offset) {
            (Some(title), None) => title.focus(),
            _ => card.sketch().focus_at(offset),
        }
        true
    }

    fn commit_title(&self) {
        if let Some((_, card)) = self.cards.focused() {
            self.cards.commit(&card);
        }
    }

    fn fields(&self) -> Vec<LineFields> {
        let field = |card: &Rc<Card>| {
            let title = card.title().map(|title| title.text().clone());
            (card.line(), title, card.sketch().text().clone())
        };
        self.cards.cards.borrow().iter().map(field).collect()
    }
}

/// Whether `card` can show a line of the kind of `line`.
fn fits(card: &Card, line: Line) -> bool {
    matches!(line, Line::Chapter(_)) == card.title().is_some()
}

impl Cards {
    /// Shows `outline`. Cards stay while the lines are of the same kinds in the
    /// same order, so that the caret and the input method in one are left alone.
    fn show(self: &Rc<Self>, outline: &[OutlineChapter]) {
        let lines: Vec<Line> = outline.iter().flat_map(lines_of).collect();
        let same = {
            let cards = self.cards.borrow();
            let fit = |(card, line): (&Rc<Card>, &Line)| fits(card, *line);
            cards.len() == lines.len() && cards.iter().zip(&lines).all(fit)
        };
        if !same {
            self.build(&lines);
        }
        let sections = outline.iter().map(|c| c.sections.len()).collect();
        self.layout.set_sections(sections);
        let cards = self.cards.borrow().clone();
        let mut cards = cards.into_iter();
        // One card per line, in the order of `lines_of`.
        for (index, chapter) in outline.iter().enumerate() {
            if let Some(card) = cards.next() {
                card.show_chapter(index + 1, chapter);
            }
            for (section, card) in chapter.sections.iter().zip(cards.by_ref()) {
                card.show_section(index + 1, section);
            }
        }
        self.outline.replace(outline.to_vec());
    }

    fn build(self: &Rc<Self>, lines: &[Line]) {
        let mut old = self.cards.take();
        for card in &old {
            self.root.remove(card.widget());
        }
        let mut cards = Vec::with_capacity(lines.len());
        // Cards of a kind are used again: one changed line makes no other anew.
        for line in lines {
            let kept = old.iter().position(|card| fits(card, *line));
            let card = match kept {
                Some(index) => old.swap_remove(index),
                None => self.card(*line),
            };
            self.root.append(card.widget());
            cards.push(card);
        }
        self.cards.replace(cards);
    }

    fn card(self: &Rc<Self>, line: Line) -> Rc<Card> {
        let card = Rc::new(Card::new(line, &self.menus, &self.composing));
        let (this, of) = (Rc::downgrade(self), Rc::downgrade(&card));
        card.sketch().connect_edited(move |text| {
            if let (Some(this), Some(card)) = (this.upgrade(), of.upgrade()) {
                (this.callbacks.on_sketch)(card.line(), text);
            }
        });
        let (this, of) = (Rc::downgrade(self), Rc::downgrade(&card));
        card.open_button().connect_clicked(move |_| {
            if let (Some(this), Some(card)) = (this.upgrade(), of.upgrade()) {
                (this.callbacks.on_key)(card.line(), StructureKey::Open);
            }
        });
        let (this, of) = (Rc::downgrade(self), Rc::downgrade(&card));
        let focus = gtk::EventControllerFocus::new();
        focus.connect_enter(move |_| {
            if let (Some(this), Some(card)) = (this.upgrade(), of.upgrade()) {
                (this.callbacks.on_line)(card.line());
            }
        });
        card.widget().add_controller(focus);
        if let Some(title) = card.title() {
            let (this, of) = (Rc::downgrade(self), Rc::downgrade(&card));
            title.text().connect_has_focus_notify(move |text| {
                if let (false, Some(this), Some(card)) =
                    (text.has_focus(), this.upgrade(), of.upgrade())
                {
                    this.commit(&card);
                }
            });
        }
        self.connect_drag(&card);
        card
    }

    /// Tells the owner a title that was typed and is not in the book yet.
    fn commit(&self, card: &Card) {
        let (Line::Chapter(chapter), Some(title)) = (card.line(), card.title()) else {
            return;
        };
        if let Some(typed) = title.take_typed() {
            (self.callbacks.on_title)(chapter, &typed);
        }
    }

    fn focused(&self) -> Option<(usize, Rc<Card>)> {
        let child = self.root.focus_child()?;
        let cards = self.cards.borrow();
        let mut holding = cards.iter().enumerate();
        let (index, card) = holding.find(|(_, card)| *card.widget() == child)?;
        Some((index, card.clone()))
    }

    fn connect_keys(self: &Rc<Self>) {
        let keys = gtk::EventControllerKey::new();
        // Before the fields, which have a meaning of their own for Enter.
        keys.set_propagation_phase(gtk::PropagationPhase::Capture);
        let weak = Rc::downgrade(self);
        keys.connect_key_pressed(move |_, key, _, state| {
            let stop = weak.upgrade().is_some_and(|this| this.pressed(key, state));
            if stop {
                glib::Propagation::Stop
            } else {
                glib::Propagation::Proceed
            }
        });
        self.root.add_controller(keys);
    }

    /// Runs what the key means here. `false` leaves it to the field.
    fn pressed(&self, key: gdk::Key, state: gdk::ModifierType) -> bool {
        // While the input method composes, every key belongs to it.
        if self.composing.get() {
            return false;
        }
        let Some((index, card)) = self.focused() else {
            return false;
        };
        if matches!(key, gdk::Key::Tab | gdk::Key::ISO_Left_Tab) {
            return false;
        }
        if let Some(asked) = key_of(key, state) {
            if let Some(means) = self.meaning(&card, asked) {
                (self.callbacks.on_key)(card.line(), means);
            }
            return true;
        }
        let held = state & gtk::accelerator_get_default_mod_mask();
        held.is_empty() && self.step(index, &card, key)
    }

    /// What a key of the view means on a card: Enter on a section opens the next
    /// one, and nothing on a blank section, which ends the run (OUT-03).
    fn meaning(&self, card: &Card, asked: StructureKey) -> Option<StructureKey> {
        let Line::Section(place) = card.line() else {
            return Some(asked);
        };
        if asked != StructureKey::Run(Command::NewChapter) {
            return Some(asked);
        }
        let outline = self.outline.borrow();
        let section = section_of(&outline, place)?;
        (!card.is_blank(section)).then_some(StructureKey::Run(Command::NewSection))
    }

    /// Goes from the edge of a field to the next field, or to the next card on
    /// that side. `false` inside a field, where the arrow keys move the caret, and
    /// at the ends of the board.
    fn step(&self, index: usize, card: &Card, key: gdk::Key) -> bool {
        let sketch = card.sketch();
        let in_title = card.title().is_some_and(|title| title.text().has_focus());
        let caret = match card.title() {
            Some(title) if in_title => (
                title.text().position() == 0,
                title.text().position() == i32::from(title.text().text_length()),
            ),
            _ => sketch.caret_ends(),
        };
        let leaves = |up| in_title || sketch.at_edge(up);
        let next = match key {
            gdk::Key::Up | gdk::Key::KP_Up if leaves(true) => {
                if let (Some(title), false) = (card.title(), in_title) {
                    title.focus();
                    return true;
                }
                self.neighbour(index, true)
            }
            gdk::Key::Down | gdk::Key::KP_Down if leaves(false) => {
                if in_title {
                    sketch.focus_at(Some(0));
                    return true;
                }
                self.neighbour(index, false)
            }
            gdk::Key::Left | gdk::Key::KP_Left if caret.0 => index.checked_sub(1),
            gdk::Key::Right | gdk::Key::KP_Right if caret.1 => Some(index + 1),
            _ => None,
        };
        let next = next.and_then(|next| self.cards.borrow().get(next).cloned());
        let Some(next) = next else {
            return false;
        };
        let to_start = matches!(
            key,
            gdk::Key::Down | gdk::Key::KP_Down | gdk::Key::Right | gdk::Key::KP_Right
        );
        next.sketch().focus_at(to_start.then_some(0));
        true
    }

    fn neighbour(&self, index: usize, up: bool) -> Option<usize> {
        let (slots, _) = self.layout.placed();
        neighbour(&slots, index, up)
    }

    fn connect_drag(self: &Rc<Self>, card: &Rc<Card>) {
        let source = gtk::DragSource::builder()
            .actions(gdk::DragAction::MOVE)
            .build();
        let (this, of) = (Rc::downgrade(self), Rc::downgrade(card));
        source.connect_prepare(move |source, x, y| {
            let (this, card) = (this.upgrade()?, of.upgrade()?);
            this.dragged.set(Some(card.line()));
            source.set_icon(Some(&card.picture()), x as i32, y as i32);
            // A type of its own, so that no text field takes the card for a text.
            let value = glib::BoxedAnyObject::new(card.line());
            Some(gdk::ContentProvider::for_value(&value.to_value()))
        });
        let of = Rc::downgrade(card);
        source.connect_drag_begin(move |_, _| {
            if let Some(card) = of.upgrade() {
                card.set_dragged(true);
            }
        });
        let (this, of) = (Rc::downgrade(self), Rc::downgrade(card));
        source.connect_drag_end(move |_, _, _| {
            if let (Some(this), Some(card)) = (this.upgrade(), of.upgrade()) {
                card.set_dragged(false);
                this.dragged.set(None);
                this.mark(None);
            }
        });
        card.widget().add_controller(source);
    }

    fn connect_drop(self: &Rc<Self>) {
        let target =
            gtk::DropTarget::new(glib::BoxedAnyObject::static_type(), gdk::DragAction::MOVE);
        let weak = Rc::downgrade(self);
        target.connect_motion(move |_, x, y| {
            let Some(this) = weak.upgrade() else {
                return gdk::DragAction::empty();
            };
            let found = this.place_at(x, y);
            this.mark(found.map(|(hit, _)| hit));
            match found {
                Some(_) => gdk::DragAction::MOVE,
                None => gdk::DragAction::empty(),
            }
        });
        let weak = Rc::downgrade(self);
        target.connect_leave(move |_| {
            if let Some(this) = weak.upgrade() {
                this.mark(None);
            }
        });
        let weak = Rc::downgrade(self);
        target.connect_drop(move |_, _, x, y| {
            let Some(this) = weak.upgrade() else {
                return false;
            };
            let found = this.place_at(x, y);
            this.mark(None);
            if let Some((_, edit)) = found {
                (this.callbacks.on_edit)(edit);
            }
            found.is_some()
        });
        self.root.add_controller(target);
    }

    /// The place under the pointer and what a drop there does to the dragged card.
    fn place_at(&self, x: f64, y: f64) -> Option<(Hit, Edit)> {
        let dragged = self.dragged.get()?;
        let (slots, rects) = self.layout.placed();
        let is_section = matches!(dragged, Line::Section(_));
        let hit = hit(&slots, &rects, is_section, (x, y))?;
        let edit = edit(&self.outline.borrow(), &slots, dragged, hit)?;
        Some((hit, edit))
    }

    fn mark(&self, hit: Option<Hit>) {
        let old = self.marked.replace(hit);
        if old == hit {
            return;
        }
        for (place, shown) in [(old, false), (hit, true)] {
            let Some(Hit { card, edge }) = place else {
                continue;
            };
            if let Some(card) = self.cards.borrow().get(card) {
                card.mark_drop(edge, shown);
            }
        }
    }
}

/// The lines of a chapter: its own, then one for each section.
fn lines_of(chapter: &OutlineChapter) -> Vec<Line> {
    let sections = chapter.sections.iter();
    let sections = sections.map(|section| Line::Section(section.place));
    std::iter::once(Line::Chapter(chapter.id))
        .chain(sections)
        .collect()
}
