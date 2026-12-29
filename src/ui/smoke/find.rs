//! Smoke scenario of Find and Replace in the real window (FIND-01, BEN-10).

use std::rc::Rc;

use adw::prelude::*;
use gtk::gio;

use super::author_tools::show_view;
use super::continuous_editor::{
    act, action_enabled, assert_agree, assert_no_toolkit_warnings, backspace, buffer_text, commit,
    descendants, place_caret, select, settle, wait_until, Rig,
};
use super::spelling::tagged;
use crate::ui::book_editor::BookEditor;
use crate::ui::find_tools::FindTools;
use crate::ui::format_tags::{BOLD, SEARCH_CURRENT, SEARCH_HIT};
use stesura_core::editing_session::StructuralRequest;

const LINE: &str =
    "Find and Replace: every chapter and title, next, back with Escape, replace, all with one Undo";

/// Runs the scenario.
///
/// # Panics
/// On the first failed assertion or toolkit warning.
pub(super) fn run_all() {
    let app = adw::Application::builder()
        .application_id("io.github.paolo_santucci.Stesura.SmokeFind")
        .flags(gio::ApplicationFlags::NON_UNIQUE)
        .build();
    app.register(None::<&gio::Cancellable>)
        .expect("the smoke application registers");
    finds_and_goes_back(&app);
    goes_on_in_the_text(&app);
    options_and_titles(&app);
    replaces(&app);
    fits_a_narrow_window(&app);
    println!("{LINE}");
    assert_no_toolkit_warnings();
}

pub(super) fn tools(rig: &Rig) -> Rc<FindTools> {
    let shell = rig.state.shell.borrow();
    shell.as_ref().expect("the shell").find().clone()
}

/// Types `words` in the find field, in place of those there.
pub(super) fn look_for(rig: &Rig, words: &str) {
    tools(rig).bar().find.set_text(words);
    settle();
}

/// The numbers the bar says of the hits, in any language: "2/7" for the second
/// of seven, nothing without a hit.
pub(super) fn count(rig: &Rig) -> String {
    let text = tools(rig).bar().count.text();
    let numbers = text.split(|letter: char| !letter.is_ascii_digit());
    let numbers: Vec<&str> = numbers.filter(|number| !number.is_empty()).collect();
    numbers.join("/")
}

/// The hits with a mark on the page, once all have theirs, and the current one.
fn marked(rig: &Rig, editor: &BookEditor) -> (Vec<String>, Vec<String>) {
    let tools = tools(rig);
    wait_until("the marks", || tools.marks().is_done());
    (tagged(editor, SEARCH_HIT), tagged(editor, SEARCH_CURRENT))
}

fn selection(editor: &BookEditor) -> (i32, i32) {
    let buffer = editor.view().buffer();
    let offset = |mark: &gtk::TextMark| buffer.iter_at_mark(mark).offset();
    (
        offset(&buffer.selection_bound()),
        offset(&buffer.get_insert()),
    )
}

/// Closes the bar as Escape does, which the keyboard check presses for real.
fn close(rig: &Rig) {
    tools(rig).bar().bar.set_search_mode(false);
    settle();
}

