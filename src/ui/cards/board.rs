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

use gettextrs::{gettext, pgettext};
use gtk::prelude::*;
use gtk::{gdk, glib};
use stesura_core::editing_session::Card as BookCard;
use stesura_core::manuscript::{LooseOutline, OutlineChapter};
use stesura_core::screenplay::counts::Eighths;
use uuid::Uuid;

use super::card::Card;
use super::desk::{dragged_content, extend_menu, Desk};
use super::drop::{edit, hit, place, Edge, Hit};
use super::geometry::{card_zoom, neighbour, BoardKind, Rect};
use super::lasso::{self, touched, Lassoed};
use super::layout::CardLayout;
use super::loose::LoosePane;
use super::picture::picture;
use super::surface::CardSurface;
use crate::ui::card_edit::{card_of, line_of, CardEdit};
use crate::ui::structure_edit::{is_script, lines_of, section_of, Command, Edit, Line};
use crate::ui::structure_face::{Callbacks, LineFields, Menus, StructureFace};
use crate::ui::structure_keys::{key_of, StructureKey};
use crate::ui::title_field::TitleField;

/// Space around the cards; the switch of the view is in the one above.
const SIDE_SPACE: i32 = 30;
const TOP_SPACE: i32 = 62;

/// The cards and what they show.
struct Cards {
    kind: BoardKind,
    desk: Rc<Desk>,
    menus: Menus,
    root: CardSurface,
    layout: CardLayout,
    cards: RefCell<Vec<Rc<Card>>>,
    /// Whether the author writes on the cards, so that the one with the focus opens.
    writing: Cell<bool>,
    /// The card that is open.
    open: RefCell<Option<Rc<Card>>>,
    /// The place to drop that is shown.
    marked: Cell<Option<Hit>>,
    /// The cards that were selected when the author began to draw a rectangle.
    before_lasso: RefCell<Vec<BookCard>>,
}

/// What a drop does.
enum Drop {
    /// A line of the book alone.
    Line(Edit),
    /// Several cards, or loose ones.
    Cards(CardEdit),
}

/// The Corkboard as a face of the structure view.
pub(super) struct Board {
    scroller: gtk::ScrolledWindow,
    cards: Rc<Cards>,
    loose: Rc<LoosePane>,
}

impl Board {
    pub(super) fn new(kind: BoardKind, callbacks: Callbacks, menus: Menus) -> Self {
        let root = CardSurface::new();
        root.set_margin_start(SIDE_SPACE);
        root.set_margin_end(SIDE_SPACE);
        root.set_margin_top(TOP_SPACE);
        root.set_margin_bottom(SIDE_SPACE);
        root.set_valign(gtk::Align::Start);
        let layout = root.layout_manager().and_downcast::<CardLayout>();
        let layout = layout.expect("the surface has the layout of the cards");
        layout.set_kind(kind);
        root.add_css_class("page-cards");
        root.update_property(&[gtk::accessible::Property::Label(&gettext("Corkboard"))]);
        for menu in [&menus.chapter, &menus.section] {
            extend_menu(
                menu,
                &[
                    &[
                        (gettext("Move to Loose Cards"), "across"),
                        (gettext("Paste as Cards"), "paste"),
                    ],
                    &[(pgettext("command", "Delete Card"), "delete")],
                ],
            );
        }
        let desk = Desk::new(callbacks);
        let cards = Rc::new(Cards {
            kind,
            desk: desk.clone(),
            menus,
            root,
            layout,
            cards: RefCell::new(Vec::new()),
            writing: Cell::new(false),
            open: RefCell::new(None),
            marked: Cell::new(None),
            before_lasso: RefCell::new(Vec::new()),
        });
        cards.connect_keys();
        cards.connect_drop();
        let scroller = gtk::ScrolledWindow::builder()
            .child(&cards.root)
            .hscrollbar_policy(gtk::PolicyType::Never)
            .build();
        cards.connect_writing(&scroller);
        lasso::connect(&scroller, cards.root.upcast_ref(), &cards);
        desk.add_actions(&scroller);
        let weak = Rc::downgrade(&cards);
        desk.connect_changed(move || {
            if let Some(cards) = weak.upgrade() {
                cards.show_states();
            }
        });
        Self {
            scroller,
            cards,
            loose: LoosePane::new(kind, desk),
        }
    }
}

impl StructureFace for Board {
    fn widget(&self) -> gtk::Widget {
        self.scroller.clone().upcast()
    }

    fn show(&self, outline: &[OutlineChapter], lengths: &[Eighths]) {
        self.cards.show(outline, lengths);
    }

    fn set_zoom(&self, zoom: f64) {
        self.cards.layout.set_zoom(card_zoom(zoom));
    }

