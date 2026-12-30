//! Smoke scenarios of the page views (FR-27, FR-28, PAG-01 to PAG-03), in builds
//! that have the module.
//!
//! The real window shows a book on pages and is driven by the signals that real
//! keys and input methods send. Each scenario looks at the shared buffer, at the
//! session and at what the pages answer to assistive technologies. Nothing is
//! printed, so the golden output of the build stays that of the shell; a failed
//! check panics.

use std::rc::Rc;
use std::time::Duration;

use adw::prelude::*;
use gtk::gdk::{Key, ModifierType};
use gtk::glib::translate::IntoGlib;
use gtk::subclass::accessible_text::AccessibleTextImpl;
use gtk::subclass::prelude::*;
use gtk::{gio, glib, AccessibleTextGranularity};
use stesura_core::page_kind::ChapterKind;

use super::author_tools::show_view;
use super::continuous_editor::{
    act, assert_agree, assert_no_toolkit_warnings, buffer_text, descendants, end_group, enter,
    manifest_ids, place_caret, run_loop_for, settle, switch_feature, wait_until, Rig,
};
use super::find::{count, look_for, tools};
use super::new_page::{assert_glide, scroll_values};
use super::page_kinds::{self, prompt, titles};
use super::page_look::type_keys;
use super::spelling::tagged;
use super::structure::{come_back_from_the_structure, fields, new_section_row};
use stesura_core::editing_session::StructuralRequest;

use crate::ui::book_editor::BookEditor;
use crate::ui::format_tags::SPELLING;
use crate::ui::hosts::page_host::CONTINUOUS;
use crate::ui::look;
use crate::ui::page_place;
use crate::ui::paged::{PagedView, FACING, SINGLE};

const FEATURE: &str = "page-views";
const ACTION: &str = "page-layout";
/// Synthetic prose, long enough for some pages when it is repeated.
const PARAGRAPH: &str = "Elisa attraversò il ponte prima dell'alba, contando le \
    lanterne «una per una», e la nebbia straordinariamente fitta copriva il fiume. 🌱";
/// Paragraphs of the long chapter.
const PARAGRAPHS: usize = 40;

/// Runs the scenarios.
///
/// # Panics
/// On the first failed check, and when GTK logged a warning.
pub(super) fn run_all() {
    let app = adw::Application::builder()
        .application_id("io.github.paolo_santucci.Stesura.SmokePageViews")
        .flags(gio::ApplicationFlags::NON_UNIQUE)
        .build();
    app.register(None::<&gio::Cancellable>)
        .expect("the smoke application registers");
    offered_only_while_on(&app);
    opens_where_the_caret_is(&app);
    goes_to_the_text_from_another_view(&app);
    comes_back_from_the_structure(&app);
    new_pages_come_to_the_window(&app);
    stays_at_the_end_of_a_chapter(&app);
    writing_and_history(&app);
    moving_and_selecting(&app);
    edited_pages_are_the_pages_of_the_text(&app);
    accessible_text(&app);
    sketches_on_the_pages(&app);
    kinds_on_the_pages(&app);
    spelling_on_the_pages(&app);
    finds_on_the_pages(&app);
    the_size_of_the_pages(&app);
    the_layout_is_kept(&app);
    the_large_initial(&app);
    paragraphs_beside_the_initial(&app);
    typing_help(&app);
    assert_no_toolkit_warnings();
}

pub(super) fn choose(rig: &Rig, layout: &str) {
    let action = rig.window.lookup_action(ACTION);
    let action = action.expect("the module offers layouts");
    action.activate(Some(&layout.to_variant()));
    run_loop_for(Duration::from_millis(100));
}

/// The size chosen in Preferences reaches the pages on screen at once and the
/// pages opened later, is stored, and changes neither the text nor the caret. A
/// size that cannot be stored is not taken.
fn the_size_of_the_pages(app: &adw::Application) {
    let (rig, editor) = open(app, &["alfa", "beta"], SINGLE);
    place_caret(&editor, 7);
    // The scale of the pages is not known here, so the desk is compared with itself.
    let desk_of_two = |height: f64| 2.0 * (height + 28.0) + 28.0;
    let upper = || editor.page().area.surface().scroll().upper();
    wait_until("the pages", || upper() > 1000.0);
    let (novel, six_by_nine) = (720.0 * 215.0 / 135.0, 720.0 * 1.5);
    let scale = upper() / desk_of_two(novel);
    let shows = |height: f64| (upper() - scale * desk_of_two(height)).abs() < 1.0;

    act(&rig.window, "preferences");
    wait_until("Preferences", || rig.window.visible_dialog().is_some());
    let dialog = rig.window.visible_dialog().expect("Preferences");
    let radios: Vec<gtk::CheckButton> = descendants(dialog.upcast_ref())
        .into_iter()
        .filter_map(|widget| widget.downcast().ok())
        .collect();
    let active = || {
        radios
            .iter()
            .map(CheckButtonExt::is_active)
            .collect::<Vec<_>>()
    };
    assert_eq!(active(), [true, false]);
    radios[1].set_active(true);
    wait_until("the pages of 6 by 9 inches", || shows(six_by_nine));
    let settings = rig.root.path().join("page.toml");
    let stored = std::fs::read_to_string(&settings).expect("the page settings");
    assert!(stored.contains("6x9in"), "{stored}");

    std::fs::write(&settings, "damaged").expect("the settings are damaged");
    radios[0].set_active(true);
    settle();
    assert_eq!(active(), [false, true], "the choice goes back");
    assert!(shows(six_by_nine));
    dialog.force_close();
    settle();

    assert_eq!(caret(&editor), 7);
    assert_eq!(buffer_text(&editor), "alfa\nbeta");
    choose(&rig, CONTINUOUS);
    choose(&rig, SINGLE);
    wait_until("the same pages again", || shows(six_by_nine));
    drop(editor);
    rig.finish();
}

