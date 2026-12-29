//! Smoke scenarios of Preview and Export… (FR-29, FR-30), driven through the
//! real window with the real compiler. The file chooser belongs to the desktop
//! and is only opened by the keyboard smoke.
//!
//! The same run inside the Flatpak shows that the pages need no network.

use std::fs;
use std::path::Path;

use adw::prelude::*;
use gettextrs::gettext;
use stesura_core::page_format::PageFormat;

use crate::ui::book_editor::BookEditor;
use crate::ui::export_format::{FormatItem, PDF};
use crate::ui::look;
use crate::ui::output_tools::Scope;

use super::continuous_editor::{
    act, action_enabled, assert_no_toolkit_warnings, commit, descendants, place_caret, settle,
    wait_until, Rig,
};

const LINE: &str =
    "Preview and Export: same pages, fonts inside, formats, cancel, failure, closing the book";

/// Runs the scenarios.
///
/// # Panics
/// On the first failed assertion or toolkit warning, and where there is no Typst
/// compiler: a build that ships without it must not pass.
pub(super) fn run_all() {
    let app = adw::Application::builder()
        .application_id("io.github.paolo_santucci.Stesura.SmokeOutput")
        .flags(gtk::gio::ApplicationFlags::NON_UNIQUE)
        .build();
    app.register(None::<&gtk::gio::Cancellable>)
        .expect("the smoke application registers");
    preview_and_export(&app);
    one_chapter(&app);
    choice_of_format(&app);
    epub_and_word(&app);
    closing_the_book(&app);
    println!("{LINE}");
    assert_no_toolkit_warnings();
}

/// Whether the bytes of `file` hold `text`. Typst leaves the page tree and the
/// font descriptors of a PDF uncompressed.
fn holds(file: &[u8], text: &str) -> bool {
    file.windows(text.len()).any(|part| part == text.as_bytes())
}

pub(super) fn output(rig: &Rig) -> std::rc::Rc<crate::ui::output_tools::OutputTools> {
    let shell = rig.state.shell.borrow();
    let shell = shell.as_ref().expect("the shell");
    shell.output().clone()
}

fn preview_and_export(app: &adw::Application) {
    let rig = Rig::new(app);
    let (editor, _) = rig.open(&["Elisa arrivò sul ponte.", "«Sono qui», disse."]);
    let folder = tempfile::tempdir().expect("a folder");
    let tools = output(&rig);
    let export = tools.export().clone();
    let (progress, banner) = export.parts();

    // The preview: a title page and a page for each chapter. Esc gives the caret back.
    act(&rig.window, "preview");
    let preview = tools.preview().expect("the preview");
    wait_until("the first page", || preview.shown().is_some());
    assert_eq!(preview.shown(), Some((1, 3)));
    preview.go_to(9);
    assert_eq!(
        preview.shown(),
        Some((3, 3)),
        "past the end is the last page"
    );
    act(&rig.window, "preview");
    let same = tools.preview().expect("the preview");
    assert!(
        std::rc::Rc::ptr_eq(&preview, &same),
        "one preview at a time"
    );
    preview.close();
    settle();
    wait_until("the caret", || editor.view().has_focus());
    assert!(!preview.is_open());

    // The PDF has the text of now, saved or not, and the pages of the preview.
    let path = folder.path().join("Il ponte.pdf");
    place_caret(&editor, 0);
    commit(&editor, "Ieri ");
    export.write_to(Scope::Book, PDF, path.clone());
    assert!(export.is_running() && progress.is_visible());
    assert!(
        !action_enabled(&rig.window, "export"),
        "one export at a time"
    );
    commit(&editor, "sera ");
    wait_until("the PDF", || !export.is_running());
    assert!(!progress.is_visible() && !banner.is_revealed());
    assert!(action_enabled(&rig.window, "export"));
    let pdf = fs::read(&path).expect("the PDF");
    assert!(pdf.starts_with(b"%PDF-"));
    for part in ["/Count 3", "/FontFile2", "/ToUnicode"] {
        assert!(holds(&pdf, part), "the PDF has {part}");
    }
    assert!(holds(&pdf, "382.67"), "a page is 13.5 cm wide");

    // The size of the pages is the one in use when the export starts.
    let mut american = look::current();
    american.library.format = PageFormat::In6x9;
    look::set(american);
    let american = folder.path().join("american.pdf");
    export.write_to(Scope::Book, PDF, american.clone());
    wait_until("the PDF of 6 by 9 inches", || !export.is_running());
    let american = fs::read(&american).expect("the PDF");
    assert!(holds(&american, "432 648"), "a page is 6 by 9 inches");
    fs::remove_file(folder.path().join("american.pdf")).expect("one file is enough");

    // Cancel leaves the file the author wanted to replace as it was.
    export.write_to(Scope::Book, PDF, path.clone());
    let cancel = progress
        .last_child()
        .and_downcast::<gtk::Button>()
        .expect("Cancel");
    cancel.emit_clicked();
    wait_until("the export to stop", || !export.is_running());
    assert_eq!(
        fs::read(&path).expect("the PDF"),
        pdf,
        "Cancel changes nothing"
    );
    assert!(!banner.is_revealed(), "Cancel is not a failure");

    // A failure stays on screen until the next export.
    export.write_to(Scope::Book, PDF, folder.path().join("gone").join("a.pdf"));
    wait_until("the failure", || !export.is_running());
    assert!(banner.is_revealed());
    export.write_to(Scope::Book, PDF, path.clone());
    assert!(!banner.is_revealed());
    wait_until("the second PDF", || !export.is_running());
    assert_eq!(
        files(folder.path()),
        ["Il ponte.pdf"],
        "nothing is left behind"
    );
    drop(editor);
    rig.finish();
}