    /// The keys of the zoom are enough for the scenes (mockup 79).
    fn offers_zoom(&self) -> bool {
        self.cards.kind == BoardKind::Chapters
    }

    fn focus_line(&self, line: Line, offset: Option<usize>) -> bool {
        let card = {
            let cards = self.cards.cards.borrow();
            cards.iter().find(|card| card.line() == line).cloned()
        };
        let Some(card) = card else {
            return false;
        };
        // A card that has the focus already tells nobody that it is another line now.
        if card
            .widget()
            .state_flags()
            .contains(gtk::StateFlags::FOCUS_WITHIN)
        {
            self.cards.entered(line);
        }
        match (card.title(), offset) {
            (Some(_), None) if card.starts_in_title(self.cards.writing.get()) => {
                card.focus_title();
            }
            _ => card.sketch().focus_at(offset),
        }
        true
    }

    fn beside(&self) -> Option<gtk::Widget> {
        Some(self.loose.widget().clone().upcast())
    }

    fn show_loose(&self, loose: &[LooseOutline]) {
        self.loose.show(loose);
    }

    fn focus_loose(&self, card: Uuid, offset: Option<usize>) -> bool {
        self.loose.focus(card, offset)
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
    matches!(line, Line::Chapter(_)) == matches!(card.line(), Line::Chapter(_))
}

impl Cards {
    /// Shows `outline`. Cards stay while the lines are of the same kinds in the
    /// same order, so that the caret and the input method in one are left alone.
    fn show(self: &Rc<Self>, outline: &[OutlineChapter], lengths: &[Eighths]) {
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
        for chapter in outline {
            if is_script(chapter) {
                for (scene, card) in chapter.sections.iter().zip(cards.by_ref()) {
                    let length = lengths.get(scene.ordinal).copied();
                    card.show_scene(scene, length.unwrap_or_default());
                }
                continue;
            }
            if let Some(card) = cards.next() {
                card.show_chapter(chapter);
            }
            for (section, card) in chapter.sections.iter().zip(cards.by_ref()) {
                card.show_section(chapter.role, section);
            }
        }
        self.desk.set_outline(outline);
    }