/// The next book opens in the layout of the last one, each layout with its zoom
/// (OPT-04). Without the module it opens in the continuous view.
fn the_layout_is_kept(app: &adw::Application) {
    let (rig, editor) = open(app, &["alfa"], SINGLE);
    act(&rig.window, "zoom-out");
    drop(editor);
    super::return_to_library(&rig.state);
    let (editor, _) = rig.open(&["beta"]);
    let zoom_of = |editor: &BookEditor| editor.surface().zoom();
    let shown = editor.page().hosts.pages.shown();
    assert_eq!(shown, SINGLE);
    assert!((zoom_of(&editor) - 0.875).abs() < f64::EPSILON);
    choose(&rig, CONTINUOUS);
    assert!((zoom_of(&editor) - 1.0).abs() < f64::EPSILON);
    choose(&rig, SINGLE);
    drop(editor);
    super::return_to_library(&rig.state);

    switch_feature(&rig, None, FEATURE, false);
    let (editor, _) = rig.open(&["gamma"]);
    assert_eq!(editor.page().hosts.pages.shown(), CONTINUOUS);
    drop(editor);
    rig.finish();
}

fn long_chapter() -> String {
    vec![PARAGRAPH; PARAGRAPHS].join("\n\n")
}

/// A window with the module on and the book of `texts` in `layout`.
fn open(app: &adw::Application, texts: &[&str], layout: &str) -> (Rig, Rc<BookEditor>) {
    let rig = Rig::new(app);
    switch_feature(&rig, None, FEATURE, true);
    let (editor, _) = rig.open(texts);
    choose(&rig, layout);
    (rig, editor)
}

fn pages(editor: &BookEditor) -> PagedView {
    let shown = editor.page().area.surface().text();
    shown.downcast().expect("the pages are on screen")
}

fn key_controller(view: &PagedView) -> gtk::EventControllerKey {
    let controllers = view.observe_controllers();
    let mut keys = controllers.iter::<glib::Object>().flatten();
    keys.find_map(|controller| controller.downcast().ok())
        .expect("the pages listen to the keys")
}

/// Sends a key to the pages and says whether they took it.
pub(super) fn press(editor: &BookEditor, key: Key, state: ModifierType) -> bool {
    let controller = key_controller(&pages(editor));
    let signal = [&key.into_glib() as &dyn ToValue, &0_u32, &state];
    let taken = controller.emit_by_name::<bool>("key-pressed", &signal);
    settle();
    taken
}

/// Text from the input method: the path of typing and of composed characters.
fn commit(editor: &BookEditor, text: &str) {
    let method = key_controller(&pages(editor)).im_context();
    method
        .expect("the pages have an input method")
        .emit_by_name::<()>("commit", &[&text]);
    settle();
}

fn caret(editor: &BookEditor) -> i32 {
    editor.view().buffer().cursor_position()
}

fn selection(editor: &BookEditor) -> Option<(i32, i32)> {
    let (start, end) = editor.view().buffer().selection_bounds()?;
    Some((start.offset(), end.offset()))
}

/// The layouts are there only while the module is on; turning it off while its
/// pages are on screen brings the continuous view back with the caret.
fn offered_only_while_on(app: &adw::Application) {
    let rig = Rig::new(app);
    let (editor, _) = rig.open(&["alfa", "beta"]);
    assert!(rig.window.lookup_action(ACTION).is_none(), "off at first");
    let sections = || editor.page().hosts.describe().main_menu;
    assert!(!sections().iter().any(|(name, _)| *name == "layout"));

    switch_feature(&rig, Some(&editor), FEATURE, true);
    let page = sections().into_iter().find(|(name, _)| *name == "layout");
    let (_, entries) = page.expect("the menu has the layouts");
    assert_eq!(entries.len(), 3);
    place_caret(&editor, 6);
    for layout in [SINGLE, FACING] {
        choose(&rig, layout);
        assert!(pages(&editor).has_focus(), "the author goes on writing");
        assert_eq!(caret(&editor), 6, "the caret stays");
    }
    switch_feature(&rig, Some(&editor), FEATURE, false);
    assert!(rig.window.lookup_action(ACTION).is_none(), "off again");
    let shown = editor.page().area.surface().text();
    assert_eq!(shown, editor.view().clone().upcast::<gtk::Widget>());
    assert_eq!(caret(&editor), 6);
    drop(editor);
    rig.finish();
}

