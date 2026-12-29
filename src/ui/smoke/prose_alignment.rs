//! Smoke scenarios of the alignment of prose (EDT-05; mockups 57 and 58), in builds that
//! have the module, and on the pages of the page views where those are built too.
//!
//! Nothing is printed; a failed check panics.

use std::rc::Rc;

use gtk::gio;
use gtk::prelude::*;
use stesura_core::manuscript::Alignment;

use super::continuous_editor::{
    act, assert_agree, assert_no_toolkit_warnings, buffer_text, place_caret, select, settle,
    switch_feature, Rig,
};
use crate::ui::book_editor::BookEditor;
use crate::ui::format_tags::alignment_at;

const FEATURE: &str = "alignment-fonts";
const PARAGRAPH: &str = "align-paragraph";
const PROSE: &str = "align-prose";

/// Runs the scenarios.
///
/// # Panics
/// On the first failed check, and when GTK logged a warning.
pub(super) fn run_all() {
    let app = adw::Application::builder()
        .application_id("io.github.paolo_santucci.Stesura.SmokeAlignment")
        .flags(gio::ApplicationFlags::NON_UNIQUE)
        .build();
    app.register(None::<&gio::Cancellable>)
        .expect("the smoke application registers");
    offered_only_while_on(&app);
    the_paragraphs_of_the_selection_stand_where_asked(&app);
    all_the_prose_moves_with_one_undo(&app);
    assert_no_toolkit_warnings();
}

fn open(app: &adw::Application, texts: &[&str]) -> (Rig, Rc<BookEditor>) {
    let rig = Rig::new(app);
    switch_feature(&rig, None, FEATURE, true);
    let (editor, _) = rig.open(texts);
    (rig, editor)
}

/// Chooses `word` in the row of `action`.
fn choose(rig: &Rig, action: &str, word: &str) {
    let action = rig.window.lookup_action(action).expect("the module is on");
    action.activate(Some(&word.to_variant()));
    settle();
}

/// The choice the row of `action` shows as on.
fn shown(rig: &Rig, action: &str) -> String {
    let action = rig.window.lookup_action(action).expect("the module is on");
    let state = action.state().and_then(|state| state.get());
    state.expect("a word")
}

/// Where each paragraph of the page stands.
fn edges(editor: &BookEditor) -> Vec<Option<Alignment>> {
    let buffer = editor.view().buffer();
    let lines = 0..buffer.line_count();
    lines
        .map(|line| alignment_at(&buffer.iter_at_line(line).expect("a line")))
        .collect()
}

/// The two rows are in the Format menu only while the module is on. A paragraph stays
/// where it is when it is off.
fn offered_only_while_on(app: &adw::Application) {
    let (rig, editor) = open(app, &["Uno.\nDue."]);
    let format = || {
        let report = editor.page().hosts.describe();
        let sections = report.main_menu.into_iter();
        let mut format = sections.filter(|(name, _)| *name == "format");
        format.next().expect("the Format section").1
    };
    assert!(format().ends_with(&["win.align-paragraph", "win.align-prose"]));
    place_caret(&editor, 6);
    choose(&rig, PARAGRAPH, "right");
    switch_feature(&rig, Some(&editor), FEATURE, false);
    assert!(!format().contains(&"win.align-paragraph"));
    assert!(rig.window.lookup_action(PARAGRAPH).is_none());
    assert_eq!(edges(&editor)[1], Some(Alignment::Right));
    drop(editor);
    rig.finish();
}

fn the_paragraphs_of_the_selection_stand_where_asked(app: &adw::Application) {
    let (rig, editor) = open(app, &["Uno.\nDue.\nTre.\n"]);
    let text = buffer_text(&editor);
    assert_eq!(shown(&rig, PARAGRAPH), "justify");
    select(&editor, 6, 12);
    choose(&rig, PARAGRAPH, "center");
    let (center, justify) = (Some(Alignment::Center), Some(Alignment::Justify));
    assert_eq!(edges(&editor)[..3], [justify, center, center]);
    assert_eq!(shown(&rig, PARAGRAPH), "center");
    assert_eq!(shown(&rig, PROSE), "justify");
    place_caret(&editor, 0);
    settle();
    assert_eq!(shown(&rig, PARAGRAPH), "justify");
    act(&rig.window, "undo");
    assert_eq!(edges(&editor)[..3], [justify; 3]);
    act(&rig.window, "redo");
    assert_eq!(edges(&editor)[..3], [justify, center, center]);
    // Back to where the book stands: the paragraph has no place of its own any more.
    select(&editor, 6, 12);
    choose(&rig, PARAGRAPH, "justify");
    assert_eq!(edges(&editor)[..3], [justify; 3]);
    // The empty last paragraph has no character that could carry a tag.
    let end = editor.view().buffer().char_count();
    place_caret(&editor, end);
    choose(&rig, PARAGRAPH, "left");
    assert_eq!(shown(&rig, PARAGRAPH), "left");
    assert_eq!(buffer_text(&editor), text);
    assert_agree(&editor, "after the alignment");
    drop(editor);
    rig.finish();
}

fn all_the_prose_moves_with_one_undo(app: &adw::Application) {
    let (rig, editor) = open(app, &["Uno.\nDue.", "Tre."]);
    place_caret(&editor, 6);
    choose(&rig, PARAGRAPH, "right");
    choose(&rig, PROSE, "left");
    let (left, right) = (Some(Alignment::Left), Some(Alignment::Right));
    assert_eq!(edges(&editor), [left, right, left]);
    assert_eq!(shown(&rig, PROSE), "left");
    let caret = || editor.view().buffer().cursor_position();
    assert_eq!(caret(), 6, "the author stays where they write");
    act(&rig.window, "undo");
    let justify = Some(Alignment::Justify);
    assert_eq!(edges(&editor), [justify, right, justify]);
    assert_eq!((shown(&rig, PROSE).as_str(), caret()), ("justify", 6));
    assert_agree(&editor, "after the alignment");
    drop(editor);
    rig.finish();
}
