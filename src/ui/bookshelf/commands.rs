//! What the commands of the shelf do: new books and shelves, names, covers and
//! places (LIB-02, LIB-03, COV-01, BEN-01). Each writes to the library first and
//! builds the shelves again from the disk.

use std::rc::Rc;

use adw::prelude::*;
use gettextrs::{gettext, pgettext};
use gtk::{gio, glib};
use stesura_core::storage::{BookDetails, FirstView, Shelf, ShelfPlace, Shelves};
use stesura_core::Result;
use uuid::Uuid;

use crate::ui::error_text::message;
use crate::ui::i18n;
use crate::ui::rename_popover::{RenamePopover, RenameWords};
use crate::ui::structure_view::STRUCTURE;
use crate::ui::window::Workspace;

/// A command of the page.
pub(super) type Command = fn(&Rc<Workspace>);

/// Fills the actions of the page.
pub(super) fn install(state: &Rc<Workspace>) {
    let commands: [(&str, Command); 6] = [
        ("new-book", Workspace::create_book),
        ("new-screenplay", Workspace::create_screenplay),
        ("new-shelf", Workspace::ask_new_shelf),
        ("import-manuscript", Workspace::choose_manuscript),
        ("import-neo", Workspace::choose_neo_library),
        ("search", |state| {
            state.shelf.search_bar.set_search_mode(true);
            state.shelf.search.grab_focus();
        }),
    ];
    for (name, run) in commands {
        let action = gio::SimpleAction::new(name, None);
        let weak = Rc::downgrade(state);
        action.connect_activate(move |_, _| {
            if let Some(state) = weak.upgrade() {
                run(&state);
            }
        });
        state.shelf.actions.add_action(&action);
    }
}

impl Workspace {
    /// Makes an untitled book signed with the name of the author, and opens it: the
    /// first word is one key away (BEN-01). Its title can wait.
    pub(in crate::ui) fn create_book(self: &Rc<Self>) {
        self.clear_recovery();
        let title = pgettext("book", "Untitled");
        let book = match self.library.create(&title, &i18n::book_language()) {
            Ok(book) => book,
            Err(error) => {
                self.shelf.say(&message(&error));
                return;
            }
        };
        let id = book.manifest.book.id;
        let author = self
            .library
            .shelves()
            .ok()
            .and_then(|shelves| shelves.author().map(str::to_owned));
        if author.is_some() {
            let signed = self
                .library
                .change_book_details(id, |details| details.author = author);
            if let Err(error) = signed {
                // The book is there; only its author is missing, and Details adds it.
                self.tell(&message(&error));
            }
        }
        self.enter_new_book(id);
    }

    /// Puts the new book `id` in front of the others and opens it.
    pub(super) fn enter_new_book(self: &Rc<Self>, id: Uuid) {
        self.put_first(id, None);
        // The session reads the new book again from disk; the interface keeps its id.
        if let Err(error) = self.enter_book(id) {
            self.refresh_library();
            self.shelf.say(&message(&error));
            return;
        }
        let start = self.device.start().unwrap_or_default();
        if start.first_view == FirstView::Structure {
            if let Some(editor) = self.current.borrow().clone() {
                editor.page().hosts.views.show(STRUCTURE);
            }
        }
    }

    /// Puts the new book `id` in front of the others on `shelf`, or on the first shelf
    /// without one. When that fails the book has the place of any book without one.
    pub(in crate::ui) fn put_first(&self, id: Uuid, shelf: Option<Uuid>) {
        let mut books = vec![id];
        if let Some(shown) = self.shelf.shown.borrow().as_ref() {
            books.extend(shown.books());
        }
        let on_screen = self.shelf.arranged.borrow().first().map(|shelf| shelf.id);
        let placed = self.library.change_shelves(&books, |shelves| {
            let all = shelves.all();
            let find = |id| all.iter().find(|candidate| Some(candidate.id) == id);
            // The shelf may be gone since it was chosen. The first one on screen is of the
            // pen name in use, which signed the book.
            let first = find(shelf).or_else(|| find(on_screen)).unwrap_or(&all[0]);
            match (first.id, first.books.first().copied()) {
                (shelf, Some(leader)) => shelves.place(id, shelf, ShelfPlace::Before(leader)),
                (shelf, None) => shelves.place(id, shelf, ShelfPlace::End),
            }
        });
        if let Err(error) = placed {
            self.tell(&message(&error));
        }
    }

