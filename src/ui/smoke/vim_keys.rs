//! Smoke scenarios of the Vim keys (EDT-09), in builds that have the module: on the
//! continuous page, and on the pages and in a LitRPG box where those are built too.
//!
//! The keys go through the page as the keyboard sends them, so the order of MOD-07 is
//! part of what is checked. Nothing is printed; a failed check panics.

use std::fs;
use std::rc::Rc;
use std::time::Duration;

use adw::prelude::*;
use gettextrs::pgettext;
use gtk::gdk::{Key, ModifierType};
use gtk::gio;
use gtk::glib::translate::IntoGlib;

use super::continuous_editor::{
    act, assert_agree, assert_no_toolkit_warnings, buffer_text, commit, descendants, place_caret,
    run_loop_for, select, settle, switch_feature, wait_until, Rig,
};
use crate::ui::book_editor::BookEditor;
use crate::ui::page_keys::KeyPress;

const FEATURE: &str = "vim-keys";
const NONE: ModifierType = ModifierType::empty();

/// Runs the scenarios.
///
/// # Panics
/// On the first failed check, and when GTK logged a warning.
pub(super) fn run_all() {
    let app = adw::Application::builder()
        .application_id("io.github.paolo_santucci.Stesura.SmokeVimKeys")
        .flags(gio::ApplicationFlags::NON_UNIQUE)
        .build();
    app.register(None::<&gio::Cancellable>)
        .expect("the smoke application registers");
    the_switch_belongs_to_the_computer(&app);
    the_mode_is_always_on_screen(&app);
    moves(&app);
    edits_are_steps_of_undo(&app);
    lines_are_copied_and_pasted_as_lines(&app);
    formatting_goes_with_the_words(&app);
    selections(&app);
    the_pointer_and_find_move_the_same_caret(&app);
    ctrl_u_scrolls_and_underlines(&app);
    the_keys_are_listed(&app);
    #[cfg(feature = "litrpg")]
    the_keys_come_before_those_of_a_box(&app);
    #[cfg(feature = "page-views")]
    on_the_pages(&app);
    assert_no_toolkit_warnings();
}

fn open(app: &adw::Application, texts: &[&str]) -> (Rig, Rc<BookEditor>) {
    let rig = Rig::new(app);
    switch_feature(&rig, None, FEATURE, true);
    let (editor, _) = rig.open(texts);
    editor.page().area.grab_focus();
    place_caret(&editor, 0);
    settle();
    (rig, editor)
}

fn offer(editor: &BookEditor, key: Key, held: ModifierType) -> bool {
    let taken = editor
        .page()
        .area
        .keys()
        .offer(&KeyPress { key, held }, false);
    settle();
    taken
}

fn key_writing(character: char) -> Key {
    match character {
        ' ' => Key::space,
        '$' => Key::dollar,
        '(' => Key::parenleft,
        ')' => Key::parenright,
        '.' => Key::period,
        '/' => Key::slash,
        '[' => Key::bracketleft,
        ']' => Key::bracketright,
        // The name of the key of a letter or a digit is the character.
        other => Key::from_name(other.to_string()).expect("a letter or a digit"),
    }
}

/// Presses the key of each character; one that nobody takes is typed.
fn keys(editor: &BookEditor, characters: &str) {
    for character in characters.chars() {
        if !offer(editor, key_writing(character), NONE) {
            commit(editor, character.encode_utf8(&mut [0; 4]));
        }
    }
    // A paste waits for the clipboard.
    run_loop_for(Duration::from_millis(30));
}

fn esc(editor: &BookEditor) {
    assert!(offer(editor, Key::Escape, NONE), "Esc is a key of Vim");
}

fn caret(editor: &BookEditor) -> i32 {
    editor.view().buffer().cursor_position()
}

fn selected(editor: &BookEditor) -> Option<(i32, i32)> {
    let bounds = editor.view().buffer().selection_bounds();
    bounds.map(|(start, end)| (start.offset(), end.offset()))
}

