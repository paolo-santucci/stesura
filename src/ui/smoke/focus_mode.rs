//! Smoke scenarios of Focus Mode and typewriter scrolling (EDT-08), in builds that
//! have the module, and on the pages of the page views where those are built too.
//!
//! What is dimmed is read from the picture of the page and not from the state of the
//! module: the darkest pixel of a line says whether it is in full ink. Where a line
//! stands is read after each frame that was drawn. Nothing is printed; a failed check
//! panics.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use adw::prelude::*;
use gettextrs::gettext;
use gtk::{gdk, gio, glib, graphene};
use stesura_core::page_look::FocusUnit;

use super::continuous_editor::{
    act, assert_agree, assert_no_toolkit_warnings, buffer_text, descendants, end_group, enter,
    place_caret, run_loop_for, settle, wait_until, Rig,
};
use crate::ui::book_editor::BookEditor;
use crate::ui::feature_state::ToggleContext;
use crate::ui::look;
use crate::ui::page_theme::Color;

const FEATURE: &str = "focus-mode";
const FOCUS: &str = "focus-mode";
const TYPEWRITER: &str = "typewriter-scrolling";
/// Longer than the fade and than the time a line is held.
const SETTLE: Duration = Duration::from_millis(400);
/// Synthetic prose, longer than a line.
const PARAGRAPH: &str = "Elisa attraversò il ponte prima dell'alba, contando le \
    lanterne una per una, e la nebbia fitta copriva il fiume fino alle case.";

/// Runs the scenarios.
///
/// # Panics
/// On the first failed check, and when GTK logged a warning.
pub(super) fn run_all() {
    let app = adw::Application::builder()
        .application_id("io.github.paolo_santucci.Stesura.SmokeFocusMode")
        .flags(gio::ApplicationFlags::NON_UNIQUE)
        .build();
    app.register(None::<&gio::Cancellable>)
        .expect("the smoke application registers");
    offered_only_while_on(&app);
    settings_in_preferences(&app);
    for layout in layouts() {
        dims_around_the_caret(&app, layout);
        holds_the_line(&app, layout);
        a_new_chapter_starts_on_the_held_line(&app, layout);
        leaves_the_page_alone_when_off(&app, layout);
    }
    a_scene_break_dims_too(&app);
    a_click_does_not_move_the_page(&app);
    assert_no_toolkit_warnings();
}

/// The layouts of the text in this build; `None` is the continuous view.
fn layouts() -> Vec<Option<&'static str>> {
    vec![
        None,
        #[cfg(feature = "page-views")]
        Some(crate::ui::paged::SINGLE),
    ]
}

/// Turns a module on or off, as its switch in Preferences does.
fn switch(rig: &Rig, editor: Option<&BookEditor>, feature: &str, on: bool) {
    let hosts = editor.map(|editor| editor.page().hosts.clone());
    let context = ToggleContext {
        library: &rig.state.library,
        window: &rig.window,
        app: &rig.state.app,
        hosts: hosts.as_ref(),
    };
    let saved = rig.state.features.set(feature, on, &context);
    saved.expect("the switch is saved");
    settle();
}

/// A window with the module on and a book of `texts` in `layout`.
fn open(app: &adw::Application, texts: &[&str], layout: Option<&str>) -> (Rig, Rc<BookEditor>) {
    let rig = Rig::new(app);
    switch(&rig, None, FEATURE, true);
    if layout.is_some() {
        switch(&rig, None, "page-views", true);
    }
    let (editor, _) = rig.open(texts);
    if let Some(layout) = layout {
        let action = rig.window.lookup_action("page-layout");
        let action = action.expect("the module offers layouts");
        action.activate(Some(&layout.to_variant()));
    }
    run_loop_for(SETTLE);
    (rig, editor)
}

fn choose_unit(rig: &Rig, unit: FocusUnit) {
    let stored = rig.state.looks.change_device(|look| look.focus_unit = unit);
    stored.expect("the unit is stored");
    run_loop_for(SETTLE);
}

/// Writes `text` where the keyboard writes, whichever surface is on screen.
fn write(editor: &BookEditor, text: &str) {
    let buffer = editor.view().buffer();
    buffer.begin_user_action();
    buffer.insert_interactive_at_cursor(text, true);
    buffer.end_user_action();
    settle();
}

