//! A shelf bound into one book: binding, unbinding and the volume that stands before its
//! books (BND-01, mockups 66 and 67). Its pages and choices are in
//! [`volume_dialog`](super::volume_dialog).

use std::rc::Rc;

use gettextrs::{gettext, pgettext};
use gtk::gio;
use gtk::prelude::*;
use stesura_core::storage::{BookState, ListedBook, Volume, VolumeName};
use uuid::Uuid;

use super::pen_names::books_label;
use super::shelf_export::Source;
use super::tile::{self, Face, Tile};
use super::{keys, shelf_name};
use crate::ui::corner_status::words_label;
use crate::ui::cover::Cover;
use crate::ui::error_text::message;
use crate::ui::i18n;
use crate::ui::window::Workspace;

/// A volume on the shelf: its choices, and its title and author as those of a book.
#[derive(Clone, PartialEq)]
pub(super) struct Bound {
    pub(super) volume: Volume,
    pub(super) pages: ListedBook,
}

/// A command on the volume with that identifier.
type VolumeCommand = fn(&Rc<Workspace>, Uuid);

/// The line under the title: `3 books, 131,592 words`.
pub(in crate::ui) fn summary(books: usize, words: Option<u64>) -> String {
    let books = books_label(books);
    let Some(words) = words else {
        return books;
    };
    pgettext("bound shelf", "{books}, {words}")
        .replace("{books}", &books)
        .replace("{words}", &words_label(words))
}

/// The tile of `bound`, which binds `books`.
pub(super) fn tile(state: &Rc<Workspace>, bound: &Bound, books: &[Uuid], cover: &Cover) -> Tile {
    let id = bound.volume.id;
    let book = &bound.pages.manifest.book;
    let author = book.author.clone().unwrap_or_default();
    let spoken = gettext("{title}, bound shelf").replace("{title}", &book.title);
    let Face {
        button,
        awaited,
        words,
        ..
    } = tile::face(cover, &book.title, &spoken);
    button.add_css_class("bound");
    button.set_widget_name("volume-tile");
    if bound.pages.state == BookState::RecoveryPending {
        words.set_label(&tile::recovery_required());
    } else {
        let count = books.len();
        words.set_label(&summary(count, None));
        state
            .shelf
            .words
            .follow(&words, books, move |label, words| {
                label.set_label(&summary(count, Some(words)));
            });
    }
    let weak = Rc::downgrade(state);
    button.connect_clicked(move |_| {
        if let Some(state) = weak.upgrade() {
            state.open_volume(id);
        }
    });
    button.insert_action_group("volume", Some(&actions(state, id)));
    let has_books = !books.is_empty();
    tile::add_menu(state, &button, move |_| menu(has_books));
    Tile {
        id,
        shelf: bound.volume.shelf,
        button,
        awaited,
        words: None,
        search_text: format!("{} {author}", book.title).to_lowercase(),
    }
}

fn actions(state: &Rc<Workspace>, id: Uuid) -> gio::SimpleActionGroup {
    let group = gio::SimpleActionGroup::new();
    let commands: [(&str, VolumeCommand); 4] = [
        ("open", Workspace::open_volume),
        ("new-cover", Workspace::draw_volume_cover),
        ("export", Workspace::export_volume),
        ("unbind", Workspace::unbind),
    ];
    for (name, run) in commands {
        let action = gio::SimpleAction::new(name, None);
        let weak = Rc::downgrade(state);
        action.connect_activate(move |_, _| {
            if let Some(state) = weak.upgrade() {
                run(&state, id);
            }
        });
        group.add_action(&action);
    }
    group
}

fn menu(has_books: bool) -> gio::Menu {
    let entry = keys::menu_item;
    let menu = gio::Menu::new();
    let mut sections = vec![
        entry(&pgettext("book", "Open"), "volume.open"),
        entry(&gettext("New Cover"), "volume.new-cover"),
    ];
    if has_books {
        sections.push(entry(&gettext("Export…"), "volume.export"));
    }
    sections.push(entry(&gettext("Unbind"), "volume.unbind"));
    for item in sections {
        menu.append_section(None, &tile::section(&[item]));
    }
    menu
}

