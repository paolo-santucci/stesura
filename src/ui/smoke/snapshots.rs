//! Smoke scenarios of the snapshots and the backups (STO-06 to STO-09, NOT-06),
//! driven through the real window.

use adw::prelude::*;
use gettextrs::gettext;
use stesura_core::storage::{SnapshotInfo, SnapshotKind};
use uuid::Uuid;

use super::author_tools::{reopened, show_view, shown_view};
use super::continuous_editor::{
    act, action_enabled, assert_agree, assert_no_toolkit_warnings, backspace, buffer_text,
    descendants, manifest_ids, select, settle, wait_until, Rig,
};
use crate::ui::book_editor::BookEditor;

const LINE_SNAPSHOTS: &str =
    "Snapshots: take, read beside the Darlings, keep a passage, restore with Undo, delete";
const LINE_BACKUPS: &str = "Backups: a folder of the author, the last one in Preferences";

/// Runs the scenarios.
///
/// # Panics
/// On the first failed assertion or toolkit warning.
pub(super) fn run_all() {
    let app = adw::Application::builder()
        .application_id("io.github.paolo_santucci.Stesura.SmokeSnapshots")
        .flags(gtk::gio::ApplicationFlags::NON_UNIQUE)
        .build();
    app.register(None::<&gtk::gio::Cancellable>)
        .expect("the smoke application registers");
    snapshots(&app);
    println!("{LINE_SNAPSHOTS}");
    backups(&app);
    println!("{LINE_BACKUPS}");
    assert_no_toolkit_warnings();
}

fn on_disk(rig: &Rig, book: Uuid) -> Vec<SnapshotInfo> {
    let list = rig.state.library.snapshots(book).expect("the snapshots");
    assert_eq!(list.unreadable, 0);
    list.snapshots
}

fn darlings(editor: &BookEditor) -> Vec<String> {
    let session = editor.session().borrow();
    let darlings = session.manuscript().items().darlings().iter();
    darlings.map(|darling| darling.reading_text()).collect()
}

/// The first shown button under `root` with `label`.
fn button(root: &impl IsA<gtk::Widget>, label: &str) -> Option<gtk::Button> {
    descendants(root.upcast_ref())
        .into_iter()
        .filter_map(|widget| widget.downcast::<gtk::Button>().ok())
        .find(|button| button.is_mapped() && button.label().as_deref() == Some(label))
}

