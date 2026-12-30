//! Smoke scenarios of a new chapter: its page comes to the middle of the window,
//! and the author writes on in it (DOC-04, UX-17).
//!
//! Every way of making a chapter is driven in the real window. Nothing is
//! printed, so the golden output does not change; a failed check panics.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

use adw::prelude::*;
use gtk::gio;

use super::author_tools::show_view;
use super::continuous_editor::{
    act, assert_agree, assert_no_toolkit_warnings, backspace, buffer_text, commit, enter,
    head_labels, manifest_ids, place_caret, run_loop_for, wait_until, Rig,
};
use super::launch::find_named;
use crate::ui::book_editor::BookEditor;

/// Time for the page to settle: GTK lays the text out in the background.
const SETTLE: Duration = Duration::from_millis(400);
/// How long the end of a long text can take to come on screen.
const END_WAIT: Duration = Duration::from_secs(20);
/// How late a frame comes on a busy computer: more than a third of `motion.page`.
const LATE: Duration = Duration::from_millis(200);

/// Runs the scenarios.
///
/// # Panics
/// On the first failed check, and when GTK logged a warning.
pub(super) fn run_all() {
    let app = adw::Application::builder()
        .application_id("io.github.paolo_santucci.Stesura.SmokeNewPage")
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
    for first in ["uno due", &long] {
        stays_still_under_the_first_letter(&app, first);
    }
    glides_to_the_page(&app, &long);
    glides_through_a_late_frame(&app, &long);
    leaves_in_the_middle_of_a_scroll(&app, &long);
    assert_no_toolkit_warnings();
}

/// The page comes at rest and stops at rest, and the author who types meanwhile is
/// on it at once (bible 7, `motion.page`).
fn glides_to_the_page(app: &adw::Application, first: &str) {
    let rig = Rig::new(app);
    let (editor, _) = rig.open(&[first]);
    let scroll = editor.surface().scroll();
    go_to_the_end(&editor);

    let way = scroll_values(&editor, || act(&rig.window, "new-chapter"));
    assert_new_page(&editor, 1, "a glide");
    assert_glide(&way, "the continuous view");

    act(&rig.window, "undo");
    go_to_the_end(&editor);
    let before = scroll.value();
    act(&rig.window, "new-chapter");
    wait_until("the glide", || scroll.value() > before + 1.0);
    commit(&editor, "Qui");
    // Well before the end of the glide.
    run_loop_for(Duration::from_millis(100));
    let sheet = editor.view().sheet_rect_of(1).expect("a sheet");
    let above = sheet.top - f64::from(editor.view().visible_rect().y());
    assert!(above.abs() < 60.0, "typing brings the page: {above} px off");
    drop(editor);
    rig.finish();
}

/// A frame that comes late, as on a busy computer, makes the glide longer and not
/// its next step: the author never sees the page jump.
fn glides_through_a_late_frame(app: &adw::Application, first: &str) {
    let rig = Rig::new(app);
    let (editor, _) = rig.open(&[first]);
    go_to_the_end(&editor);
    let scroll = editor.surface().scroll();
    let is_late = Rc::new(Cell::new(false));
    let seen = is_late.clone();
    let before = scroll.value();
    let handler = scroll.connect_value_changed(move |scroll| {
        if scroll.value() > before + 1.0 && !seen.replace(true) {
            std::thread::sleep(LATE);
        }
    });
    let way = scroll_values(&editor, || act(&rig.window, "new-chapter"));
    scroll.disconnect(handler);
    assert!(is_late.get(), "a frame came late");
    assert_new_page(&editor, 1, "a glide with a late frame");
    assert_glide(&way, "a late frame");
    let whole = way[way.len() - 1] - way[0];
    assert!(
        way.windows(2).all(|pair| pair[1] - pair[0] < whole * 0.2),
        "a late frame: no step is a jump: {way:?}"
    );
    drop(editor);
    rig.finish();
}

/// The page can leave the screen while GTK still scrolls it: that scroll is over then.
///
/// GTK ends it itself with a last change of value, and counts it as ended twice when a
/// listener sets the scroll during that change. Its own text view is such a listener,
/// when the lines at the new place have no height yet; here one stands in for it.
fn leaves_in_the_middle_of_a_scroll(app: &adw::Application, first: &str) {
    let rig = Rig::new(app);
    let (editor, _) = rig.open(&[first]);
    go_to_the_end(&editor);
    let (view, scroll) = (editor.view().clone(), editor.surface().scroll());
    let weak = view.downgrade();
    let handler = scroll.connect_value_changed(move |scroll| {
        if weak.upgrade().is_some_and(|view| !view.is_mapped()) {
            scroll.set_value(scroll.value() - 1.0);
        }
    });
    let before = scroll.value();
    view.scroll_to_iter(&mut view.buffer().start_iter(), 0.0, false, 0.0, 0.0);
    wait_until("the scroll", || scroll.value() < before);
    assert!(scroll.value() > 0.0, "the scroll is under way");
    let area = editor.page().area.clone();
    area.set_visible(false);
    run_loop_for(SETTLE);
    assert_no_toolkit_warnings();
    scroll.disconnect(handler);
    area.set_visible(true);
    drop(editor);
    rig.finish();
}

