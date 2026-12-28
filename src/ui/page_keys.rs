//! The keys of the text before the widget that shows it sees them (MOD-07).
//!
//! The shell and the modules each take some keys of the page: Enter pressed again and
//! again, the edges of a LitRPG box, the Vim keys. None of them knows another: each
//! says at which [`Stage`] it stands, and the core asks them in the order of the
//! stages until one takes the key. What none takes goes on to the text.

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use gtk::gdk::{Key, ModifierType};
use gtk::glib;
use gtk::prelude::*;
use stesura_core::key_order::{offer, Handler, Stage};

/// One press of a key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct KeyPress {
    pub(super) key: Key,
    pub(super) held: ModifierType,
}

/// Who takes keys at one stage.
#[derive(Clone)]
struct Taker {
    id: u64,
    stage: Stage,
    /// Whether it took the key.
    takes: Rc<dyn Fn(&KeyPress) -> bool>,
    /// Told of a key that did not get as far as `takes`.
    missed: Rc<dyn Fn()>,
}

#[derive(Default)]
struct Inner {
    takers: RefCell<Vec<Taker>>,
    next_id: Cell<u64>,
}

/// The takers of the keys of one page. Cloning shares them.
#[derive(Clone, Default)]
pub(super) struct PageKeys {
    inner: Rc<Inner>,
}

/// A place among the takers. Dropping it gives the place up.
#[must_use = "dropping this gives the keys back at once"]
pub(super) struct KeyPlace {
    inner: Weak<Inner>,
    id: u64,
}

impl Drop for KeyPlace {
    fn drop(&mut self) {
        if let Some(inner) = self.inner.upgrade() {
            // The borrow ends before the taker is dropped with what it holds.
            let mut takers = inner.takers.borrow_mut();
            let place = takers.iter().position(|taker| taker.id == self.id);
            let gone = place.map(|place| takers.remove(place));
            drop(takers);
            drop(gone);
        }
    }
}

impl PageKeys {
    /// Offers keys to `takes` at `stage` for as long as the answer lives; it says
    /// whether it took the key. `missed` is told of every key that something else took
    /// before.
    pub(super) fn add(
        &self,
        stage: Stage,
        takes: impl Fn(&KeyPress) -> bool + 'static,
        missed: impl Fn() + 'static,
    ) -> KeyPlace {
        let id = self.inner.next_id.get();
        self.inner.next_id.set(id + 1);
        self.inner.takers.borrow_mut().push(Taker {
            id,
            stage,
            takes: Rc::new(takes),
            missed: Rc::new(missed),
        });
        KeyPlace {
            inner: Rc::downgrade(&self.inner),
            id,
        }
    }

    /// Offers `press` in the order of the stages; `true` when it was taken and the text
    /// must not see it. During a composition of the input method, `is_composing`,
    /// nobody is asked and the text gets the key, whose input method takes it.
    pub(super) fn offer(&self, press: &KeyPress, is_composing: bool) -> bool {
        // The borrow ends before the first is asked: a key can turn a module off.
        let takers = self.inner.takers.borrow().clone();
        let asked = RefCell::new(Vec::new());
        let mut handlers: Vec<(Stage, Handler<'_, KeyPress, ()>)> = vec![(
            Stage::InputMethod,
            Box::new(move |_| is_composing.then_some(())),
        )];
        for taker in &takers {
            let asked = &asked;
            let handler = move |press: &KeyPress| {
                asked.borrow_mut().push(taker.id);
                (taker.takes)(press).then_some(())
            };
            handlers.push((taker.stage, Box::new(handler)));
        }
        let taken = offer(press, handlers);
        let asked = asked.into_inner();
        for taker in takers.iter().filter(|taker| !asked.contains(&taker.id)) {
            (taker.missed)();
        }
        taken.is_some_and(|(stage, ())| stage != Stage::InputMethod)
    }

    /// A controller that offers every key before its widget sees it. `is_open` says
    /// whether the keys go to the text now; if not, everybody misses them.
    /// `is_composing` says whether an input method has
    /// them.
    pub(super) fn controller(
        &self,
        is_open: impl Fn() -> bool + 'static,
        is_composing: impl Fn() -> bool + 'static,
    ) -> gtk::EventControllerKey {
        let controller = gtk::EventControllerKey::new();
        controller.set_propagation_phase(gtk::PropagationPhase::Capture);
        let keys = self.clone();
        controller.connect_key_pressed(move |_, key, _, held| {
            if !is_open() {
                // The borrow ends before the first is told.
                let takers = keys.inner.takers.borrow().clone();
                takers.iter().for_each(|taker| (taker.missed)());
                return glib::Propagation::Proceed;
            }
            if keys.offer(&KeyPress { key, held }, is_composing()) {
                return glib::Propagation::Stop;
            }
            glib::Propagation::Proceed
        });
        controller
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PRESS: KeyPress = KeyPress {
        key: Key::Return,
        held: ModifierType::empty(),
    };

    #[test]
    fn a_key_goes_to_the_first_stage_that_takes_it_and_the_others_hear_of_it() {
        let keys = PageKeys::default();
        let log: Rc<RefCell<Vec<&str>>> = Rc::default();
        let note = |what: &'static str| {
            let log = log.clone();
            move || log.borrow_mut().push(what)
        };
        let (enter, missed) = (note("enter"), note("enter missed"));
        let _enter = keys.add(
            Stage::Enter,
            move |_| {
                enter();
                true
            },
            missed,
        );
        let (block, missed) = (note("block"), note("block missed"));
        let in_block = keys.add(
            Stage::Block,
            move |_| {
                block();
                true
            },
            missed,
        );
        assert!(keys.offer(&PRESS, false));
        assert_eq!(log.take(), ["block", "enter missed"]);
        // An input method that composes has the key, and the text passes it on.
        assert!(!keys.offer(&PRESS, true));
        assert_eq!(log.take(), ["enter missed", "block missed"]);
        drop(in_block);
        assert!(keys.offer(&PRESS, false));
        assert_eq!(log.take(), ["enter"]);
    }
}
