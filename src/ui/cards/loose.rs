//! The loose cards beside the Structure view: ideas and parts of the book that wait
//! outside the manuscript (OUT-07, mockup 15).
//!
//! A loose card behaves as one of the board: a click opens it to write on, any part
//! of it can be dragged while it is at rest, and Enter opens the next one until one
//! is left blank.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gettextrs::{gettext, pgettext};
use gtk::prelude::*;
use gtk::{gdk, gio, glib, pango};
use stesura_core::editing_session::{Card, CardPlace};
use stesura_core::manuscript::{LooseKind, LooseOutline};
use uuid::Uuid;

use super::card::{select_mark, show_dragged, show_selected};
use super::desk::{extend_menu, Desk};
use super::geometry::BoardKind;
use super::picture::picture;
use crate::ui::card_edit::CardEdit;
use crate::ui::chapter_label;
use crate::ui::outline_list::{quoted, word_count};
use crate::ui::sketch_field::SketchField;
use crate::ui::style;

/// Space between two cards, and from the cards to the edges of the pane.
const CARD_GAP: i32 = 10;
/// Space between the sketch and the caption.
const CAPTION_GAP: i32 = 6;
/// Thickness of the line at a place to drop, a third of the space as on the board.
const LINE: i32 = 4;

struct LooseCard {
    id: Uuid,
    root: gtk::Box,
    sketch: SketchField,
    caption: gtk::Label,
    check: gtk::Image,
    words: Cell<usize>,
}

/// What a card says of itself: an idea has nothing written yet.
fn caption(card: &LooseOutline, of: BoardKind) -> String {
    let words = || word_count(card.words);
    match &card.kind {
        LooseKind::Section if card.words == 0 => pgettext("a loose card", "Idea"),
        LooseKind::Section if of == BoardKind::Scenes => {
            gettext("Scene · {words} · out of the manuscript").replace("{words}", &words())
        }
        LooseKind::Section => {
            gettext("Section · {words} · out of the manuscript").replace("{words}", &words())
        }
        LooseKind::Chapter { title, .. } => {
            let title = title.as_deref().filter(|title| !title.trim().is_empty());
            let name = title.map_or_else(|| pgettext("a loose card", "Chapter"), str::to_owned);
            // The title last: it can hold anything.
            gettext("{chapter} · {words} · out of the manuscript")
                .replace("{words}", &words())
                .replace("{chapter}", &name)
        }
    }
}

impl LooseCard {
    fn new(id: Uuid, menu: &gio::Menu, composing: &Rc<Cell<bool>>) -> Self {
        let sketch = SketchField::new(composing);
        sketch.fit_prompt();
        sketch.text().set_extra_menu(Some(menu));
        sketch.widget().set_can_target(false);
        let caption = gtk::Label::builder()
            .xalign(0.0)
            .wrap(true)
            .wrap_mode(pango::WrapMode::WordChar)
            .build();
        for class in ["loose-caption", "numeric"] {
            caption.add_css_class(class);
        }
        let check = select_mark();
        let foot = gtk::Box::new(gtk::Orientation::Horizontal, CAPTION_GAP);
        foot.append(&caption);
        foot.append(&check);
        let root = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(CAPTION_GAP)
            .accessible_role(gtk::AccessibleRole::Group)
            .build();
        root.add_css_class("loose-card");
        root.append(sketch.widget());
        root.append(&foot);
        Self {
            id,
            root,
            sketch,
            caption,
            check,
            words: Cell::new(0),
        }
    }

    fn card(&self) -> Card {
        Card::Loose(self.id)
    }

    fn show(&self, card: &LooseOutline, of: BoardKind) {
        self.words.set(card.words);
        let prompt = if card.opening.is_empty() {
            gettext("What happens here…")
        } else {
            quoted(&card.opening)
        };
        self.sketch.load(&card.sketch, &prompt);
        let caption = caption(card, of);
        self.caption.set_label(&caption);
        let name = gettext("Loose card");
        self.sketch.set_name(&chapter_label::sketch_name(&name));
        let spoken = pgettext("a card, spoken", "{name}, {counts}")
            .replace("{name}", &name)
            .replace("{counts}", &caption);
        self.root
            .update_property(&[gtk::accessible::Property::Label(&spoken)]);
    }

    fn is_blank(&self) -> bool {
        self.words.get() == 0 && self.sketch.text().buffer().char_count() == 0
    }

    fn set_open(&self, open: bool) {
        self.sketch.widget().set_can_target(open);
        if open {
            self.root.add_css_class("open");
        } else {
            self.root.remove_css_class("open");
        }
    }
}