/// The page of the caret is on screen at once, and stays there while the chapters
/// before it are counted and turn out longer than they were taken for.
fn opens_where_the_caret_is(app: &adw::Application) {
    // Short paragraphs fill more pages than their characters let expect.
    let before = vec!["Sì."; 200].join("\n\n");
    let rig = Rig::new(app);
    switch_feature(&rig, None, FEATURE, true);
    let (editor, _) = rig.open(&["alfa", &before, "Qui."]);
    let caret = editor.view().buffer().char_count() - 4;
    place_caret(&editor, caret);
    for layout in [SINGLE, FACING] {
        choose(&rig, layout);
        run_loop_for(Duration::from_millis(400));
        let surface = editor.page().area.surface();
        let area = surface
            .character_area(caret)
            .expect("the caret has a place");
        let bottom = f64::from(area.y() + area.height());
        assert!(
            area.y() > 0 && bottom < surface.scroll().page_size(),
            "{layout}: the caret is on screen: {area:?}"
        );
    }
    drop(editor);
    rig.finish();
}

/// A line of the Outline leads to its chapter on the pages, which were hidden while
/// the caret moved.
fn goes_to_the_text_from_another_view(app: &adw::Application) {
    let (rig, editor) = open(app, &["alfa", &long_chapter(), "Qui."], SINGLE);
    place_caret(&editor, 0);
    show_view(&rig, "outline");
    let last = editor.view().buffer().char_count() - 4;
    let spans = |offset| {
        let registry = editor.registry().borrow();
        registry.tally().spans().position(offset)
    };
    let place = spans(last as usize).expect("the last chapter has a place");
    page_place::go_to(&editor, place);
    run_loop_for(Duration::from_millis(400));

    assert!(pages(&editor).has_focus(), "the author goes on writing");
    assert_eq!(caret(&editor), last);
    let surface = editor.page().area.surface();
    let area = surface.character_area(last);
    let area = area.expect("the caret has a place");
    assert!(
        area.y() > 0 && f64::from(area.y() + area.height()) < surface.scroll().page_size(),
        "the caret is on screen: {area:?}"
    );
    drop(editor);
    rig.finish();
}

/// A command of the structure, its Undo and its Redo change the text while the
/// pages are off screen: they open at the caret.
fn comes_back_from_the_structure(app: &adw::Application) {
    let rig = Rig::new(app);
    switch_feature(&rig, None, FEATURE, true);
    let long = long_chapter();
    let (editor, ids) = rig.open(&[&long, &long, &long, &long]);
    choose(&rig, SINGLE);
    let second = long.chars().count() as i32 + 40;
    place_caret(&editor, second);
    come_back_from_the_structure(&rig, &editor, &ids);
    drop(editor);
    rig.finish();
}

/// Writing at the end of a chapter leaves the page where it is: the caret is never
/// taken for the start of the next chapter.
fn stays_at_the_end_of_a_chapter(app: &adw::Application) {
    let (rig, editor) = open(app, &["alfa", &long_chapter()], SINGLE);
    place_caret(&editor, 4);
    let scroll = editor.page().area.surface().scroll();
    run_loop_for(Duration::from_millis(200));
    let before = scroll.value();
    for word in [" uno", " due", " tre"] {
        commit(&editor, word);
        run_loop_for(Duration::from_millis(60));
        assert_eq!(scroll.value(), before, "the page stays");
    }
    drop(editor);
    rig.finish();
}

/// What is written on the pages is in the session, one history serves both ways to
/// see the text, and Delete at the end of a chapter joins it to the next.
fn writing_and_history(app: &adw::Application) {
    let (rig, editor) = open(app, &["alfa", "beta"], SINGLE);
    let none = ModifierType::empty();
    place_caret(&editor, 4);
    commit(&editor, "漢é🌱");
    assert_eq!(buffer_text(&editor), "alfa漢é🌱\nbeta");
    end_group(&editor);
    assert!(press(&editor, Key::BackSpace, none));
    assert_eq!(buffer_text(&editor), "alfa漢é\nbeta");
    end_group(&editor);
    assert_agree(&editor, "written on the pages");

    assert!(press(&editor, Key::Delete, none));
    assert_eq!(manifest_ids(&editor).len(), 1, "Delete joins two chapters");
    act(&rig.window, "undo");
    assert_eq!(manifest_ids(&editor).len(), 2);
    act(&rig.window, "undo");
    assert_eq!(buffer_text(&editor), "alfa漢é🌱\nbeta");
    choose(&rig, CONTINUOUS);
    act(&rig.window, "undo");
    assert_eq!(buffer_text(&editor), "alfa\nbeta", "one history");
    choose(&rig, FACING);
    act(&rig.window, "redo");
    act(&rig.window, "redo");
    assert_eq!(buffer_text(&editor), "alfa漢é\nbeta");
    assert_agree(&editor, "undone and redone on the pages");
    drop(editor);
    rig.finish();
}

