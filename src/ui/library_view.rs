//! The library shelf: rows, book creation and opening, and save recovery.

use super::error_text::message;
use super::style::margin;
use super::window::Workspace;
use super::{italian, library_text, tr};
use adw::prelude::*;
use std::rc::Rc;
use stesura_core::storage::{BookState, LibraryListing};
use uuid::Uuid;

/// The widgets of the library shelf that the workspace updates or connects.
pub(super) struct ShelfWidgets {
    pub(super) entry: gtk::Entry,
    pub(super) create: gtk::Button,
    pub(super) list: gtk::Box,
    pub(super) status: gtk::Label,
    pub(super) recovery: gtk::Box,
    pub(super) confirm_recovery: gtk::Button,
    pub(super) cancel_recovery: gtk::Button,
}

impl ShelfWidgets {
    /// Builds the shelf and returns it with the page that shows it. Signals are
    /// connected by the window composition, which owns the workspace.
    pub(super) fn build() -> (Self, adw::Clamp) {
        let list = gtk::Box::new(gtk::Orientation::Vertical, 6);
        let entry = gtk::Entry::new();
        entry.set_placeholder_text(Some(tr("Book title", "Titolo del libro")));
        entry.update_property(&[gtk::accessible::Property::Label(tr(
            "Book title",
            "Titolo del libro",
        ))]);
        let create = gtk::Button::with_mnemonic(tr("_New book", "_Nuovo libro"));
        create.add_css_class("suggested-action");
        let status = gtk::Label::new(None);
        status.set_wrap(true);
        let (recovery, cancel_recovery, confirm_recovery) = recovery_prompt();
        let shelf = gtk::Box::new(gtk::Orientation::Vertical, 12);
        margin(&shelf, 24);
        let shelf_heading = gtk::Label::new(Some(tr("Your books", "I tuoi libri")));
        shelf_heading.add_css_class("title-1");
        shelf.append(&shelf_heading);
        shelf.append(&entry);
        shelf.append(&create);
        shelf.append(&status);
        shelf.append(&recovery);
        shelf.append(&list);
        let library_scroll = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .child(&shelf)
            .build();
        let page = adw::Clamp::builder()
            .maximum_size(560)
            .child(&library_scroll)
            .build();
        let widgets = Self {
            entry,
            create,
            list,
            status,
            recovery,
            confirm_recovery,
            cancel_recovery,
        };
        (widgets, page)
    }
}

/// The hidden in-place recovery prompt: the box, its Cancel button and its
/// Recover button.
fn recovery_prompt() -> (gtk::Box, gtk::Button, gtk::Button) {
    let recovery = gtk::Box::new(gtk::Orientation::Vertical, 6);
    let explanation = gtk::Label::new(Some(tr(
        "Finish the recorded save? Recovery stops if conflicting changes are detected. You can cancel without changing the book.",
        "Completare il salvataggio registrato? Il recupero si interrompe se rileva modifiche in conflitto. Puoi annullare senza modificare il libro.",
    )));
    explanation.set_wrap(true);
    explanation.set_xalign(0.0);
    recovery.append(&explanation);
    let recovery_actions = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    recovery_actions.set_halign(gtk::Align::End);
    let cancel_recovery = gtk::Button::with_mnemonic(tr("_Cancel", "_Annulla"));
    let confirm_recovery = gtk::Button::with_mnemonic(tr("_Recover save", "_Recupera salvataggio"));
    recovery_actions.append(&cancel_recovery);
    recovery_actions.append(&confirm_recovery);
    recovery.append(&recovery_actions);
    recovery.set_visible(false);
    (recovery, cancel_recovery, confirm_recovery)
}

/// How one row of the library list behaves (FR-25, FR-26, FR-27).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RowKind {
    /// A button that opens the book.
    Open,
    /// A button that starts the in-place recovery prompt; the book is not damaged.
    Recover,
    /// A focusable label without an action: the directory cannot be listed.
    Damaged,
}

/// Decides the kind of every row, in display order: listed books first, then
/// damaged directories. Pure so that the decision is tested without GTK.
fn row_kinds(listing: &LibraryListing) -> Vec<RowKind> {
    let listed = listing.books.iter().map(|book| match book.state {
        BookState::Openable => RowKind::Open,
        BookState::RecoveryPending => RowKind::Recover,
    });
    let damaged = listing.damaged.iter().map(|_| RowKind::Damaged);
    listed.chain(damaged).collect()
}

