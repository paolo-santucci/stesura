//! The covers of a book on the shelf: changing between them (mockup 82), and what a
//! module that makes a new one needs to know and to show meanwhile (mockup 71).

use std::rc::Rc;

use stesura_core::storage::CoverChoice;
use uuid::Uuid;

use super::Bookshelf;
use crate::ui::error_text::message;
use crate::ui::window::Workspace;

impl Workspace {
    /// Shows the cover `choice` of book `id`. The others stay in the book.
    pub(super) fn show_cover(self: &Rc<Self>, id: Uuid, choice: CoverChoice) {
        let written = self
            .library
            .change_book_covers(id, |covers| covers.choice = choice);
        self.refresh_library();
        self.shelf.focus_book(Some(id));
        if let Err(error) = written {
            self.tell(&message(&error));
        }
    }
}

#[cfg_attr(
    not(feature = "covers"),
    allow(dead_code, reason = "only the covers module makes a cover")
)]
impl Bookshelf {
    /// The words of the story of book `id`, once they were counted.
    pub(in crate::ui) fn words_of(&self, id: Uuid) -> Option<usize> {
        self.words.of(id)
    }

    /// The title of book `id`, while it is on the shelf.
    pub(in crate::ui) fn title_of(&self, id: Uuid) -> Option<String> {
        self.details_of(id).map(|details| details.title)
    }

    /// Darkens the cover of book `id` and says `what` on it, until it is called with
    /// `None`.
    pub(in crate::ui) fn wait_for_cover(&self, id: Uuid, what: Option<&str>) {
        match what {
            Some(what) => self.awaited.borrow_mut().insert(id, what.to_owned()),
            None => self.awaited.borrow_mut().remove(&id),
        };
        for tile in self.tiles.borrow().iter().filter(|tile| tile.id == id) {
            tile.wait_for_cover(what);
        }
    }

    /// Whether another cover of book `id` is being made.
    pub(in crate::ui) fn awaits_cover(&self, id: Uuid) -> bool {
        self.awaited.borrow().contains_key(&id)
    }
}
