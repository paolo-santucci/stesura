//! Smoke scenarios of Goals and Sprints (GOA-01 to GOA-03), in builds that have the
//! module.
//!
//! The real window is driven by what the keys and the pointer reach: the actions of
//! the window, the buttons of the popover and the input of the text. Nothing is
//! printed, so the golden output of the build stays that of the shell; a failed check
//! panics.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use adw::prelude::*;
use gettextrs::{gettext, ngettext, pgettext};
use gtk::{gio, glib};
use stesura_core::manuscript::CutDate;

use super::closed_book;
use super::continuous_editor::{
    act, assert_agree, assert_no_toolkit_warnings, commit, descendants, place_caret, run_loop_for,
    settle, wait_until, Rig,
};
use crate::ui::book_editor::BookEditor;
use crate::ui::corner_status::words_label;
use crate::ui::feature_state::ToggleContext;

const FEATURE: &str = "goals";

/// Runs the scenarios.
///
/// # Panics
/// On the first failed check, and when GTK logged a warning.
pub(super) fn run_all() {
    let app = adw::Application::builder()
        .application_id("io.github.paolo_santucci.Stesura.SmokeGoals")
        .flags(gio::ApplicationFlags::NON_UNIQUE)
        .build();
    app.register(None::<&gio::Cancellable>)
        .expect("the smoke application registers");
    offered_only_while_on(&app);
    counts_what_is_written(&app);
    keeps_the_goals(&app);
    runs_a_sprint(&app);
    ends_a_sprint_early_and_by_time(&app);
    leaves_nothing_of_a_closed_book(&app);
    assert_no_toolkit_warnings();
}

/// Turns the module on or off, as its switch in Preferences does.
fn switch(rig: &Rig, editor: Option<&BookEditor>, on: bool) {
    let hosts = editor.map(|editor| editor.page().hosts.clone());
    let context = ToggleContext {
        library: &rig.state.library,
        window: &rig.window,
        app: &rig.state.app,
        hosts: hosts.as_ref(),
    };
    let saved = rig.state.features.set(FEATURE, on, &context);
    saved.expect("the switch is saved");
    settle();
}

fn open(app: &adw::Application, texts: &[&str]) -> (Rig, Rc<BookEditor>) {
    let rig = Rig::new(app);
    switch(&rig, None, true);
    let (editor, _) = rig.open(texts);
    (rig, editor)
}

/// The right corner status in full.
fn status(editor: &BookEditor) -> String {
    editor.page().project.status_text().right
}

fn wait_for_status(editor: &BookEditor, start: &str) {
    let what = format!("{start:?} in the status");
    wait_until(&what, || status(editor).starts_with(start));
}

// The texts are compared in the language of the run: the sandbox runs it in Italian too.

/// The start of the status on a day with `today` words, in a book of `total`.
fn day(today: u32, total: u64) -> String {
    let today = pgettext("corner status", "{words} today").replace("{words}", &today.to_string());
    format!("{today} · {}", words_label(total))
}

/// The start of the status in a sprint, in a book of `total` words.
fn sprint(count: &str, total: u64) -> String {
    let sprint = pgettext("corner status", "{count} sprint").replace("{count}", count);
    format!("{sprint} · {}", words_label(total))
}

fn minutes(count: &str) -> String {
    pgettext("sprint", "{minutes} min").replace("{minutes}", count)
}

/// The popover at the status.
fn popover(editor: &BookEditor) -> Option<gtk::Popover> {
    let label = editor.page().project.visible_status()?.clone();
    descendants(label.upcast_ref())
        .into_iter()
        .filter_map(|widget| widget.downcast::<gtk::Popover>().ok())
        .find(|popover| popover.widget_name() == "goals")
}

fn open_popover(rig: &Rig, editor: &BookEditor) -> gtk::Popover {
    act(&rig.window, "goals");
    let popover = popover(editor).expect("the popover is at the status");
    wait_until("the popover", || popover.is_mapped());
    popover
}