    fn build(self: &Rc<Self>, lines: &[Line]) {
        let mut old = self.cards.take();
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
        let card = Rc::new(Card::new(
            line,
            self.kind,
            &self.menus,
            &self.desk.composing,
        ));
        let (this, of) = (Rc::downgrade(self), Rc::downgrade(&card));
        card.sketch().connect_edited(move |text| {
            if let (Some(this), Some(card)) = (this.upgrade(), of.upgrade()) {
                this.write();
                (this.desk.callbacks.on_sketch)(card.line(), text);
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
                    (this.desk.callbacks.on_key)(card.line(), means);
                }
            });
        }
        let (this, of) = (Rc::downgrade(self), Rc::downgrade(&card));
        let focus = gtk::EventControllerFocus::new();
        focus.connect_enter(move |_| {
            if let (Some(this), Some(card)) = (this.upgrade(), of.upgrade()) {
                this.entered(card.line());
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

    /// The focus is in the card of `line`.
    fn entered(&self, line: Line) {
        self.desk.entered(card_of(line));
        (self.desk.callbacks.on_line)(line);
    }

    /// Tells the owner a title that was typed and is not in the book yet.
    fn commit(&self, card: &Card) {
        if let Some(typed) = card.title().and_then(TitleField::take_typed) {
            (self.desk.callbacks.on_title)(card.line(), &typed);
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
        self.desk.unselect();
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
        let is_writing = self.writing.get() && self.desk.dragged().is_empty();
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
        beside.connect_released(move |click, _, _, _| {
            if let Some(this) = weak.upgrade() {
                let adds = gdk::ModifierType::CONTROL_MASK | gdk::ModifierType::SHIFT_MASK;
                if !click.current_event_state().intersects(adds) {
                    this.desk.unselect();
                }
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
            let own = card_of(card.line());
            match click.current_button() {
                gdk::BUTTON_PRIMARY if this.desk.clicked(own, click.current_event_state()) => {
                    this.rest();
                    card.sketch().focus_at(None);
                }
                gdk::BUTTON_PRIMARY if !is_open => {
                    card.focus_at(x, y);
                    this.write();
                }
                gdk::BUTTON_SECONDARY => {
                    if !this.desk.is_selected(own) {
                        this.desk.unselect();
                    }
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
        if self.desk.composing.get() {
            return false;
        }
        let Some((index, card)) = self.focused() else {
            return false;
        };
        if matches!(key, gdk::Key::Tab | gdk::Key::ISO_Left_Tab) {
            return false;
        }
        let title = card.title().map(|title| title.text().clone());
        let field = match title.filter(|title| title.has_focus()) {
            Some(title) => title.upcast::<gtk::Widget>(),
            None => card.sketch().text().clone().upcast(),
        };
        if self.desk.pressed(card_of(card.line()), &field, key, state) {
            return true;
        }
        if let Some(asked) = key_of(key, state) {
            if let Some(means) = self.meaning(&card, asked) {
                let is_new = matches!(
                    means,
                    StructureKey::Run(Command::NewChapter | Command::NewSection)
                );
                // The new card is there to be written on.
                self.writing.set(self.writing.get() || is_new);
                (self.desk.callbacks.on_key)(card.line(), means);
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
        let outline = self.desk.outline();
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
            this.desk.begin_drag(card_of(card.line()));
            let count = this.desk.dragged().len();
            // The picture has no check icon; `show_drag` follows and brings it back.
            card.show_state(false, false);
            let picture = picture(card.widget().upcast_ref(), width, (x, y), count);
            source.set_icon(picture.paintable.as_ref(), picture.hot.0, picture.hot.1);
            // No open card stands over the places to drop.
            this.rest();
            Some(dragged_content(card_of(card.line())))
        });
        let weak = Rc::downgrade(self);
        source.connect_drag_begin(move |_, _| {
            if let Some(this) = weak.upgrade() {
                this.desk.show_drag();
            }
        });
        let weak = Rc::downgrade(self);
        source.connect_drag_end(move |_, _, _| {
            if let Some(this) = weak.upgrade() {
                this.desk.end_drag();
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
            this.mark(found.as_ref().map(|(hit, _)| *hit));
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
            let is_taken = found.is_some();
            match found {
                Some((_, Drop::Line(edit))) => (this.desk.callbacks.on_edit)(edit),
                Some((_, Drop::Cards(edit))) => this.desk.run(edit),
                None => {}
            }
            is_taken
        });
        self.root.add_controller(target);
    }

    /// The place under the pointer and what a drop there does to the dragged cards.
    fn place_at(&self, x: f64, y: f64) -> Option<(Hit, Drop)> {
        let dragged = self.desk.dragged();
        dragged.first()?;
        let (slots, rects) = self.layout.placed();
        let outline = self.desk.outline();
        if let [card] = dragged[..] {
            if let Some(line) = line_of(card) {
                let is_section = matches!(line, Line::Section(_));
                let hit = hit(&slots, &rects, is_section, (x, y))?;
                return Some((hit, Drop::Line(edit(&outline, &slots, line, hit)?)));
            }
        }
        // A chapter among the cards goes between chapters, and so do all.
        let is_chapter = |card: &BookCard| matches!(card, BookCard::Chapter(_));
        let has_chapter = dragged.iter().any(is_chapter) || self.desk.has_loose_chapter(&dragged);
        let hit = hit(&slots, &rects, !has_chapter, (x, y))?;
        let to = place(&outline, &slots, hit)?;
        let edit = self.desk.move_to(dragged, to)?;
        Some((hit, Drop::Cards(edit)))
    }

    /// Shows which cards are selected and which are dragged.
    fn show_states(&self) {
        for card in &*self.cards.borrow() {
            let own = card_of(card.line());
            card.show_state(self.desk.is_selected(own), self.desk.is_dragged(own));
        }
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

impl Lassoed for Cards {
    fn is_on_card(&self, x: f64, y: f64) -> bool {
        let (_, rects) = self.layout.placed();
        let is_open = self.open.borrow().as_ref().is_some_and(|open| {
            let bounds = open.widget().compute_bounds(&self.root);
            let point = gtk::graphene::Point::new(x as f32, y as f32);
            bounds.is_some_and(|bounds| bounds.contains_point(&point))
        });
        is_open || rects.iter().any(|rect| rect.holds(x, y))
    }

    fn begin(&self, adds: bool) {
        let before = if adds {
            self.desk.selected()
        } else {
            Vec::new()
        };
        self.before_lasso.replace(before);
        self.rest();
        self.root.lasso().set_visible(true);
    }

    fn draw(&self, rect: Rect) {
        self.layout.set_lasso(Some(rect));
        let (_, rects) = self.layout.placed();
        let mut selected = self.before_lasso.borrow().clone();
        let cards = self.cards.borrow();
        for index in touched(&rects, rect) {
            let card = card_of(cards[index].line());
            if !selected.contains(&card) {
                selected.push(card);
            }
        }
        drop(cards);
        self.desk.select(selected);
    }

    fn end(&self) {
        self.root.lasso().set_visible(false);
        self.layout.set_lasso(None);
        // The keys act on the cards from here on.
        let first = self.desk.selected().first().copied();
        let cards = self.cards.borrow().clone();
        let mut same = cards
            .iter()
            .filter(|card| Some(card_of(card.line())) == first);
        if let Some(card) = same.next() {
            card.sketch().focus_at(None);
        }
    }
}