impl Workspace {
    /// The volume `id` as the shelf shows it.
    pub(super) fn bound(&self, id: Uuid) -> Option<Bound> {
        let shown = self.shelf.shown.borrow();
        let mut volumes = shown.as_ref()?.volumes.iter();
        volumes.find(|bound| bound.volume.id == id).cloned()
    }

    /// The books of the shelf of `volume` that it binds, in their order.
    pub(in crate::ui) fn books_of(&self, volume: &Volume) -> Vec<Uuid> {
        let shelves = self.shelf.arranged.borrow();
        let shelf = shelves.iter().find(|shelf| shelf.id == volume.shelf);
        let shown = self.shelf.shown.borrow();
        let own = shelf.zip(shown.as_ref());
        own.map(|(shelf, shown)| shown.bindable(&shelf.books))
            .unwrap_or_default()
    }

    /// Binds shelf `id`, or binds it again with the pages it had. No book is touched.
    pub(super) fn bind_shelf(self: &Rc<Self>, id: Uuid) {
        let shelves = self.shelves_on_screen();
        let Some(shelf) = shelves.iter().find(|shelf| shelf.id == id) else {
            return;
        };
        let title = shelf_name(shelf);
        let first = shelf.books.first();
        let language = first.and_then(|book| Some(self.shelf.details_of(*book)?.language));
        let author = {
            let shown = self.shelf.shown.borrow();
            let shelves = shown.as_ref().map(|shown| &shown.shelves);
            shelves.and_then(|shelves| shelves.author().map(str::to_owned))
        };
        let bound = self.library.bind_shelf(
            id,
            VolumeName {
                title: &title,
                author: author.as_deref(),
                language: &language.unwrap_or_else(i18n::book_language),
            },
        );
        self.refresh_library();
        match bound {
            Ok(volume) => self.shelf.focus_book(Some(volume.id)),
            Err(error) => self.tell(&message(&error)),
        }
    }

    /// Leaves the books of volume `id` as they always were, and offers Undo.
    pub(super) fn unbind(self: &Rc<Self>, id: Uuid) {
        let Some(bound) = self.bound(id) else {
            return;
        };
        let first = self.books_of(&bound.volume).first().copied();
        let written = self
            .library
            .change_volume(id, |volume| volume.is_bound = false);
        self.refresh_library();
        self.shelf.focus_book(first);
        if let Err(error) = written {
            self.tell(&message(&error));
            return;
        }
        let title = pgettext("toast", "“{title}” unbound")
            .replace("{title}", &bound.pages.manifest.book.title);
        let toast = adw::Toast::builder()
            .title(title)
            .use_markup(false)
            .button_label(gettext("Undo"))
            .build();
        let (weak, shelf) = (Rc::downgrade(self), bound.volume.shelf);
        toast.connect_button_clicked(move |_| {
            if let Some(state) = weak.upgrade() {
                state.bind_shelf(shelf);
            }
        });
        self.toasts.add_toast(toast);
    }

    fn draw_volume_cover(self: &Rc<Self>, id: Uuid) {
        let seed = Uuid::new_v4().as_fields().0;
        let pages = self.library.volume_pages();
        let written = pages.change_book_details(id, |book| book.cover_seed = Some(seed));
        self.refresh_library();
        self.shelf.focus_book(Some(id));
        if let Err(error) = written {
            self.tell(&message(&error));
        }
    }

    pub(super) fn export_volume(self: &Rc<Self>, id: Uuid) {
        if let Some(bound) = self.bound(id) {
            let books = self.books_of(&bound.volume);
            self.export_from_shelf(Source::Volume(bound.volume, books));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::summary;

    #[test]
    fn a_volume_says_its_books_and_their_words_once_they_are_counted() {
        assert_eq!(summary(3, None), "3 books");
        assert_eq!(summary(3, Some(131_592)), "3 books, 131,592 words");
        assert_eq!(summary(1, Some(1)), "1 book, 1 word");
    }
}