/// The keys move and select by character, word, line, page and book, over the ends
/// of pages and chapters. Enter and Tab are the window's to handle or to refuse.
fn moving_and_selecting(app: &adw::Application) {
    let chapter = long_chapter();
    let (rig, editor) = open(app, &["alfa beta", &chapter, "e\u{301}x"], SINGLE);
    let (none, shift) = (ModifierType::empty(), ModifierType::SHIFT_MASK);
    let control = ModifierType::CONTROL_MASK;
    place_caret(&editor, 0);
    press(&editor, Key::Right, control);
    assert_eq!(caret(&editor), 4, "to the end of the word");
    press(&editor, Key::End, none);
    assert_eq!(caret(&editor), 9, "to the end of the line");
    press(&editor, Key::Right, none);
    assert_eq!(caret(&editor), 10, "over the end of the chapter");
    press(&editor, Key::Left, shift);
    press(&editor, Key::Up, shift);
    let (start, end) = selection(&editor).expect("a selection over two chapters");
    assert!(start < 10 && end == 10, "{start}..{end}");

    // Down, line by line, comes to every line of the book once.
    place_caret(&editor, 0);
    let mut last = -1;
    let mut lines = 0;
    while caret(&editor) != last {
        assert!(caret(&editor) > last, "the caret goes down");
        last = caret(&editor);
        press(&editor, Key::Down, none);
        lines += 1;
    }
    assert!(lines > PARAGRAPHS * 2, "{lines} lines");
    let count = editor.view().buffer().char_count();
    assert!(last >= count - 3, "Down stops in the last line");

    press(&editor, Key::End, control);
    assert_eq!(caret(&editor), count);
    press(&editor, Key::Left, none);
    press(&editor, Key::Left, none);
    assert_eq!(caret(&editor), count - 3, "a letter and its accent are one");
    let before = caret(&editor);
    press(&editor, Key::Page_Up, none);
    let up = caret(&editor);
    assert!(up < before, "a page up");
    press(&editor, Key::Home, control | shift);
    assert_eq!(selection(&editor), Some((0, up)), "over all the pages");
    press(&editor, Key::a, control);
    assert_eq!(selection(&editor), Some((0, count)));
    let surface = editor.page().area.surface();
    assert!(surface.scroll().upper() > surface.scroll().page_size() * 2.0);
    drop(editor);
    rig.finish();
}

/// After many edits the pages are those a new view makes of the same text (R-06).
fn edited_pages_are_the_pages_of_the_text(app: &adw::Application) {
    let chapter = long_chapter();
    let (rig, editor) = open(app, &["alfa", &chapter, "gamma"], SINGLE);
    let none = ModifierType::empty();
    for step in 1..20 {
        place_caret(&editor, (step * 211) % 5000);
        match step % 4 {
            0 => {
                press(&editor, Key::Up, ModifierType::SHIFT_MASK);
                press(&editor, Key::Delete, none);
            }
            1 => commit(&editor, "una parola incomprensibilmente lunga "),
            2 => commit(&editor, "\n"),
            _ => {
                press(&editor, Key::BackSpace, none);
            }
        }
    }
    assert_agree(&editor, "edited on the pages");
    let edited = places(&editor);
    choose(&rig, CONTINUOUS);
    choose(&rig, SINGLE);
    let fresh = places(&editor);
    assert_eq!(edited.0, fresh.0, "as many pages");
    assert_eq!(edited.1.len(), fresh.1.len());
    for (one, other) in edited.1.iter().zip(&fresh.1) {
        // Areas are whole pixels from the scroll of the moment.
        let near = one.0.abs_diff(other.0) <= 1 && one.1.abs_diff(other.1) <= 1;
        assert!(near, "{one:?} is at {other:?} on fresh pages");
    }
    drop(editor);
    rig.finish();
}