/// The labels under `root`, in tree order.
fn labels(root: &impl IsA<gtk::Widget>) -> Vec<String> {
    descendants(root.upcast_ref())
        .into_iter()
        .filter(gtk::Widget::is_mapped)
        .filter_map(|widget| Some(widget.downcast::<gtk::Label>().ok()?.label().to_string()))
        .collect()
}

fn click(root: &impl IsA<gtk::Widget>, label: &str) {
    let button = descendants(root.upcast_ref())
        .into_iter()
        .filter_map(|widget| widget.downcast::<gtk::Button>().ok())
        .find(|button| button.label().as_deref() == Some(label));
    button
        .unwrap_or_else(|| panic!("no button {label:?}"))
        .emit_clicked();
    settle();
}

fn child<T: IsA<gtk::Widget>>(root: &impl IsA<gtk::Widget>, at: usize) -> T {
    let mut found = descendants(root.upcast_ref())
        .into_iter()
        .filter_map(|widget| widget.downcast::<T>().ok());
    found.nth(at).expect("the widget is there")
}

/// Off, the window has none of it. On, it comes and goes with an open book, and the
/// words written before it came are not words of the day.
fn offered_only_while_on(app: &adw::Application) {
    let rig = Rig::new(app);
    let (editor, _) = rig.open(&["alfa beta"]);
    let before = editor.page().hosts.describe();
    let saved = pgettext("corner status", "Saved");
    assert_eq!(status(&editor), format!("{} · {saved}", words_label(2)));
    assert!(rig.window.lookup_action("goals").is_none());
    assert!(!editor.page().hosts.status.open());

    switch(&rig, Some(&editor), true);
    assert_eq!(status(&editor), format!("{} · {saved}", day(0, 2)));
    assert_eq!(app.accels_for_action("win.goals").len(), 1);
    assert!(editor.page().hosts.status.shortcut().is_some());
    commit(&editor, "gamma ");
    wait_for_status(&editor, &day(1, 3));

    let open = open_popover(&rig, &editor);
    switch(&rig, Some(&editor), false);
    assert!(!open.is_mapped(), "the popover leaves with the module");
    assert!(status(&editor).starts_with(&words_label(3)));
    assert!(rig.window.lookup_action("goals").is_none());
    assert!(app.accels_for_action("win.goals").is_empty());
    assert_eq!(editor.page().hosts.describe(), before);
    drop(editor);
    rig.finish();
}

/// The day counts what is written, not what is moved, cut to the Darlings or made of a
/// new chapter; Undo takes the words back; the next opening goes on from there.
fn counts_what_is_written(app: &adw::Application) {
    let (rig, editor) = open(app, &["alfa beta gamma", "delta"]);
    let id = editor.id;
    place_caret(&editor, 0);
    commit(&editor, "uno due tre ");
    wait_for_status(&editor, &day(3, 7));
    let short = editor.page().project.status_text().right_short;
    let today = pgettext("corner status", "{words} today").replace("{words}", "3");
    assert!(short.starts_with(&today), "{short}");
    assert!(!short.contains(&words_label(7)), "{short}");

    act(&rig.window, "move-chapter-down");
    // After "delta", a new line and "uno ".
    place_caret(&editor, 10);
    act(&rig.window, "split-chapter");
    wait_for_status(&editor, &day(3, 7));
    act(&rig.window, "undo");
    act(&rig.window, "undo");
    wait_for_status(&editor, &day(3, 7));
    act(&rig.window, "undo");
    wait_for_status(&editor, &day(0, 4));
    act(&rig.window, "redo");
    wait_for_status(&editor, &day(3, 7));
    assert_agree(&editor, "goals");

    drop(editor);
    super::return_to_library(&rig.state);
    let days = rig.state.library.day_words(id).expect("the days");
    assert_eq!(days.values().copied().collect::<Vec<_>>(), [3]);
    rig.state.open_book(id);
    let editor = rig.state.current.borrow().clone().expect("the book opened");
    wait_for_status(&editor, &day(3, 7));
    drop(editor);
    rig.finish();
}

