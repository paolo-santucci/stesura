//! First application vertical slice: library, continuous editor and durable save.
//! The specialized paginated widget remains a separately tested spike.

use adw::prelude::*;
use error_text::{message, Message};
use gtk::{gdk, gio, glib};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;
use stesura_core::storage::{BookState, Library, LibraryListing, OpenedBook};
use uuid::Uuid;

mod error_text;
mod failure_smoke;
mod library_text;
mod projected_action;
mod projected_group_smoke;

const APP_ID: &str = "io.github.paolo_santucci.Stesura";

fn italian() -> bool {
    glib::language_names()
        .first()
        .is_some_and(|language| language.starts_with("it"))
}

fn tr(english: &'static str, italian_text: &'static str) -> &'static str {
    if italian() {
        italian_text
    } else {
        english
    }
}

fn tr_message(message: Message) -> &'static str {
    tr(message.english, message.italian)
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

struct Workspace {
    library: Library,
    current: RefCell<Option<OpenedBook>>,
    pending: RefCell<Option<glib::SourceId>>,
    stack: gtk::Stack,
    title: adw::WindowTitle,
    list: gtk::Box,
    entry: gtk::Entry,
    library_status: gtk::Label,
    recovery_id: Cell<Option<Uuid>>,
    recovery: gtk::Box,
    confirm_recovery: gtk::Button,
    cancel_recovery: gtk::Button,
    editor_status: gtk::Label,
    retry: gtk::Button,
    editor: gtk::TextView,
}