fn finds_and_goes_back(app: &adw::Application) {
    let rig = Rig::new(app);
    let (editor, _) = rig.open(&["Un lume, un Lume.", "Nel lume la notte."]);
    let text = buffer_text(&editor);
    let bar = tools(&rig);
    let bar = bar.bar();
    select(&editor, 9, 11);
    let before = selection(&editor);
    assert_eq!(bar.bar.height(), 0, "a closed bar takes no room");

    let action = rig.window.lookup_action("find").expect("the action");
    action.activate(None);
    // Before the main loop runs again: a key pressed at once must not get lost.
    assert!(bar.is_open() && bar.find.has_focus() && bar.find.is_mapped());
    settle();
    assert_eq!(bar.find.text(), "un", "the selected words");
    assert_eq!(count(&rig), "2/2");
    look_for(&rig, "lume");
    // From where the author was, not from the top of the book.
    assert_eq!(count(&rig), "2/3");
    let (hits, current) = marked(&rig, &editor);
    assert_eq!(hits, ["lume", "Lume", "lume"]);
    assert_eq!(current, ["Lume"]);
    act(&rig.window, "find-next");
    assert_eq!(count(&rig), "3/3");
    act(&rig.window, "find-next");
    assert_eq!(count(&rig), "1/3", "around the end of the book");
    act(&rig.window, "find-previous");
    assert_eq!(count(&rig), "3/3");
    assert_eq!(marked(&rig, &editor).1, ["lume"]);

    look_for(&rig, "lumen");
    assert_eq!(count(&rig), "");
    assert!(!bar.next.is_sensitive() && !bar.replace_all.is_sensitive());
    assert_eq!(selection(&editor), before, "nothing found, nowhere to go");
    look_for(&rig, "lume");
    act(&rig.window, "find-next");

    // Its height comes with the next frame, which a release build is ahead of.
    wait_until("the bar on the screen", || bar.bar.height() > 0);
    close(&rig);
    wait_until("the room of the bar given back", || bar.bar.height() == 0);
    assert_eq!(selection(&editor), before, "back to the starting point");
    assert!(editor.view().has_focus());
    assert_eq!(marked(&rig, &editor), (vec![], vec![]));
    assert_eq!(buffer_text(&editor), text);
    assert!(
        !action_enabled(&rig.window, "undo"),
        "a search records nothing"
    );

    // Another view hides the bar, and the search goes back to the Manuscript.
    act(&rig.window, "find");
    show_view(&rig, "notes");
    settle();
    assert!(!bar.is_open());
    act(&rig.window, "find");
    assert!(bar.is_open() && editor.shows_manuscript());
    close(&rig);
    drop(editor);
    rig.finish();
}

/// The text goes on from the hit, and the hits follow what is written.
fn goes_on_in_the_text(app: &adw::Application) {
    let rig = Rig::new(app);
    let (editor, _) = rig.open(&["Un lume, un lume, un lume."]);
    place_caret(&editor, 0);
    act(&rig.window, "find");
    look_for(&rig, "lume");
    editor.view().grab_focus();
    settle();
    assert_eq!(selection(&editor), (3, 7), "the hit is selected");
    act(&rig.window, "find-next");
    assert_eq!(selection(&editor), (12, 16));
    assert!(editor.view().has_focus(), "the author stays in the text");

    commit(&editor, "sole");
    settle();
    assert_eq!(buffer_text(&editor), "Un lume, un sole, un lume.");
    wait_until("the hits of the new text", || {
        tagged(&editor, SEARCH_HIT).len() == 2
    });
    act(&rig.window, "find-previous");
    assert_eq!(selection(&editor), (3, 7));
    // GTK's own two steps: the insertion, then the deletion of the selection.
    act(&rig.window, "undo");
    act(&rig.window, "undo");
    wait_until("the hits after Undo", || {
        tagged(&editor, SEARCH_HIT).len() == 3
    });
    let here = selection(&editor);
    close(&rig);
    assert_eq!(selection(&editor), here, "the author has been in the text");

    // The next hit again, with the words it had, from a closed bar.
    place_caret(&editor, 8);
    act(&rig.window, "find-next");
    assert!(tools(&rig).bar().is_open());
    assert_eq!(count(&rig), "2/3");
    close(&rig);
    assert_agree(&editor, "a search beside the writing");
    drop(editor);
    rig.finish();
}

fn options_and_titles(app: &adw::Application) {
    let rig = Rig::new(app);
    let (editor, chapters) = rig.open(&["Un lume e Lumen.", "Lume."]);
    let request = StructuralRequest::Rename {
        chapter: chapters[1],
        title: Some("Il lume".to_owned()),
    };
    let step = editor.session().borrow_mut().execute(request);
    let step = step.expect("a title").expect("a new title");
    crate::ui::step_render::present(&editor, &step);
    place_caret(&editor, 0);
    act(&rig.window, "find");
    look_for(&rig, "lume");
    assert_eq!(count(&rig), "1/4");
    act(&rig.window, "find-previous");
    act(&rig.window, "find-previous");
    // The title is found, and cannot be replaced here.
    assert_eq!(count(&rig), "3/4");
    let bar = tools(&rig);
    let bar = bar.bar();
    assert!(!bar.replace.is_sensitive() && bar.replace_all.is_sensitive());
    assert_eq!(marked(&rig, &editor).1, [""; 0]);
    assert_eq!(editor.shown_chapter(), chapters[1]);
    act(&rig.window, "find-previous");
    assert_eq!(count(&rig), "2/4", "the way back leaves the title");

    act(&rig.window, "find-whole-words");
    assert_eq!(marked(&rig, &editor).0, ["lume", "Lume"]);
    act(&rig.window, "find-match-case");
    assert_eq!(marked(&rig, &editor).0, ["lume"]);
    look_for(&rig, "Lume");
    assert_eq!(count(&rig), "1/1");
    close(&rig);
    drop(editor);
    rig.finish();
}

