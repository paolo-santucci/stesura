//! Smoke scenarios of LitRPG boxes (EDT-10), in builds that have the module, and on the
//! pages of the page views where those are built too.
//!
//! The keys go through the page as the keyboard sends them, so the order of MOD-07 is
//! part of what is checked. Nothing is printed; a failed check panics.

use std::rc::Rc;

use gtk::gdk::Key;
use gtk::gio;
use gtk::prelude::*;
use stesura_core::editing_session::{BlockLook, FormatRequest};
use stesura_core::manuscript::BlockKind;

use super::continuous_editor::{
    act, assert_agree, assert_no_toolkit_warnings, backspace, buffer_text, commit, end_group,
    enter, place_caret, press, select, settle, switch_feature, wait_until, Rig,
};
use crate::ui::book_editor::BookEditor;
use crate::ui::format_tags::{self, build_tag_table, TagMetrics};
use crate::ui::page_theme::PageTheme;
use crate::ui::{box_frame, edit_actions};

const FEATURE: &str = "litrpg";
const ACTION: &str = "litrpg-box";

/// Runs the scenarios.
///
/// # Panics
/// On the first failed check, and when GTK logged a warning.
pub(super) fn run_all() {
    let app = adw::Application::builder()
        .application_id("io.github.paolo_santucci.Stesura.SmokeLitrpg")
        .flags(gio::ApplicationFlags::NON_UNIQUE)
        .build();
    app.register(None::<&gio::Cancellable>)
        .expect("the smoke application registers");
    a_frame_ends_with_the_text();
    offered_only_while_on(&app);
    written_with_the_keyboard(&app);
    the_first_line_goes_back_to_the_prose(&app);
    the_menu_item_makes_and_unmakes_a_box(&app);
    the_other_keys_of_a_box_are_typing(&app);
    #[cfg(feature = "page-views")]
    written_on_the_pages(&app);
    assert_no_toolkit_warnings();
}

/// The first and last flags of each line of a box in the first chapter, `None` for a
/// block of prose.
fn boxes(editor: &BookEditor) -> Vec<Option<(bool, bool)>> {
    let session = editor.session().borrow();
    let chapter = session.manuscript().chapters().first().expect("a chapter");
    let layout = session.manuscript().chapter_layout(chapter.id());
    layout
        .expect("a layout")
        .blocks
        .iter()
        .map(|block| match block.kind {
            BlockKind::BoxLine { first, last } => Some((first, last)),
            _ => None,
        })
        .collect()
}

fn is_checked(rig: &Rig) -> bool {
    let action = rig.window.lookup_action(ACTION).expect("the module is on");
    action.state().and_then(|state| state.get()) == Some(true)
}

fn open(app: &adw::Application, texts: &[&str]) -> (Rig, Rc<BookEditor>) {
    let rig = Rig::new(app);
    switch_feature(&rig, None, FEATURE, true);
    let (editor, _) = rig.open(texts);
    (rig, editor)
}

/// Makes the paragraphs of a range lines of a box, whether the module is on or not.
fn make_box(editor: &Rc<BookEditor>, from: i32, to: i32) {
    select(editor, from, to);
    edit_actions::format_selection(editor, |start, end| {
        let look = BlockLook::Litrpg;
        Some(FormatRequest::SetLook { start, end, look })
    });
    settle();
}

/// Types one character after the other, as the keyboard does.
fn type_out(editor: &BookEditor, text: &str) {
    for character in text.chars() {
        commit(editor, character.encode_utf8(&mut [0; 4]));
    }
}

/// Between two steps of an edit the last line of the book can be an empty line after a
/// line of a box that is not marked as the last. A frame drawn at that moment ends with
/// the text: once this never returned, and the window stood still.
fn a_frame_ends_with_the_text() {
    let theme = PageTheme::paper();
    let metrics = TagMetrics::new(theme.body_px, 1.0);
    let buffer = gtk::TextBuffer::new(Some(&build_tag_table(&theme, metrics)));
    buffer.set_text("HP 10\n");
    let (start, end) = buffer.bounds();
    for tag in [format_tags::LITRPG, format_tags::LITRPG_FIRST] {
        buffer.apply_tag_by_name(tag, &start, &end);
    }
    let view = gtk::TextView::with_buffer(&buffer);
    let window = gtk::Window::builder().child(&view).build();
    window.set_default_size(400, 300);
    window.present();
    wait_until("the text on screen", || view.visible_rect().height() > 0);
    assert!(box_frame::frames(&view, metrics, false).is_empty());
    assert_eq!(box_frame::frames(&view, metrics, true).len(), 1);
    window.destroy();
}

