//! Failure paths of the live GUI on a synthetic library of their own: each one
//! must show only its translated pair and keep its protective behaviour. Prints
//! nothing, so the smoke output lines stay as they are.

use crate::ui::window::{build_window, Workspace};
use crate::ui::{library_text, tr};
use adw::prelude::*;
use std::fs;
use std::path::Path;
use std::rc::Rc;
use stesura_core::storage::{DamageReason, Library, RecoveryOutcome};
use uuid::Uuid;

pub(super) fn run(app: &adw::Application) -> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::tempdir()?;
    let (window, state) = build_window(app, Library::open(root.path())?);
    assert_status(
        &state,
        tr("Create your first book.", "Crea il tuo primo libro."),
    );
    rejects_blank_title(&state);
    keeps_text_on_external_change(&state, root.path())?;
    refuses_two_chapters(&state)?;
    reports_missing_chapter_file(&state, root.path())?;
    reports_corrupt_journal(&state, root.path())?;
    window.close();
    lists_damaged_and_recoverable_books(app)?;
    Ok(())
}

fn assert_status(state: &Workspace, expected: &str) {
    assert_eq!(state.shelf.status.text(), expected);
}

fn assert_not_entered(state: &Workspace) {
    assert!(state.current.borrow().is_none());
    assert_eq!(state.stack.visible_child_name().as_deref(), Some("library"));
}

fn book_directory(root: &Path, id: Uuid) -> std::path::PathBuf {
    root.join("books").join(id.to_string())
}

fn rejects_blank_title(state: &Rc<Workspace>) {
    state.shelf.entry.set_text("   ");
    state.create_book();
    assert_status(
        state,
        tr(
            "Enter a nonempty title without control characters.",
            "Inserisci un titolo non vuoto e senza caratteri di controllo.",
        ),
    );
    assert_eq!(state.shelf.entry.text(), "   ");
    assert_not_entered(state);
    state.shelf.entry.set_text("");
}

fn keeps_text_on_external_change(
    state: &Rc<Workspace>,
    root: &Path,
) -> Result<(), Box<dyn std::error::Error>> {
    let book = state.library.create("Conflict", "it-IT")?;
    let id = book.manifest.book.id;
    let chapter = book_directory(root, id).join(&book.manifest.chapters[0].file);
    state.open_book(id);
    let baseline = fs::read(&chapter)?;
    fs::write(&chapter, "external")?;
    let buffer = state.editor.view.buffer();
    buffer.set_text("Non salvato. 🌱");

    let expected = format!(
        "{}: {}",
        tr("Not saved", "Non salvato"),
        tr(
            "A file of this book changed outside Stesura. Nothing was changed.",
            "Un file di questo libro è stato modificato fuori da Stesura. Non è stato modificato nulla.",
        ),
    );
    let assert_protected = || -> std::io::Result<()> {
        assert_eq!(state.editor.status.text(), expected);
        assert!(state.editor.retry.is_visible());
        assert_eq!(
            buffer.text(&buffer.start_iter(), &buffer.end_iter(), true),
            "Non salvato. 🌱"
        );
        assert_eq!(fs::read_to_string(&chapter)?, "external");
        Ok(())
    };
    assert!(!state.flush());
    assert_protected()?;
    state.editor.retry.emit_clicked();
    assert_protected()?;

    fs::write(&chapter, baseline)?;
    assert!(state.flush());
    state.shelf();
    Ok(())
}

fn refuses_two_chapters(state: &Rc<Workspace>) -> Result<(), Box<dyn std::error::Error>> {
    let mut book = state.library.create("Two chapters", "it-IT")?;
    state.library.append_chapter(&mut book, None, "")?;
    state.open_book(book.manifest.book.id);
    assert_status(
        state,
        tr(
            "The current editor only supports one chapter. The book was not changed.",
            "L'editor attuale supporta un solo capitolo. Il libro non è stato modificato.",
        ),
    );
    assert_not_entered(state);
    Ok(())
}

fn reports_missing_chapter_file(
    state: &Rc<Workspace>,
    root: &Path,
) -> Result<(), Box<dyn std::error::Error>> {
    let book = state.library.create("Missing file", "it-IT")?;
    let id = book.manifest.book.id;
    fs::remove_file(book_directory(root, id).join(&book.manifest.chapters[0].file))?;
    state.open_book(id);
    assert_status(
        state,
        tr(
            "The library files could not be read or written. Check that the disk is available and not full.",
            "Impossibile leggere o scrivere i file della libreria. Verifica che il disco sia disponibile e non pieno.",
        ),
    );
    assert_not_entered(state);
    Ok(())
}