/// The first paragraph of a chapter stands beside its initial for three lines, on one
/// page, and the caret goes everywhere in it.
fn the_large_initial(app: &adw::Application) {
    let (rig, editor) = open(app, &[&long_chapter()], SINGLE);
    run_loop_for(Duration::from_millis(200));
    let surface = editor.page().area.surface();
    let area = |offset| surface.character_area(offset).expect("on screen");
    // The left edge of each of the first lines.
    let mut starts: Vec<(i32, i32)> = Vec::new();
    for offset in 1..200 {
        let place = area(offset);
        if starts.last().is_none_or(|(_, y)| *y != place.y()) {
            starts.push((place.x(), place.y()));
        }
    }
    assert!(starts.len() > 3, "{starts:?}");
    let edge = starts[3].0;
    let beside: Vec<bool> = starts[..3].iter().map(|(x, _)| *x > edge + 20).collect();
    assert_eq!(beside, [true; 3], "{starts:?}");
    assert_eq!(starts[1].0, starts[2].0, "both start after the initial");
    let pitch = |line: usize| starts[line + 1].1 - starts[line].1;
    assert!(pitch(0).abs_diff(pitch(2)) <= 1, "{starts:?}");

    // From the start, each key moves the caret by one character.
    place_caret(&editor, 0);
    let _ = pages(&editor).grab_focus();
    for expected in 1..200 {
        press(&editor, Key::Right, ModifierType::empty());
        assert_eq!(caret(&editor), expected);
    }
    place_caret(&editor, 0);
    commit(&editor, "«");
    assert_agree(&editor, "a mark before the initial");
    drop(editor);
    rig.finish();

    // Every letter is on the page, wherever the lines beside the initial end: each
    // chapter ends them at other words, and some of these can be divided there.
    let words = "naturalmente l’incomprensibile meravigliosamente impossibilitava ".repeat(4);
    let chapters = ["Io", "Ella", "Costui", "Improvvisamente", "Un altro giorno"];
    let chapters = chapters.map(|first| format!("{first} {words}."));
    let texts: Vec<&str> = chapters.iter().map(String::as_str).collect();
    let (rig, editor) = open(app, &texts, SINGLE);
    let surface = editor.page().area.surface();
    let width = surface.text().width();
    for at in 0..editor.view().buffer().char_count() - 1 {
        let area = surface.character_area(at).expect("a place on the page");
        assert!(area.x() + area.width() <= width, "{at}: {area:?}");
    }
    drop((surface, editor));
    rig.finish();
}

/// Short paragraphs go on beside the initial, one line under the other, until its three
/// lines are full; what cannot stand there starts under it.
fn paragraphs_beside_the_initial(app: &adw::Application) {
    let (rig, editor) = open(app, &["Sera."], SINGLE);
    let surface = editor.page().area.surface();
    let place = |offset: i32| {
        settle();
        let area = surface.character_area(offset).expect("on screen");
        (area.x(), area.y())
    };
    let end = || editor.view().buffer().char_count();
    let first = place(1);
    let _ = pages(&editor).grab_focus();
    place_caret(&editor, end());
    commit(&editor, "\n");
    let empty = place(end());
    assert!(empty.0 > first.0, "indented from the initial: {empty:?}");
    commit(&editor, "Due.\nTre.\nQuattro.");
    assert_agree(&editor, "paragraphs beside the initial");
    // The first letters of the four paragraphs, but for the initial.
    let lines = [1, 6, 11, 16].map(place);
    assert_eq!(lines[1], empty, "the text starts where the caret was");
    let pitch = lines[1].1 - lines[0].1;
    assert!((20..60).contains(&pitch), "the next line: {lines:?}");
    assert!((lines[2].1 - lines[1].1).abs_diff(pitch) <= 1, "{lines:?}");
    assert!((lines[3].1 - lines[2].1).abs_diff(pitch) <= 1, "{lines:?}");
    assert_eq!(lines[2].0, lines[1].0);
    assert!(lines[3].0 < lines[1].0 - 20, "under the initial: {lines:?}");

    // From the end of a line the caret goes to the next one and back.
    place_caret(&editor, 5);
    press(&editor, Key::Right, ModifierType::empty());
    press(&editor, Key::Down, ModifierType::empty());
    assert_eq!(caret(&editor), 11);
    press(&editor, Key::Up, ModifierType::empty());
    assert_eq!(caret(&editor), 6);

    // A first paragraph that fills the lines leaves none, and gives them back.
    place_caret(&editor, 5);
    commit(&editor, &" E ancora parole".repeat(20));
    let long = [end() - 18, end() - 13, end() - 8].map(place);
    assert_eq!(long[0].0, long[2].0, "all under the initial: {long:?}");
    act(&rig.window, "undo");
    assert_eq!([1, 6, 11, 16].map(place), lines);
    drop((surface, editor));
    rig.finish();

    // The pages of a text that was edited are those of the same text opened.
    let (rig, editor) = open(app, &["Sera.\nDue.\nTre.\nQuattro."], SINGLE);
    let surface = editor.page().area.surface();
    let place = |offset: i32| {
        settle();
        let area = surface.character_area(offset).expect("on screen");
        (area.x(), area.y())
    };
    assert_eq!([1, 6, 11, 16].map(place), lines);
    // A scene break between them stands under the three lines.
    choose(&rig, CONTINUOUS);
    place_caret(&editor, 10);
    enter(&editor);
    enter(&editor);
    choose(&rig, SINGLE);
    let shown = buffer_text(&editor);
    assert!(shown.starts_with("Sera.\nDue.\n\u{FFFC}\n"), "{shown:?}");
    assert_eq!([1, 6].map(place), lines[..2]);
    let below = place(11).1 - lines[0].1;
    assert!(below > 3 * pitch, "{below} under the first line");
    drop((surface, editor));
    rig.finish();
}

