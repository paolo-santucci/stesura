//! The widget the cards stand on: it holds them in the order of the book.
//!
//! GTK draws and picks children in the order they were put in the parent, and a
//! card that is written on lies over the ones after it. So the order of the
//! children is not always that of the book, and the surface keeps the latter for
//! the layout and for Tab.

use gtk::glib;
use gtk::prelude::*;
use gtk::subclass::prelude::*;

use super::layout::CardLayout;

mod imp {
    use super::*;
    use std::cell::RefCell;

    #[derive(Default)]
    pub struct CardSurface {
        /// The cards, in the order of the book.
        pub(super) cards: RefCell<Vec<gtk::Widget>>,
        /// Shows where a dragged card goes. Always the last child.
        pub(super) line: gtk::Box,
        /// The rectangle the author draws to select cards. Next to last.
        pub(super) lasso: gtk::Box,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for CardSurface {
        const NAME: &'static str = "StesuraCardSurface";
        type Type = super::CardSurface;
        type ParentType = gtk::Widget;

        fn class_init(class: &mut Self::Class) {
            class.set_layout_manager_type::<CardLayout>();
            class.set_accessible_role(gtk::AccessibleRole::Group);
        }
    }

    impl ObjectImpl for CardSurface {
        fn constructed(&self) {
            self.parent_constructed();
            self.line.add_css_class("drop-line");
            self.line.set_visible(false);
            // The drop is for the board under it.
            self.line.set_can_target(false);
            self.line.set_parent(&*self.obj());
            self.lasso.add_css_class("card-lasso");
            self.lasso.set_visible(false);
            self.lasso.set_can_target(false);
            self.lasso.insert_before(&*self.obj(), Some(&self.line));
        }

        fn dispose(&self) {
            for card in self.cards.take() {
                card.unparent();
            }
            self.lasso.unparent();
            self.line.unparent();
        }
    }

    impl WidgetImpl for CardSurface {
        /// Tab goes through the cards in the order of the book. GTK would sort them
        /// by their places, and a card that is written on is larger than its own.
        fn focus(&self, direction: gtk::DirectionType) -> bool {
            let is_forward = match direction {
                gtk::DirectionType::TabForward => true,
                gtk::DirectionType::TabBackward => false,
                _ => return self.parent_focus(direction),
            };
            let mut cards = self.cards.borrow().clone();
            if !is_forward {
                cards.reverse();
            }
            let held = self.obj().focus_child();
            let from = cards.iter().position(|card| Some(card) == held.as_ref());
            // From the card with the focus, which may have another field for it, to
            // the first one that takes it.
            let mut rest = cards.iter().skip(from.unwrap_or(0));
            rest.any(|card| card.child_focus(direction))
        }
    }
}

glib::wrapper! {
    /// The board under the cards.
    pub struct CardSurface(ObjectSubclass<imp::CardSurface>)
        @extends gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl CardSurface {
    pub(super) fn new() -> Self {
        glib::Object::new()
    }

    /// The cards, in the order of the book.
    pub(super) fn cards(&self) -> Vec<gtk::Widget> {
        self.imp().cards.borrow().clone()
    }

    pub(super) fn line(&self) -> &gtk::Box {
        &self.imp().line
    }

    pub(super) fn lasso(&self) -> &gtk::Box {
        &self.imp().lasso
    }

    /// Puts `cards` on the board in place of those it has. One that stays never leaves
    /// it: GTK would keep the focus of the window in it and forget the way there, and
    /// the keys would then reach no card.
    pub(super) fn set_cards(&self, cards: Vec<gtk::Widget>) {
        for card in self.imp().cards.take() {
            if !cards.contains(&card) {
                card.unparent();
            }
        }
        for card in &cards {
            card.insert_before(self, Some(self.lasso()));
        }
        self.imp().cards.replace(cards);
    }

    /// Lays `card` over the others, or puts it back among them.
    pub(super) fn raise(&self, card: &gtk::Widget, raised: bool) {
        let before = {
            let cards = self.imp().cards.borrow();
            let Some(index) = cards.iter().position(|other| other == card) else {
                return;
            };
            cards.get(index + 1).cloned()
        };
        let end = self.lasso().upcast_ref::<gtk::Widget>();
        let before = before.filter(|_| !raised);
        card.insert_before(self, Some(before.as_ref().unwrap_or(end)));
    }
}
