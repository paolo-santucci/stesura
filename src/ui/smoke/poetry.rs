//! Smoke scenarios of Poetry (EDT-03, OPT-01), driven through the real window. Nothing is
//! printed, so the golden output stays that of the shell; a failed check panics.

use std::rc::Rc;

use adw::prelude::*;
use stesura_core::manuscript::BlockKind;
use stesura_core::storage::Library;

use super::continuous_editor::{
    act, action_enabled, assert_agree, assert_no_toolkit_warnings, commit, end_group, place_caret,
    settle, switch_feature, Rig,
};
use crate::ui::book_editor::BookEditor;

const FEATURE: &str = "poetry";

/// Runs the scenarios.
///
/// # Panics
/// On the first failed check, and when GTK logged a warning.
pub(super) fn run_all() {
    let app = adw::Application::builder()
        .application_id("io.github.paolo_santucci.Stesura.SmokePoetry")
        .flags(gtk::gio::ApplicationFlags::NON_UNIQUE)
        .build();
    app.register(None::<&gtk::gio::Cancellable>)
        .expect("the smoke application registers");
    offered_only_while_on(&app);
    a_library_from_before_keeps_the_command(&app);
    verse_stays_without_the_command(&app);
    a_key_begins_verse(&app);
    assert_no_toolkit_warnings();
}

/// The entries of the Format menu, in order.
fn format_entries(editor: &BookEditor) -> Vec<&'static str> {
    let report = editor.page().hosts.describe();
    let mut sections = report.main_menu.into_iter();
    let format = sections.find(|(id, _)| *id == "format");
    format.expect("the Format menu").1
}

fn kind(editor: &BookEditor) -> BlockKind {
    let session = editor.session().borrow();
    let manuscript = session.manuscript();
    let first = manuscript.chapters()[0].id();
    let layout = manuscript.chapter_layout(first).expect("a layout");
    layout.blocks[0].kind
}

/// A new library starts without the command. The switch gives it, with its place in the
/// menu, while a book is open, and takes it back; the next book opens as the switch is.
fn offered_only_while_on(app: &adw::Application) {
    let rig = Rig::new(app);
    let (editor, _) = rig.open(&["uno"]);
    let is_there = || rig.window.lookup_action(FEATURE).is_some();
    let shell = [
        "win.bold",
        "win.italic",
        "win.underline",
        "win.strike",
        "win.flush",
        "win.body-paragraph",
    ];
    assert!(!is_there());
    assert_eq!(format_entries(&editor), shell);

    switch_feature(&rig, Some(&editor), FEATURE, true);
    assert!(action_enabled(&rig.window, FEATURE));
    let mut with_poetry = shell.to_vec();
    with_poetry.insert(5, "win.poetry");
    assert_eq!(format_entries(&editor), with_poetry);

    switch_feature(&rig, Some(&editor), FEATURE, false);
    assert!(!is_there());
    assert_eq!(format_entries(&editor), shell);

    switch_feature(&rig, Some(&editor), FEATURE, true);
    drop(editor);
    super::return_to_library(&rig.state);
    assert!(!is_there(), "no book is open");
    let (editor, _) = rig.open(&["due"]);
    assert!(is_there());
    drop(editor);
    rig.finish();
}

/// A window on a library with a book from before the switch starts with the command, and
/// stores that; on a new library it stores the opposite, before the first book (OPT-01).
fn a_library_from_before_keeps_the_command(app: &adw::Application) {
    for has_a_book in [true, false] {
        let root = tempfile::tempdir().expect("a temporary library");
        let library = Library::open(root.path()).expect("the library opens");
        if has_a_book {
            library.create("Il ponte", "it-IT").expect("a book");
        }
        let (window, state) = super::scenario_window(app, library);
        assert_eq!(state.features.enabled(FEATURE), has_a_book);
        let stored = std::fs::read_to_string(root.path().join("library.toml"));
        let stored = stored.expect("the switch is stored at once");
        assert!(
            stored.contains(&format!("poetry = {has_a_book}")),
            "{stored}"
        );
        window.close();
    }
}

/// The command makes verse as one entry of the history. Turned off, the verse stays in
/// the book and on the page, and Body Paragraph and Undo still work on it.
fn verse_stays_without_the_command(app: &adw::Application) {
    let rig = Rig::new(app);
    switch_feature(&rig, None, FEATURE, true);
    let (editor, _): (Rc<BookEditor>, _) = rig.open(&["uno\n\ndue"]);
    place_caret(&editor, 1);
    let plain = kind(&editor);
    act(&rig.window, "poetry");
    let is_verse = |editor: &BookEditor| matches!(kind(editor), BlockKind::StanzaLine { .. });
    assert!(is_verse(&editor));
    assert_agree(&editor, "poetry");
    act(&rig.window, "undo");
    assert_eq!(kind(&editor), plain);
    act(&rig.window, "redo");
    end_group(&editor);

    switch_feature(&rig, Some(&editor), FEATURE, false);
    settle();
    assert!(is_verse(&editor), "the content stays");
    assert_agree(&editor, "poetry turned off");
    act(&rig.window, "body-paragraph");
    assert!(!is_verse(&editor));
    act(&rig.window, "undo");
    assert!(is_verse(&editor));
    assert_agree(&editor, "undo of Body Paragraph");
    drop(editor);
    rig.finish();
}

/// The text of the first chapter as its file has it.
fn source(editor: &BookEditor) -> String {
    let session = editor.session().borrow();
    let chapter = session.manuscript().chapters().first().expect("a chapter");
    stesura_core::markdown::serialise_chapter(chapter)
}

/// Ctrl+Shift+Enter makes room for verse, which the first letter begins, before the
/// first prose of a chapter too.
fn a_key_begins_verse(app: &adw::Application) {
    let rig = Rig::new(app);
    switch_feature(&rig, None, FEATURE, true);
    let (editor, _): (Rc<BookEditor>, _) = rig.open(&["Uno due.\nTre."]);
    place_caret(&editor, 0);
    act(&rig.window, "poetry-paragraph");
    commit(&editor, "R");
    commit(&editor, "osa");
    assert_eq!(source(&editor), "| *Rosa*\n\nUno due.\n\nTre.");
    act(&rig.window, "poetry-paragraph");
    commit(&editor, "Blu");
    assert_eq!(source(&editor), "| *Rosa*\n| *Blu*\n\nUno due.\n\nTre.");
    assert_agree(&editor, "two lines of verse");

    // Between the two parts of a paragraph, and at its end.
    place_caret(&editor, 12);
    act(&rig.window, "poetry-paragraph");
    commit(&editor, "a");
    let split = "| *Rosa*\n| *Blu*\n\nUno\n\n| *a*\n\n&#32;due.\n\nTre.";
    assert_eq!(source(&editor), split);
    // A caret that leaves takes the promise with it.
    let end = editor.view().buffer().char_count();
    place_caret(&editor, end);
    act(&rig.window, "poetry-paragraph");
    place_caret(&editor, 0);
    settle();
    let end = editor.view().buffer().char_count();
    place_caret(&editor, end);
    commit(&editor, "b");
    assert_eq!(source(&editor), format!("{split}\n\nb"));
    assert_agree(&editor, "after the caret left");

    switch_feature(&rig, Some(&editor), FEATURE, false);
    assert!(rig.window.lookup_action("poetry-paragraph").is_none());
    drop(editor);
    rig.finish();
}