/// The menu item is there only while the module is on, after Poetry. A box stays a box
/// when it is off, and its keys are then typing.
fn offered_only_while_on(app: &adw::Application) {
    let rig = Rig::new(app);
    let (editor, _) = rig.open(&["Uno.\nHP 10"]);
    make_box(&editor, 5, 10);
    let format = |editor: &BookEditor| {
        let report = editor.page().hosts.describe();
        let sections = report.main_menu.into_iter();
        let mut format = sections.filter(|(name, _)| *name == "format");
        format.next().expect("the Format section").1
    };
    assert_eq!(boxes(&editor), [None, Some((true, true))]);
    assert!(rig.window.lookup_action(ACTION).is_none());
    place_caret(&editor, 5);
    press(&editor, Key::BackSpace, "");
    type_out(&editor, "[[");
    assert_eq!(buffer_text(&editor), "Uno.\n[[HP 10");
    let without = format(&editor);

    switch_feature(&rig, Some(&editor), FEATURE, true);
    let with = format(&editor);
    let place = with.iter().position(|id| *id == "win.litrpg-box");
    let place = place.expect("the item is in the menu");
    // Poetry, right before it, is a module of its own.
    assert_eq!(with[place - 1], "win.flush");
    assert_eq!(with[place + 1], "win.body-paragraph");
    assert!(is_checked(&rig), "the caret is in a box");
    switch_feature(&rig, Some(&editor), FEATURE, false);
    assert_eq!(format(&editor), without);
    assert!(rig.window.lookup_action(ACTION).is_none());
    drop(editor);
    rig.finish();
}

/// `[[` opens a box, Enter adds lines, Enter on the blank last line leaves it, and each
/// is a step of Undo.
fn written_with_the_keyboard(app: &adw::Application) {
    let (rig, editor) = open(app, &["Uno.\nDue."]);
    place_caret(&editor, 4);
    assert!(!enter(&editor), "the first Enter is typing");
    type_out(&editor, "[[");
    assert_eq!(buffer_text(&editor), "Uno.\n\nDue.");
    assert_eq!(boxes(&editor), [None, Some((true, true)), None]);
    assert!(is_checked(&rig));
    type_out(&editor, "HP 10");
    assert!(!enter(&editor));
    type_out(&editor, "MP 4");
    assert_eq!(buffer_text(&editor), "Uno.\nHP 10\nMP 4\nDue.");
    let two = [None, Some((true, false)), Some((false, true)), None];
    assert_eq!(boxes(&editor), two);
    assert_agree(&editor, "a box of two lines");

    // A blank line inside the box is one of its lines, never a scene break.
    assert!(!enter(&editor));
    assert_eq!(boxes(&editor).len(), 5);
    end_group(&editor);
    assert!(enter(&editor), "the box is left");
    assert_eq!(buffer_text(&editor), "Uno.\nHP 10\nMP 4\n\nDue.");
    let left = [None, two[1], two[2], None, None];
    assert_eq!(boxes(&editor), left);
    assert!(!is_checked(&rig));
    assert_agree(&editor, "out of the box");

    act(&rig.window, "undo");
    assert_eq!(boxes(&editor).len(), 5);
    assert_eq!(boxes(&editor)[3], Some((false, true)), "back in the box");
    act(&rig.window, "redo");
    assert_eq!(boxes(&editor), left);

    // Only at the start of a line: elsewhere the brackets are prose.
    type_out(&editor, "a[[");
    assert_eq!(boxes(&editor), left);
    assert!(buffer_text(&editor).contains("a[["));
    drop(editor);
    rig.finish();
}