/// The mode on screen by its English name, whatever language the smoke runs in.
fn mode(editor: &BookEditor) -> Option<String> {
    let shown = editor.page().project.shown_mode()?;
    let names = [
        ("Normal", pgettext("vim mode", "Normal")),
        ("Insert", pgettext("vim mode", "Insert")),
        ("Visual", pgettext("vim mode", "Visual")),
    ];
    let name = names
        .into_iter()
        .find(|(_, translated)| *translated == shown);
    Some(name.map_or(shown, |(name, _)| name.to_owned()))
}

/// The switch goes to the settings of the computer and leaves the library as it was
/// (OPT-04). Without it no key is taken.
fn the_switch_belongs_to_the_computer(app: &adw::Application) {
    let rig = Rig::new(app);
    let (editor, _) = rig.open(&["uno due"]);
    let library = rig.root.path().join("library.toml");
    let before = fs::read_to_string(&library).ok();
    place_caret(&editor, 0);
    assert!(!offer(&editor, Key::w, NONE));
    assert_eq!(mode(&editor), None);

    switch_feature(&rig, Some(&editor), FEATURE, true);
    assert!(rig.state.features.enabled(FEATURE));
    assert_eq!(fs::read_to_string(&library).ok(), before);
    let device = fs::read_to_string(rig.device.path().join("page-look.toml"));
    assert!(device.expect("the settings").contains("vim_keys = true"));
    assert_eq!(mode(&editor).as_deref(), Some("Normal"));
    assert!(!editor.view().is_cursor_visible(), "a block is drawn");
    keys(&editor, "w");
    assert_eq!(caret(&editor), 4);

    switch_feature(&rig, Some(&editor), FEATURE, false);
    assert_eq!(mode(&editor), None);
    assert!(editor.view().is_cursor_visible());
    keys(&editor, "w");
    assert_eq!(buffer_text(&editor), "uno wdue");
    drop(editor);
    rig.finish();
}

/// The label follows the mode, stays bright when the chrome dims, and leads the
/// subtitle of a narrow window (NAT-02; mockups 38, 39 and 47).
fn the_mode_is_always_on_screen(app: &adw::Application) {
    let (rig, editor) = open(app, &["uno due"]);
    keys(&editor, "i");
    assert_eq!(mode(&editor).as_deref(), Some("Insert"));
    assert!(editor.view().is_cursor_visible());
    esc(&editor);
    assert_eq!(mode(&editor).as_deref(), Some("Normal"));
    keys(&editor, "v");
    assert_eq!(mode(&editor).as_deref(), Some("Visual"));
    keys(&editor, "V");
    assert_eq!(mode(&editor).as_deref(), Some("Visual"));
    esc(&editor);
    assert_eq!(mode(&editor).as_deref(), Some("Normal"));

    let project = &editor.page().project;
    let chrome = || {
        let shell = rig.state.shell.borrow();
        let shell = shell.as_ref().expect("the book has a shell");
        shell.navigation().chrome_widgets()
    };
    let is_dimmed = |widget: &gtk::Widget| {
        let chrome = chrome();
        chrome
            .iter()
            .any(|part| part == widget || widget.is_ancestor(part))
    };
    let marks: Vec<gtk::Widget> = descendants(project.widget().upcast_ref())
        .into_iter()
        .filter(|widget| widget.has_css_class("mode-mark"))
        .collect();
    assert_eq!(marks.len(), 2, "one on the desk and one in the pane");
    assert!(!marks.iter().any(is_dimmed));
    assert!(is_dimmed(project.header().upcast_ref()));

    rig.window.set_default_size(400, 860);
    wait_until("the narrow window", || {
        let mode = pgettext("vim mode", "Normal");
        project
            .status_subtitle()
            .starts_with(&format!("{mode} \u{b7} "))
    });
    assert_eq!(mode(&editor), None, "the header has it");
    assert!(!is_dimmed(project.header().upcast_ref()));
    drop(editor);
    rig.finish();
}

