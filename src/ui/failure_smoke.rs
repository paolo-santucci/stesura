//! Failure paths of the live GUI on a synthetic library of their own: each one
//! must show only its translated pair and keep its protective behaviour. Prints
//! nothing, so the smoke output lines stay as they are.

use super::{build_window, tr, Workspace};
use adw::prelude::*;
use std::fs;
use std::path::Path;
use std::rc::Rc;
use stesura_core::storage::Library;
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
    reports_invalid_manifest(&state, root.path())?;
    window.close();
    Ok(())
}

fn assert_status(state: &Workspace, expected: &str) {
    assert_eq!(state.library_status.text(), expected);
}

fn assert_not_entered(state: &Workspace) {
    assert!(state.current.borrow().is_none());
    assert_eq!(state.stack.visible_child_name().as_deref(), Some("library"));
}

fn book_directory(root: &Path, id: Uuid) -> std::path::PathBuf {
    root.join("books").join(id.to_string())
}

fn rejects_blank_title(state: &Rc<Workspace>) {
    state.entry.set_text("   ");
    state.create_book();
    assert_status(
        state,
        tr(
            "Enter a nonempty title without control characters.",
            "Inserisci un titolo non vuoto e senza caratteri di controllo.",
        ),
    );
    assert_eq!(state.entry.text(), "   ");
    assert_not_entered(state);
    state.entry.set_text("");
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
    let buffer = state.editor.buffer();
    buffer.set_text("Non salvato. 🌱");

    let expected = format!(
        "{}: {}",
        tr("Not saved", "Non salvato"),
        tr(
            "Book changed externally. Save stopped; copy your unsaved text before leaving.",
            "Il libro è stato modificato esternamente. Salvataggio interrotto: copia il testo non salvato prima di uscire.",
        ),
    );
    let assert_protected = || -> std::io::Result<()> {
        assert_eq!(state.editor_status.text(), expected);
        assert!(state.retry.is_visible());
        assert_eq!(
            buffer.text(&buffer.start_iter(), &buffer.end_iter(), true),
            "Non salvato. 🌱"
        );
        assert_eq!(fs::read_to_string(&chapter)?, "external");
        Ok(())
    };
    assert!(!state.flush());
    assert_protected()?;
    state.retry.emit_clicked();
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
    state.confirm_recovery.emit_clicked();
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
    state.cancel_recovery.emit_clicked();
    fs::remove_file(journal)?;
    Ok(())
}

/// Last, because one unreadable manifest fails the whole library listing.
fn reports_invalid_manifest(
    state: &Rc<Workspace>,
    root: &Path,
) -> Result<(), Box<dyn std::error::Error>> {
    let id = state.library.create("Manifest", "it-IT")?.manifest.book.id;
    let manifest = book_directory(root, id).join("book.toml");
    fs::write(&manifest, "SEGRETO-7f3a = [")?;
    let expected = tr(
        "This book's files are not in a format Stesura supports. The original files were not changed.",
        "I file di questo libro non sono in un formato supportato da Stesura. I file originali non sono stati modificati.",
    );
    state.refresh_library();
    assert_status(state, expected);
    state.open_book(id);
    assert_status(state, expected);
    assert_eq!(fs::read_to_string(&manifest)?, "SEGRETO-7f3a = [");
    assert_not_entered(state);
    Ok(())
}