/// Backspace at the start of a box gives its first line back to the prose; inside it is
/// typing.
fn the_first_line_goes_back_to_the_prose(app: &adw::Application) {
    let (rig, editor) = open(app, &["Uno.\nHP\nMP"]);
    make_box(&editor, 5, 10);
    place_caret(&editor, 5);
    assert!(press(&editor, Key::BackSpace, ""));
    assert_eq!(buffer_text(&editor), "Uno.\nHP\nMP");
    assert_eq!(boxes(&editor), [None, None, Some((true, true))]);
    act(&rig.window, "undo");
    assert_eq!(
        boxes(&editor),
        [None, Some((true, false)), Some((false, true))]
    );
    place_caret(&editor, 8);
    assert!(!press(&editor, Key::BackSpace, ""), "the second line");
    backspace(&editor);
    assert_eq!(buffer_text(&editor), "Uno.\nHPMP");
    assert_eq!(boxes(&editor), [None, Some((true, true))]);
    assert_agree(&editor, "joined lines");
    drop(editor);
    rig.finish();
}

/// The item of the menu makes the paragraphs of the selection lines of a box, and in a
/// box makes its lines prose again.
fn the_menu_item_makes_and_unmakes_a_box(app: &adw::Application) {
    let (rig, editor) = open(app, &["Uno.\nHP\nMP"]);
    place_caret(&editor, 6);
    act(&rig.window, ACTION);
    assert_eq!(boxes(&editor), [None, Some((true, true)), None]);
    assert!(is_checked(&rig));
    act(&rig.window, ACTION);
    assert_eq!(boxes(&editor), [None, None, None]);
    assert!(!is_checked(&rig));
    select(&editor, 5, 10);
    act(&rig.window, ACTION);
    assert_eq!(
        boxes(&editor),
        [None, Some((true, false)), Some((false, true))]
    );
    assert_agree(&editor, "a box from the menu");
    drop(editor);
    rig.finish();
}

/// Shift+Enter adds a line and never leaves the box.
fn the_other_keys_of_a_box_are_typing(app: &adw::Application) {
    let (rig, editor) = open(app, &[""]);
    type_out(&editor, "[[HP");
    assert!(!enter(&editor));
    let shifted = crate::ui::page_keys::KeyPress {
        key: Key::Return,
        held: gtk::gdk::ModifierType::SHIFT_MASK,
    };
    assert!(!editor.page().area.keys().offer(&shifted, false));
    let plain = crate::ui::page_keys::KeyPress {
        key: Key::Return,
        held: gtk::gdk::ModifierType::empty(),
    };
    assert!(
        !editor.page().area.keys().offer(&plain, true),
        "the input method composes"
    );
    let two = [Some((true, false)), Some((false, true))];
    assert_eq!(boxes(&editor), two);
    assert!(editor.page().area.keys().offer(&plain, false));
    settle();
    assert_eq!(boxes(&editor), [Some((true, true)), None]);
    drop(editor);
    rig.finish();
}

/// The same keys on the pages, whose surface is another widget.
#[cfg(feature = "page-views")]
fn written_on_the_pages(app: &adw::Application) {
    let rig = Rig::new(app);
    switch_feature(&rig, None, FEATURE, true);
    switch_feature(&rig, None, "page-views", true);
    let (editor, _) = rig.open(&["Uno.\nDue."]);
    let layouts = rig.window.lookup_action("page-layout");
    let layouts = layouts.expect("the module offers layouts");
    layouts.activate(Some(&crate::ui::paged::SINGLE.to_variant()));
    settle();
    place_caret(&editor, 5);
    for bracket in ["[", "["] {
        let buffer = editor.view().buffer();
        buffer.begin_user_action();
        buffer.insert_interactive_at_cursor(bracket, true);
        buffer.end_user_action();
        settle();
    }
    super::continuous_editor::wait_until("the box", || boxes(&editor)[1].is_some());
    assert_eq!(buffer_text(&editor), "Uno.\nDue.");
    assert!(press(&editor, Key::BackSpace, ""));
    assert_eq!(boxes(&editor), [None, None]);
    drop(editor);
    rig.finish();
}