fn reports_corrupt_journal(
    state: &Rc<Workspace>,
    root: &Path,
) -> Result<(), Box<dyn std::error::Error>> {
    let id = state.library.create("Journal", "it-IT")?.manifest.book.id;
    let journal = book_directory(root, id).join(".pending-save.toml");
    fs::write(&journal, "SEGRETO-7f3a = [")?;
    state.open_book(id);
    state.shelf.confirm_recovery.emit_clicked();
    assert_status(
        state,
        &format!(
            "{}: {}",
            tr(
                "Recovery stopped. The recovery record is retained",
                "Recupero interrotto. Il registro di recupero è conservato",
            ),
            tr(
                "The recovery record of this book cannot be read. It has been kept unchanged.",
                "Il registro di recupero di questo libro non è leggibile. È stato conservato senza modifiche.",
            ),
        ),
    );
    assert_eq!(fs::read_to_string(&journal)?, "SEGRETO-7f3a = [");
    assert_not_entered(state);
    state.shelf.cancel_recovery.emit_clicked();
    fs::remove_file(journal)?;
    Ok(())
}

/// The one on-disk fixture of an interrupted save: a version 2 text intent that
/// rewrites one chapter. It is the real wire format, written by hand because
/// the storage API exposes no way to stage an intent without applying it.
/// Returns the text written, so a caller can prove the record was kept.
pub(super) fn write_text_intent(
    book_dir: &Path,
    chapter: Uuid,
    before: &str,
    after: &str,
) -> Result<String, Box<dyn std::error::Error>> {
    use serde::Serialize;

    #[derive(Serialize)]
    struct Intent<'a> {
        schema_version: u32,
        id: Uuid,
        operation: &'a str,
        writes: Vec<Write<'a>>,
    }

    #[derive(Serialize)]
    struct Write<'a> {
        file: File<'a>,
        before: &'a str,
        after: &'a str,
    }

    #[derive(Serialize)]
    struct File<'a> {
        kind: &'a str,
        id: Uuid,
    }

    let source = toml::to_string(&Intent {
        schema_version: 2,
        id: Uuid::new_v4(),
        operation: "text",
        writes: vec![Write {
            file: File {
                kind: "chapter",
                id: chapter,
            },
            before,
            after,
        }],
    })?;
    fs::write(book_dir.join(".pending-save.toml"), &source)?;
    Ok(source)
}

/// Creates a book with one chapter and a valid pending text intent on it.
/// Returns the book ID, the chapter path and its text before the save.
fn pending_book(
    library: &Library,
    root: &Path,
    title: &str,
    after: &str,
) -> Result<(Uuid, std::path::PathBuf, String), Box<dyn std::error::Error>> {
    let book = library.create(title, "it-IT")?;
    let id = book.manifest.book.id;
    let directory = book_directory(root, id);
    let chapter = directory.join(&book.manifest.chapters[0].file);
    let before = fs::read_to_string(&chapter)?;
    write_text_intent(&directory, book.manifest.chapters[0].id, &before, after)?;
    Ok((id, chapter, before))
}

/// What one row of the library list is, read back from the widget tree.
#[derive(Debug, PartialEq, Eq)]
enum Row {
    Button(String),
    Label(String),
}

fn rows(state: &Workspace) -> Vec<Row> {
    let mut rows = Vec::new();
    let mut child = state.shelf.list.first_child();
    // Walks the list top to bottom, so the vector keeps the display order.
    while let Some(widget) = child {
        rows.push(match widget.downcast_ref::<gtk::Button>() {
            Some(button) => Row::Button(button.label().unwrap_or_default().to_string()),
            None => Row::Label(
                widget
                    .downcast_ref::<gtk::Label>()
                    .expect("a library row is a button or a label")
                    .text()
                    .to_string(),
            ),
        });
        child = widget.next_sibling();
    }
    rows
}

