//! The look of the page in use: the settings of this computer and those of the
//! library, in one place that every widget on the page reads (UX-05, UX-06, EDT-04,
//! EDT-06).
//!
//! Like `AdwStyleManager`, there is one for the application, on the thread of GTK.
//! The window sets it from the settings files at the start, and Preferences and the
//! main menu change it after they have written the file. A widget that shows the look
//! reads [`current`] and asks to be told of a change.

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use adw::prelude::*;
use stesura_core::page_look::PageLook;
use stesura_core::page_style::PageSettings;

/// The settings that decide what the page looks like.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Look {
    pub(super) device: PageLook,
    pub(super) library: PageSettings,
}

type Listener = Rc<dyn Fn()>;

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
    for listener in listeners {
        listener();
    }
}

/// Calls `changed` with `widget` after each change of the look, for as long as the
/// widget lives. What `changed` holds goes with the widget.
pub(super) fn connect_changed<W: IsA<gtk::Widget>>(widget: &W, changed: impl Fn(&W) + 'static) {
    let weak = widget.downgrade();
    let listener: Listener = Rc::new(move || {
        if let Some(widget) = weak.upgrade() {
            changed(&widget);
        }
    });
    let ended = Rc::downgrade(&listener);
    LISTENERS.with_borrow_mut(|all| all.push(listener));
    widget.add_weak_ref_notify_local(move || forget(&ended));
}

/// Takes `ended` out of the listeners.
fn forget(ended: &Weak<dyn Fn()>) {
    let gone = LISTENERS.with_borrow_mut(|all| {
        let place = all
            .iter()
            .position(|listener| std::ptr::addr_eq(Rc::as_ptr(listener), ended.as_ptr()))?;
        Some(all.remove(place))
    });
    // Outside the borrow: a widget that goes with it can have a listener of its own.
    drop(gone);
}

#[cfg(test)]
mod tests {
    use super::*;
    use stesura_core::page_look::PageProfile;

    /// A listener that counts its calls, and what [`forget`] takes to end it.
    fn count() -> (Rc<Cell<u32>>, Weak<dyn Fn()>) {
        let seen = Rc::new(Cell::new(0));
        let counter = Rc::clone(&seen);
        let listener: Listener = Rc::new(move || counter.set(counter.get() + 1));
        let ended = Rc::downgrade(&listener);
        LISTENERS.with_borrow_mut(|all| all.push(listener));
        (seen, ended)
    }

    #[test]
    fn a_listener_hears_each_change_until_it_is_forgotten() {
        let ((long, _), (short, ended)) = (count(), count());
        let mut look = current();
        set(look);
        assert_eq!(long.get(), 0, "the same look is no change");
        for profile in [PageProfile::Night, PageProfile::Light] {
            look.device.profile = Some(profile);
            set(look);
            forget(&ended);
        }
        assert_eq!((long.get(), short.get()), (2, 1));
        assert_eq!(Rc::strong_count(&short), 1, "what it held is gone");
        assert_eq!(current(), look);
    }
}
