//! A new screenplay from the shelf (SCR-01, mockup 83). The screenplays that are there
//! are on the shelf whether or not their module is on; only a new one needs it.

use std::rc::Rc;

use gettextrs::pgettext;
use gtk::gio;
use gtk::prelude::*;
use stesura_core::storage::NewScreenplay;

use crate::ui::error_text::message;
use crate::ui::i18n;
use crate::ui::window::Workspace;

/// The registry id of the module that offers a new screenplay.
const FEATURE: &str = "screenplay";
/// The name of the command in the group of the page.
const COMMAND: &str = "new-screenplay";

impl Workspace {
    /// Whether the author can begin a screenplay, and import one, in this library.
    pub(in crate::ui) fn has_screenplays(&self) -> bool {
        self.features.enabled(FEATURE)
    }

    /// Turns New Screenplay on only with its module; without, it is not on the shelf.
    pub(super) fn offer_screenplays(&self) {
        let is_on = self.has_screenplays();
        let action = self.shelf.actions.lookup_action(COMMAND);
        if let Some(action) = action.and_downcast::<gio::SimpleAction>() {
            action.set_enabled(is_on);
        }
    }

    /// Makes an untitled screenplay signed with the name of the author, and opens it.
    pub(super) fn create_screenplay(self: &Rc<Self>) {
        self.clear_recovery();
        let shelves = self.library.shelves().ok();
        let author = shelves.and_then(|shelves| shelves.author().map(str::to_owned));
        let made = self.library.new_screenplay(&NewScreenplay {
            title: &pgettext("book", "Untitled"),
            credit: &pgettext("title page of a screenplay", "Written by"),
            author: author.as_deref(),
            language: &i18n::book_language(),
        });
        match made {
            Ok(id) => {
                self.enter_new_book(id);
                self.start_after_title_page();
            }
            Err(error) => self.shelf.say(&message(&error)),
        }
    }

    /// Puts the caret on the first line of the new screenplay that is open, which is its
    /// last one: the lines before it are the title page.
    fn start_after_title_page(&self) {
        if let Some(editor) = self.current.borrow().as_ref() {
            let buffer = editor.view().buffer();
            buffer.place_cursor(&buffer.end_iter());
            editor.surface().reveal_caret();
        }
    }
}
