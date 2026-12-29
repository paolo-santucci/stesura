//! Smoke scenarios of Chapter Notes Pages (NOT-01, OPT-01, OPT-03), driven through the
//! real window. Nothing is printed, so the golden output stays that of the shell; a
//! failed check panics.

use std::rc::Rc;

use adw::prelude::*;
use gettextrs::gettext;
use uuid::Uuid;

use super::author_tools::{show_view, shown_view};
use super::continuous_editor::{
    act, assert_agree, assert_no_toolkit_warnings, descendants, place_caret, settle,
    switch_feature, Rig,
};
use crate::ui::book_editor::BookEditor;
use crate::ui::note_tools::NoteTools;

const FEATURE: &str = "chapter-notes";

/// Runs the scenarios.
///
/// # Panics
/// On the first failed check, and when GTK logged a warning.
pub(super) fn run_all() {
    let app = adw::Application::builder()
        .application_id("io.github.paolo_santucci.Stesura.SmokeChapterNotes")
        .flags(gtk::gio::ApplicationFlags::NON_UNIQUE)
        .build();
    app.register(None::<&gtk::gio::Cancellable>)
        .expect("the smoke application registers");
    a_page_for_each_chapter_while_on(&app);
    written_notes_stay_within_reach(&app);
    assert_no_toolkit_warnings();
}

fn tools(rig: &Rig) -> Rc<NoteTools> {
    let shell = rig.state.shell.borrow();
    shell.as_ref().expect("the shell").notes().clone()
}

/// Writes in the first note of the page on screen.
fn write(rig: &Rig, text: &str) {
    tools(rig).note_views()[0].buffer().set_text(text);
    settle();
}

fn notes(editor: &BookEditor, page: Option<Uuid>) -> Vec<String> {
    let session = editor.session().borrow();
    let notes = session.manuscript().page_notes(page);
    notes.iter().map(|note| note.text()).collect()
}

/// The button that goes from the notes of a chapter to those of the book and back,
/// or `None` while it is hidden.
fn other_page(editor: &BookEditor) -> Option<gtk::Button> {
    let labels = [gettext("Show Book Notes"), gettext("Show Chapter Notes")];
    descendants(editor.page().hosts.views.stack().upcast_ref())
        .into_iter()
        .filter_map(|widget| widget.downcast::<gtk::Button>().ok())
        .find(|button| {
            button
                .label()
                .is_some_and(|own| labels.contains(&own.into()))
        })
        .filter(|button| button.get_visible())
}

/// What the button offers, as text.
fn offer(editor: &BookEditor) -> Option<String> {
    let button = other_page(editor)?;
    button.label().map(Into::into)
}

/// A new library has the notes of the book only. The switch gives each chapter a page
/// and takes it back while the view is on screen.
fn a_page_for_each_chapter_while_on(app: &adw::Application) {
    let rig = Rig::new(app);
    let (editor, ids) = rig.open(&["uno", "due"]);
    show_view(&rig, "notes");
    assert_eq!(offer(&editor), None, "only the book has a page");
    write(&rig, "Tutto di notte.");
    assert_eq!(notes(&editor, None), ["Tutto di notte."]);

    switch_feature(&rig, Some(&editor), FEATURE, true);
    assert_eq!(offer(&editor), Some(gettext("Show Book Notes")));
    write(&rig, "La luce tre volte.");
    assert_eq!(notes(&editor, Some(ids[0])), ["La luce tre volte."]);

    // The page follows the caret, and the notes of the book are one button away.
    show_view(&rig, "manuscript");
    place_caret(&editor, 5);
    show_view(&rig, "notes");
    write(&rig, "Marea.");
    assert_eq!(notes(&editor, Some(ids[1])), ["Marea."]);
    other_page(&editor).expect("the button").emit_clicked();
    settle();
    assert_eq!(offer(&editor), Some(gettext("Show Chapter Notes")));
    write(&rig, "Sempre di notte.");
    assert_eq!(notes(&editor, None), ["Sempre di notte."]);
    assert_agree(&editor, "notes of a chapter");
    drop(editor);
    rig.finish();
}

/// Turned off, a chapter with notes keeps its page (OPT-03) and one without has none.
/// Undo and Redo go where the note was, and an author who takes the last letter away
/// stays on the page until they leave it.
fn written_notes_stay_within_reach(app: &adw::Application) {
    let rig = Rig::new(app);
    switch_feature(&rig, None, FEATURE, true);
    let (editor, ids) = rig.open(&["uno", "due"]);
    show_view(&rig, "notes");
    write(&rig, "La luce tre volte.");
    switch_feature(&rig, Some(&editor), FEATURE, false);
    assert_eq!(notes(&editor, Some(ids[0])), ["La luce tre volte."]);
    assert_eq!(offer(&editor), Some(gettext("Show Book Notes")));

    show_view(&rig, "manuscript");
    act(&rig.window, "undo");
    assert_eq!(shown_view(&editor), "notes");
    assert_eq!(notes(&editor, Some(ids[0])), [""; 0]);
    assert_eq!(offer(&editor), Some(gettext("Show Book Notes")));
    act(&rig.window, "redo");
    assert_eq!(notes(&editor, Some(ids[0])), ["La luce tre volte."]);

    write(&rig, "");
    assert_eq!(notes(&editor, Some(ids[0])), [""; 0]);
    write(&rig, "Di nuovo.");
    assert_eq!(notes(&editor, Some(ids[0])), ["Di nuovo."]);

    // The other chapter has no note, so the view shows those of the book.
    show_view(&rig, "manuscript");
    place_caret(&editor, 5);
    show_view(&rig, "notes");
    assert_eq!(offer(&editor), None);
    write(&rig, "Tutto di notte.");
    assert_eq!(notes(&editor, None), ["Tutto di notte."]);
    assert_eq!(notes(&editor, Some(ids[1])), [""; 0]);
    assert_agree(&editor, "notes without the module");
    drop(editor);
    rig.finish();
}