/// Export Chapter… is there on a page of the story with text, and gives that page
/// alone: no title page, no blank page before it, and its number in the book.
fn one_chapter(app: &adw::Application) {
    let rig = Rig::new(app);
    let (editor, _) = rig.open(&["Elisa arrivò sul ponte.", "", "«Sono qui», disse."]);
    let folder = tempfile::tempdir().expect("a folder");
    let export = output(&rig).export().clone();
    place_caret(&editor, 0);
    assert!(action_enabled(&rig.window, "export-chapter"));
    // The empty chapter, between the two line breaks, until it has a word.
    place_caret(&editor, 24);
    assert!(!action_enabled(&rig.window, "export-chapter"));
    commit(&editor, "Notte");
    wait_until("the first word", || {
        action_enabled(&rig.window, "export-chapter")
    });

    let second = editor.caret_chapter().expect("the chapter of the caret");
    let path = folder.path().join("two.pdf");
    export.write_to(Scope::Chapter(second), PDF, path.clone());
    for name in ["export", "export-chapter"] {
        assert!(!action_enabled(&rig.window, name), "one export at a time");
    }
    wait_until("the PDF of the chapter", || !export.is_running());
    let pdf = fs::read(&path).expect("the PDF");
    assert!(holds(&pdf, "/Count 1"), "one page");
    assert!(action_enabled(&rig.window, "export-chapter"));

    // A chapter that went away is a failure, never the whole book.
    let gone = folder.path().join("gone.pdf");
    export.write_to(Scope::Chapter(uuid::Uuid::new_v4()), PDF, gone.clone());
    assert!(export.parts().1.is_revealed() && !gone.exists());
    drop(editor);
    rig.finish();
}

/// The offered format `id` of the open book.
pub(super) fn format(editor: &BookEditor, id: &str) -> FormatItem {
    let formats = editor.page().hosts.formats.items();
    let found = formats.into_iter().find(|format| format.id == id);
    found.unwrap_or_else(|| panic!("the format {id} is offered"))
}

/// Every widget under `root` that is a `T`, in tree order.
pub(super) fn found<T: IsA<gtk::Widget>>(root: &impl IsA<gtk::Widget>) -> Vec<T> {
    descendants(root.upcast_ref())
        .into_iter()
        .filter_map(|widget| widget.downcast().ok())
        .collect()
}

/// The rows of the choice of format on screen, each with whether it is chosen. The rows
/// that open a page have no choice.
pub(super) fn rows(dialog: &adw::Dialog) -> Vec<(String, bool)> {
    found::<adw::ActionRow>(dialog)
        .iter()
        .filter_map(|row| {
            let radio = found::<gtk::CheckButton>(row);
            Some((row.title().to_string(), radio.first()?.is_active()))
        })
        .collect()
}

