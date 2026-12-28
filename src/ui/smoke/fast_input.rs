//! A person who types on without waiting for the application.
//!
//! Some commands run after the signal that asked for them, on an idle of the main
//! loop. The next key must find them done: a key that came first would write in
//! the place the command is about to leave. Each case asks for a command and has
//! the next key waiting in the queue, as a slow computer or a quick hand does.

use adw::prelude::*;
use gtk::glib;

use super::continuous_editor::{
    act, assert_agree, assert_no_toolkit_warnings, buffer_text, place_caret, settle, wait_until,
    Rig,
};
use crate::ui::book_editor::BookEditor;

/// What the author types in the popover.
const QUESTION: &str = "chi parla?";
const LINE: &str = "Fast typing: the next key finds the command done";

/// Runs the scenario.
///
/// # Panics
/// When a key wrote before the command asked for ahead of it, or on a toolkit
/// warning.
pub(super) fn run_all() {
    let app = adw::Application::builder()
        .application_id("io.github.paolo_santucci.Stesura.SmokeFastInput")
        .flags(gtk::gio::ApplicationFlags::NON_UNIQUE)
        .build();
    app.register(None::<&gtk::gio::Cancellable>)
        .expect("the smoke application registers");
    let found = [
        ("resolve", after_the_popover(&app, true)),
        ("Escape", after_the_popover(&app, false)),
        ("new chapter", after_a_new_chapter(&app)),
        ("join", after_a_join(&app)),
        ("paste", after_a_paste(&app)),
    ];
    let wanted = [
        ("resolve", "uno XY|due".to_owned()),
        ("Escape", "uno \u{FFFC}XY|due".to_owned()),
        ("new chapter", "uno\nXY|\ndue".to_owned()),
        ("join", "unoXY|\ndue".to_owned()),
        ("paste", "uno a\nbXY|due".to_owned()),
    ];
    assert_eq!(found, wanted, "text typed right behind a command");
    assert_no_toolkit_warnings();
    println!("{LINE}");
}

/// Queues two keys the way the display does: one source of the priority of input
/// events, and one letter each time it runs.
fn queue_keys(editor: &BookEditor) {
    let view = editor.view().clone();
    let mut letters = ["X", "Y"].into_iter();
    glib::idle_add_local_full(glib::Priority::DEFAULT, move || {
        let Some(letter) = letters.next() else {
            return glib::ControlFlow::Break;
        };
        let buffer = view.buffer();
        buffer.insert_interactive_at_cursor(letter, true);
        glib::ControlFlow::Continue
    });
}

/// The text after a placeholder's popover closed, with Resolve or with Escape,
/// and two keys followed.
fn after_the_popover(app: &adw::Application, resolve: bool) -> String {
    let rig = Rig::new(app);
    let (editor, _) = rig.open(&["uno due"]);
    let tools = {
        let shell = rig.state.shell.borrow();
        shell.as_ref().expect("the shell").placeholders().clone()
    };
    place_caret(&editor, 4);
    act(&rig.window, "placeholder");
    let (surface, field, button) = tools.popover().parts();
    wait_until("the popover", || surface.is_visible());
    if resolve {
        button.emit_clicked();
    } else {
        field.buffer().set_text(QUESTION);
        surface.popdown();
    }
    queue_keys(&editor);
    finish(rig, &editor, "after the popover")
}

fn after_a_new_chapter(app: &adw::Application) -> String {
    let rig = Rig::new(app);
    let (editor, _) = rig.open(&["uno", "due"]);
    place_caret(&editor, 3);
    let action = rig.window.lookup_action("new-chapter").expect("the action");
    action.activate(None);
    queue_keys(&editor);
    finish(rig, &editor, "after a new chapter")
}

/// Backspace at the start of the second chapter joins it to the first, as a
/// paragraph of its own, with the caret where the first ended.
fn after_a_join(app: &adw::Application) -> String {
    let rig = Rig::new(app);
    let (editor, _) = rig.open(&["uno", "due"]);
    place_caret(&editor, 4);
    editor.view().emit_by_name::<()>("backspace", &[]);
    queue_keys(&editor);
    finish(rig, &editor, "after a join")
}

/// Text with line ends of another system is cleaned before it is written.
fn after_a_paste(app: &adw::Application) -> String {
    let rig = Rig::new(app);
    let (editor, _) = rig.open(&["uno due"]);
    place_caret(&editor, 4);
    let buffer = editor.view().buffer();
    buffer.insert_interactive_at_cursor("a\r\nb", true);
    queue_keys(&editor);
    finish(rig, &editor, "after a paste")
}

/// Lets everything that waits run, and returns the text of the page, with
/// a bar at the caret.
fn finish(rig: Rig, editor: &BookEditor, step: &str) -> String {
    settle();
    let caret = editor.view().buffer().cursor_position();
    let caret = usize::try_from(caret).expect("an offset");
    let mut text: Vec<char> = buffer_text(editor).chars().collect();
    text.insert(caret, '|');
    assert_agree(editor, step);
    rig.finish();
    text.into_iter().collect()
}