/// The pane of the loose cards.
pub(super) struct LoosePane {
    /// What the cards of the board beside it are.
    of: BoardKind,
    root: gtk::Box,
    list: gtk::Box,
    /// Shows where dragged cards go.
    line: gtk::Box,
    desk: Rc<Desk>,
    menu: gio::Menu,
    cards: RefCell<Vec<Rc<LooseCard>>>,
    /// Whether the author writes on the cards, so that the one with the focus opens.
    writing: Cell<bool>,
}

fn menu() -> gio::Menu {
    let menu = gio::Menu::new();
    extend_menu(
        &menu,
        &[
            &[
                (gettext("Move to Manuscript"), "across"),
                (gettext("Move Up"), "move-up"),
                (gettext("Move Down"), "move-down"),
            ],
            &[(gettext("Paste as Cards"), "paste")],
            &[(pgettext("command", "Delete Card"), "delete")],
        ],
    );
    menu
}

impl LoosePane {
    pub(super) fn new(of: BoardKind, desk: Rc<Desk>) -> Rc<Self> {
        let list = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(CARD_GAP)
            .margin_start(CARD_GAP)
            .margin_end(CARD_GAP)
            .margin_top(CARD_GAP)
            .margin_bottom(CARD_GAP)
            .valign(gtk::Align::Start)
            .build();
        let line = gtk::Box::builder()
            .height_request(LINE)
            .valign(gtk::Align::Start)
            .margin_start(CARD_GAP)
            .margin_end(CARD_GAP)
            .can_target(false)
            .visible(false)
            .build();
        line.add_css_class("drop-line");
        let overlay = gtk::Overlay::builder().child(&list).build();
        overlay.add_overlay(&line);
        let scroller = gtk::ScrolledWindow::builder()
            .child(&overlay)
            .hscrollbar_policy(gtk::PolicyType::Never)
            .vexpand(true)
            .build();
        let add = style::add_row(&gettext("New Loose Card"));
        let root = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .name("loose-cards")
            .vexpand(true)
            .build();
        root.append(&style::pane_heading(&gettext("Loose Cards")));
        root.append(&scroller);
        root.append(&add);
        let this = Rc::new(Self {
            of,
            root,
            list,
            line,
            desk,
            menu: menu(),
            cards: RefCell::new(Vec::new()),
            writing: Cell::new(false),
        });
        this.desk.add_actions(&this.root);
        let weak = Rc::downgrade(&this);
        this.desk.connect_changed(move || {
            if let Some(this) = weak.upgrade() {
                this.show_states();
            }
        });
        let weak = Rc::downgrade(&this);
        add.connect_clicked(move |_| {
            if let Some(this) = weak.upgrade() {
                let end = this.cards.borrow().len();
                this.add_card(end);
            }
        });
        this.connect_keys();
        this.connect_drop(&overlay);
        this.connect_rest(&scroller);
        this
    }

    pub(super) fn widget(&self) -> &gtk::Box {
        &self.root
    }

    /// Shows `loose`. A card stays while it is there, so that the caret and the input
    /// method in it are left alone.
    pub(super) fn show(self: &Rc<Self>, loose: &[LooseOutline]) {
        let old = self.cards.take();
        for gone in &old {
            if !loose.iter().any(|card| card.id == gone.id) {
                self.list.remove(&gone.root);
            }
        }
        let mut cards: Vec<Rc<LooseCard>> = Vec::with_capacity(loose.len());
        for shown in loose {
            let kept = old.iter().find(|card| card.id == shown.id).cloned();
            let card = kept.unwrap_or_else(|| {
                let card = self.card(shown.id);
                self.list.append(&card.root);
                card
            });
            let before = cards.last().map(|before| &before.root);
            self.list.reorder_child_after(&card.root, before);
            card.show(shown, self.of);
            cards.push(card);
        }
        self.cards.replace(cards);
        self.desk.set_loose(loose);
    }

    /// Puts the caret in the sketch of `id`; `false` when the card is not on screen.
    pub(super) fn focus(&self, id: Uuid, offset: Option<usize>) -> bool {
        let card = self.cards.borrow().iter().find(|own| own.id == id).cloned();
        let Some(card) = card.filter(|card| card.root.is_mapped()) else {
            return false;
        };
        card.sketch.focus_at(offset);
        true
    }

    /// Adds a card at `index`, to write on.
    fn add_card(&self, index: usize) {
        self.writing.set(true);
        self.desk.run(CardEdit::NewLoose(index));
    }