/// The help with typing is the same on the pages.
fn typing_help(app: &adw::Application) {
    let (rig, editor) = open(app, &[""], SINGLE);
    let mut look = look::current();
    look.device.smart_typography = true;
    look.device.markdown_emphasis = true;
    look::set(look);
    type_keys("\"è *sì*\" --", |key| {
        commit(&editor, key);
        settle();
    });
    assert_eq!(buffer_text(&editor), "«È sì» —");
    act(&rig.window, "undo");
    assert_eq!(buffer_text(&editor), "«È sì» --");
    assert_agree(&editor, "typed with help on the pages");
    drop(editor);
    rig.finish();
}

/// The height of the desk, and where some characters are on it, once every page is
/// counted.
fn places(editor: &BookEditor) -> (f64, Vec<(i32, i32)>) {
    let surface = editor.page().area.surface();
    place_caret(editor, 0);
    surface.reveal_caret();
    run_loop_for(Duration::from_millis(400));
    let count = editor.view().buffer().char_count();
    let scroll = surface.scroll();
    let found = (0..count).step_by(37).filter_map(|offset| {
        let area = surface.character_area(offset)?;
        Some((
            area.x(),
            (f64::from(area.y()) + scroll.value()).round() as i32,
        ))
    });
    (scroll.upper(), found.collect())
}

/// A screen reader finds the text, the caret, the selection and the marks of the
/// book, and can move them (NFR-04). The keyboard smoke asks the same over the bus.
fn accessible_text(app: &adw::Application) {
    let (rig, editor) = open(app, &["Una frase. Un'altra.", "beta"], FACING);
    let view = pages(&editor);
    let text = view.imp();
    let read = |bytes: glib::Bytes| {
        let (end, words) = bytes.split_last().expect("the null at the end");
        assert_eq!(*end, 0);
        String::from_utf8(words.to_vec()).expect("UTF-8")
    };
    assert_eq!(
        text.contents(0, u32::MAX).map(read).as_deref(),
        Some("Una frase. Un'altra.\nbeta")
    );
    for (granularity, expected) in [
        (AccessibleTextGranularity::Character, "U"),
        (AccessibleTextGranularity::Word, "Una"),
        (AccessibleTextGranularity::Sentence, "Una frase."),
        (AccessibleTextGranularity::Line, "Una frase. Un'altra.\n"),
        (
            AccessibleTextGranularity::Paragraph,
            "Una frase. Un'altra.\n",
        ),
    ] {
        let (start, _, found) = text.contents_at(0, granularity).expect("a unit");
        assert_eq!(
            (start, read(found).as_str()),
            (0, expected),
            "{granularity:?}"
        );
    }
    assert!(text.set_caret_position(21), "to the second chapter");
    assert_eq!(caret(&editor), 21);
    assert_eq!(text.caret_position(), 21);
    assert!(text.selection().is_empty());
    press(&editor, Key::Right, ModifierType::SHIFT_MASK);
    let selected = text.selection();
    assert_eq!(selected.len(), 1);
    assert_eq!((selected[0].start(), selected[0].length()), (21, 1));
    assert!(!text.attributes(0).is_empty(), "GTK reads a null otherwise");
    // One character: GTK names it as the first and the last. The one before it is the
    // large initial of its chapter.
    let area = text.extents(22, 22).expect("the character is on a page");
    assert!(area.width() > 2.0 && area.width() < 20.0, "{area:?}");
    let line = text.extents(0, 20).expect("the first line");
    assert!(line.width() > 200.0, "to the end of the line: {line:?}");
    let centre = area.center();
    let found = AccessibleTextImpl::offset(text, &centre);
    assert!(matches!(found, Some(22 | 23)), "{found:?}");

    // Every chapter has a heading an author can go to.
    let mut child = view.first_child();
    let mut headings = 0;
    while let Some(widget) = child {
        headings += usize::from(widget.accessible_role() == gtk::AccessibleRole::Heading);
        child = widget.next_sibling();
    }
    assert_eq!(headings, 2);
    wait_until("the pages to have the focus", || view.has_focus());
    drop(editor);
    rig.finish();
}