fn is_on(rig: &Rig, action: &str) -> bool {
    let action = rig.window.lookup_action(action).expect("the module is on");
    action.state().and_then(|state| state.get()) == Some(true)
}

/// The commands are there only while the module is on. Turning it off gives the page
/// back as it was and keeps the choices.
fn offered_only_while_on(app: &adw::Application) {
    let rig = Rig::new(app);
    let (editor, _) = rig.open(&["Uno.\n\nDue."]);
    let offered = |editor: &BookEditor| {
        let actions = [FOCUS, TYPEWRITER].map(|name| rig.window.lookup_action(name).is_some());
        let report = editor.page().hosts.describe();
        let entries = report
            .main_menu
            .iter()
            .flat_map(|(_, entries)| entries.iter())
            .filter(|id| ["win.focus-mode", "win.typewriter-scrolling"].contains(id))
            .count();
        (actions, entries)
    };
    assert_eq!(offered(&editor), ([false, false], 0));
    switch(&rig, Some(&editor), FEATURE, true);
    assert_eq!(offered(&editor), ([true, true], 2));
    assert!(!is_on(&rig, FOCUS) && !is_on(&rig, TYPEWRITER));
    place_caret(&editor, 0);
    act(&rig.window, FOCUS);
    act(&rig.window, TYPEWRITER);
    run_loop_for(SETTLE);
    assert_eq!(shades(&editor, &["Uno", "Due"]), [Shade::Ink, Shade::Dim]);
    assert!(editor.view().is_line_held());

    switch(&rig, Some(&editor), FEATURE, false);
    run_loop_for(SETTLE);
    assert_eq!(offered(&editor), ([false, false], 0));
    assert_eq!(shades(&editor, &["Uno", "Due"]), [Shade::Ink, Shade::Ink]);
    assert!(!editor.view().is_line_held());

    switch(&rig, Some(&editor), FEATURE, true);
    assert!(is_on(&rig, FOCUS) && is_on(&rig, TYPEWRITER), "kept");
    drop(editor);
    super::return_to_library(&rig.state);
    assert!(rig.window.lookup_action(FOCUS).is_none(), "no book is open");
    let (editor, _) = rig.open(&["Tre.\n\nQuattro."]);
    run_loop_for(SETTLE);
    place_caret(&editor, 0);
    run_loop_for(SETTLE);
    assert_eq!(
        shades(&editor, &["Tre", "Quattro"]),
        [Shade::Ink, Shade::Dim]
    );
    drop(editor);
    rig.finish();
}

/// The rows of the Page page are there while the module is on, and change what the
/// menu changes.
fn settings_in_preferences(app: &adw::Application) {
    for on in [false, true] {
        let rig = Rig::new(app);
        switch(&rig, None, FEATURE, on);
        let (editor, _) = rig.open(&["Uno."]);
        act(&rig.window, "preferences");
        wait_until("Preferences", || rig.window.visible_dialog().is_some());
        let dialog = rig.window.visible_dialog().expect("Preferences");
        let row = |title: &str| {
            let rows = descendants(dialog.upcast_ref()).into_iter();
            let mut rows = rows.filter_map(|row| row.downcast::<adw::PreferencesRow>().ok());
            rows.find(|row| row.title() == title).expect("the row")
        };
        let focus = row(&gettext("Focus Mode"));
        let typewriter = row(&gettext("Typewriter Scrolling"));
        assert_eq!((focus.get_visible(), typewriter.get_visible()), (on, on));
        if on {
            let focus = focus.downcast::<adw::ComboRow>().expect("a choice");
            focus.set_selected(2);
            let typewriter = typewriter.downcast::<adw::SwitchRow>().expect("a switch");
            typewriter.set_active(true);
            settle();
            assert!(is_on(&rig, FOCUS) && is_on(&rig, TYPEWRITER));
            focus.set_selected(0);
            settle();
            assert!(!is_on(&rig, FOCUS));
            let kept = look::current().device.focus_unit;
            assert_eq!(kept, FocusUnit::Sentence, "for the next time");
        }
        dialog.force_close();
        settle();
        drop(editor);
        rig.finish();
    }
}