    fn card(self: &Rc<Self>, id: Uuid) -> Rc<LooseCard> {
        let card = Rc::new(LooseCard::new(id, &self.menu, &self.desk.composing));
        let weak = Rc::downgrade(self);
        card.sketch.connect_edited(move |text| {
            if let Some(this) = weak.upgrade() {
                this.write();
                (this.desk.callbacks.on_loose_sketch)(id, text);
            }
        });
        let focus = gtk::EventControllerFocus::new();
        let weak = Rc::downgrade(self);
        focus.connect_enter(move |_| {
            if let Some(this) = weak.upgrade() {
                this.desk.entered(Card::Loose(id));
                this.open_focused();
            }
        });
        let weak = Rc::downgrade(self);
        focus.connect_leave(move |_| {
            // The pane knows where the focus goes only once it is there.
            let weak = weak.clone();
            glib::idle_add_local_once(move || {
                if let Some(this) = weak.upgrade() {
                    this.open_focused();
                }
            });
        });
        card.root.add_controller(focus);
        self.connect_click(&card);
        self.connect_drag(&card);
        card
    }

    fn focused(&self) -> Option<(usize, Rc<LooseCard>)> {
        let child = self.list.focus_child()?;
        let cards = self.cards.borrow();
        let mut holding = cards.iter().enumerate();
        let (index, card) = holding.find(|(_, card)| card.root == child)?;
        Some((index, card.clone()))
    }

    /// The author writes on the card with the focus.
    fn write(&self) {
        self.writing.set(true);
        self.desk.unselect();
        self.open_focused();
    }

    fn rest(&self) {
        self.writing.set(false);
        self.open_focused();
    }

    fn open_focused(&self) {
        let focused = self.focused().filter(|_| self.writing.get());
        for (index, card) in self.cards.borrow().iter().enumerate() {
            card.set_open(focused.as_ref().is_some_and(|(own, _)| *own == index));
        }
    }

    fn show_states(&self) {
        for card in &*self.cards.borrow() {
            let own = card.card();
            show_selected(&card.root, &card.check, self.desk.is_selected(own));
            show_dragged(&card.root, self.desk.is_dragged(own));
        }
    }

    /// Puts the cards at rest when the pane goes, and on a click beside them.
    fn connect_rest(self: &Rc<Self>, scroller: &gtk::ScrolledWindow) {
        let weak = Rc::downgrade(self);
        self.root.connect_unmap(move |_| {
            if let Some(this) = weak.upgrade() {
                this.rest();
            }
        });
        let beside = gtk::GestureClick::new();
        let weak = Rc::downgrade(self);
        // The click on a card is claimed there.
        beside.connect_released(move |_, _, _, _| {
            if let Some(this) = weak.upgrade() {
                this.desk.unselect();
                this.rest();
            }
        });
        scroller.add_controller(beside);
    }

    fn connect_click(self: &Rc<Self>, card: &Rc<LooseCard>) {
        let click = gtk::GestureClick::builder().button(0).build();
        let (this, of) = (Rc::downgrade(self), Rc::downgrade(card));
        click.connect_released(move |click, _, _, _| {
            let (Some(this), Some(card)) = (this.upgrade(), of.upgrade()) else {
                return;
            };
            click.set_state(gtk::EventSequenceState::Claimed);
            match click.current_button() {
                gdk::BUTTON_PRIMARY => {
                    if this.desk.clicked(card.card(), click.current_event_state()) {
                        this.rest();
                        card.sketch.focus_at(None);
                    } else if !card.root.has_css_class("open") {
                        card.sketch.focus_at(None);
                        this.write();
                    }
                }
                gdk::BUTTON_SECONDARY => {
                    if !this.desk.is_selected(card.card()) {
                        this.desk.unselect();
                    }
                    card.sketch.focus_at(None);
                    // GTK has the menu of a text view as an action of it.
                    let shown = card.sketch.text().activate_action("menu.popup", None);
                    shown.expect("a text view has a menu");
                }
                _ => {}
            }
        });
        card.root.add_controller(click);
    }

    fn connect_keys(self: &Rc<Self>) {
        let keys = gtk::EventControllerKey::new();
        // Before the field, which has a meaning of its own for Enter.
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
        self.list.add_controller(keys);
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
        let field = card.sketch.text().upcast_ref();
        if self.desk.pressed(card.card(), field, key, state) {
            return true;
        }
        if !(state & gtk::accelerator_get_default_mod_mask()).is_empty() {
            return false;
        }
        let next = match key {
            gdk::Key::Return | gdk::Key::KP_Enter | gdk::Key::ISO_Enter => {
                if !card.is_blank() {
                    self.add_card(index + 1);
                }
                return true;
            }
            gdk::Key::Up | gdk::Key::KP_Up if card.sketch.at_edge(true) => index.checked_sub(1),
            gdk::Key::Down | gdk::Key::KP_Down if card.sketch.at_edge(false) => Some(index + 1),
            _ => None,
        };
        let next = next.and_then(|next| self.cards.borrow().get(next).cloned());
        let Some(next) = next else {
            return false;
        };
        let is_down = matches!(key, gdk::Key::Down | gdk::Key::KP_Down);
        next.sketch.focus_at(is_down.then_some(0));
        true
    }

