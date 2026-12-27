//! What the board and the loose cards share: the selection, the cards that are
//! dragged and the commands on both (OUT-06, OUT-07, OUT-09).
//!
//! The two views show the state and tell the desk what the author did. A command
//! acts on the selection when the card it was given on is part of it, else on that
//! card alone, and ends the selection: the places it named are then others.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gtk::prelude::*;
use gtk::{gdk, gio, glib};
use stesura_core::editing_session::{Card, CardPlace};
use stesura_core::manuscript::{LooseKind, LooseOutline, OutlineChapter, SectionId};
use uuid::Uuid;

use super::keys::{card_key, CardKey};
use super::selection::{can_be_loose, into_manuscript, order, shifted, Selection};
use crate::ui::card_edit::{after, line_of, CardEdit};
use crate::ui::outline_paste;
use crate::ui::structure_face::Callbacks;

/// The group of the actions of the menus.
const GROUP: &str = "cards";
/// The actions of the menus, each with the key it stands for. `paste` is not among
/// them: from the menu any text makes cards.
const ACTIONS: [(&str, CardKey); 3] = [
    ("across", CardKey::Across),
    ("move-up", CardKey::Up),
    ("move-down", CardKey::Down),
];

pub(super) struct Desk {
    pub(super) callbacks: Callbacks,
    /// True while an input method composes in one of the fields.
    pub(super) composing: Rc<Cell<bool>>,
    outline: RefCell<Vec<OutlineChapter>>,
    loose: RefCell<Vec<LooseOutline>>,
    selection: RefCell<Selection>,
    dragged: RefCell<Vec<Card>>,
    /// The card that had the focus last.
    current: Cell<Option<Card>>,
    /// The card of the book that had the focus last.
    line: Cell<Option<Card>>,
    /// Called when the selection or the dragged cards are others.
    listeners: RefCell<Vec<Box<dyn Fn()>>>,
}

/// What an action of the menus does with the card it was opened on.
type OnCard = Box<dyn Fn(&Rc<Desk>, Card)>;

/// What names the sections of a chapter and what they hold.
type Shape = Vec<(Uuid, Vec<(Option<SectionId>, usize, String)>)>;

/// What a selection rests on: the chapters and sections in order. A sketch or a
/// title that is typed changes none of it.
fn shape(outline: &[OutlineChapter]) -> Shape {
    let of = |chapter: &OutlineChapter| {
        let sections = chapter.sections.iter();
        let sections = sections.map(|own| (own.id, own.words, own.opening.clone()));
        (chapter.id, sections.collect())
    };
    outline.iter().map(of).collect()
}

impl Desk {
    pub(super) fn new(callbacks: Callbacks) -> Rc<Self> {
        Rc::new(Self {
            callbacks,
            composing: Rc::new(Cell::new(false)),
            outline: RefCell::new(Vec::new()),
            loose: RefCell::new(Vec::new()),
            selection: RefCell::new(Selection::default()),
            dragged: RefCell::new(Vec::new()),
            current: Cell::new(None),
            line: Cell::new(None),
            listeners: RefCell::new(Vec::new()),
        })
    }

    /// Calls `listener` when a card is selected or dragged, or no longer.
    pub(super) fn connect_changed(&self, listener: impl Fn() + 'static) {
        self.listeners.borrow_mut().push(Box::new(listener));
    }

    fn changed(&self) {
        for listener in &*self.listeners.borrow() {
            listener();
        }
    }

    /// Takes the outline that the board shows.
    pub(super) fn set_outline(&self, outline: &[OutlineChapter]) {
        let old = self.outline.replace(outline.to_vec());
        if shape(&old) != shape(outline) {
            self.unselect();
        }
    }

    /// Takes the loose cards that the pane shows.
    pub(super) fn set_loose(&self, loose: &[LooseOutline]) {
        let old = self.loose.replace(loose.to_vec());
        let ids = |cards: &[LooseOutline]| cards.iter().map(|card| card.id).collect::<Vec<_>>();
        if ids(&old) != ids(loose) {
            self.unselect();
        }
    }