    /// Shows `text` in a toast.
    pub(in crate::ui) fn tell(&self, text: &str) {
        let toast = adw::Toast::builder().title(text).use_markup(false).build();
        self.toasts.add_toast(toast);
    }

    /// Explains in a dialog why something the author asked for did not happen.
    pub(in crate::ui) fn explain(&self, heading: &str, body: &str) {
        let dialog = adw::AlertDialog::new(Some(heading), Some(body));
        dialog.add_response("close", &pgettext("button", "_Close"));
        dialog.present(self.window.upgrade().as_ref());
    }

    /// Changes the shelves on disk and shows them. A refused change says why.
    pub(super) fn change_shelves(self: &Rc<Self>, change: impl FnOnce(&mut Shelves) -> Result<()>) {
        let books = self.shelf.shown.borrow().as_ref().map(super::Shown::books);
        let written = self
            .library
            .change_shelves(&books.unwrap_or_default(), change);
        self.refresh_library();
        if let Err(error) = written {
            self.tell(&message(&error));
        }
    }

    /// The shelves on screen, with the books on them.
    pub(super) fn shelves_on_screen(&self) -> Vec<Shelf> {
        self.shelf.arranged.borrow().clone()
    }

    pub(super) fn move_book(self: &Rc<Self>, id: Uuid, shelf: Uuid, place: ShelfPlace) {
        self.change_shelves(|shelves| shelves.place(id, shelf, place));
        self.shelf.focus_book(Some(id));
    }

    /// Moves book `id` one place along its shelf; at an end it stays.
    pub(super) fn step_book(self: &Rc<Self>, id: Uuid, step: Step) {
        let shelves = self.shelves_on_screen();
        let found = shelves.iter().find(|shelf| shelf.books.contains(&id));
        let place = found.and_then(|shelf| Some((shelf.id, stepped(&shelf.books, id, step)?)));
        if let Some((shelf, place)) = place {
            self.move_book(id, shelf, place);
        }
    }

    /// Moves book `id` to the end of the next shelf up or down.
    pub(super) fn step_shelf(self: &Rc<Self>, id: Uuid, step: Step) {
        let shelves = self.shelves_on_screen();
        let index = shelves.iter().position(|shelf| shelf.books.contains(&id));
        let next = index.and_then(|index| match step {
            Step::Back => index.checked_sub(1),
            Step::Forward => index.checked_add(1),
        });
        if let Some(shelf) = next.and_then(|next| shelves.get(next)) {
            self.move_book(id, shelf.id, ShelfPlace::End);
        }
    }

    fn ask_new_shelf(self: &Rc<Self>) {
        let words = RenameWords {
            field: pgettext("shelf", "Shelf name"),
            name: gettext("New Shelf"),
        };
        let weak = Rc::downgrade(self);
        let popover = RenamePopover::new(&self.shelf.add, &words, move |name| {
            if let (Some(state), Some(name)) = (weak.upgrade(), name) {
                state.add_shelf(&name);
            }
        });
        popover.present(None);
    }

    /// Adds a shelf of the pen name in use.
    fn add_shelf(self: &Rc<Self>, name: &str) {
        let mut added = None;
        self.change_shelves(|shelves| {
            added = Some(shelves.add_shelf(name)?);
            Ok(())
        });
        let Some(shelf) = added.filter(|_| self.has_pen_names()) else {
            return;
        };
        let shelves = self.library.shelves();
        let given = shelves.and_then(|own| self.library.give_shelf(shelf, own.author()));
        self.refresh_library();
        if let Err(error) = given {
            self.tell(&message(&error));
        }
    }