/// The page does not move when the author writes the first letter of a new chapter,
/// takes it back, and goes through both in the history: neither the scroll nor the
/// place of the line and of the chapter head in the window is another in any frame.
fn stays_still_under_the_first_letter(app: &adw::Application, first: &str) {
    let rig = Rig::new(app);
    let (editor, _) = rig.open(&[first]);
    go_to_the_end(&editor);
    act(&rig.window, "new-chapter");
    assert_new_page(&editor, 1, "before the first letter");
    let line = || {
        let start = editor.view().chapter_start(1).expect("the new chapter");
        let area = editor.surface().character_area(start.offset());
        area.expect("the line has a place").y()
    };
    let place = line();
    // The head over the line, wherever the page keeps the ones off screen.
    let head_label = head_labels(&editor).pop().expect("the head of the chapter");
    let view = editor.view().clone();
    let head = move || {
        let bounds = head_label.compute_bounds(&view);
        bounds.expect("the head is on the page").y()
    };
    let head_place = head();
    assert!(
        head_place > 0.0 && head_place < place as f32,
        "the head is over the line: {head_place} for {place}"
    );
    let edits: [(&str, &dyn Fn()); 5] = [
        ("the first letter", &|| commit(&editor, "Q")),
        ("the second letter", &|| commit(&editor, "u")),
        ("both letters deleted", &|| {
            backspace(&editor);
            backspace(&editor);
        }),
        ("Undo", &|| act(&rig.window, "undo")),
        ("Redo", &|| act(&rig.window, "redo")),
    ];
    // What the author sees: GTK may move the scroll and go back before it draws.
    let clock = rig.window.frame_clock().expect("the window is drawn");
    let drawn = Rc::new(RefCell::new(Vec::new()));
    let (seen, scroll) = (drawn.clone(), editor.surface().scroll());
    let handler = clock.connect_after_paint({
        let head = head.clone();
        move |_| seen.borrow_mut().push((scroll.value(), head()))
    });
    let kept = editor.surface().scroll().value();
    for (how, edit) in edits {
        drawn.borrow_mut().clear();
        edit();
        run_loop_for(SETTLE);
        let drawn = drawn.borrow();
        assert!(!drawn.is_empty(), "{how}: the window was drawn");
        assert!(
            drawn.iter().all(|(value, _)| (value - kept).abs() <= 1.0),
            "{how}, after {} characters: the page moved from {kept}: {drawn:?}",
            first.len()
        );
        assert!(
            drawn
                .iter()
                .all(|(_, head)| (head - head_place).abs() <= 1.0),
            "{how}, after {} characters: the head moved from {head_place}: {drawn:?}",
            first.len()
        );
        assert!((line() - place).abs() <= 1, "{how}: {} for {place}", line());
    }
    clock.disconnect(handler);
    drop(editor);
    rig.finish();
}

/// Puts the caret at the end of the book and waits until the page rests there, which
/// takes a busy computer a while in a long text.
///
/// # Panics
/// When the end does not come on screen.
fn go_to_the_end(editor: &BookEditor) {
    let (view, scroll) = (editor.view(), editor.surface().scroll());
    place_caret(editor, view.buffer().char_count());
    let started = Instant::now();
    let mut before = None;
    // Each turn scrolls as far as the text is laid out, until a turn adds nothing. The
    // scroll also rests while GTK has had no time to lay out more: then the last line
    // is not on screen.
    loop {
        editor.surface().reveal_caret();
        run_loop_for(SETTLE);
        let place = (scroll.value(), scroll.upper());
        let end = view.iter_location(&view.buffer().end_iter());
        let shown = view.visible_rect();
        let is_shown = end.y() >= shown.y() && end.y() + end.height() <= shown.y() + shown.height();
        if is_shown && before == Some(place) {
            return;
        }
        assert!(started.elapsed() < END_WAIT, "the end comes on screen");
        before = Some(place);
    }
}

/// The scroll before `command` and at each change after it, until it is over: a busy
/// computer takes longer.
pub(super) fn scroll_values(editor: &BookEditor, command: impl FnOnce()) -> Vec<f64> {
    let scroll = editor.surface().scroll();
    let values = Rc::new(RefCell::new(vec![scroll.value()]));
    let seen = values.clone();
    let handler = scroll.connect_value_changed(move |scroll| {
        seen.borrow_mut().push(scroll.value());
    });
    command();
    run_loop_for(Duration::from_millis(900));
    let mut seen = 0;
    while values.borrow().len() > seen {
        seen = values.borrow().len();
        run_loop_for(SETTLE);
    }
    scroll.disconnect(handler);
    let values = values.borrow().clone();
    values
}

/// `way` goes forward only, in many steps, and its first and last visible steps are
/// a small part of it: what starts at full speed reads as a jump.
///
/// # Panics
/// When it does not.
pub(super) fn assert_glide(way: &[f64], how: &str) {
    let whole = way[way.len() - 1] - way[0];
    let steps: Vec<f64> = way.windows(2).map(|pair| pair[1] - pair[0]).collect();
    assert!(whole > 100.0, "{how}: there is a way to go: {way:?}");
    assert!(
        steps.iter().all(|step| *step >= -1.0),
        "{how}: never backward: {way:?}"
    );
    assert!(steps.len() >= 6, "{how}: too few steps: {way:?}");
    let seen: Vec<f64> = steps.into_iter().filter(|step| *step > 1.0).collect();
    let (first, last) = (seen[0], seen[seen.len() - 1]);
    assert!(
        first < whole * 0.15 && last < whole * 0.15,
        "{how}: starts and stops at rest: {way:?}"
    );
}

/// Shift+Ctrl+T, at the end of the book and between two chapters, and its Redo.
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
        .and_downcast::<adw::SplitButton>()
        .expect("the row of the pane");
    row.grab_focus();
    row.emit_by_name::<()>("clicked", &[]);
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
