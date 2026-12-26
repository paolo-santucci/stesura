//! Smoke scenarios of the placeholders, the Darlings and the notes (NOT-01,
//! NOT-02, NOT-04, NOT-05), driven through the real window.
//!
//! They act through what a person's input reaches: window actions, the signals
//! of the text views, the buttons and rows of the panes and the popovers. Each
//! scenario ends by reading the saved book again, so what it proves is on disk.

use adw::prelude::*;
use gettextrs::gettext;
use gtk::glib;
use stesura_core::editing_session::EditingSession;
use stesura_core::manuscript::Manuscript;
use uuid::Uuid;

use super::continuous_editor::{
    act, action_enabled, assert_agree, assert_no_toolkit_warnings, buffer_text, commit, cut,
    descendants, end_group, manifest_ids, paste, place_caret, select, settle, wait_until, Rig,
};
use crate::ui::book_editor::BookEditor;
use crate::ui::note_popover::NotePopover;

const LINE_PLACEHOLDERS: &str =
    "Placeholders: insert, remind, walk, follow cut text, resolve, never in the reading text";
const LINE_DARLINGS: &str =
    "Darlings: cut a selection, delete a chapter, restore, choose a place, Undo";
const LINE_NOTES: &str =
    "Notes: outline, chapter and book pages, Undo across views, kept on a move";

/// Runs the scenarios.
///
/// # Panics
/// On the first failed assertion or toolkit warning.
pub(super) fn run_all() {
    let app = adw::Application::builder()
        .application_id("io.github.paolosantucci.Stesura.SmokeAuthorTools")
        .flags(gtk::gio::ApplicationFlags::NON_UNIQUE)
        .build();
    app.register(None::<&gtk::gio::Cancellable>)
        .expect("the smoke application registers");
    placeholders(&app);
    println!("{LINE_PLACEHOLDERS}");
    darlings(&app);
    println!("{LINE_DARLINGS}");
    notes(&app);
    println!("{LINE_NOTES}");
    assert_no_toolkit_warnings();
}

/// The object character a mark is in the buffer.
const MARK: char = '\u{FFFC}';

/// Returns to the library, then hands the book as the disk has it to `check`.
pub(super) fn reopened(rig: &Rig, book: Uuid, check: impl FnOnce(&Manuscript)) {
    super::return_to_library(&rig.state);
    let library = rig.state.library.clone();
    let session = EditingSession::open(library, book).expect("the saved book opens");
    check(session.manuscript());
}

/// The view on screen.
pub(super) fn shown_view(editor: &BookEditor) -> String {
    let views = editor.page().hosts.views.stack().clone();
    views.visible_child_name().expect("a view").into()
}

pub(super) fn show_view(rig: &Rig, id: &str) {
    rig.window
        .lookup_action("show-view")
        .expect("the view action")
        .activate(Some(&id.to_variant()));
    settle();
}

/// The first shown button under `root` that says `label`.
fn button(root: &impl IsA<gtk::Widget>, label: &str) -> gtk::Button {
    descendants(root.upcast_ref())
        .into_iter()
        .filter_map(|widget| widget.downcast::<gtk::Button>().ok())
        .find(|button| button.is_mapped() && button.label().as_deref() == Some(label))
        .unwrap_or_else(|| panic!("no button {label}"))
}

/// Writes `text` in the open `popover` and closes it as Esc does.
fn answer(popover: &NotePopover, text: &str) {
    let (surface, field, _) = popover.parts();
    wait_until("the popover", || surface.is_visible());
    field.buffer().set_text(text);
    surface.popdown();
    wait_until("the popover to close", || !surface.is_visible());
    settle();
}

fn reminders(editor: &BookEditor) -> Vec<String> {
    let session = editor.session().borrow();
    let marks = session.manuscript().placeholders();
    marks.into_iter().map(|mark| mark.reminder).collect()
}