/// The paragraph or the sentence of the caret is in full ink and the rest is not; the
/// unit follows the caret and the text.
fn dims_around_the_caret(app: &adw::Application, layout: Option<&str>) {
    let text = "Prima frase. Seconda frase.\n\nAltro paragrafo.";
    let places = ["Prima", "Seconda", "Altro"];
    let (rig, editor) = open(app, &[text], layout);
    use Shade::{Dim, Ink};
    place_caret(&editor, 3);
    run_loop_for(SETTLE);
    assert_eq!(shades(&editor, &places), [Ink, Ink, Ink], "off");

    act(&rig.window, FOCUS);
    run_loop_for(SETTLE);
    assert_eq!(shades(&editor, &places), [Ink, Ink, Dim], "the paragraph");
    choose_unit(&rig, FocusUnit::Sentence);
    assert_eq!(shades(&editor, &places), [Ink, Dim, Dim], "the sentence");
    place_caret(&editor, place_of(&editor, "Seconda"));
    run_loop_for(SETTLE);
    assert_eq!(shades(&editor, &places), [Dim, Ink, Dim], "the next one");
    place_caret(&editor, editor.view().buffer().char_count());
    run_loop_for(SETTLE);
    assert_eq!(shades(&editor, &places), [Dim, Dim, Ink], "below");

    // The author goes on: the sentence they start is the active one, in the first
    // frame after it.
    write(&editor, " Nuova.");
    run_loop_for(Duration::from_millis(60));
    assert_eq!(
        shades(&editor, &["Altro", "Nuova"]),
        [Dim, Ink],
        "a new sentence"
    );
    assert_agree(&editor, "focus");

    act(&rig.window, FOCUS);
    run_loop_for(SETTLE);
    assert_eq!(shades(&editor, &places), [Ink, Ink, Ink], "off again");
    drop(editor);
    rig.finish();
}

/// The mark of a scene break is a widget over the page: it dims with the text around it
/// (mockup 04).
fn a_scene_break_dims_too(app: &adw::Application) {
    let (rig, editor) = open(app, &["Uno."], None);
    place_caret(&editor, 4);
    enter(&editor);
    assert!(enter(&editor), "the second Enter makes a scene break");
    settle();
    place_caret(&editor, 0);
    let colour = || {
        let labels = descendants(editor.view().upcast_ref()).into_iter();
        let mut labels = labels.filter(|label| label.has_css_class("page-ornament"));
        labels.next().expect("the scene break").color()
    };
    let theme = editor.view().theme();
    assert_eq!(colour(), theme.ornament.rgba());
    act(&rig.window, FOCUS);
    run_loop_for(SETTLE);
    assert_eq!(colour(), theme.ink_dim.rgba());
    act(&rig.window, FOCUS);
    run_loop_for(SETTLE);
    assert_eq!(colour(), theme.ornament.rgba());
    drop(editor);
    rig.finish();
}

/// While the author writes and moves with the keys, the line of the caret stays at 45 %
/// of the window in every frame, also at the end of the book.
fn holds_the_line(app: &adw::Application, layout: Option<&str>) {
    let long = vec![PARAGRAPH; 60].join("\n\n");
    let (rig, editor) = open(app, &[&long], layout);
    place_caret(&editor, 3_000);
    act(&rig.window, TYPEWRITER);
    run_loop_for(SETTLE);
    assert_held(&editor, "turned on");
    let drawn = Drawn::watch(&rig, &editor);
    // Three lines at least, a word at a time.
    for word in PARAGRAPH.split_inclusive(' ').cycle().take(45) {
        write(&editor, word);
        run_loop_for(Duration::from_millis(12));
    }
    drawn.assert_still("writing");
    for how in ["Enter", "Undo"] {
        if how == "Enter" {
            end_group(&editor);
            new_paragraph(&editor);
        } else {
            act(&rig.window, "undo");
        }
        run_loop_for(SETTLE);
        assert_held(&editor, how);
    }
    let end = editor.view().buffer().char_count();
    place_caret(&editor, end);
    editor.surface().reveal_caret();
    run_loop_for(SETTLE * 3);
    assert_held(&editor, "the last line");
    drawn.clear();
    for word in PARAGRAPH.split_inclusive(' ').cycle().take(30) {
        write(&editor, word);
        run_loop_for(Duration::from_millis(12));
    }
    drawn.assert_still("writing at the end");
    drop(drawn);
    assert_agree(&editor, "typewriter");
    drop(editor);
    rig.finish();
}