fn replaces(app: &adw::Application) {
    let rig = Rig::new(app);
    let (editor, _) = rig.open(&["Un lume, un lume.", "Lume e lume."]);
    let text = buffer_text(&editor);
    select(&editor, 3, 7);
    act(&rig.window, "bold");
    place_caret(&editor, 0);
    act(&rig.window, "find-replace");
    assert!(tools(&rig).bar().find.has_focus(), "no words to find yet");
    look_for(&rig, "lume");
    act(&rig.window, "find-replace");
    let bar = tools(&rig);
    let bar = bar.bar();
    let focused = gtk::prelude::GtkWindowExt::focus(&rig.window).expect("a focus");
    assert!(focused.is_ancestor(&bar.replacement));

    let lighthouse = "faro";
    bar.replacement.set_text(lighthouse);
    bar.replace.emit_clicked();
    settle();
    assert_eq!(buffer_text(&editor), "Un faro, un lume.\nLume e lume.");
    assert_eq!(tagged(&editor, BOLD), ["faro"], "the look stays");
    assert_eq!(count(&rig), "1/3", "on to the next one");
    assert_agree(&editor, "a replaced hit");

    bar.replace_all.emit_clicked();
    settle();
    assert_eq!(buffer_text(&editor), "Un faro, un faro.\nfaro e faro.");
    assert_eq!(count(&rig), "");
    assert_agree(&editor, "every hit replaced");
    act(&rig.window, "undo");
    assert_eq!(buffer_text(&editor), "Un faro, un lume.\nLume e lume.");
    assert_eq!(marked(&rig, &editor).0.len(), 3, "the hits are back");
    act(&rig.window, "undo");
    assert_eq!(buffer_text(&editor), text);
    assert_eq!(tagged(&editor, BOLD), ["lume"]);

    // Escape goes back to the words the author was at, wherever they moved.
    close(&rig);
    place_caret(&editor, 18);
    act(&rig.window, "find");
    bar.replacement.set_text("");
    bar.replace_all.emit_clicked();
    settle();
    close(&rig);
    let caret = usize::try_from(selection(&editor).1).expect("a caret");
    let rest: String = buffer_text(&editor).chars().skip(caret).collect();
    assert_eq!(rest, " e .");
    act(&rig.window, "undo");
    assert_eq!(buffer_text(&editor), text);
    place_caret(&editor, 1);
    backspace(&editor);
    drop(editor);
    rig.finish();
}

/// The narrow header has no room for the search button (mockup 27); the keys still
/// open the bar. A header that does not fit logs a warning, which fails the run.
fn fits_a_narrow_window(app: &adw::Application) {
    let rig = Rig::new(app);
    rig.window.set_default_size(400, 860);
    let (editor, _) = rig.open(&["Un lume."]);
    let page = &editor.page().project;
    wait_until("the compact layout", || page.observed().status_in_subtitle);
    let search = || {
        let buttons = descendants(rig.window.upcast_ref()).into_iter();
        let mut buttons = buttons.filter_map(|widget| widget.downcast::<gtk::ToggleButton>().ok());
        let icon = "system-search-symbolic";
        buttons
            .any(|button| button.icon_name().is_some_and(|name| name == icon) && button.is_mapped())
    };
    wait_until("the header without the search button", || !search());
    act(&rig.window, "find");
    look_for(&rig, "lume");
    assert_eq!(count(&rig), "1/1");
    close(&rig);
    drop(editor);
    rig.finish();
}
