//! Smoke of the in-place recovery prompt.

use crate::ui::library_text;
use crate::ui::window::Workspace;
use adw::prelude::*;
use std::rc::Rc;
use uuid::Uuid;

/// The interrupted save is staged by the core `fixture` helper, so the journal is
/// the one the real builder writes (FR-65, MR-21); this module only exists in a
/// `fixture` build.
pub(super) fn recovery_smoke(
    state: &Rc<Workspace>,
    root: &std::path::Path,
    id: Uuid,
) -> Result<(), Box<dyn std::error::Error>> {
    use std::fs;
    use stesura_core::storage::RecoveryOutcome;

    let book = state.library.load(id)?;
    let chapter = book.manifest.chapters[0].id;
    let directory = root.join("books").join(id.to_string());
    let chapter_path = directory.join(&book.manifest.chapters[0].file);
    let before = fs::read_to_string(&chapter_path)?;
    let after = "Recuperato. 🌱";
    let journal = directory.join(".pending-save.toml");
    stesura_core::storage::stage_pending_text_save(&state.library, &book, chapter, after)?;
    let source = fs::read_to_string(&journal)?;

    state.open_book(id);
    assert!(state.shelf.recovery.widget().is_visible());
    assert_eq!(state.recovery_id.get(), Some(id));
    assert!(state.current.borrow().is_none());
    state.shelf.recovery.cancel.emit_clicked();
    assert!(!state.shelf.recovery.widget().is_visible());
    assert_eq!(fs::read_to_string(&journal)?, source);
    assert_eq!(fs::read_to_string(&chapter_path)?, before);

    // A destination changed outside Stesura: nothing is applied, both versions
    // are kept and the outcome message says so.
    state.open_book(id);
    fs::write(&chapter_path, "external")?;
    state.shelf.recovery.confirm.emit_clicked();
    assert!(!state.shelf.recovery.widget().is_visible());
    assert_eq!(fs::read_to_string(&chapter_path)?, "external");
    assert!(!state.library.has_pending_save(id)?);
    assert!(state.current.borrow().is_none());
    assert_eq!(
        state.shelf.status.text(),
        library_text::recovery_text(RecoveryOutcome::KeptBoth { retained: 1 })
    );

    // Restore only the synthetic fixture and stage the intent again to
    // exercise a recoverable one.
    fs::write(&chapter_path, &before)?;
    let book = state.library.load(id)?;
    stesura_core::storage::stage_pending_text_save(&state.library, &book, chapter, after)?;
    state.open_book(id);
    state.shelf.recovery.confirm.emit_clicked();
    assert!(!state.shelf.recovery.widget().is_visible());
    assert!(!state.library.has_pending_save(id)?);
    assert_eq!(fs::read_to_string(&chapter_path)?, after);
    state.open_book(id);
    let editor = state
        .current
        .borrow()
        .clone()
        .expect("the recovered book opens");
    let buffer = editor.view().buffer();
    assert_eq!(
        buffer.text(&buffer.start_iter(), &buffer.end_iter(), true),
        "Recuperato. 🌱"
    );
    drop(editor);
    super::return_to_library(state);
    println!("Recovery UI smoke: explicit confirmation, cancel, kept-both outcome, successful replay and reopen");
    Ok(())
}