fn moves(app: &adw::Application) {
    let long = "parola ".repeat(60);
    let first = format!("Uno due. Tre quattro.\n{}", long.trim_end());
    let (rig, editor) = open(app, &[&first, "Fine del libro."]);
    for (typed, at) in [
        ("w", 4),
        ("e", 6),
        ("b", 4),
        ("$", 20),
        ("0", 0),
        ("3l", 3),
        ("h", 2),
        (")", 9),
        ("(", 0),
    ] {
        keys(&editor, typed);
        assert_eq!(caret(&editor), at, "after {typed}");
    }
    // A step is a line of the page, not a paragraph, and it keeps its column.
    keys(&editor, "5l");
    keys(&editor, "j");
    let below = caret(&editor);
    assert!(below >= 22, "in the second paragraph: {below}");
    keys(&editor, "j");
    let next = caret(&editor);
    assert!(next > below + 20 && next < below + 120, "one line: {next}");
    keys(&editor, "2k");
    assert_eq!(caret(&editor), 5);
    let start = i32::try_from(first.chars().count() + 1).expect("a short book");
    for (typed, at) in [("]]", start), ("[[", 0), ("G", start), ("gg", 0)] {
        keys(&editor, typed);
        assert_eq!(caret(&editor), at, "after {typed}");
    }
    // The last line of the book is not left to its end.
    keys(&editor, "Gwj");
    assert_eq!(caret(&editor), start + 5);
    assert_eq!(buffer_text(&editor), format!("{first}\nFine del libro."));
    drop(editor);
    rig.finish();
}

fn edits_are_steps_of_undo(app: &adw::Application) {
    let (rig, editor) = open(app, &["uno due tre\nquattro"]);
    keys(&editor, "dw");
    assert_eq!(buffer_text(&editor), "due tre\nquattro");
    keys(&editor, "u");
    assert_eq!(buffer_text(&editor), "uno due tre\nquattro");
    assert!(offer(&editor, Key::r, ModifierType::CONTROL_MASK));
    assert_eq!(buffer_text(&editor), "due tre\nquattro");
    keys(&editor, "cwDUE");
    esc(&editor);
    assert_eq!(buffer_text(&editor), "DUE tre\nquattro");
    assert_eq!(caret(&editor), 2);
    keys(&editor, "A.");
    esc(&editor);
    keys(&editor, "onuova");
    esc(&editor);
    assert_eq!(buffer_text(&editor), "DUE tre.\nnuova\nquattro");
    keys(&editor, "Oprima");
    esc(&editor);
    assert_eq!(buffer_text(&editor), "DUE tre.\nprima\nnuova\nquattro");
    keys(&editor, "ggx2lD");
    assert_eq!(buffer_text(&editor), "UE\nprima\nnuova\nquattro");
    assert_agree(&editor, "the edits of Vim");
    drop(editor);
    rig.finish();
}

fn lines_are_copied_and_pasted_as_lines(app: &adw::Application) {
    let (rig, editor) = open(app, &["uno\ndue\ntre"]);
    keys(&editor, "yyp");
    assert_eq!(buffer_text(&editor), "uno\nuno\ndue\ntre");
    assert_eq!(caret(&editor), 4);
    keys(&editor, "u");
    assert_eq!(buffer_text(&editor), "uno\ndue\ntre", "one step of Undo");
    keys(&editor, "G2P");
    assert_eq!(buffer_text(&editor), "uno\ndue\nuno\nuno\ntre");
    keys(&editor, "u");
    assert_eq!(buffer_text(&editor), "uno\ndue\ntre", "one step of Undo");
    keys(&editor, "ggddp");
    assert_eq!(buffer_text(&editor), "due\nuno\ntre");
    keys(&editor, "ggylP");
    assert_eq!(buffer_text(&editor), "ddue\nuno\ntre");
    assert_eq!(caret(&editor), 0);
    keys(&editor, "3p");
    assert_eq!(buffer_text(&editor), "dddddue\nuno\ntre");
    keys(&editor, "u");
    assert_eq!(buffer_text(&editor), "ddue\nuno\ntre");
    assert_agree(&editor, "pasted lines");
    drop(editor);
    rig.finish();
}

/// What is cut and pasted keeps its italic.
fn formatting_goes_with_the_words(app: &adw::Application) {
    let (rig, editor) = open(app, &["uno due tre"]);
    select(&editor, 4, 7);
    act(&rig.window, "italic");
    let italics = || {
        let session = editor.session().borrow();
        let chapter = session.manuscript().chapters().first().expect("a chapter");
        let layout = session.manuscript().chapter_layout(chapter.id());
        layout.expect("a layout").marks.len()
    };
    assert_eq!(italics(), 1);
    place_caret(&editor, 4);
    keys(&editor, "dw$p");
    assert_eq!(buffer_text(&editor), "uno tredue ");
    assert_eq!(italics(), 1);
    drop(editor);
    rig.finish();
}