/// A mark at the caret in three steps, the walk, the move by cut and paste, and
/// Resolve with its Undo.
fn placeholders(app: &adw::Application) {
    let rig = Rig::new(app);
    let (editor, ids) = rig.open(&["uno due", "tre"]);
    let (tools, chapter_actions) = {
        let shell = rig.state.shell.borrow();
        let shell = shell.as_ref().expect("the shell");
        (
            shell.placeholders().clone(),
            shell.chapter_actions().clone(),
        )
    };

    // The MARGIN section tells how to make a mark until the chapter has one.
    let section = editor.page().margin_pane.host().widget().clone();
    let words = gettext("{keys} leaves a reminder at the caret").replace("{keys}", "");
    let hint = || {
        descendants(section.upcast_ref())
            .into_iter()
            .filter(|widget| widget.is_visible())
            .filter_map(|widget| widget.downcast::<gtk::Label>().ok())
            .any(|label| label.label().ends_with(words.as_str()))
    };
    assert!(hint(), "the hint of an empty section");
    place_caret(&editor, 4);
    act(&rig.window, "placeholder");
    answer(tools.popover(), "chi parla?");
    assert!(!hint(), "no hint beside a mark");
    assert_eq!(buffer_text(&editor), format!("uno {MARK}due\ntre"));
    assert_eq!(reminders(&editor), ["chi parla?"]);
    assert_agree(&editor, "a new mark");

    // The same key beside the mark opens it: no second mark.
    act(&rig.window, "placeholder");
    answer(tools.popover(), "chi parla qui?");
    assert_eq!(reminders(&editor), ["chi parla qui?"]);

    place_caret(&editor, 12);
    act(&rig.window, "placeholder");
    answer(tools.popover(), "quando?");
    assert_eq!(buffer_text(&editor), format!("uno {MARK}due\ntre{MARK}"));

    // The walk goes round the book, and leaves the caret after each mark.
    let caret = || editor.view().buffer().cursor_position();
    let mut seen = Vec::new();
    for name in [
        "next-placeholder",
        "next-placeholder",
        "previous-placeholder",
    ] {
        act(&rig.window, name);
        seen.push(caret());
    }
    assert_eq!(seen, [5, 13, 5], "the walk");

    // A mark follows the text it is in, and keeps its identity.
    let mark = editor.session().borrow().manuscript().placeholders()[0].id;
    select(&editor, 4, 8);
    cut(&editor);
    assert_eq!(reminders(&editor), ["quando?"]);
    end_group(&editor);
    place_caret(&editor, 5);
    let clipboard = glib::MainContext::default()
        .block_on(editor.view().clipboard().read_text_future())
        .expect("the clipboard")
        .expect("a text");
    assert_eq!(
        clipboard, "due",
        "the reminder never leaves in the plain text"
    );
    editor.view().emit_by_name::<()>("paste-clipboard", &[]);
    wait_until("the paste", || reminders(&editor).len() == 2);
    settle();
    assert_eq!(buffer_text(&editor), format!("uno \n{MARK}duetre{MARK}"));
    let moved = editor.session().borrow().manuscript().placeholders()[0].clone();
    assert_eq!(
        (moved.id, moved.at.chapter),
        (mark, ids[1]),
        "same mark, moved"
    );
    assert_agree(&editor, "a moved mark");

    // Text from elsewhere is still pasted as text.
    end_group(&editor);
    place_caret(&editor, 0);
    paste(&editor, "zero ");
    assert!(buffer_text(&editor).starts_with("zero uno"));

    // Resolve takes the mark away; Undo brings it back with its words.
    act(&rig.window, "next-placeholder");
    act(&rig.window, "placeholder");
    let (surface, _, resolve) = tools.popover().parts();
    wait_until("the popover", || surface.is_visible());
    resolve.emit_clicked();
    wait_until("the mark to go", || reminders(&editor) == ["quando?"]);
    settle();
    assert!(chapter_actions.undo_toast().is_waiting());
    act(&rig.window, "undo");
    assert_eq!(reminders(&editor), ["chi parla qui?", "quando?"]);
    assert_agree(&editor, "after Resolve and Undo");

    let book = editor.id;
    drop(editor);
    reopened(&rig, book, |book| {
        assert_eq!(book.placeholders().len(), 2, "the marks are saved");
        assert_eq!(book.placeholders()[0].id, mark);
    });
    rig.finish();
}

