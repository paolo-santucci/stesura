//! Smoke scenarios of a new chapter: its page comes to the middle of the window,
//! and the author writes on in it (DOC-04, UX-17).
//!
//! Every way of making a chapter is driven in the real window. Nothing is
//! printed, so the golden output does not change; a failed check panics.

use std::rc::Rc;
use std::time::Duration;

use adw::prelude::*;
use gtk::gio;

use super::author_tools::show_view;
use super::continuous_editor::{
    act, assert_agree, assert_no_toolkit_warnings, buffer_text, enter, manifest_ids, place_caret,
    run_loop_for, wait_until, Rig,
};
use super::launch::find_named;
use crate::ui::book_editor::BookEditor;

/// Time for the page to settle: GTK lays the text out in the background.
const SETTLE: Duration = Duration::from_millis(400);

/// Runs the scenarios.
///
/// # Panics
/// On the first failed check, and when GTK logged a warning.
pub(super) fn run_all() {
    let app = adw::Application::builder()
        .application_id("io.github.paolosantucci.Stesura.SmokeNewPage")
        .flags(gio::ApplicationFlags::NON_UNIQUE)
        .build();
    app.register(None::<&gio::Cancellable>)
        .expect("the smoke application registers");
    let long = vec!["Elisa attraversò il ponte prima dell'alba."; 120].join("\n\n");
    for first in ["uno due", &long] {
        by_command(&app, first);
        by_the_row_of_the_pane(&app, first);
        by_the_third_enter(&app, first);
        by_a_split(&app, first);
        behind_the_outline(&app, first);
    }
    assert_no_toolkit_warnings();
}

/// Shift+Ctrl+N, at the end of the book and between two chapters, and its Redo.
fn by_command(app: &adw::Application, first: &str) {
    let rig = Rig::new(app);
    let (editor, _) = rig.open(&[first]);
    let end = editor.view().buffer().char_count();
    place_caret(&editor, end);
    editor.surface().reveal_caret();
    run_loop_for(SETTLE);
    act(&rig.window, "new-chapter");
    assert_new_page(&editor, 1, "the last chapter");
    // The caret goes back: the next chapter is made between the two.
    place_caret(&editor, 0);
    editor.surface().reveal_caret();
    run_loop_for(SETTLE);
    act(&rig.window, "new-chapter");
    assert_eq!(manifest_ids(&editor).len(), 3);
    assert_new_page(&editor, 1, "a chapter between two");
    act(&rig.window, "undo");
    editor.surface().scroll().set_value(0.0);
    run_loop_for(SETTLE);
    act(&rig.window, "redo");
    assert_new_page(&editor, 1, "Redo");
    drop(editor);
    rig.finish();
}

/// The row at the bottom of the BOOK pane, which takes the focus when clicked.
fn by_the_row_of_the_pane(app: &adw::Application, first: &str) {
    let rig = Rig::new(app);
    let (editor, _) = rig.open(&[first]);
    let row = find_named(rig.window.upcast_ref(), "new-chapter")
        .and_downcast::<gtk::Button>()
        .expect("the row of the pane");
    row.grab_focus();
    row.emit_clicked();
    assert_new_page(&editor, 1, "the row of the pane");
    drop(editor);
    rig.finish();
}

fn by_the_third_enter(app: &adw::Application, first: &str) {
    let rig = Rig::new(app);
    let (editor, _) = rig.open(&[first]);
    let end = editor.view().buffer().char_count();
    place_caret(&editor, end);
    editor.surface().reveal_caret();
    run_loop_for(SETTLE);
    for _ in 0..3 {
        enter(&editor);
    }
    assert_new_page(&editor, 1, "the third Enter");
    drop(editor);
    rig.finish();
}

/// The text after the caret goes to the new page, which starts with it.
fn by_a_split(app: &adw::Application, first: &str) {
    let rig = Rig::new(app);
    let (editor, _) = rig.open(&[first]);
    place_caret(&editor, 4);
    act(&rig.window, "split-chapter");
    assert_new_page(&editor, 1, "a split");
    drop(editor);
    rig.finish();
}

/// A chapter that comes while another view is on screen is on the page when the
/// Manuscript comes back.
fn behind_the_outline(app: &adw::Application, first: &str) {
    let rig = Rig::new(app);
    let (editor, _) = rig.open(&[first, "tre"]);
    place_caret(&editor, 0);
    act(&rig.window, "new-chapter");
    act(&rig.window, "undo");
    show_view(&rig, "outline");
    act(&rig.window, "redo");
    show_view(&rig, "manuscript");
    assert_new_page(&editor, 1, "back from the Outline");
    drop(editor);
    rig.finish();
}

/// The caret is at the start of chapter `index`, with the focus, and its sheet is
/// in the middle of the window, and stays there; a sheet taller than the window
/// shows its head.
fn assert_new_page(editor: &Rc<BookEditor>, index: usize, how: &str) {
    let view = editor.view();
    let desk = f64::from(view.theme().desk_top) * view.zoom();
    // The desk shown above and below the sheet.
    let around = || {
        let sheet = view.sheet_rect_of(index)?;
        let shown = view.visible_rect();
        let above = sheet.top - f64::from(shown.y());
        let below = f64::from(shown.y() + shown.height()) - sheet.bottom;
        Some((above, below))
    };
    let is_in_place = || {
        around().is_some_and(|(above, below)| (above - desk).abs() <= 2.0 && below <= desk + 2.0)
    };
    let length = buffer_text(editor).chars().count();
    let how = format!("{how}, {length} characters");
    wait_until(&format!("the new page: {how}"), is_in_place);
    run_loop_for(SETTLE);
    assert!(
        is_in_place(),
        "{how}: desk above and below the new page: {:?}, expected {desk}",
        around()
    );
    assert_agree(editor, &how);
    let start = view.chapter_start(index).expect("the new chapter");
    assert_eq!(view.buffer().cursor_position(), start.offset(), "{how}");
    assert!(view.has_focus(), "{how}: the author writes on in the page");
}
