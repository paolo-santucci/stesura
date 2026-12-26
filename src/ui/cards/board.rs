//! The board: the cards of the book, their keys and their drag and drop.
//!
//! The keys are those of the Outline, except two that OUT-03 gives the cards: Tab
//! goes to the next one, and Enter on a section opens the next section, until one
//! is left blank.
//!
//! The card that is written on is open: larger, over its neighbours. A click opens
//! a card, and so does the first letter typed on the one with the focus; from there
//! on each card that takes the focus opens. A click beside the cards ends that.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gettextrs::gettext;
use gtk::prelude::*;
use gtk::{gdk, glib};
use stesura_core::manuscript::OutlineChapter;

use super::card::Card;
use super::drop::{edit, hit, Edge, Hit};
use super::geometry::{card_zoom, neighbour};
use super::layout::CardLayout;
use super::surface::CardSurface;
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
    root: CardSurface,
    layout: CardLayout,
    cards: RefCell<Vec<Rc<Card>>>,
    outline: RefCell<Vec<OutlineChapter>>,
    composing: Rc<Cell<bool>>,
    /// Whether the author writes on the cards, so that the one with the focus opens.
    writing: Cell<bool>,
    /// The card that is open.
    open: RefCell<Option<Rc<Card>>>,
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
        let root = CardSurface::new();
        root.set_margin_start(SIDE_SPACE);
        root.set_margin_end(SIDE_SPACE);
        root.set_margin_top(TOP_SPACE);
        root.set_margin_bottom(SIDE_SPACE);
        root.set_valign(gtk::Align::Start);
        let layout = root.layout_manager().and_downcast::<CardLayout>();
        let layout = layout.expect("the surface has the layout of the cards");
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
            writing: Cell::new(false),
            open: RefCell::new(None),
            dragged: Cell::new(None),
            marked: Cell::new(None),
        });
        cards.connect_keys();
        cards.connect_drop();
        let scroller = gtk::ScrolledWindow::builder()
            .child(&cards.root)
            .hscrollbar_policy(gtk::PolicyType::Never)
            .build();
        cards.connect_writing(&scroller);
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
            // A card at rest has no place for a title that is not there.
            (Some(_), None) if card.has_title() || self.cards.writing.get() => card.focus_title(),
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
        self.layout.set_sections(&self.root, sections);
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
        self.root.set_cards(Vec::new());
        let mut cards = Vec::with_capacity(lines.len());
        // Cards of a kind are used again: one changed line makes no other anew.
        for line in lines {
            let kept = old.iter().position(|card| fits(card, *line));
            let card = match kept {
                Some(index) => old.swap_remove(index),
                None => self.card(*line),
            };
            cards.push(card);
        }
        let widgets = cards.iter().map(|card| card.widget().clone().upcast());
        self.root.set_cards(widgets.collect());
        self.cards.replace(cards);
    }

    fn card(self: &Rc<Self>, line: Line) -> Rc<Card> {
        let card = Rc::new(Card::new(line, &self.menus, &self.composing));
        let (this, of) = (Rc::downgrade(self), Rc::downgrade(&card));
        card.sketch().connect_edited(move |text| {
            if let (Some(this), Some(card)) = (this.upgrade(), of.upgrade()) {
                this.write();
                (this.callbacks.on_sketch)(card.line(), text);
            }
        });
        let new_section = StructureKey::Run(Command::NewSection);
        for (button, means) in [
            (card.text_button(), StructureKey::Open),
            (card.section_button(), new_section),
        ] {
            let (this, of) = (Rc::downgrade(self), Rc::downgrade(&card));
            button.connect_clicked(move |_| {
                if let (Some(this), Some(card)) = (this.upgrade(), of.upgrade()) {
                    (this.callbacks.on_key)(card.line(), means);
                }
            });
        }
        let (this, of) = (Rc::downgrade(self), Rc::downgrade(&card));
        let focus = gtk::EventControllerFocus::new();
        focus.connect_enter(move |_| {
            if let (Some(this), Some(card)) = (this.upgrade(), of.upgrade()) {
                (this.callbacks.on_line)(card.line());
                this.open_focused();
            }
        });
        let this = Rc::downgrade(self);
        focus.connect_leave(move |_| {
            // The board knows where the focus goes only once it is there.
            let this = this.clone();
            glib::idle_add_local_once(move || {
                if let Some(this) = this.upgrade() {
                    this.open_focused();
                }
            });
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
            let this = Rc::downgrade(self);
            title.text().connect_changed(move |text| {
                if let (true, Some(this)) = (text.has_focus(), this.upgrade()) {
                    this.write();
                }
            });
        }
        self.connect_click(&card);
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

    /// The author writes on the card with the focus.
    fn write(&self) {
        self.writing.set(true);
        self.open_focused();
    }

    /// Puts every card at rest. The focus stays where it is.
    fn rest(&self) {
        self.writing.set(false);
        self.open_focused();
    }

    /// Opens the card with the focus while the author writes on the cards, and puts
    /// the one that was open at rest.
    fn open_focused(&self) {
        let is_writing = self.writing.get() && self.dragged.get().is_none();
        let focused = self.focused().filter(|_| is_writing);
        let new = focused.map(|(_, card)| card);
        let old = self.open.replace(new.clone());
        if old.as_ref().map(Rc::as_ptr) == new.as_ref().map(Rc::as_ptr) {
            return;
        }
        if let Some(card) = old {
            let title_goes = card.title().is_some_and(|title| title.text().has_focus());
            if title_goes && !card.has_title() {
                card.sketch().focus_at(None);
            }
            card.set_open(false);
            self.root.raise(card.widget().upcast_ref(), false);
        }
        let widget = new.as_ref().map(|card| card.widget().clone().upcast());
        self.layout.set_open(widget);
        if let Some(card) = new {
            self.root.raise(card.widget().upcast_ref(), true);
            card.set_open(true);
        }
    }

    /// Puts the cards at rest when the view goes, and on a click beside them.
    fn connect_writing(self: &Rc<Self>, scroller: &gtk::ScrolledWindow) {
        let weak = Rc::downgrade(self);
        self.root.connect_unmap(move |_| {
            if let Some(this) = weak.upgrade() {
                this.rest();
            }
        });
        // A click on a card is taken there and does not come this far.
        let beside = gtk::GestureClick::new();
        let weak = Rc::downgrade(self);
        beside.connect_pressed(move |_, _, _, _| {
            if let Some(this) = weak.upgrade() {
                this.rest();
            }
        });
        scroller.add_controller(beside);
    }

    /// A click on a card at rest opens it; the secondary button gives its menu.
    fn connect_click(self: &Rc<Self>, card: &Rc<Card>) {
        let click = gtk::GestureClick::builder().button(0).build();
        let (this, of) = (Rc::downgrade(self), Rc::downgrade(card));
        click.connect_released(move |click, _, x, y| {
            let (Some(this), Some(card)) = (this.upgrade(), of.upgrade()) else {
                return;
            };
            click.set_state(gtk::EventSequenceState::Claimed);
            let is_open = this
                .open
                .borrow()
                .as_ref()
                .is_some_and(|o| Rc::ptr_eq(o, &card));
            match click.current_button() {
                gdk::BUTTON_PRIMARY if !is_open => {
                    card.focus_at(x, y);
                    this.write();
                }
                gdk::BUTTON_SECONDARY => {
                    card.sketch().focus_at(None);
                    // GTK has the menu of a text view as an action of it.
                    let shown = card.sketch().text().activate_action("menu.popup", None);
                    shown.expect("a text view has a menu");
                }
                _ => {}
            }
        });
        card.widget().add_controller(click);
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
                let is_new = matches!(
                    means,
                    StructureKey::Run(Command::NewChapter | Command::NewSection)
                );
                // The new card is there to be written on.
                self.writing.set(self.writing.get() || is_new);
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
                if let (Some(_), false) = (card.title(), in_title) {
                    card.focus_title();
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
            let index = this
                .cards
                .borrow()
                .iter()
                .position(|c| Rc::ptr_eq(c, &card))?;
            let width = this.layout.placed().1.get(index)?.width;
            let picture = card.picture(width, x, y);
            source.set_icon(picture.paintable.as_ref(), picture.hot.0, picture.hot.1);
            this.dragged.set(Some(card.line()));
            // No open card stands over the places to drop.
            this.rest();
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
        let into = |hit: Option<Hit>| hit.filter(|hit| hit.edge == Edge::Into);
        for (place, shown) in [(into(old), false), (into(hit), true)] {
            let cards = self.cards.borrow();
            if let Some(card) = place.and_then(|place| cards.get(place.card)) {
                card.mark_into(shown);
            }
        }
        let beside = hit.filter(|hit| hit.edge != Edge::Into);
        self.root.line().set_visible(beside.is_some());
        self.layout.set_marked(beside);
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