/// A selection and a chapter go to the Darlings and come back, also after the
/// place they came from is gone.
fn darlings(app: &adw::Application) {
    let rig = Rig::new(app);
    let (editor, ids) = rig.open(&["alfa beta gamma", "delta", "epsilon"]);
    let kept = |editor: &BookEditor| -> Vec<String> {
        let session = editor.session().borrow();
        let darlings = session.manuscript().items().darlings().iter();
        darlings.map(|darling| darling.reading_text()).collect()
    };

    assert!(!action_enabled(&rig.window, "move-to-darlings"));
    select(&editor, 5, 10);
    assert!(action_enabled(&rig.window, "move-to-darlings"));
    act(&rig.window, "move-to-darlings");
    assert_eq!(buffer_text(&editor), "alfa gamma\ndelta\nepsilon");
    assert_eq!(kept(&editor).len(), 1);
    assert_agree(&editor, "a cut Darling");

    // Restore finds the place although the text before it grew.
    place_caret(&editor, 0);
    commit(&editor, "Ora ");
    show_view(&rig, "darlings");
    assert_eq!(shown_view(&editor), "darlings");
    button(editor.page().hosts.views.stack(), &gettext("Restore")).emit_clicked();
    wait_until("the restore", || kept(&editor).is_empty());
    settle();
    assert_eq!(buffer_text(&editor), "Ora alfa beta gamma\ndelta\nepsilon");
    assert_eq!(shown_view(&editor), "manuscript", "Restore shows the place");
    assert_agree(&editor, "a restored Darling");

    // A deleted chapter waits there with its text, and Undo brings it back.
    place_caret(&editor, 21);
    act(&rig.window, "delete-chapter");
    assert_eq!(kept(&editor), ["delta"]);
    assert_eq!(manifest_ids(&editor), [ids[0], ids[2]]);
    act(&rig.window, "undo");
    assert!(kept(&editor).is_empty());
    assert_eq!(manifest_ids(&editor), ids);
    act(&rig.window, "redo");
    assert_eq!(kept(&editor), ["delta"]);

    // After a restart the chapter still comes back, with its identity.
    let book = editor.id;
    drop(editor);
    super::return_to_library(&rig.state);
    rig.state.open_book(book);
    let editor = rig.state.current.borrow().clone().expect("the book");
    settle();
    assert_eq!(kept(&editor), ["delta"]);
    show_view(&rig, "darlings");
    button(editor.page().hosts.views.stack(), &gettext("Restore")).emit_clicked();
    wait_until("the chapter", || manifest_ids(&editor).len() == 3);
    settle();
    assert_eq!(manifest_ids(&editor), ids, "same chapter, same place");
    assert_agree(&editor, "a restored chapter");

    // A passage whose surroundings are gone asks for a place and is not lost.
    select(&editor, 9, 13);
    act(&rig.window, "move-to-darlings");
    select(&editor, 0, 15);
    editor.view().buffer().delete_selection(true, true);
    settle();
    show_view(&rig, "darlings");
    button(editor.page().hosts.views.stack(), &gettext("Restore")).emit_clicked();
    wait_until("the question", || rig.window.visible_dialog().is_some());
    assert_eq!(kept(&editor), ["beta"], "nothing moves before the answer");
    let dialog = rig
        .window
        .visible_dialog()
        .and_downcast::<adw::AlertDialog>();
    let dialog = dialog.expect("the alert");
    dialog.emit_by_name::<()>("response", &[&"caret"]);
    dialog.force_close();
    wait_until("the restore", || kept(&editor).is_empty());
    settle();
    assert!(buffer_text(&editor).contains("beta"));
    assert_agree(&editor, "a Darling at a chosen place");
    drop(editor);
    rig.finish();
}

/// The short note of a row, the page of a chapter and that of the book, with one
/// history for all of them and the text.
fn notes(app: &adw::Application) {
    let rig = Rig::new(app);
    let (editor, ids) = rig.open(&["uno", "due"]);
    let tools = {
        let shell = rig.state.shell.borrow();
        shell.as_ref().expect("the shell").notes().clone()
    };
    let write = |text: &str| {
        let views = tools.note_views();
        views[0].buffer().set_text(text);
        settle();
    };
    let outline = |editor: &BookEditor, id| {
        let session = editor.session().borrow();
        let note = session.manuscript().outline_note(id);
        note.map(|note| note.text()).unwrap_or_default()
    };
    let page = |editor: &BookEditor, id: Option<Uuid>| -> Vec<String> {
        let session = editor.session().borrow();
        let notes = session.manuscript().page_notes(id);
        notes.iter().map(|note| note.text()).collect()
    };

    // The short note of the second row.
    if !editor.page().book_pane.widget().is_mapped() {
        act(&rig.window, "toggle-book-pane");
    }
    tools.edit_outline(ids[1], editor.page().book_pane.widget());
    answer(tools.outline_popover(), "Arriva la lettera.");
    assert_eq!(outline(&editor, ids[1]), "Arriva la lettera.");

    // The page of the caret's chapter, then that of the book.
    show_view(&rig, "notes");
    assert_eq!(shown_view(&editor), "notes");
    write("La luce tre volte.");
    assert_eq!(page(&editor, Some(ids[0])), ["La luce tre volte."]);
    button(
        editor.page().hosts.views.stack(),
        &gettext("Show Book Notes"),
    )
    .emit_clicked();
    settle();
    write("Tutto di notte.");
    assert_eq!(page(&editor, None), ["Tutto di notte."]);

    // One history: text and notes are undone in the order they were written, and
    // each Undo shows where it acted.
    show_view(&rig, "manuscript");
    place_caret(&editor, 3);
    commit(&editor, "X");
    show_view(&rig, "notes");
    act(&rig.window, "undo");
    assert_eq!(buffer_text(&editor), "uno\ndue");
    assert_eq!(shown_view(&editor), "manuscript");
    act(&rig.window, "undo");
    assert_eq!(page(&editor, None), [""; 0]);
    assert_eq!(shown_view(&editor), "notes");
    act(&rig.window, "redo");
    assert_eq!(page(&editor, None), ["Tutto di notte."]);
    assert_agree(&editor, "Undo across views");

    // A chapter that moves keeps its notes.
    show_view(&rig, "manuscript");
    place_caret(&editor, 0);
    act(&rig.window, "move-chapter-down");
    assert_eq!(manifest_ids(&editor), [ids[1], ids[0]]);
    let book = editor.id;
    drop(editor);
    reopened(&rig, book, |book| {
        let text = |id| book.page_notes(id)[0].text();
        assert_eq!(text(Some(ids[0])), "La luce tre volte.");
        assert_eq!(text(None), "Tutto di notte.");
        let short = book.outline_note(ids[1]).expect("the outline note");
        assert_eq!(short.text(), "Arriva la lettera.");
    });
    rig.finish();
}