/// The sketch of a section stands on its empty line, goes under the text with the
/// first letter and leaves the page when the author closes it (OUT-08). The text
/// after it makes room.
fn sketches_on_the_pages(app: &adw::Application) {
    let (rig, editor) = open(app, &["uno due", "fine"], SINGLE);
    place_caret(&editor, 3);
    new_section_row(&rig).emit_clicked();
    settle();
    commit(&editor, "tre");
    // The section of the sketch goes between the two.
    place_caret(&editor, 3);
    new_section_row(&rig).emit_clicked();
    settle();
    let place = caret(&editor);
    let long = "Elio parte senza deciderlo e Marta lo guarda dal molo. ".repeat(60);
    show_view(&rig, "outline");
    fields(&rig, 1).2.buffer().set_text(long.trim_end());
    settle();
    show_view(&rig, "manuscript");
    place_caret(&editor, place);
    let shown = || pages(&editor).sketches_shown();
    let bounds = |child: &gtk::Widget| {
        let bounds = child.compute_bounds(&pages(&editor));
        bounds.expect("the sketch is on the page")
    };
    let line = |offset: i32| {
        let area = editor.page().area.surface().character_area(offset);
        area.expect("the character has a place")
    };
    wait_until("the sketch on the empty line", || {
        let found = shown();
        found.first().is_some_and(|(label, dismiss)| {
            let top = bounds(label.upcast_ref()).y();
            !dismiss.is_child_visible() && (top - line(place).y() as f32).abs() < 2.0
        })
    });
    let (label, _) = shown().remove(0);
    assert!(label.text().ends_with('…'), "a long one is cut");
    assert!(!buffer_text(&editor).contains("Elio"), "never in the text");

    commit(&editor, "Notte");
    wait_until("the sketch under the text", || {
        shown().first().is_some_and(|(label, dismiss)| {
            let own = line(caret(&editor) - 1);
            let is_under = bounds(label.upcast_ref()).y() >= (own.y() + own.height()) as f32;
            dismiss.is_child_visible() && is_under
        })
    });
    let (label, dismiss) = shown().remove(0);
    let (words, button) = (bounds(label.upcast_ref()), bounds(dismiss.upcast_ref()));
    assert!(words.x() + words.width() <= button.x(), "side by side");
    // The break after the section stands under the sketch, on the same page.
    let next = line(caret(&editor) + 1);
    let below = next.y() as f32 - (words.y() + words.height());
    assert!(
        (-1.0..60.0).contains(&below),
        "the text after it is under it: {next:?} {words:?}"
    );

    dismiss.emit_clicked();
    settle();
    wait_until("the sketch is closed", || shown().is_empty());
    act(&rig.window, "undo");
    settle();
    wait_until("Undo shows it again", || shown().len() == 1);
    assert_agree(&editor, "a sketch on the pages");
    drop(editor);
    rig.finish();
}

/// A dedication has its prompt and no heading, and the Contents their list; both
/// are left out of the text (DOC-04).
fn kinds_on_the_pages(app: &adw::Application) {
    let (rig, editor) = open(app, &["uno", "due"], SINGLE);
    let shown = || -> Vec<String> {
        let found = pages(&editor).sketches_shown().into_iter();
        found.map(|(label, _)| label.text().into()).collect()
    };
    page_kinds::add(&rig, ChapterKind::Dedication);
    wait_until("the prompt", || shown() == [prompt()]);
    let area = editor.page().area.surface().heading_area(0);
    assert!(area.is_some(), "a menu has a place on it");
    commit(&editor, "Per Elio");
    wait_until("no prompt", || shown().is_empty());
    page_kinds::add(&rig, ChapterKind::Contents);
    wait_until("the list", || shown() == [titles()]);
    assert_eq!(buffer_text(&editor), "Per Elio\n\nuno\ndue");
    assert_agree(&editor, "kinds on the pages");
    drop(editor);
    rig.finish();
}

/// The pages show the misspelled words, tell them to assistive technologies and
/// know which word is under the pointer, the context menu included.
fn spelling_on_the_pages(app: &adw::Application) {
    let text = "Una parola sbagliatta qui.";
    let (rig, editor) = open(app, &[text], SINGLE);
    act(&rig.window, "check-spelling");
    wait_until("the underline", || {
        tagged(&editor, SPELLING) == ["sbagliatta"]
    });
    let view = pages(&editor);
    let told = |at: u32| view.imp().attributes(at);
    let (range, name, value) = told(14).remove(0);
    assert_eq!((range.start(), range.length()), (11, 10));
    assert_eq!((name.as_str(), value.as_str()), ("underline", "error"));
    assert_ne!(told(2)[0].1, "underline", "the right words have none");

    let surface = editor.page().area.surface();
    let word = surface.character_area(14).expect("the word has a place");
    let (x, y) = (f64::from(word.x()), f64::from(word.y() + word.height() / 2));
    let at = surface.offset_at(x + 1.0, y).expect("the word is there");
    assert!((11..=21).contains(&at), "{at} is in the word");
    assert_eq!(surface.offset_at(x, y + 200.0), None, "no text there");
    let end = surface.character_area(26).expect("the end has a place");
    let beside = f64::from(end.x()) + 200.0;
    assert_eq!(surface.offset_at(beside, y), None, "no text there");
    assert_agree(&editor, "the spelling on the pages");
    drop((surface, view, editor));
    rig.finish();
}