/// True only when the library holds neither a book nor a damaged directory. A
/// library with damaged rows only shows them, not the invitation to create a
/// first book (EC-03).
fn is_empty_library(listing: &LibraryListing) -> bool {
    listing.books.is_empty() && listing.damaged.is_empty()
}
impl Workspace {
    pub(super) fn refresh_library(self: &Rc<Self>) {
        while let Some(child) = self.shelf.list.first_child() {
            self.shelf.list.remove(&child);
        }
        let listing = match self.library.list() {
            Ok(listing) => listing,
            Err(error) => {
                self.shelf.status.set_text(&message(&error));
                return;
            }
        };
        self.shelf.status.set_text(if is_empty_library(&listing) {
            tr("Create your first book.", "Crea il tuo primo libro.")
        } else {
            ""
        });
        // Rows follow `row_kinds`: listed books first, then damaged directories.
        let kinds = row_kinds(&listing);
        for (book, kind) in listing.books.iter().zip(&kinds) {
            let id = book.manifest.book.id;
            let label = match kind {
                RowKind::Recover => format!(
                    "{} · {}",
                    book.manifest.book.title,
                    tr("Recovery required", "Recupero necessario")
                ),
                RowKind::Open | RowKind::Damaged => book.manifest.book.title.clone(),
            };
            let button = gtk::Button::with_label(&label);
            button.set_halign(gtk::Align::Fill);
            let weak = Rc::downgrade(self);
            button.connect_clicked(move |_| {
                if let Some(state) = weak.upgrade() {
                    // `open_book` starts the recovery prompt for a pending save.
                    state.open_book(id);
                }
            });
            self.shelf.list.append(&button);
        }
        for (damaged, _) in listing
            .damaged
            .iter()
            .zip(kinds.iter().skip(listing.books.len()))
        {
            let text = library_text::damage_text(damaged.id, damaged.reason);
            let row = gtk::Label::new(Some(&text));
            row.set_wrap(true);
            row.set_xalign(0.0);
            row.set_focusable(true);
            row.update_property(&[gtk::accessible::Property::Label(&text)]);
            self.shelf.list.append(&row);
        }
    }

    pub(super) fn create_book(&self) {
        self.clear_recovery();
        let language = if italian() { "it-IT" } else { "en" };
        match self.library.create(&self.shelf.entry.text(), language) {
            Ok(book) => {
                self.shelf.entry.set_text("");
                if let Err(error) = self.enter_book(book) {
                    self.shelf.status.set_text(&message(&error));
                }
            }
            Err(error) => self.shelf.status.set_text(&message(&error)),
        }
    }

    pub(super) fn open_book(&self, id: Uuid) {
        self.clear_recovery();
        match self.library.has_pending_save(id) {
            Ok(true) => {
                self.recovery_id.set(Some(id));
                self.shelf.status.set_text(tr(
                    "This book has an interrupted save. Review the recovery action below.",
                    "Questo libro ha un salvataggio interrotto. Verifica l'azione di recupero qui sotto.",
                ));
                self.shelf.recovery.set_visible(true);
                self.shelf.cancel_recovery.grab_focus();
                return;
            }
            Ok(false) => {}
            Err(error) => {
                self.shelf.status.set_text(&message(&error));
                return;
            }
        }
        match self.library.load(id).and_then(|book| self.enter_book(book)) {
            Ok(()) => {}
            Err(error) => self.shelf.status.set_text(&message(&error)),
        }
    }

    fn clear_recovery(&self) {
        self.recovery_id.set(None);
        self.shelf.recovery.set_visible(false);
    }

    pub(super) fn cancel_pending_recovery(&self) {
        self.clear_recovery();
        self.shelf.status.set_text(tr(
            "Recovery postponed. The book and recovery record have not been changed.",
            "Recupero rinviato. Il libro e il registro di recupero non sono stati modificati.",
        ));
        self.shelf.entry.grab_focus();
    }

    pub(super) fn recover_selected(self: &Rc<Self>) {
        if self.current.borrow().is_some() {
            return;
        }
        let Some(id) = self.recovery_id.get() else {
            return;
        };
        match self.library.recover_pending(id) {
            Ok(outcome) => {
                self.clear_recovery();
                self.refresh_library();
                // `recovery_text` words every `RecoveryOutcome` variant, with no wildcard.
                self.shelf
                    .status
                    .set_text(&library_text::recovery_text(outcome));
                self.shelf.entry.grab_focus();
            }
            Err(error) => {
                self.shelf.status.set_text(&format!(
                    "{}: {}",
                    tr(
                        "Recovery stopped. The recovery record is retained",
                        "Recupero interrotto. Il registro di recupero è conservato"
                    ),
                    message(&error),
                ));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use stesura_core::storage::{DamageReason, DamagedBook, Library, ListedBook};

    fn listed(state: BookState) -> ListedBook {
        let root = tempfile::tempdir().unwrap();
        let library = Library::open(root.path()).unwrap();
        let manifest = library.create("Libro", "it-IT").unwrap().manifest;
        ListedBook { manifest, state }
    }

    fn damaged() -> DamagedBook {
        DamagedBook {
            id: Uuid::nil(),
            reason: DamageReason::InvalidManifest,
        }
    }

    #[test]
    fn openable_and_recoverable_rows_are_buttons_and_damaged_rows_are_labels() {
        let listing = LibraryListing {
            books: vec![
                listed(BookState::Openable),
                listed(BookState::RecoveryPending),
            ],
            damaged: vec![damaged()],
        };

        assert_eq!(
            row_kinds(&listing),
            [RowKind::Open, RowKind::Recover, RowKind::Damaged]
        );
        assert!(!is_empty_library(&listing));
    }

    #[test]
    fn all_damaged_library_shows_only_damaged_rows_and_no_empty_text() {
        let listing = LibraryListing {
            books: Vec::new(),
            damaged: vec![damaged(), damaged()],
        };

        assert_eq!(row_kinds(&listing), [RowKind::Damaged, RowKind::Damaged]);
        assert!(!is_empty_library(&listing));
    }

    #[test]
    fn library_without_any_directory_is_empty() {
        let listing = LibraryListing {
            books: Vec::new(),
            damaged: Vec::new(),
        };

        assert!(row_kinds(&listing).is_empty());
        assert!(is_empty_library(&listing));
    }
}