    fn connect_drag(self: &Rc<Self>, card: &Rc<LooseCard>) {
        let source = gtk::DragSource::builder()
            .actions(gdk::DragAction::MOVE)
            .build();
        let (this, of) = (Rc::downgrade(self), Rc::downgrade(card));
        source.connect_prepare(move |source, x, y| {
            let (this, card) = (this.upgrade()?, of.upgrade()?);
            this.desk.begin_drag(card.card());
            let count = this.desk.dragged().len();
            // The picture has no check icon; `show_drag` follows and brings it back.
            show_selected(&card.root, &card.check, false);
            let picture = picture(card.root.upcast_ref(), card.root.width(), (x, y), count);
            source.set_icon(picture.paintable.as_ref(), picture.hot.0, picture.hot.1);
            this.rest();
            Some(super::desk::dragged_content(card.card()))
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
                this.line.set_visible(false);
            }
        });
        card.root.add_controller(source);
    }

    /// The place among the cards at the height `y`, and that of the line there.
    fn place_at(&self, y: f64) -> (usize, i32) {
        let mut edge = CARD_GAP / 2;
        let cards = self.cards.borrow();
        // Down to the first card whose middle is under the pointer.
        for (index, card) in cards.iter().enumerate() {
            let bounds = card.root.compute_bounds(&self.list);
            let Some(bounds) = bounds else {
                break;
            };
            let top = f64::from(bounds.y()) + f64::from(CARD_GAP);
            let bottom = top + f64::from(bounds.height());
            if y < (top + bottom) / 2.0 {
                return (index, edge);
            }
            edge = bottom.round() as i32 + CARD_GAP / 2;
        }
        (cards.len(), edge)
    }

    fn connect_drop(self: &Rc<Self>, area: &gtk::Overlay) {
        let target =
            gtk::DropTarget::new(glib::BoxedAnyObject::static_type(), gdk::DragAction::MOVE);
        let edit = |this: &Self, y: f64| {
            let (index, line) = this.place_at(y);
            let cards = this.desk.dragged();
            if cards.is_empty() {
                return None;
            }
            let edit = this.desk.move_to(cards, CardPlace::Loose(index))?;
            Some((edit, line))
        };
        let weak = Rc::downgrade(self);
        target.connect_motion(move |_, _, y| {
            let Some(this) = weak.upgrade() else {
                return gdk::DragAction::empty();
            };
            let found = edit(&this, y);
            this.line.set_visible(found.is_some());
            let Some((_, line)) = found else {
                return gdk::DragAction::empty();
            };
            this.line.set_margin_top((line - LINE / 2).max(0));
            gdk::DragAction::MOVE
        });
        let weak = Rc::downgrade(self);
        target.connect_leave(move |_| {
            if let Some(this) = weak.upgrade() {
                this.line.set_visible(false);
            }
        });
        let weak = Rc::downgrade(self);
        target.connect_drop(move |_, _, _, y| {
            let Some(this) = weak.upgrade() else {
                return false;
            };
            this.line.set_visible(false);
            let found = edit(&this, y);
            let is_taken = found.is_some();
            if let Some((edit, _)) = found {
                this.desk.run(edit);
            }
            is_taken
        });
        area.add_controller(target);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use stesura_core::page_kind::ChapterKind;

    #[test]
    fn a_card_says_what_waits_with_it() {
        let card = |kind, words| LooseOutline {
            id: Uuid::new_v4(),
            kind,
            words,
            sketch: String::new(),
            opening: String::new(),
        };
        assert_eq!(
            caption(&card(LooseKind::Section, 0), BoardKind::Chapters),
            "Idea"
        );
        assert_eq!(
            caption(&card(LooseKind::Section, 310), BoardKind::Chapters),
            "Section · 310 words · out of the manuscript"
        );
        let chapter = |title: &str| LooseKind::Chapter {
            title: Some(title.to_owned()),
            page: ChapterKind::Chapter,
        };
        assert_eq!(
            caption(&card(chapter("The {words} lamp"), 1), BoardKind::Chapters),
            "The {words} lamp · 1 word · out of the manuscript"
        );
        assert!(caption(&card(chapter(" "), 0), BoardKind::Chapters).starts_with("Chapter · "));
    }
}