fn new_paragraph(editor: &BookEditor) {
    if editor.view().is_mapped() {
        enter(editor);
    } else {
        write(editor, "\n");
    }
}

/// A new chapter comes with its first line at the place where it will be held, so the
/// first letter moves nothing.
fn a_new_chapter_starts_on_the_held_line(app: &adw::Application, layout: Option<&str>) {
    let long = vec![PARAGRAPH; 40].join("\n\n");
    let (rig, editor) = open(app, &[&long], layout);
    act(&rig.window, TYPEWRITER);
    place_caret(&editor, editor.view().buffer().char_count());
    editor.surface().reveal_caret();
    run_loop_for(SETTLE * 2);
    act(&rig.window, "new-chapter");
    run_loop_for(Duration::from_millis(1_200));
    assert_held(&editor, "the new chapter");
    let drawn = Drawn::watch(&rig, &editor);
    for letter in ["Q", "u", "i"] {
        write(&editor, letter);
        run_loop_for(Duration::from_millis(200));
    }
    drawn.assert_still("the first letters");
    drop(drawn);
    drop(editor);
    rig.finish();
}

/// With the module on and both switches off, and with the module off, writing at the
/// top and at the bottom of the window scrolls nothing.
fn leaves_the_page_alone_when_off(app: &adw::Application, layout: Option<&str>) {
    let long = vec![PARAGRAPH; 60].join("\n\n");
    let (rig, editor) = open(app, &[&long], layout);
    place_caret(&editor, 3_000);
    editor.surface().reveal_caret();
    run_loop_for(SETTLE);
    let scroll = editor.surface().scroll();
    for module in [true, false] {
        if !module {
            switch(&rig, Some(&editor), FEATURE, false);
        }
        for down in [40.0, 300.0] {
            let place = middle(&editor);
            scroll.set_value(scroll.value() + place - down);
            run_loop_for(SETTLE);
            let kept = scroll.value();
            assert!((middle(&editor) - down).abs() <= 2.0, "in the window");
            write(&editor, "a");
            run_loop_for(SETTLE);
            assert!(
                (scroll.value() - kept).abs() <= 1.0,
                "{layout:?}, {module}: the page moved from {kept} to {}",
                scroll.value()
            );
        }
    }
    drop(editor);
    rig.finish();
}

/// The line under the pointer stays there until the author writes (EDT-08): the page
/// must not run away from a click.
fn a_click_does_not_move_the_page(app: &adw::Application) {
    let long = vec![PARAGRAPH; 60].join("\n\n");
    let (rig, editor) = open(app, &[&long], None);
    place_caret(&editor, 3_000);
    act(&rig.window, TYPEWRITER);
    run_loop_for(SETTLE);
    let scroll = editor.surface().scroll();
    let kept = scroll.value();
    let controllers = editor.view().observe_controllers();
    let press = controllers
        .iter::<glib::Object>()
        .flatten()
        .filter_map(|controller| controller.downcast::<gtk::GestureClick>().ok())
        .find(|click| click.propagation_phase() == gtk::PropagationPhase::Capture)
        .expect("the page tells the pointer from the keys");
    press.emit_by_name::<()>("pressed", &[&1, &10.0, &10.0]);
    place_caret(&editor, 2_600);
    run_loop_for(SETTLE);
    assert!((scroll.value() - kept).abs() <= 1.0, "the page stays");
    write(&editor, "a");
    run_loop_for(SETTLE);
    assert_held(&editor, "after the first letter");
    drop(editor);
    rig.finish();
}

/// The middle of the line of the caret, in the coordinates of the surface.
fn middle(editor: &BookEditor) -> f64 {
    let caret = editor.view().buffer().cursor_position();
    let area = editor.surface().character_area(caret);
    let area = area.expect("the caret has a place");
    f64::from(area.y()) + f64::from(area.height()) / 2.0
}

