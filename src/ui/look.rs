//! The look of the page in use: the settings of this computer and those of the
//! library, in one place that every widget on the page reads (UX-05, UX-06, EDT-04,
//! EDT-06).
//!
//! Like `AdwStyleManager`, there is one for the application, on the thread of GTK.
//! The window sets it from the settings files at the start, and Preferences and the
//! main menu change it after they have written the file. A widget that shows the look
//! reads [`current`] and asks to be told of a change.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use adw::prelude::*;
use gtk::glib;
use stesura_core::page_look::PageLook;
use stesura_core::page_style::PageSettings;

/// The settings that decide what the page looks like.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Look {
    pub(super) device: PageLook,
    pub(super) library: PageSettings,
}

type Listener = Rc<dyn Fn() -> glib::ControlFlow>;

thread_local! {
    static CURRENT: Cell<Look> = Cell::new(Look::default());
    static LISTENERS: RefCell<Vec<Listener>> = const { RefCell::new(Vec::new()) };
}

/// The look in use.
pub(super) fn current() -> Look {
    CURRENT.get()
}

/// Takes `look` into use and tells every listener, when it is another one.
pub(super) fn set(look: Look) {
    if CURRENT.replace(look) == look {
        return;
    }
    // The borrow ends before a listener runs: it can add another.
    let listeners = LISTENERS.with_borrow(Clone::clone);
    let ended: Vec<Listener> = listeners
        .into_iter()
        .filter(|listener| listener().is_break())
        .collect();
    LISTENERS.with_borrow_mut(|all| {
        all.retain(|listener| !ended.iter().any(|gone| Rc::ptr_eq(gone, listener)));
    });
}

/// Calls `changed` with `widget` after each change of the look, for as long as the
/// widget lives.
pub(super) fn connect_changed<W: IsA<gtk::Widget>>(widget: &W, changed: impl Fn(&W) + 'static) {
    let weak = widget.downgrade();
    let listener = Rc::new(move || match weak.upgrade() {
        Some(widget) => {
            changed(&widget);
            glib::ControlFlow::Continue
        }
        None => glib::ControlFlow::Break,
    });
    LISTENERS.with_borrow_mut(|all| all.push(listener));
}

#[cfg(test)]
mod tests {
    use super::*;
    use stesura_core::page_look::PageProfile;

    /// A listener that counts its calls and leaves after `calls` of them.
    fn count(calls: u32) -> Rc<Cell<u32>> {
        let seen = Rc::new(Cell::new(0));
        let counter = Rc::clone(&seen);
        let listener = Rc::new(move || {
            counter.set(counter.get() + 1);
            if counter.get() < calls {
                glib::ControlFlow::Continue
            } else {
                glib::ControlFlow::Break
            }
        });
        LISTENERS.with_borrow_mut(|all| all.push(listener));
        seen
    }

    #[test]
    fn a_listener_hears_each_change_until_it_leaves() {
        let (long, short) = (count(9), count(1));
        let mut look = current();
        set(look);
        assert_eq!(long.get(), 0, "the same look is no change");
        for profile in [PageProfile::Night, PageProfile::Light] {
            look.device.profile = Some(profile);
            set(look);
        }
        assert_eq!((long.get(), short.get()), (2, 1));
        assert_eq!(current(), look);
    }
}