impl Workspace {
    fn refresh_library(self: &Rc<Self>) {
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

    fn create_book(&self) {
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

    fn open_book(&self, id: Uuid) {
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

    fn cancel_pending_recovery(&self) {
        self.clear_recovery();
        self.library_status.set_text(tr(
            "Recovery postponed. The book and recovery record have not been changed.",
            "Recupero rinviato. Il libro e il registro di recupero non sono stati modificati.",
        ));
        self.entry.grab_focus();
    }

    fn recover_selected(self: &Rc<Self>) {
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

    fn enter_book(&self, book: OpenedBook) -> stesura_core::Result<()> {
        let prose = book.prose()?;
        let title = book.manifest.book.title.clone();
        let buffer = self.editor.buffer();
        buffer.set_enable_undo(false);
        buffer.set_text(&prose);
        buffer.set_enable_undo(true);
        buffer.place_cursor(&buffer.start_iter());
        buffer.set_modified(false);
        self.title.set_title(&title);
        self.title.set_subtitle("");
        *self.current.borrow_mut() = Some(book);
        self.stack.set_visible_child_name("manuscript");
        self.update_status(&prose);
        self.editor.grab_focus();
        Ok(())
    }

    fn update_status(&self, prose: &str) {
        self.editor_status.set_text(&format!(
            "{} {} · {}",
            prose.split_whitespace().count(),
            tr("words", "parole"),
            tr("Saved", "Salvato"),
        ));
        self.retry.set_visible(false);
    }

    fn schedule(self: &Rc<Self>) {
        if self.current.borrow().is_none() {
            return;
        }
        if let Some(id) = self.pending.borrow_mut().take() {
            id.remove();
        }
        self.editor_status
            .set_text(tr("Unsaved changes", "Modifiche da salvare"));
        let weak = Rc::downgrade(self);
        let id = glib::timeout_add_local_once(Duration::from_millis(800), move || {
            if let Some(state) = weak.upgrade() {
                state.pending.borrow_mut().take();
                state.flush();
            }
        });
        *self.pending.borrow_mut() = Some(id);
    }

    fn flush(&self) -> bool {
        if let Some(id) = self.pending.borrow_mut().take() {
            id.remove();
        }
        let buffer = self.editor.buffer();
        let mut current = self.current.borrow_mut();
        let Some(book) = current.as_mut() else {
            return true;
        };
        let text = buffer.text(&buffer.start_iter(), &buffer.end_iter(), true);
        match self.library.save(book, &text) {
            Ok(()) => {
                buffer.set_modified(false);
                self.update_status(&text);
                true
            }
            Err(error) => {
                self.editor_status.set_text(&format!(
                    "{}: {}",
                    tr("Not saved", "Non salvato"),
                    tr_message(message(&error)),
                ));
                self.retry.set_visible(true);
                false
            }
        }
    }

    fn shelf(self: &Rc<Self>) {
        if !self.flush() {
            return;
        }
        self.current.borrow_mut().take();
        self.editor.buffer().set_text("");
        self.title.set_title("Stesura");
        self.title.set_subtitle(tr("Library", "Libreria"));
        self.refresh_library();
        self.stack.set_visible_child_name("library");
        self.entry.grab_focus();
    }
}

fn install_style() {
    let css = gtk::CssProvider::new();
    css.load_from_string("textview.manuscript { font-family: serif; font-size: 18px; }");
    if let Some(display) = gdk::Display::default() {
        gtk::style_context_add_provider_for_display(
            &display,
            &css,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }
}

fn margin(widget: &impl IsA<gtk::Widget>, value: i32) {
    widget.set_margin_start(value);
    widget.set_margin_end(value);
    widget.set_margin_top(value);
    widget.set_margin_bottom(value);
}

fn build_window(
    app: &adw::Application,
    library: Library,
) -> (adw::ApplicationWindow, Rc<Workspace>) {
    install_style();
    let title = adw::WindowTitle::new("Stesura", tr("Library", "Libreria"));
    let header = adw::HeaderBar::new();
    header.set_title_widget(Some(&title));

    let list = gtk::Box::new(gtk::Orientation::Vertical, 6);
    let entry = gtk::Entry::new();
    entry.set_placeholder_text(Some(tr("Book title", "Titolo del libro")));
    entry.update_property(&[gtk::accessible::Property::Label(tr(
        "Book title",
        "Titolo del libro",
    ))]);
    let create = gtk::Button::with_mnemonic(tr("_New book", "_Nuovo libro"));
    create.add_css_class("suggested-action");
    let library_status = gtk::Label::new(None);
    library_status.set_wrap(true);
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
    let shelf = gtk::Box::new(gtk::Orientation::Vertical, 12);
    margin(&shelf, 24);
    let shelf_heading = gtk::Label::new(Some(tr("Your books", "I tuoi libri")));
    shelf_heading.add_css_class("title-1");
    shelf.append(&shelf_heading);
    shelf.append(&entry);
    shelf.append(&create);
    shelf.append(&library_status);
    shelf.append(&recovery);
    shelf.append(&list);
    let library_scroll = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .child(&shelf)
        .build();
    let library_page = adw::Clamp::builder()
        .maximum_size(560)
        .child(&library_scroll)
        .build();

    let buffer = gtk::TextBuffer::new(None::<&gtk::TextTagTable>);
    buffer.set_enable_undo(true);
    let editor = gtk::TextView::builder()
        .buffer(&buffer)
        .wrap_mode(gtk::WrapMode::WordChar)
        .left_margin(44)
        .right_margin(44)
        .top_margin(36)
        .bottom_margin(36)
        .pixels_below_lines(10)
        .accepts_tab(false)
        .vexpand(true)
        .build();
    editor.add_css_class("manuscript");
    editor.update_property(&[gtk::accessible::Property::Label(tr(
        "Manuscript",
        "Manoscritto",
    ))]);
    let editor_scroll = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vexpand(true)
        .child(&editor)
        .build();
    let clamp = adw::Clamp::builder()
        .maximum_size(720)
        .child(&editor_scroll)
        .vexpand(true)
        .build();
    let editor_status = gtk::Label::new(None);
    editor_status.set_wrap(true);
    editor_status.set_hexpand(true);
    editor_status.set_xalign(1.0);
    let retry = gtk::Button::with_label(tr("Retry save", "Riprova salvataggio"));
    retry.set_visible(false);
    let back = gtk::Button::with_mnemonic(tr("_Library", "_Libreria"));
    let footer = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    margin(&footer, 6);
    footer.append(&back);
    footer.append(&retry);
    footer.append(&editor_status);
    let manuscript = gtk::Box::new(gtk::Orientation::Vertical, 0);
    manuscript.append(&clamp);
    manuscript.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
    manuscript.append(&footer);
    let stack = gtk::Stack::new();
    stack.add_named(&library_page, Some("library"));
    stack.add_named(&manuscript, Some("manuscript"));
    stack.set_visible_child_name("library");
    stack.set_vexpand(true);
    let layout = gtk::Box::new(gtk::Orientation::Vertical, 0);
    layout.append(&header);
    layout.append(&stack);
    let window = adw::ApplicationWindow::builder()
        .application(app)
        .title("Stesura")
        .default_width(1000)
        .default_height(760)
        .build();
    window.set_content(Some(&layout));

    let state = Rc::new(Workspace {
        library,
        current: RefCell::new(None),
        pending: RefCell::new(None),
        stack,
        title,
        list,
        entry,
        library_status,
        recovery_id: Cell::new(None),
        recovery,
        confirm_recovery,
        cancel_recovery,
        editor_status,
        retry,
        editor,
    });
    let weak = Rc::downgrade(&state);
    create.connect_clicked(move |_| {
        if let Some(state) = weak.upgrade() {
            state.create_book();
        }
    });
    let weak = Rc::downgrade(&state);
    state.confirm_recovery.connect_clicked(move |_| {
        if let Some(state) = weak.upgrade() {
            state.recover_selected();
        }
    });
    let weak = Rc::downgrade(&state);
    state.cancel_recovery.connect_clicked(move |_| {
        if let Some(state) = weak.upgrade() {
            state.cancel_pending_recovery();
        }
    });
    let weak = Rc::downgrade(&state);
    state.entry.connect_activate(move |_| {
        if let Some(state) = weak.upgrade() {
            state.create_book();
        }
    });
    let weak = Rc::downgrade(&state);
    back.connect_clicked(move |_| {
        if let Some(state) = weak.upgrade() {
            state.shelf();
        }
    });
    let weak = Rc::downgrade(&state);
    state.retry.connect_clicked(move |_| {
        if let Some(state) = weak.upgrade() {
            state.flush();
        }
    });
    let weak = Rc::downgrade(&state);
    buffer.connect_changed(move |_| {
        if let Some(state) = weak.upgrade() {
            state.schedule();
        }
    });

    let action = gio::SimpleAction::new("library", None);
    let weak = Rc::downgrade(&state);
    action.connect_activate(move |_, _| {
        if let Some(state) = weak.upgrade() {
            state.shelf();
        }
    });
    window.add_action(&action);
    app.set_accels_for_action("win.library", &["<Alt>Left"]);
    let owner = state.clone();
    window.connect_close_request(move |_| {
        if owner.flush() {
            glib::Propagation::Proceed
        } else {
            owner.retry.grab_focus();
            glib::Propagation::Stop
        }
    });
    state.refresh_library();
    window.present();
    state.entry.grab_focus();
    (window, state)
}

pub fn run() -> Result<(), Box<dyn std::error::Error>> {
    // Separate development data from any future stable application data.
    let root = glib::user_data_dir()
        .join("stesura-development")
        .join("library");
    let app = adw::Application::builder().application_id(APP_ID).build();
    app.connect_activate(move |app| {
        if let Some(window) = app.active_window() {
            window.present();
            return;
        }
        match Library::open(&root) {
            Ok(library) => {
                build_window(app, library);
            }
            Err(error) => {
                let label = gtk::Label::new(Some(&format!(
                    "{}: {}",
                    tr("Cannot open library", "Impossibile aprire la libreria"),
                    tr_message(message(&error)),
                )));
                label.set_wrap(true);
                margin(&label, 24);
                let window = adw::ApplicationWindow::builder()
                    .application(app)
                    .title("Stesura")
                    .default_width(480)
                    .default_height(200)
                    .build();
                window.set_content(Some(&label));
                window.present();
            }
        }
    });
    app.run_with_args(&["stesura"]);
    Ok(())
}

pub fn smoke() -> Result<(), Box<dyn std::error::Error>> {
    adw::init()?;
    let root = tempfile::tempdir()?;
    let app = adw::Application::builder()
        .application_id("io.github.paolo_santucci.Stesura.Smoke")
        .flags(gio::ApplicationFlags::NON_UNIQUE)
        .build();
    app.register(None::<&gio::Cancellable>)?;
    let (window, state) = build_window(&app, Library::open(root.path())?);
    state.entry.set_text("Il ponte");
    state.create_book();
    assert_eq!(
        state.stack.visible_child_name().as_deref(),
        Some("manuscript")
    );
    let id = state.current.borrow().as_ref().unwrap().manifest.book.id;
    let buffer = state.editor.buffer();
    let prose = "Elisa arrivò.\n«Sono qui». 🌱";
    buffer.begin_user_action();
    buffer.insert_at_cursor(prose);
    buffer.end_user_action();
    assert!(state.flush());
    state.shelf();
    assert_eq!(state.stack.visible_child_name().as_deref(), Some("library"));
    state.open_book(id);
    assert_eq!(
        buffer.text(&buffer.start_iter(), &buffer.end_iter(), true),
        prose
    );
    assert_eq!(Library::open(root.path())?.load(id)?.prose()?, prose);
    state.shelf();
    failure_smoke::run(&app)?;
    recovery_smoke(&state, root.path(), id)?;
    projected_group_smoke::run(&state.library)?;
    window.close();
    println!("Application smoke: create, native buffer, save, shelf, reopen, exact UTF-8");
    Ok(())
}

/// Synthetic on-disk fixture uses the actual versioned journal wire format.
/// No test-only recovery bypass is exposed by the storage API.
fn recovery_smoke(
    state: &Rc<Workspace>,
    root: &std::path::Path,
    id: Uuid,
) -> Result<(), Box<dyn std::error::Error>> {
    use serde::Serialize;
    use std::fs;
    use stesura_core::storage::Manifest;

    #[derive(Serialize)]
    struct Intent<'a> {
        version: u32,
        manifest: &'a Manifest,
        chapters: Vec<Write>,
    }

    #[derive(Serialize)]
    struct Write {
        id: Uuid,
        before: String,
        after: String,
    }

    let book = state.library.load(id)?;
    let chapter = book.manifest.chapters[0].id;
    let directory = root.join("books").join(id.to_string());
    let chapter_path = directory.join(&book.manifest.chapters[0].file);
    let before = fs::read_to_string(&chapter_path)?;
    // Legacy fixture: TASK-44 rewrites this smoke against the generalised journal.
    let after = "Recuperato. 🌱\n".to_owned();
    let journal = directory.join(".pending-save.toml");
    let source = toml::to_string(&Intent {
        version: 1,
        manifest: &book.manifest,
        chapters: vec![Write {
            id: chapter,
            before: before.clone(),
            after: after.clone(),
        }],
    })?;
    fs::write(&journal, &source)?;

    state.open_book(id);
    assert!(state.recovery.is_visible());
    assert_eq!(state.recovery_id.get(), Some(id));
    assert!(state.current.borrow().is_none());
    state.cancel_recovery.emit_clicked();
    assert!(!state.recovery.is_visible());
    assert_eq!(fs::read_to_string(&journal)?, source);
    assert_eq!(fs::read_to_string(&chapter_path)?, before);

    state.open_book(id);
    fs::write(&chapter_path, "external")?;
    state.confirm_recovery.emit_clicked();
    assert!(state.recovery.is_visible());
    assert_eq!(fs::read_to_string(&chapter_path)?, "external");
    assert_eq!(fs::read_to_string(&journal)?, source);
    assert!(state.current.borrow().is_none());
    assert_eq!(
        state.library_status.text(),
        format!(
            "{}: {}",
            tr(
                "Recovery stopped. The recovery record is retained",
                "Recupero interrotto. Il registro di recupero è conservato"
            ),
            tr(
                "Book changed externally. Save stopped; copy your unsaved text before leaving.",
                "Il libro è stato modificato esternamente. Salvataggio interrotto: copia il testo non salvato prima di uscire."
            ),
        )
    );

    // Restore only the synthetic fixture to exercise a recoverable intent.
    fs::write(&chapter_path, &before)?;
    state.confirm_recovery.emit_clicked();
    assert!(!state.recovery.is_visible());
    assert!(!state.library.has_pending_save(id)?);
    assert_eq!(fs::read_to_string(&chapter_path)?, after);
    state.open_book(id);
    assert_eq!(
        state.editor.buffer().text(
            &state.editor.buffer().start_iter(),
            &state.editor.buffer().end_iter(),
            true
        ),
        "Recuperato. 🌱"
    );
    println!("Recovery UI smoke: explicit confirmation, cancel, conflict retention, successful replay and reopen");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use stesura_core::storage::{DamageReason, DamagedBook, ListedBook};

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
