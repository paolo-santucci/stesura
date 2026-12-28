//! Smoke scenario of the group "Agents and Printers" of the export dialog and of the
//! page Paperback for KDP (EXP-05, EXP-06), with the real compiler. The chooser of the
//! folder belongs to the desktop, so the files are written without it.
//!
//! Nothing is printed: a failed check panics.

use std::fs;
use std::rc::Rc;

use adw::prelude::*;
use gettextrs::gettext;

use super::continuous_editor::{act, assert_no_toolkit_warnings, settle, wait_until, Rig};
use super::output::{found, output};
use crate::ui::book_editor::BookEditor;
use crate::ui::export_page::BuiltPage;

/// Runs the scenario.
///
/// # Panics
/// On the first failed check, when GTK logged a warning, and without a compiler.
pub(super) fn run_all() {
    let app = adw::Application::builder()
        .application_id("io.github.paolo_santucci.Stesura.SmokeExportPages")
        .flags(gtk::gio::ApplicationFlags::NON_UNIQUE)
        .build();
    app.register(None::<&gtk::gio::Cancellable>)
        .expect("the smoke application registers");
    the_page_keeps_what_is_set(&app);
    two_files_in_a_folder(&app);
    assert_no_toolkit_warnings();
}

/// The titles of all the rows of the export dialog.
pub(super) fn row_titles(dialog: &adw::Dialog) -> Vec<String> {
    let rows = found::<adw::ActionRow>(dialog);
    rows.iter().map(|row| row.title().to_string()).collect()
}

/// Opens Export… and in it the page called `title`.
pub(super) fn open_page(rig: &Rig, title: &str) -> adw::Dialog {
    act(&rig.window, "export");
    settle();
    let dialog = output(rig).export().dialog().expect("the export dialog");
    let rows = found::<adw::ActionRow>(&dialog);
    let row = rows.iter().find(|row| row.title() == title);
    ActionRowExt::activate(row.expect("the row of the page"));
    settle();
    let shown = navigation(&dialog).visible_page().expect("a page");
    assert_eq!(shown.title(), title);
    dialog
}

/// Writes `text` in `entry`, as the author does.
pub(super) fn fill(entry: &adw::EntryRow, text: &str) {
    entry.set_text(text);
}

pub(super) fn close(dialog: &adw::Dialog) {
    dialog.force_close();
    settle();
}

/// The Export… that Enter presses.
pub(super) fn export_button(dialog: &adw::Dialog) -> gtk::Button {
    let button = dialog.default_widget().and_downcast();
    button.expect("Export…")
}

/// The page `id` as the dialog would build it now.
pub(super) fn built(rig: &Rig, editor: &Rc<BookEditor>, id: &str) -> BuiltPage {
    let pages = editor.page().hosts.export_pages.items();
    let page = pages.into_iter().find(|page| page.id == id);
    (page.expect("the page is offered").build)(&output(rig).export().page_context(editor))
}

fn navigation(dialog: &adw::Dialog) -> adw::NavigationView {
    found(dialog).remove(0)
}

/// What the author sets is there again after Back and after closing the dialog; a number
/// that is no ISBN is shown and stops Export….
fn the_page_keeps_what_is_set(app: &adw::Application) {
    let rig = Rig::new(app);
    let (editor, ids) = rig.open(&["Elisa arrivò sul ponte.", "«Sono qui», disse."]);
    assert!(!ids.is_empty());
    let book = editor.session().borrow().manifest().book.id;
    let title = gettext("Paperback for KDP");

    let dialog = open_page(&rig, &title);
    found::<adw::ComboRow>(&dialog)[0].set_selected(3);
    let first = export_button(&dialog);
    navigation(&dialog).pop();
    wait_until("the page to be gone", || {
        navigation(&dialog).navigation_stack().n_items() == 1 && export_button(&dialog) != first
    });
    let kept = || rig.state.library.book_publishing(book).expect("settings");
    wait_until("the settings", || kept().trim.is_some());
    close(&dialog);

    let dialog = open_page(&rig, &title);
    assert_eq!(found::<adw::ComboRow>(&dialog)[0].selected(), 3);
    let isbn = found::<adw::EntryRow>(&dialog).remove(0);
    fill(&isbn, "978-0-306-40615-8");
    assert!(isbn.has_css_class("error"));
    export_button(&dialog).emit_clicked();
    settle();
    assert!(output(&rig).export().dialog().is_some(), "still open");
    fill(&isbn, "978-0-306-40615-7");
    assert!(!isbn.has_css_class("error"));
    close(&dialog);
    assert_eq!(kept().isbn.as_deref(), Some("978-0-306-40615-7"));

    // A chapter alone is nothing for a printer.
    act(&rig.window, "export-chapter");
    settle();
    let dialog = output(&rig).export().dialog().expect("the export dialog");
    assert!(!row_titles(&dialog).contains(&title));
    close(&dialog);
    drop(editor);
    rig.finish();
}

/// Both files are there together, and a second export takes other names. A book too
/// short for Amazon is a failure that leaves nothing.
fn two_files_in_a_folder(app: &adw::Application) {
    let rig = Rig::new(app);
    let long = "Il mare era calmo e la luce girava.\n\n".repeat(1200);
    let (editor, _) = rig.open(&[&long, "«Sono qui», disse."]);
    let folder = tempfile::tempdir().expect("a folder");
    let export = output(&rig).export().clone();
    let write = || {
        let page = built(&rig, &editor, "paperback");
        let job = (page.job)().expect("nothing to put right");
        export.write(job, folder.path().to_path_buf());
        wait_until("the paperback", || !export.is_running());
    };
    let files = || fs::read_dir(folder.path()).expect("the folder").count();
    write();
    let banner = export.parts().1;
    assert!(!banner.is_revealed(), "exported: {}", banner.title());
    assert_eq!(files(), 2);
    for file in fs::read_dir(folder.path()).expect("the folder") {
        let file = fs::read(file.expect("an entry").path()).expect("the file");
        assert!(file.starts_with(b"%PDF-"));
    }
    write();
    assert_eq!(files(), 4, "nothing is replaced");

    let short = "Uno.\nDue.";
    editor.view().buffer().set_text(short);
    settle();
    write();
    assert!(export.parts().1.is_revealed(), "too few pages");
    assert_eq!(files(), 4);
    drop(editor);
    rig.finish();
}