fn selections(app: &adw::Application) {
    let (rig, editor) = open(app, &["uno due\ntre\nquattro"]);
    keys(&editor, "v");
    assert_eq!(selected(&editor), Some((0, 1)));
    keys(&editor, "e");
    assert_eq!(selected(&editor), Some((0, 3)));
    keys(&editor, "o");
    assert_eq!((selected(&editor), caret(&editor)), (Some((0, 3)), 0));
    keys(&editor, "oV");
    assert_eq!(selected(&editor), Some((0, 7)));
    keys(&editor, "jd");
    assert_eq!(buffer_text(&editor), "quattro");
    assert_eq!(
        (selected(&editor), mode(&editor).as_deref()),
        (None, Some("Normal"))
    );
    drop(editor);
    rig.finish();
}

/// A selection made with the pointer is Visual mode, a click is Normal mode, and Find
/// goes to its hits. In Insert mode they change nothing.
fn the_pointer_and_find_move_the_same_caret(app: &adw::Application) {
    let (rig, editor) = open(app, &["uno due\ndue tre"]);
    select(&editor, 4, 7);
    // The mode follows on an idle, which on a slow computer waits for the drawing.
    wait_until("Visual mode", || mode(&editor).as_deref() == Some("Visual"));
    assert_eq!(selected(&editor), Some((4, 7)));
    place_caret(&editor, 7);
    wait_until("Normal mode", || mode(&editor).as_deref() == Some("Normal"));
    assert_eq!(caret(&editor), 6, "on the last letter");
    keys(&editor, "i");
    select(&editor, 0, 3);
    run_loop_for(Duration::from_millis(30));
    assert_eq!(mode(&editor).as_deref(), Some("Insert"));
    esc(&editor);

    place_caret(&editor, 0);
    keys(&editor, "/");
    let entry = descendants(editor.page().project.widget().upcast_ref())
        .into_iter()
        .find(|widget| widget.widget_name() == "find-field")
        .and_downcast::<gtk::Text>()
        .expect("the field of Find");
    wait_until("the search bar", || entry.is_mapped());
    entry.set_text("due");
    run_loop_for(Duration::from_millis(300));
    editor.page().area.grab_focus();
    wait_until("a hit to be a place", || selected(&editor).is_none());
    keys(&editor, "gg");
    keys(&editor, "n");
    assert_eq!((selected(&editor), caret(&editor)), (None, 4));
    keys(&editor, "n");
    assert_eq!(caret(&editor), 8);
    keys(&editor, "N");
    assert_eq!(caret(&editor), 4);
    assert_eq!(mode(&editor).as_deref(), Some("Normal"));
    drop(editor);
    rig.finish();
}

/// Ctrl+U comes to the page before it is Underline, except in Insert mode.
fn ctrl_u_scrolls_and_underlines(app: &adw::Application) {
    let text = vec!["riga"; 80].join("\n");
    let (rig, editor) = open(app, &[&text]);
    let press = |key: Key| {
        let controllers = rig.window.observe_controllers();
        let mut keys = (0..controllers.n_items())
            .filter_map(|at| controllers.item(at))
            .filter_map(|item| item.downcast::<gtk::EventControllerKey>().ok())
            .filter(|keys| keys.propagation_phase() == gtk::PropagationPhase::Capture);
        let held = ModifierType::CONTROL_MASK;
        let is_taken = keys.any(|keys| {
            keys.emit_by_name::<bool>("key-pressed", &[&key.into_glib(), &0_u32, &held])
        });
        settle();
        is_taken
    };
    assert!(press(Key::d));
    let down = caret(&editor);
    assert!(down > 10, "half a page down: {down}");
    assert!(press(Key::u));
    assert_eq!(caret(&editor), 0);
    keys(&editor, "i");
    assert!(!press(Key::u), "Underline");
    drop(editor);
    rig.finish();
}

