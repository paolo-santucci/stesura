//! The words under the covers, counted away from the main thread: a long book on a
//! slow disk must not hold the shelf.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use gtk::{gio, glib};
use stesura_core::storage::{BookStamp, Library};
use uuid::Uuid;

use crate::ui::corner_status::words_label;

/// What was counted last, for the files as they were then.
#[derive(Clone)]
struct Counted {
    stamp: BookStamp,
    words: usize,
}

/// The counts of the shelf. Cloning shares them.
#[derive(Clone, Default)]
pub(super) struct WordCounts {
    known: Rc<RefCell<HashMap<Uuid, Counted>>>,
    /// Grows with every request, so that an older one stops.
    request: Rc<Cell<u64>>,
}

impl WordCounts {
    /// Fills the label of each book: at once with the last count, then with the count
    /// of the files as they are. A book that cannot be read keeps its label.
    pub(super) fn show(&self, library: &Library, books: Vec<(Uuid, gtk::Label)>) {
        for (id, label) in &books {
            if let Some(counted) = self.known.borrow().get(id) {
                label.set_label(&text(counted.words));
            }
        }
        let request = self.request.get() + 1;
        self.request.set(request);
        let (this, library) = (self.clone(), library.clone());
        glib::spawn_future_local(async move {
            // One book at a time: the disk is shared with the autosave.
            for (id, label) in books {
                let (library, before) = (library.clone(), this.known.borrow().get(&id).cloned());
                let counted = gio::spawn_blocking(move || count(&library, id, before)).await;
                if this.request.get() != request {
                    return;
                }
                if let Ok(Some(counted)) = counted {
                    label.set_label(&text(counted.words));
                    this.known.borrow_mut().insert(id, counted);
                }
            }
        });
    }
}

/// The words of book `id`, counted again only when its files changed.
fn count(library: &Library, id: Uuid, before: Option<Counted>) -> Option<Counted> {
    let stamp = library.book_stamp(id).ok()?;
    if before
        .as_ref()
        .is_some_and(|counted| counted.stamp == stamp)
    {
        return before;
    }
    let words = library.book_words(id).ok()?;
    Some(Counted { stamp, words })
}

fn text(words: usize) -> String {
    words_label(u64::try_from(words).unwrap_or(u64::MAX))
}