/// Export… and Export Chapter… ask for the format first, say what they export and
/// propose the last format used (mockups 55 and 56).
fn choice_of_format(app: &adw::Application) {
    let rig = Rig::new(app);
    let (editor, _) = rig.open(&["Elisa arrivò sul ponte.", "«Sono qui», disse."]);
    let folder = tempfile::tempdir().expect("a folder");
    let export = output(&rig).export().clone();
    let chosen = |dialog: &adw::Dialog| {
        let rows = rows(dialog);
        assert_eq!(rows.iter().filter(|(_, is_chosen)| *is_chosen).count(), 1);
        rows.iter().position(|(_, is_chosen)| *is_chosen)
    };
    let titles = |dialog: &adw::Dialog| {
        let title = found::<adw::WindowTitle>(dialog).remove(0);
        (title.title().to_string(), title.subtitle().to_string())
    };

    act(&rig.window, "export");
    settle();
    let dialog = export.dialog().expect("the choice of the format");
    let book = editor.session().borrow().manifest().book.title.clone();
    assert_eq!(titles(&dialog), (gettext("Export Book"), book));
    assert_eq!(rows(&dialog).len(), 3, "PDF, EPUB and Word");
    assert_eq!(chosen(&dialog), Some(0), "the first one at the first time");
    act(&rig.window, "export");
    settle();
    let same = export.dialog().expect("the choice of the format");
    assert_eq!(dialog, same, "one dialog at a time");
    dialog.close();
    assert!(export.dialog().is_none(), "gone at once, for a quick key");
    wait_until("the caret", || editor.view().has_focus());

    // What was exported last is chosen the next time, for a chapter too.
    let word = format(&editor, "docx");
    export.write_to(Scope::Book, word, folder.path().join("a.docx"));
    wait_until("the Word document", || !export.is_running());
    act(&rig.window, "export-chapter");
    settle();
    let dialog = export.dialog().expect("the choice of the format");
    assert_eq!(titles(&dialog).0, gettext("Export Chapter"));
    assert_eq!(chosen(&dialog), Some(2), "the last format");
    dialog.close();
    settle();
    drop(editor);
    rig.finish();
}

/// The two formats that need no compiler: the EPUB of a book has the cover of the
/// shelf, that of a chapter has none.
fn epub_and_word(app: &adw::Application) {
    let rig = Rig::new(app);
    let (editor, _) = rig.open(&["Elisa arrivò sul ponte.", "«Sono qui», disse."]);
    let folder = tempfile::tempdir().expect("a folder");
    let export = output(&rig).export().clone();
    let chapter = Scope::Chapter(editor.caret_chapter().expect("the chapter of the caret"));
    let write = |id: &str, scope, name: &str| {
        let path = folder.path().join(name);
        export.write_to(scope, format(&editor, id), path.clone());
        wait_until(name, || !export.is_running());
        assert!(!export.parts().1.is_revealed(), "{name} is exported");
        fs::read(path).expect("the file")
    };
    let book = write("epub", Scope::Book, "book.epub");
    assert!(holds(&book, "application/epub+zip") && holds(&book, "cover.png"));
    assert!(!holds(&write("epub", chapter, "one.epub"), "cover.png"));
    assert!(holds(
        &write("docx", chapter, "one.docx"),
        "word/document.xml"
    ));
    drop(editor);
    rig.finish();
}

/// A book that closes takes its export and its preview with it.
fn closing_the_book(app: &adw::Application) {
    let rig = Rig::new(app);
    let (editor, _) = rig.open(&["Uno."]);
    let folder = tempfile::tempdir().expect("a folder");
    let tools = output(&rig);
    act(&rig.window, "preview");
    let preview = tools.preview().expect("the preview");
    let long = "Il mare era calmo. ".repeat(20_000);
    editor.view().buffer().insert_at_cursor(&long);
    drop(editor);
    tools
        .export()
        .write_to(Scope::Book, PDF, folder.path().join("a.pdf"));
    super::return_to_library(&rig.state);
    assert!(!tools.export().is_running() && !preview.is_open());
    for name in ["preview", "export", "export-chapter", "email-draft"] {
        assert!(rig.window.lookup_action(name).is_none(), "{name} is gone");
    }
    rig.finish();
}

fn files(folder: &Path) -> Vec<String> {
    fs::read_dir(folder)
        .expect("the folder")
        .map(|entry| {
            entry
                .expect("an entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect()
}