/// The dialog sets the goals, which the popover, the files and the shelf then show.
fn keeps_the_goals(app: &adw::Application) {
    let (rig, editor) = open(app, &["alfa beta gamma"]);
    let id = editor.id;
    // Yesterday is on disk for the next opening: the chart has two days.
    let device = rig.state.device.device_id().expect("the device has a name");
    let past = CutDate::new(2020, 1, 1).expect("a day");
    let added = rig.state.library.add_day_words(id, device, &[(past, 9)]);
    added.expect("a day is added");
    commit(&editor, "uno ");
    wait_for_status(&editor, &day(1, 4));

    let open = open_popover(&rig, &editor);
    let shown = labels(&open);
    assert!(shown.contains(&pgettext("goals", "Today")), "{shown:?}");
    assert!(!shown.iter().any(|label| label.contains('/')), "{shown:?}");
    click(&open, &gettext("Goals and Progress"));
    wait_until("the dialog", || rig.window.visible_dialog().is_some());
    let dialog = rig.window.visible_dialog().expect("Goals and Progress");
    run_loop_for(Duration::from_millis(300));
    let shown = labels(&dialog);
    assert!(shown.contains(&words_label(1)), "{shown:?}");
    let days = ngettext("{count} day of writing", "{count} days of writing", 1);
    let today = ngettext("{count} word today", "{count} words today", 1);
    let summary = format!("{days} · {today}").replace("{count}", "1");
    assert!(shown.contains(&summary), "{shown:?}");
    child::<adw::SpinRow>(&dialog, 0).set_value(10.0);
    child::<adw::SpinRow>(&dialog, 1).set_value(8.0);
    settle();
    let written = pgettext("words of the book", "{words} written, {percent} %");
    let written = written.replace("{words}", "4").replace("{percent}", "50");
    assert!(labels(&dialog).contains(&written));
    dialog.force_close();
    wait_until("the text has the focus", || editor.view().has_focus());

    let open = open_popover(&rig, &editor);
    let shown = labels(&open);
    for count in ["1 / 10", "4 / 8"] {
        assert!(shown.contains(&count.to_owned()), "{count}: {shown:?}");
    }
    let bar = child::<gtk::ProgressBar>(&open, 1);
    assert!((bar.fraction() - 0.5).abs() < f64::EPSILON);
    open.popdown();
    wait_until("the text has the focus", || editor.view().has_focus());

    drop(editor);
    super::return_to_library(&rig.state);
    let library = &rig.state.library;
    assert_eq!(library.daily_goal().expect("the goal of a day"), Some(10));
    assert_eq!(
        library.book_goal(id).expect("the goal of the book"),
        Some(8)
    );
    let shelf = rig.window.clone().upcast::<gtk::Widget>();
    let is_shown = |text: &str| labels(&shelf).contains(&text.to_owned());
    let with_goal = ngettext("{count} / {goal} word", "{count} / {goal} words", 8);
    let with_goal = with_goal.replace("{count}", "4").replace("{goal}", "8");
    wait_until("the goal on the shelf", || is_shown(&with_goal));
    switch(&rig, None, false);
    rig.state.refresh_library();
    wait_until("the words alone", || is_shown(&words_label(4)));
    rig.finish();
}