fn assert_held(editor: &BookEditor, how: &str) {
    let height = editor.surface().scroll().page_size();
    let place = middle(editor) / height;
    assert!(
        (place - 0.45).abs() <= 0.005,
        "{how}: the line is at {place}"
    );
}

/// The place of the line in each frame the author saw.
struct Drawn {
    clock: gdk::FrameClock,
    handler: Option<glib::SignalHandlerId>,
    places: Rc<RefCell<Vec<f64>>>,
}

impl Drawn {
    fn watch(rig: &Rig, editor: &Rc<BookEditor>) -> Self {
        let clock = rig.window.frame_clock().expect("the window is drawn");
        let places = Rc::new(RefCell::new(Vec::new()));
        let (seen, editor) = (places.clone(), Rc::downgrade(editor));
        let handler = clock.connect_after_paint(move |_| {
            if let Some(editor) = editor.upgrade() {
                seen.borrow_mut().push(middle(&editor));
            }
        });
        Self {
            clock,
            handler: Some(handler),
            places,
        }
    }

    fn clear(&self) {
        self.places.borrow_mut().clear();
    }

    fn assert_still(&self, how: &str) {
        let places = self.places.borrow();
        let first = *places.first().expect("the window was drawn");
        let is_still = places.iter().all(|place| (place - first).abs() <= 2.0);
        assert!(is_still, "{how}: the line moved: {places:?}");
    }
}

impl Drop for Drawn {
    fn drop(&mut self) {
        if let Some(handler) = self.handler.take() {
            self.clock.disconnect(handler);
        }
    }
}

/// How a character is shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shade {
    Ink,
    Dim,
}

/// Where `word` starts in the text.
fn place_of(editor: &BookEditor, word: &str) -> i32 {
    let text = buffer_text(editor);
    let (before, _) = text.split_once(word).expect("the word is in the text");
    i32::try_from(before.chars().count()).expect("a short text")
}

/// How the first letters of `words` are shown in the picture of the surface.
fn shades<const N: usize>(editor: &BookEditor, words: &[&str; N]) -> [Shade; N] {
    let widget = editor.surface().widget();
    let (width, height) = (widget.width(), widget.height());
    let paintable = gtk::WidgetPaintable::new(Some(&widget));
    let draw = || {
        let snapshot = gtk::Snapshot::new();
        paintable.snapshot(&snapshot, f64::from(width), f64::from(height));
        snapshot.to_node()
    };
    // A widget that waits for its layout has no picture: a slow machine is still there
    // when the time of the caller is over.
    wait_until("the picture of the surface", || draw().is_some());
    let node = draw().expect("the surface has a picture");
    let renderer = widget.native().and_then(|native| native.renderer());
    let bounds = graphene::Rect::new(0.0, 0.0, width as f32, height as f32);
    let renderer = renderer.expect("the window is drawn");
    let picture = renderer.render_texture(node, Some(&bounds));
    let stride = usize::try_from(width).expect("a width") * 4;
    let mut pixels = vec![0; stride * usize::try_from(height).expect("a height")];
    picture.download(&mut pixels, stride);
    let theme = editor.view().theme();
    let light = |colour: Color| u32::from(colour.r) + u32::from(colour.g) + u32::from(colour.b);
    // Between the ink and the dimmed ink.
    let limit = (light(theme.ink) + light(theme.ink_dim)) / 2;
    words.map(|word| {
        let area = editor.surface().character_area(place_of(editor, word));
        let area = area.expect("the letter has a place");
        let mut darkest = u32::MAX;
        for y in area.y()..area.y() + area.height() {
            for x in area.x()..area.x() + area.width() {
                let at = usize::try_from(y).expect("in the window") * stride
                    + usize::try_from(x).expect("in the window") * 4;
                let sum = pixels[at..at + 3].iter().map(|part| u32::from(*part)).sum();
                darkest = darkest.min(sum);
            }
        }
        if darkest < limit {
            Shade::Ink
        } else {
            Shade::Dim
        }
    })
}
