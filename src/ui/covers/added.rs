//! A new cover in a book, with Undo (COV-02, COV-03, mockup 72).

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gettextrs::gettext;
use gtk::gio;
use gtk::prelude::*;
use stesura_core::storage::{BookCovers, CoverChoice};
use uuid::Uuid;

use crate::ui::error_text::message;
use crate::ui::window::Workspace;

/// Seconds the toast stays (bible 6.8, reversible result).
const SECONDS: u32 = 5;

thread_local! {
    /// The last toast, with its book. It may have ended.
    static OFFERED: RefCell<Option<(Uuid, adw::Toast)>> = const { RefCell::new(None) };
}

/// Gives book `id` the picture `bytes` as its cover `choice`, shows it and offers
/// Undo under `title`.
///
/// The picture that the new one replaced goes to the system trash when the toast
/// ends. Undo puts it back; a painted cover that replaced none stays in the menu,
/// because the author paid for it.
pub(super) async fn add(
    state: &Rc<Workspace>,
    id: Uuid,
    choice: CoverChoice,
    bytes: Vec<u8>,
    title: &str,
) {
    // Before the new one is there: an earlier toast would take it back too, and
    // discard the picture that this one replaces.
    let earlier = OFFERED.take();
    match earlier {
        Some((book, toast)) if book == id => toast.dismiss(),
        other => drop(OFFERED.replace(other)),
    }
    let library = state.library.clone();
    let added = gio::spawn_blocking(move || library.add_book_cover(id, choice, &bytes));
    let added = added
        .await
        .unwrap_or_else(|_| Err(std::io::Error::other("the worker stopped").into()));
    // An open book hides the shelf, which is read again when it comes back.
    if state.current.borrow().is_none() {
        state.refresh_library();
    }
    let before = match added {
        Ok(before) => before,
        Err(error) => {
            state.tell(&message(&error));
            return;
        }
    };
    let after = state.library.book_covers(id).unwrap_or_default();
    let undone = BookCovers {
        painted: before.painted.clone().or_else(|| after.painted.clone()),
        ..before.clone()
    };
    let toast = adw::Toast::builder()
        .title(title)
        .use_markup(false)
        .button_label(gettext("Undo"))
        .timeout(SECONDS)
        .build();
    // Its button can still be pressed while the toast leaves the screen.
    let has_ended = Rc::new(Cell::new(false));
    let (weak, ended) = (Rc::downgrade(state), Rc::clone(&has_ended));
    toast.connect_button_clicked(move |_| {
        if let Some(state) = weak.upgrade().filter(|_| !ended.get()) {
            restore(&state, id, undone.clone());
        }
    });
    let weak = Rc::downgrade(state);
    toast.connect_dismissed(move |_| {
        has_ended.set(true);
        if let Some(state) = weak.upgrade() {
            discard(&state, id, [&before, &after]);
        }
    });
    OFFERED.replace(Some((id, toast.clone())));
    state.toasts.add_toast(toast);
}

fn restore(state: &Rc<Workspace>, id: Uuid, covers: BookCovers) {
    let written = state
        .library
        .change_book_covers(id, |current| *current = covers);
    if state.current.borrow().is_none() {
        state.refresh_library();
        state.shelf.focus_book(Some(id));
    }
    if let Err(error) = written {
        state.tell(&message(&error));
    }
}

/// Moves the pictures of `known` that book `id` does not have any more to the system
/// trash. Where there is none they stay: they do no harm.
fn discard(state: &Workspace, id: Uuid, known: [&BookCovers; 2]) {
    let Ok(current) = state.library.book_covers(id) else {
        return;
    };
    for file in known.iter().flat_map(|covers| covers.replaced_in(&current)) {
        let file = gio::File::for_path(state.library.cover_path(id, file));
        // Also when it is gone already.
        let _ = file.trash(gio::Cancellable::NONE);
    }
}
