//! `--check-library-folder DIR`: whether a real folder can hold a library (PKG-04).
//!
//! It runs what the application needs from a folder, on synthetic data, and says
//! what happened: whole replacement of a file, the lock, a change from outside, a
//! snapshot, a backup and the deletion of a book. CI runs it in the sandbox on the folder that the application
//! may always use, where the trash must work, and on one granted through the document
//! portal, which is not an ordinary file system and has no trash.
//!
//! DIR must exist and be empty. What the check made there is left there.

use std::path::Path;

use gtk::gio;
use gtk::prelude::*;
use stesura_core::calendar::Calendar;
use stesura_core::storage::{BackupOutcome, DeviceId, Library};

use super::library_folder;
use super::writing_day::SystemCalendar;

type Outcome = Result<(), Box<dyn std::error::Error>>;

/// Runs the check and prints one line for each thing that works.
///
/// # Errors
/// The first thing that does not work, or a folder that is not empty.
pub fn check_library_folder(directory: &Path) -> Outcome {
    if std::fs::read_dir(directory)?.next().is_some() {
        return Err("the folder is not empty".into());
    }
    let library = library_folder::open_new(directory)?;
    let mut book = library.create("Prova", "it-IT")?;
    let id = book.manifest.book.id;
    library.save(&mut book, "Elisa arrivò. 🌱")?;
    library.change_shelves(&[id], |shelves| shelves.add_shelf("Finiti").map(drop))?;
    let reopened = Library::open_existing(directory)?;
    require(
        library_folder::with_locks(reopened).load(id)?.prose()? == "Elisa arrivò. 🌱",
        "a saved book is read back",
    )?;
    outside_change(&library, id)?;
    history_and_backup(&library, id)?;
    if directory == library_folder::proposed_folder() {
        println!("ok: this is the folder that the first start proposes");
    }
    // The portals of 2026 refuse the trash for a folder they granted themselves.
    match gio::File::for_path(library.book_folder(id)).trash(gio::Cancellable::NONE) {
        Ok(()) => {
            println!("ok: the system trash takes the folder of a book");
            require(
                library.list()?.books.is_empty(),
                "a deleted book is gone from the library",
            )
        }
        Err(error) => {
            println!("no system trash here: {error}");
            require(
                library.load(id)?.prose()? == "Da fuori.",
                "a book that the trash refuses is whole in the library",
            )
        }
    }
}

/// Takes a snapshot, deletes it, and makes the backup of the day.
fn history_and_backup(library: &Library, id: uuid::Uuid) -> Outcome {
    let now = SystemCalendar
        .now()
        .ok_or("the system has no usable clock")?;
    let taken = library.take_manual_snapshot(id, now)?;
    let taken = taken.ok_or("no snapshot was taken")?;
    require(
        library.read_snapshot(id, &taken.id)?.is_whole(),
        "a snapshot is read back",
    )?;
    library.delete_snapshot(id, &taken.id, |folder| std::fs::remove_dir_all(folder))?;
    require(
        library.snapshots(id)?.snapshots.is_empty(),
        "a deleted snapshot is gone",
    )?;
    let made = library.back_up(None, DeviceId::random(), now.day)?;
    require(
        matches!(&made, BackupOutcome::Written { unavailable, .. } if unavailable.is_empty()),
        "a backup is written whole",
    )
}

/// Changes a chapter behind the back of the library, as another program would.
fn outside_change(library: &Library, id: uuid::Uuid) -> Outcome {
    let session = stesura_core::editing_session::EditingSession::open(library.clone(), id)?;
    let before = library.book_stamp(id)?;
    let chapter = library
        .book_folder(id)
        .join(&session.manifest().chapters[0].file);
    std::fs::write(chapter, "Da fuori.\n")?;
    let check = session.disk_check().ok_or("the session is not clean")?;
    require(
        library.book_stamp(id)? != before && check.finds_another_version(),
        "a change from outside is seen",
    )
}

fn require(holds: bool, what: &str) -> Outcome {
    if !holds {
        return Err(format!("failed: {what}").into());
    }
    println!("ok: {what}");
    Ok(())
}