/// A sprint of words starts from the popover, shows in the status and ends by itself
/// without taking the author from the text.
fn runs_a_sprint(app: &adw::Application) {
    let (rig, editor) = open(app, &["alfa"]);
    commit(&editor, "uno ");
    wait_for_status(&editor, &day(1, 2));
    let open = open_popover(&rig, &editor);
    click(&open, &gettext("Start a Sprint…"));
    let words = child::<gtk::SpinButton>(&open, 0);
    wait_until("the number has the focus", || {
        words.has_focus() || words.focus_child().is_some()
    });
    words.set_text("3");
    click(&open, &pgettext("sprint", "Start"));
    assert!(status(&editor).starts_with(&sprint("0 / 3", 2)));
    wait_until("the text has the focus", || editor.view().has_focus());
    commit(&editor, "due ");
    wait_for_status(&editor, &sprint("1 / 3", 3));

    let open = open_popover(&rig, &editor);
    let shown = labels(&open);
    for text in [
        pgettext("goals", "Sprint"),
        "1 / 3".to_owned(),
        minutes("0"),
        gettext("End Sprint"),
        gettext("Goals"),
    ] {
        assert!(shown.contains(&text), "{text}: {shown:?}");
    }
    open.popdown();
    wait_until("the text has the focus", || editor.view().has_focus());
    commit(&editor, "tre quattro ");
    wait_for_status(&editor, &day(4, 5));
    assert!(editor.view().has_focus(), "the author writes on");
    let toast = || labels(&rig.window);
    let time = ngettext("{count} minute", "{count} minutes", 1).replace("{count}", "1");
    let said = gettext("Sprint finished: {words} in {time}")
        .replace("{words}", &words_label(3))
        .replace("{time}", &time);
    wait_until("the toast", || toast().contains(&said));
    drop(editor);
    rig.finish();
}

/// A book closed in a sprint, after its popover and its dialog were open, does not stay
/// in memory, and neither do they.
fn leaves_nothing_of_a_closed_book(app: &adw::Application) {
    let rig = Rig::new(app);
    switch(&rig, None, true);
    let opened = RefCell::new(Vec::new());
    closed_book::leaves_nothing(&rig, "a book in a sprint", |editor| {
        let open = open_popover(&rig, editor);
        click(&open, &gettext("Goals and Progress"));
        wait_until("the dialog", || rig.window.visible_dialog().is_some());
        let dialog = rig.window.visible_dialog().expect("Goals and Progress");
        child::<adw::SpinRow>(&dialog, 0).set_value(10.0);
        settle();
        dialog.force_close();
        wait_until("the text has the focus", || editor.view().has_focus());

        let open_again = open_popover(&rig, editor);
        click(&open_again, &gettext("Start a Sprint…"));
        click(&open_again, &pgettext("sprint", "Start"));
        commit(editor, "uno ");
        wait_until("the text has the focus", || editor.view().has_focus());
        let widgets: [gtk::Widget; 3] = [open.upcast(), dialog.upcast(), open_again.upcast()];
        let held = widgets.iter().map(ObjectExt::downgrade);
        opened.borrow_mut().extend(held);
    });
    let alive = || {
        opened
            .borrow()
            .iter()
            .filter_map(glib::WeakRef::upgrade)
            .count()
    };
    wait_until("the popovers and the dialog are gone", || alive() == 0);
    rig.finish();
}

fn ends_a_sprint_early_and_by_time(app: &adw::Application) {
    let (rig, editor) = open(app, &["alfa"]);
    let open = open_popover(&rig, &editor);
    click(&open, &gettext("Start a Sprint…"));
    let kind = child::<adw::ToggleGroup>(&open, 0);
    kind.set_active_name(Some("time"));
    child::<gtk::SpinButton>(&open, 1).set_text("20");
    click(&open, &pgettext("sprint", "Start"));
    let left = pgettext("corner status", "{minutes} min left").replace("{minutes}", "20");
    assert!(status(&editor).starts_with(&format!("{left} · {}", words_label(1))));

    let open = open_popover(&rig, &editor);
    assert!(labels(&open).contains(&minutes("0 / 20")));
    click(&open, &gettext("End Sprint"));
    assert!(!open.is_mapped());
    wait_for_status(&editor, &day(0, 1));
    // The next one offers what the last one was.
    let open = open_popover(&rig, &editor);
    click(&open, &gettext("Start a Sprint…"));
    let kind = child::<adw::ToggleGroup>(&open, 0);
    assert_eq!(kind.active_name().as_deref(), Some("time"));
    let minutes = child::<gtk::SpinButton>(&open, 1);
    assert_eq!(minutes.value_as_int(), 20);
    open.popdown();
    settle();
    glib::MainContext::default().iteration(false);
    drop(editor);
    rig.finish();
}