    pub(super) fn outline(&self) -> std::cell::Ref<'_, Vec<OutlineChapter>> {
        self.outline.borrow()
    }

    fn order(&self) -> Vec<Card> {
        order(&self.outline.borrow(), &self.loose.borrow())
    }

    /// The focus entered `card`.
    pub(super) fn entered(&self, card: Card) {
        self.current.set(Some(card));
        if line_of(card).is_some() {
            self.line.set(Some(card));
        }
    }

    pub(super) fn is_selected(&self, card: Card) -> bool {
        self.selection.borrow().contains(card)
    }

    pub(super) fn is_dragged(&self, card: Card) -> bool {
        self.dragged.borrow().contains(&card)
    }

    pub(super) fn unselect(&self) {
        if self.selection.borrow().is_empty() {
            return;
        }
        self.selection.borrow_mut().clear();
        self.changed();
    }

    pub(super) fn select(&self, cards: Vec<Card>) {
        self.selection.borrow_mut().set(cards);
        self.changed();
    }

    /// The selected cards in the order of the screen.
    pub(super) fn selected(&self) -> Vec<Card> {
        self.selection.borrow().in_order(&self.order())
    }

    /// What a click on `card` does with the selection while `held` is held. `false`
    /// for a plain click, which ends it and is for the card.
    pub(super) fn clicked(&self, card: Card, held: gdk::ModifierType) -> bool {
        let from = self.current.get();
        if held.contains(gdk::ModifierType::SHIFT_MASK) {
            let order = self.order();
            self.selection.borrow_mut().run_to(&order, from, card);
        } else if held.contains(gdk::ModifierType::CONTROL_MASK) {
            self.selection.borrow_mut().toggle(card);
        } else {
            self.unselect();
            return false;
        }
        self.changed();
        true
    }

    /// The cards a command on `card` is for.
    fn picked(&self, card: Card) -> Vec<Card> {
        if self.is_selected(card) {
            self.selected()
        } else {
            vec![card]
        }
    }

    /// The author takes `card` to drag it, and the others with it when it is
    /// selected.
    pub(super) fn begin_drag(&self, card: Card) {
        let cards = self.picked(card);
        self.dragged.replace(cards);
        if !self.is_selected(card) {
            self.selection.borrow_mut().clear();
        }
    }

    /// The dragged cards have left their places.
    pub(super) fn show_drag(&self) {
        self.changed();
    }

    pub(super) fn end_drag(&self) {
        self.dragged.borrow_mut().clear();
        self.changed();
    }

    pub(super) fn dragged(&self) -> Vec<Card> {
        self.dragged.borrow().clone()
    }

    pub(super) fn has_loose_chapter(&self, cards: &[Card]) -> bool {
        let loose = self.loose.borrow();
        let mut chapters = loose
            .iter()
            .filter(|card| matches!(card.kind, LooseKind::Chapter { .. }));
        chapters.any(|card| cards.contains(&Card::Loose(card.id)))
    }

    /// Moves `cards` to `to` when they can go there. A drop asks first and shows no
    /// place where this is `None`.
    pub(super) fn move_to(&self, cards: Vec<Card>, to: CardPlace) -> Option<CardEdit> {
        let can_go = match to {
            CardPlace::Loose(_) => can_be_loose(&self.outline.borrow(), &cards),
            CardPlace::Section(place) => {
                let outline = self.outline.borrow();
                let own = Card::Chapter(place.chapter);
                let mut pages = outline.iter().filter(|own| own.id == place.chapter);
                let is_story = pages.any(|page| page.role.kind.tells_story());
                is_story
                    && !cards.contains(&own)
                    && !self.has_loose_chapter(&cards)
                    && can_be_loose(&outline, &cards)
            }
            CardPlace::Chapter(_) => true,
        };
        can_go.then_some(CardEdit::Move { cards, to })
    }

    /// Asks for `edit`, which ends the selection.
    pub(super) fn run(&self, edit: CardEdit) {
        self.unselect();
        (self.callbacks.on_cards)(edit);
    }

    /// Runs what the key means on `card`, whose field with the focus is `field`.
    /// `false` leaves the key to others.
    pub(super) fn pressed(
        self: &Rc<Self>,
        card: Card,
        field: &gtk::Widget,
        key: gdk::Key,
        state: gdk::ModifierType,
    ) -> bool {
        let Some(asked) = card_key(key, state) else {
            return false;
        };
        let has_selection = !self.selection.borrow().is_empty();
        match asked {
            CardKey::Toggle => self.selection.borrow_mut().toggle(card),
            CardKey::Run => {
                let order = self.order();
                self.selection.borrow_mut().run_to(&order, None, card);
            }
            CardKey::Unselect if has_selection => self.unselect(),
            CardKey::Delete if has_selection => self.run(CardEdit::Delete(self.selected())),
            // In a field without a selection of cards these are its own.
            CardKey::Unselect | CardKey::Delete => return false,
            CardKey::Paste => self.paste(card, field, false),
            // The view moves a line of the book alone.
            CardKey::Up | CardKey::Down
                if line_of(card).is_some() && self.picked(card).len() == 1 =>
            {
                return false;
            }
            CardKey::Across | CardKey::Up | CardKey::Down => self.command(card, asked),
        }
        if matches!(asked, CardKey::Toggle | CardKey::Run) {
            self.changed();
        }
        true
    }

    /// Moves the cards that a command on `card` is for.
    fn command(&self, card: Card, asked: CardKey) {
        let cards = self.picked(card);
        let to = {
            let (outline, loose) = (self.outline.borrow(), self.loose.borrow());
            match asked {
                CardKey::Up => shifted(&outline, &loose, &cards, true),
                CardKey::Down => shifted(&outline, &loose, &cards, false),
                _ if cards.iter().any(|card| line_of(*card).is_some()) => {
                    Some(CardPlace::Loose(loose.len()))
                }
                _ => {
                    let order = order(&outline, &loose);
                    let line = self.line.get().filter(|line| order.contains(line));
                    let has_chapter = self.has_loose_chapter(&cards);
                    Some(into_manuscript(&outline, line, has_chapter))
                }
            }
        };
        if let Some(edit) = to.and_then(|to| self.move_to(cards, to)) {
            self.run(edit);
        }
    }

    /// Pastes on `card`: a list as cards after it, and with `lines` any text, a card
    /// for each line.
    fn paste(self: &Rc<Self>, card: Card, field: &gtk::Widget, lines: bool) {
        let weak = Rc::downgrade(self);
        outline_paste::paste(field, lines, move |entries| {
            let Some(this) = weak.upgrade() else {
                return;
            };
            let to = match line_of(card) {
                Some(line) => {
                    let outline = this.outline.borrow();
                    after(outline.iter().map(|chapter| chapter.id), line)
                }
                None => {
                    let loose = this.loose.borrow();
                    let mut ids = loose.iter().map(|own| Card::Loose(own.id));
                    let own = ids.position(|own| own == card);
                    own.map(|own| CardPlace::Loose(own + 1))
                }
            };
            if let Some(to) = to {
                let on = card;
                this.run(CardEdit::Paste { entries, to, on });
            }
        });
    }

    /// Gives `widget`, which holds cards, the actions of their menus. They act on the
    /// card that had the focus last.
    pub(super) fn add_actions(self: &Rc<Self>, widget: &impl IsA<gtk::Widget>) {
        let group = gio::SimpleActionGroup::new();
        let add = |name: &str, run: OnCard| {
            let action = gio::SimpleAction::new(name, None);
            let weak = Rc::downgrade(self);
            action.connect_activate(move |_, _| {
                let this = weak.upgrade();
                if let Some((this, card)) =
                    this.and_then(|this| Some((this.clone(), this.current.get()?)))
                {
                    run(&this, card);
                }
            });
            group.add_action(&action);
        };
        for (name, key) in ACTIONS {
            add(name, Box::new(move |this, card| this.command(card, key)));
        }
        add(
            "delete",
            Box::new(|this, card| this.run(CardEdit::Delete(this.picked(card)))),
        );
        let field = widget.as_ref().downgrade();
        add(
            "paste",
            Box::new(move |this, card| {
                if let Some(field) = field.upgrade() {
                    this.paste(card, &field, true);
                }
            }),
        );
        widget.insert_action_group(GROUP, Some(&group));
    }
}

/// Adds the entries of the cards to `menu`: `across` moves between the manuscript and
/// the loose cards.
pub(super) fn extend_menu(menu: &gio::Menu, entries: &[&[(String, &str)]]) {
    for entries in entries {
        let section = gio::Menu::new();
        for (label, action) in *entries {
            section.append(Some(label), Some(&format!("{GROUP}.{action}")));
        }
        menu.append_section(None, &section);
    }
}

/// What a drag of `card` carries: a type of its own, so that no text field takes the
/// card for a text.
pub(super) fn dragged_content(card: Card) -> gdk::ContentProvider {
    let value = glib::BoxedAnyObject::new(card);
    gdk::ContentProvider::for_value(&value.to_value())
}