/// FR-25 to FR-27 and NFR-11 on a library holding a healthy, a version 1, a
/// corrupt-manifest and a pending-intent book. Runs on a window and library of
/// its own, because the other flows leave books behind.
pub(super) fn lists_damaged_and_recoverable_books(
    app: &adw::Application,
) -> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::tempdir()?;
    let library = Library::open(root.path())?;
    let (window, state) = build_window(app, library.clone());

    library.create("Healthy", "it-IT")?;
    let (pending, chapter, before) =
        pending_book(&library, root.path(), "Pending", "Recuperato. 🌱\n")?;

    let old = library.create("Old format", "it-IT")?.manifest.book.id;
    let old_manifest = book_directory(root.path(), old).join("book.toml");
    let source = fs::read_to_string(&old_manifest)?;
    fs::write(
        &old_manifest,
        source.replacen("schema_version = 2", "schema_version = 1", 1),
    )?;

    let corrupt = library.create("Corrupt", "it-IT")?.manifest.book.id;
    let corrupt_manifest = book_directory(root.path(), corrupt).join("book.toml");
    fs::write(&corrupt_manifest, "SEGRETO-7f3a = [")?;

    state.refresh_library();
    let (first, second) = if old < corrupt {
        (old, corrupt)
    } else {
        (corrupt, old)
    };
    let reason = |id| {
        if id == old {
            DamageReason::UnsupportedVersion
        } else {
            DamageReason::InvalidManifest
        }
    };
    // Books first (sorted by title), then damaged directories (sorted by ID).
    let expected = [
        Row::Button("Healthy".to_owned()),
        Row::Button(format!(
            "Pending · {}",
            tr("Recovery required", "Recupero necessario")
        )),
        Row::Label(library_text::damage_text(first, reason(first))),
        Row::Label(library_text::damage_text(second, reason(second))),
    ];
    assert_eq!(rows(&state), expected);
    // Damaged books do not turn the library into the empty one.
    assert_status(&state, "");

    // Damaged rows name no path, no file and nothing from the damaged text, and
    // are reachable with the keyboard (NFR-11): every row is a focusable, sensitive
    // widget and the list order is the Tab order.
    // <!-- CANON GAP: library-row states (damaged, recovery pending) have no canon IDs (spec 6.1). -->
    let root_text = root.path().to_string_lossy().into_owned();
    let mut child = state.shelf.list.first_child();
    while let Some(widget) = child {
        if let Some(label) = widget.downcast_ref::<gtk::Label>() {
            let text = label.text().to_string();
            assert!(!text.is_empty());
            for forbidden in [root_text.as_str(), "book.toml", ".toml", "SEGRETO", "/"] {
                assert!(!text.contains(forbidden), "{text:?} names {forbidden:?}");
            }
            assert!(label.is_focusable() && label.is_sensitive() && label.is_visible());
        } else {
            assert!(widget.is_focusable() && widget.is_sensitive());
        }
        child = widget.next_sibling();
    }
    // A damaged book cannot be opened: the typed message is shown, nothing is
    // entered and the files stay as they were.
    state.open_book(corrupt);
    assert_status(
        &state,
        tr(
            "This book's files are not in a format Stesura supports. The original files were not changed.",
            "I file di questo libro non sono in un formato supportato da Stesura. I file originali non sono stati modificati.",
        ),
    );
    assert_not_entered(&state);
    state.open_book(old);
    assert_status(
        &state,
        tr(
            "This book was saved in a format version that this Stesura cannot read. Nothing was changed.",
            "Questo libro è stato salvato in una versione del formato che questa versione di Stesura non può leggere. Non è stato modificato nulla.",
        ),
    );
    assert_not_entered(&state);
    assert_eq!(fs::read_to_string(&corrupt_manifest)?, "SEGRETO-7f3a = [");

    // The recoverable button starts the prompt; confirming replays the intent
    // and the outcome message replaces the prompt text.
    state.open_book(pending);
    assert!(state.shelf.recovery.is_visible());
    state.shelf.confirm_recovery.emit_clicked();
    assert!(!state.shelf.recovery.is_visible());
    assert_status(
        &state,
        &library_text::recovery_text(RecoveryOutcome::Replayed),
    );
    assert_eq!(fs::read_to_string(&chapter)?, "Recuperato. 🌱\n");
    assert_ne!(fs::read_to_string(&chapter)?, before);
    assert_eq!(
        rows(&state)[..2],
        [
            Row::Button("Healthy".to_owned()),
            Row::Button("Pending".to_owned())
        ]
    );

    // A diverged destination keeps both versions and says so.
    let (diverged, chapter, _) = pending_book(&library, root.path(), "Diverged", "Mio testo.\n")?;
    fs::write(&chapter, "external")?;
    state.open_book(diverged);
    state.shelf.confirm_recovery.emit_clicked();
    assert_status(
        &state,
        &library_text::recovery_text(RecoveryOutcome::KeptBoth { retained: 1 }),
    );
    assert_eq!(fs::read_to_string(&chapter)?, "external");
    assert!(!library.has_pending_save(diverged)?);
    assert_not_entered(&state);
    window.close();
    Ok(())
}