/// The groups are in the shortcuts window only while the module is on, with the
/// characters themselves on the caps, also after a search (mockup 46).
fn the_keys_are_listed(app: &adw::Application) {
    let (rig, editor) = open(app, &["uno"]);
    act(&rig.window, "show-shortcuts");
    wait_until("the shortcuts", || rig.window.visible_dialog().is_some());
    let dialog = rig.window.visible_dialog().expect("the shortcuts");
    let caps = || -> Vec<String> {
        descendants(dialog.upcast_ref())
            .into_iter()
            .filter(|widget| widget.has_css_class("keycap") && widget.is_mapped())
            .filter_map(|widget| widget.downcast::<gtk::Label>().ok())
            .map(|label| label.label().to_string())
            .collect()
    };
    wait_until("the list of the shortcuts", || !caps().is_empty());
    let shown = caps();
    for cap in ["i", "A", "gg", "[[", "Esc"] {
        assert!(shown.iter().any(|shown| shown == cap), "{cap}: {shown:?}");
    }
    let entry = descendants(dialog.upcast_ref())
        .into_iter()
        .find_map(|widget| widget.downcast::<gtk::SearchEntry>().ok())
        .expect("the search of the list");
    entry.set_text("vim");
    wait_until("the keys of Vim alone", || {
        let found = caps();
        found.contains(&"gg".to_owned()) && !found.contains(&"F13".to_owned())
    });
    dialog.force_close();
    run_loop_for(Duration::from_millis(300));

    switch_feature(&rig, Some(&editor), FEATURE, false);
    assert!(editor.page().hosts.aids.key_groups().is_empty());
    drop(editor);
    rig.finish();
}

/// In Normal mode Enter and Backspace move, also at the edges of a box, and in Insert
/// mode they are those of the box again (MOD-07).
#[cfg(feature = "litrpg")]
fn the_keys_come_before_those_of_a_box(app: &adw::Application) {
    let rig = Rig::new(app);
    switch_feature(&rig, None, "litrpg", true);
    switch_feature(&rig, None, FEATURE, true);
    let (editor, _) = rig.open(&["Uno.\nDue."]);
    editor.page().area.grab_focus();
    place_caret(&editor, 0);
    keys(&editor, "o[[HP 10");
    assert_eq!(buffer_text(&editor), "Uno.\nHP 10\nDue.");
    let is_box = || {
        let view = editor.view();
        view.is_in_box(&view.buffer().iter_at_offset(5))
    };
    assert!(is_box());
    esc(&editor);
    keys(&editor, "0");
    assert!(offer(&editor, Key::BackSpace, NONE));
    assert!(is_box(), "a move");
    place_caret(&editor, 5);
    keys(&editor, "i");
    assert!(offer(&editor, Key::BackSpace, NONE));
    assert!(!is_box(), "the first line goes back to the prose");
    assert_agree(&editor, "Vim and a box");
    drop(editor);
    rig.finish();
}

/// The same keys on the pages, whose surface is another widget.
#[cfg(feature = "page-views")]
fn on_the_pages(app: &adw::Application) {
    let rig = Rig::new(app);
    switch_feature(&rig, None, FEATURE, true);
    switch_feature(&rig, None, "page-views", true);
    let long = "parola ".repeat(60);
    let text = format!("Uno due.\n{}", long.trim_end());
    let (editor, _) = rig.open(&[&text]);
    let layouts = rig.window.lookup_action("page-layout");
    let layouts = layouts.expect("the module offers layouts");
    layouts.activate(Some(&crate::ui::paged::SINGLE.to_variant()));
    settle();
    editor.page().area.grab_focus();
    place_caret(&editor, 0);
    keys(&editor, "2lj");
    let below = caret(&editor);
    assert!((9..20).contains(&below), "the next line: {below}");
    keys(&editor, "j");
    let next = caret(&editor);
    assert!(next > below + 20 && next < below + 120, "one line: {next}");
    keys(&editor, "2k");
    assert_eq!(caret(&editor), 2);
    keys(&editor, "0dw");
    assert!(buffer_text(&editor).starts_with("due.\n"));
    keys(&editor, "G$j");
    let end = editor.view().buffer().char_count();
    assert_eq!(caret(&editor), end - 1);
    drop(editor);
    rig.finish();
}