    /// Makes a copy of book `id`, which stands after it (LIB-04). The copy is made away
    /// from the main thread: a long book has many files.
    pub(super) fn duplicate_book(self: &Rc<Self>, id: Uuid) {
        let Some(details) = self.shelf.details_of(id) else {
            return;
        };
        let title = pgettext("book", "{title} (copy)").replace("{title}", &details.title);
        let (library, name) = (self.library.clone(), title.clone());
        let weak = Rc::downgrade(self);
        glib::spawn_future_local(async move {
            let made = gio::spawn_blocking(move || library.duplicate_book(id, &name)).await;
            let Some(state) = weak.upgrade() else {
                return;
            };
            match made {
                Ok(Ok(copy)) => state.show_copy(id, copy, &title),
                Ok(Err(error)) => state.tell(&message(&error)),
                Err(_) => state.tell(&gettext("The book was not duplicated")),
            }
        });
    }

    /// Puts `copy` after book `id` and says that it is there.
    fn show_copy(self: &Rc<Self>, id: Uuid, copy: Uuid, title: &str) {
        self.change_shelves(|shelves| {
            let mut all = shelves.all().iter();
            let Some(shelf) = all.find(|shelf| shelf.books.contains(&id)) else {
                return Ok(());
            };
            let at = shelf.books.iter().position(|book| *book == id);
            let next = at.and_then(|at| shelf.books.get(at + 1)).copied();
            let place = next.map_or(ShelfPlace::End, ShelfPlace::Before);
            shelves.place(copy, shelf.id, place)
        });
        self.shelf.focus_book(Some(copy));
        self.tell(&gettext("“{title}” is on the shelf").replace("{title}", title));
    }

    /// Asks for a new title of book `id` in a popover on its tile.
    pub(super) fn rename_book(self: &Rc<Self>, id: Uuid) {
        let (Some(tile), Some(title)) = (
            self.shelf.tile_button(id),
            self.shelf.details_of(id).map(|details| details.title),
        ) else {
            return;
        };
        let words = RenameWords {
            field: pgettext("book", "Book title"),
            name: gettext("Rename Book"),
        };
        let weak = Rc::downgrade(self);
        let popover = RenamePopover::new(&tile, &words, move |title| {
            // A blank title leaves the book as it is called.
            if let (Some(state), Some(title)) = (weak.upgrade(), title) {
                state.change_details(id, |details| details.title = title);
            }
        });
        popover.present(Some(&title));
    }

    /// Changes the details of book `id` on disk and shows them.
    pub(super) fn change_details(self: &Rc<Self>, id: Uuid, change: impl FnOnce(&mut BookDetails)) {
        let written = self.library.change_book_details(id, change);
        self.refresh_library();
        self.shelf.focus_book(Some(id));
        if let Err(error) = written {
            self.tell(&message(&error));
        }
    }

    /// Gives book `id` another picture, chosen by chance (COV-01).
    pub(super) fn draw_new_cover(self: &Rc<Self>, id: Uuid) {
        let seed = Uuid::new_v4().as_fields().0;
        self.change_details(id, |details| details.cover_seed = Some(seed));
    }
}

/// One place back or forward.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Step {
    Back,
    Forward,
}

/// Where `id` goes when it takes one step among `books`; `None` at an end.
fn stepped(books: &[Uuid], id: Uuid, step: Step) -> Option<ShelfPlace> {
    let index = books.iter().position(|book| *book == id)?;
    match step {
        Step::Back => index.checked_sub(1).map(|at| ShelfPlace::Before(books[at])),
        Step::Forward if index + 1 == books.len() => None,
        Step::Forward => Some(match books.get(index + 2) {
            Some(after) => ShelfPlace::Before(*after),
            None => ShelfPlace::End,
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_step_moves_past_one_neighbour_and_stops_at_the_ends() {
        let books: Vec<Uuid> = (1..=3).map(Uuid::from_u128).collect();
        let step = |book: usize, step| stepped(&books, books[book], step);
        assert_eq!(step(0, Step::Back), None);
        assert_eq!(step(1, Step::Back), Some(ShelfPlace::Before(books[0])));
        assert_eq!(step(0, Step::Forward), Some(ShelfPlace::Before(books[2])));
        assert_eq!(step(1, Step::Forward), Some(ShelfPlace::End));
        assert_eq!(step(2, Step::Forward), None);
        assert_eq!(stepped(&books, Uuid::nil(), Step::Back), None);
    }
}
