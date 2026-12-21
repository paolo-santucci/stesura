//! The library shelf: rows, book creation and opening, and save recovery.

use super::error_text::message;
use super::window::Workspace;
use super::{italian, library_text, tr, tr_message};
use adw::prelude::*;
use std::rc::Rc;
use stesura_core::storage::{BookState, LibraryListing};
use uuid::Uuid;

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
        while let Some(child) = self.list.first_child() {
            self.list.remove(&child);
        }
        let listing = match self.library.list() {
            Ok(listing) => listing,
            Err(error) => {
                self.library_status.set_text(tr_message(message(&error)));
                return;
            }
        };
        self.library_status.set_text(if is_empty_library(&listing) {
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
            self.list.append(&button);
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
            self.list.append(&row);
        }
    }

    pub(super) fn create_book(&self) {
        self.clear_recovery();
        let language = if italian() { "it-IT" } else { "en" };
        match self.library.create(&self.entry.text(), language) {
            Ok(book) => {
                self.entry.set_text("");
                if let Err(error) = self.enter_book(book) {
                    self.library_status.set_text(tr_message(message(&error)));
                }
            }
            Err(error) => self.library_status.set_text(tr_message(message(&error))),
        }
    }

    pub(super) fn open_book(&self, id: Uuid) {
        self.clear_recovery();
        match self.library.has_pending_save(id) {
            Ok(true) => {
                self.recovery_id.set(Some(id));
                self.library_status.set_text(tr(
                    "This book has an interrupted save. Review the recovery action below.",
                    "Questo libro ha un salvataggio interrotto. Verifica l'azione di recupero qui sotto.",
                ));
                self.recovery.set_visible(true);
                self.cancel_recovery.grab_focus();
                return;
            }
            Ok(false) => {}
            Err(error) => {
                self.library_status.set_text(tr_message(message(&error)));
                return;
            }
        }
        match self.library.load(id).and_then(|book| self.enter_book(book)) {
            Ok(()) => {}
            Err(error) => self.library_status.set_text(tr_message(message(&error))),
        }
    }

    fn clear_recovery(&self) {
        self.recovery_id.set(None);
        self.recovery.set_visible(false);
    }

    pub(super) fn cancel_pending_recovery(&self) {
        self.clear_recovery();
        self.library_status.set_text(tr(
            "Recovery postponed. The book and recovery record have not been changed.",
            "Recupero rinviato. Il libro e il registro di recupero non sono stati modificati.",
        ));
        self.entry.grab_focus();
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
                self.library_status
                    .set_text(&library_text::recovery_text(outcome));
                self.entry.grab_focus();
            }
            Err(error) => {
                self.library_status.set_text(&format!(
                    "{}: {}",
                    tr(
                        "Recovery stopped. The recovery record is retained",
                        "Recupero interrotto. Il registro di recupero è conservato"
                    ),
                    tr_message(message(&error)),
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