/// A search goes over the pages and back, and marks the headings too.
fn finds_on_the_pages(app: &adw::Application) {
    let long = format!("{} Un segnale lontano.", long_chapter());
    for layout in [SINGLE, FACING] {
        let (rig, editor) = open(app, &["alfa segnale", &long], layout);
        let rename = StructuralRequest::Rename {
            chapter: manifest_ids(&editor)[1],
            title: Some("Il segnale".to_owned()),
        };
        let step = editor.session().borrow_mut().execute(rename);
        let step = step.expect("a title").expect("a new title");
        crate::ui::step_render::present(&editor, &step);
        place_caret(&editor, 2);
        let surface = editor.page().area.surface();
        surface.reveal_caret();
        settle();
        let scroll = || surface.scroll().value();
        let marked = || {
            let labels = descendants(rig.window.upcast_ref()).into_iter();
            let labels = labels.filter_map(|widget| widget.downcast::<gtk::Label>().ok());
            let labels = labels.filter(|label| label.is_mapped() && has_background(label));
            labels
                .map(|label| label.text().into())
                .collect::<Vec<String>>()
        };
        let before = scroll();

        act(&rig.window, "find");
        look_for(&rig, "segnale");
        assert_eq!(count(&rig), "1/3");
        act(&rig.window, "find-next");
        assert_eq!(count(&rig), "2/3");
        // The number above the title is in the language of the interface.
        wait_until(
            "the hit in the heading",
            || matches!(marked().as_slice(), [heading] if heading.ends_with("\nIl segnale")),
        );
        act(&rig.window, "find-next");
        assert_eq!(count(&rig), "3/3");
        wait_until("the page of the hit", || scroll() > before + 1000.0);
        tools(&rig).bar().bar.set_search_mode(false);
        wait_until("the page before the search", || {
            (scroll() - before).abs() < 1.0
        });
        assert_eq!(editor.view().buffer().cursor_position(), 2);
        assert!(surface.text().has_focus());
        assert_eq!(marked(), [""; 0]);
        drop((surface, editor));
        rig.finish();
    }
}

fn has_background(label: &gtk::Label) -> bool {
    let marks = label.attributes().map(|list| list.attributes());
    let background = gtk::pango::AttrType::Background;
    marks.is_some_and(|marks| marks.iter().any(|mark| mark.type_() == background))
}

/// The page of a new chapter comes to the window, from the page and from the view
/// of the structure, and the author writes on in it.
fn new_pages_come_to_the_window(app: &adw::Application) {
    let long = long_chapter();
    for layout in [SINGLE, FACING] {
        let (rig, editor) = open(app, &["alfa", &long, "gamma"], layout);
        for zoom in [1.0, 0.5] {
            editor.surface().set_zoom(zoom);
            place_caret(&editor, 4);
            editor.surface().reveal_caret();
            run_loop_for(Duration::from_millis(200));
            let way = scroll_values(&editor, || act(&rig.window, "new-chapter"));
            assert_new_page(&editor, &format!("{layout} at {zoom}"));
            if zoom == 1.0 {
                assert_glide(&way, layout);
            }
            act(&rig.window, "undo");

            place_caret(&editor, 4);
            show_view(&rig, "outline");
            act(&rig.window, "redo");
            show_view(&rig, "manuscript");
            assert_new_page(
                &editor,
                &format!("{layout} at {zoom}, back from the Outline"),
            );
            act(&rig.window, "undo");
        }
        drop(editor);
        rig.finish();
    }
}

/// The empty second chapter has the caret, and its first line is in the upper half
/// of the window with its heading above it.
fn assert_new_page(editor: &BookEditor, how: &str) {
    run_loop_for(Duration::from_millis(300));
    assert_eq!(caret(editor), 5, "{how}: the caret is in the new chapter");
    assert!(
        pages(editor).has_focus(),
        "{how}: the author goes on writing"
    );
    let surface = editor.surface();
    let line = surface.character_area(5).expect("the caret has a place");
    let head = surface.heading_area(1).expect("the heading has a place");
    let middle = surface.scroll().page_size() / 2.0;
    assert!(
        head.y() > 0 && head.y() < line.y() && f64::from(line.y()) < middle,
        "{how}: heading {head:?}, first line {line:?}, middle {middle}"
    );
}