fn snapshots(app: &adw::Application) {
    const BEFORE: &str = "La porta azzurra era aperta.\nfine";
    const AFTER: &str = "La porta era aperta.\nfine";
    let rig = Rig::new(app);
    let (editor, ids) = rig.open(&["La porta azzurra era aperta.", "fine"]);
    let book = editor.id;
    let tools = {
        let shell = rig.state.shell.borrow();
        shell.as_ref().expect("the shell").snapshots().clone()
    };
    let (page, list) = tools.parts();

    act(&rig.window, "take-snapshot");
    wait_until("the snapshot", || on_disk(&rig, book).len() == 1);
    assert_eq!(on_disk(&rig, book)[0].kind, SnapshotKind::Manual);
    select(&editor, 9, 17);
    backspace(&editor);
    assert_eq!(buffer_text(&editor), AFTER);

    // The list stands beside the Darlings and nowhere else.
    assert!(!list.is_mapped());
    act(&rig.window, "snapshots");
    settle();
    assert_eq!(shown_view(&editor), "darlings");
    let rows = |count: usize| list.row_at_index(count as i32 - 1).is_some() && list.is_mapped();
    wait_until("the list", || rows(on_disk(&rig, book).len()));
    let open_oldest = || {
        let last = on_disk(&rig, book).len() - 1;
        wait_until("the rows", || rows(last + 1));
        let row = list.row_at_index(last as i32).expect("the oldest snapshot");
        row.emit_by_name::<()>("activate", &[]);
        wait_until("the page", || page.widget().is_mapped());
        settle();
    };
    open_oldest();
    let text = page.text().buffer();
    let shown = text.text(&text.start_iter(), &text.end_iter(), true);
    assert_eq!(shown, "La porta azzurra era aperta.");
    assert_eq!(page.marked(), ["azzurra"], "what the book lost");
    assert!(!page.text().is_editable());

    // A passage goes to the Darlings; the text and the view stay, also with Undo.
    assert!(!action_enabled(&rig.window, "snapshot-to-darlings"));
    text.select_range(&text.iter_at_offset(3), &text.iter_at_offset(16));
    act(&rig.window, "snapshot-to-darlings");
    settle();
    assert_eq!(darlings(&editor), ["porta azzurra"]);
    assert_eq!(buffer_text(&editor), AFTER);
    act(&rig.window, "undo");
    settle();
    assert!(darlings(&editor).is_empty());
    assert_eq!(shown_view(&editor), "darlings");
    assert_agree(&editor, "a passage kept and given back");

    // One step restores the chapter, and Undo takes it back (BEN-15).
    page.controls.restore_chapter.emit_clicked();
    settle();
    assert_eq!(buffer_text(&editor), BEFORE);
    assert_eq!(shown_view(&editor), "manuscript");
    assert_eq!(on_disk(&rig, book)[0].kind, SnapshotKind::BeforeRestore);
    assert_agree(&editor, "a restored chapter");
    act(&rig.window, "undo");
    settle();
    assert_eq!(buffer_text(&editor), AFTER);
    assert_agree(&editor, "the restore undone");

    // The whole book: a deleted chapter comes back with its text.
    act(&rig.window, "delete-chapter");
    settle();
    assert_eq!(manifest_ids(&editor).len(), 1);
    act(&rig.window, "snapshots");
    settle();
    open_oldest();
    page.controls.restore_book.emit_clicked();
    settle();
    assert_eq!(manifest_ids(&editor), ids);
    assert_eq!(buffer_text(&editor), BEFORE);
    assert_agree(&editor, "a restored book");

    // Leaving the view closes the page.
    act(&rig.window, "snapshots");
    settle();
    open_oldest();
    show_view(&rig, "manuscript");
    show_view(&rig, "darlings");
    assert!(!page.widget().is_mapped());

    // To the trash, or for good where there is none.
    let before = on_disk(&rig, book).len();
    open_oldest();
    page.controls.delete.emit_clicked();
    let ask = || button(&rig.window, &gettext("Delete"));
    wait_until("the end or the question", || {
        on_disk(&rig, book).len() < before || ask().is_some()
    });
    if let Some(delete) = ask() {
        delete.emit_clicked();
    }
    wait_until("the snapshot to go", || on_disk(&rig, book).len() < before);
    wait_until("its row to go", || {
        list.row_at_index(before as i32 - 1).is_none()
    });

    drop(tools);
    drop(editor);
    reopened(&rig, book, |book| {
        assert_eq!(book.chapters().len(), 2, "the restored book is saved");
    });
    rig.finish();
}

fn backups(app: &adw::Application) {
    let rig = Rig::new(app);
    let (editor, _) = rig.open(&["uno"]);
    drop(editor);
    super::return_to_library(&rig.state);
    let outside = tempfile::tempdir().expect("another folder");
    let backups = rig.state.make_backups(outside.path().join("backup.toml"));
    let archives = |folder: &std::path::Path| {
        let entries = std::fs::read_dir(folder).into_iter().flatten().flatten();
        let names = entries.map(|entry| entry.file_name().to_string_lossy().into_owned());
        names.filter(|name| name.ends_with(".zip")).count()
    };
    act(&rig.window, "preferences");
    let says = |text: &str| {
        descendants(rig.window.upcast_ref())
            .into_iter()
            .filter_map(|widget| widget.downcast::<adw::ActionRow>().ok())
            .any(|row| row.is_mapped() && row.subtitle().as_deref() == Some(text))
    };
    let library = gettext("In the library folder");
    let none = gettext("None yet");
    wait_until("the rows", || says(&library) && says(&none));
    backups.run();
    wait_until("a backup", || {
        archives(&rig.root.path().join("backups")) == 1
    });
    wait_until("its day", || !says(&none));

    let chosen = outside.path().join("disk");
    std::fs::create_dir(&chosen).expect("the chosen folder");
    backups
        .set_folder(Some(chosen.clone()))
        .expect("the choice");
    wait_until("a backup there", || archives(&chosen) == 1);
    let dialog = rig.window.visible_dialog().expect("Preferences");
    dialog.close();
    wait_until("Preferences to close", || {
        rig.window.visible_dialog().is_none()
    });
    rig.finish();
}
