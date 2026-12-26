//! Smoke scenario of the Corkboard: the feature is turned on and off with a book
//! open, and the cards write the same book as the Outline (OUT-01, OUT-02, ROW).
//!
//! The keys and the drag of a real pointer are in `tests/keyboard_smoke.py`.

use adw::prelude::*;

use super::author_tools::{show_view, shown_view};
use super::continuous_editor::{
    act, assert_agree, assert_no_toolkit_warnings, place_caret, settle, wait_until, Rig,
};
use super::structure::{fields, on_line, shape};
use crate::ui::book_editor::BookEditor;
use crate::ui::feature_state::ToggleContext;
use crate::ui::structure_edit::Line;

/// What the author types; synthetic.
const SKETCH: &str = "Elio parte";

const LINE_CARDS: &str =
    "Corkboard: off at first, on with a book open, same book as the Outline, off again";

/// Runs the scenario.
///
/// # Panics
/// On the first failed assertion or toolkit warning.
pub(super) fn run_all() {
    let app = adw::Application::builder()
        .application_id("io.github.paolosantucci.Stesura.SmokeCards")
        .flags(gtk::gio::ApplicationFlags::NON_UNIQUE)
        .build();
    app.register(None::<&gtk::gio::Cancellable>)
        .expect("the smoke application registers");
    corkboard(&app);
    println!("{LINE_CARDS}");
    assert_no_toolkit_warnings();
}

fn switch_feature(rig: &Rig, editor: &BookEditor, on: bool) {
    let context = ToggleContext {
        library: &rig.state.library,
        window: &rig.window,
        app: &rig.state.app,
        hosts: Some(&editor.page().hosts),
    };
    let features = &rig.state.features;
    features.set("cards", on, &context).expect("the flag");
    settle();
}

fn corkboard(app: &adw::Application) {
    let rig = Rig::new(app);
    let (editor, ids) = rig.open(&["uno due", "tre"]);
    let hosts = editor.page().hosts.clone();
    assert_eq!(hosts.faces.ids(), ["list"], "off until enabled");
    show_view(&rig, "outline");
    wait_until("the list", || fields(&rig, 0).1.is_some());
    let list = fields(&rig, 0).2;

    switch_feature(&rig, &editor, true);
    assert_eq!(hosts.faces.ids(), ["corkboard", "list"]);
    assert!(list.is_mapped(), "the face on screen stays");
    let before = shape(&editor);

    // The next time the view opens the author chooses; here the switch does.
    let controls = super::launch::find_named(rig.window.upcast_ref(), "structure-faces")
        .and_downcast::<adw::ToggleGroup>()
        .expect("the switch of the faces");
    assert!(controls.is_visible());
    controls.set_active_name(Some("corkboard"));
    settle();
    wait_until("the cards", || fields(&rig, 0).2.is_mapped());
    assert!(!list.is_mapped());

    // A sketch on a card is the sketch of the Outline, and a command is one step.
    let (line, title, sketch) = fields(&rig, 1);
    assert_eq!(line, Line::Chapter(ids[1]));
    title.expect("the title of a chapter").grab_focus();
    settle();
    sketch.buffer().set_text(SKETCH);
    settle();
    on_line(&rig, "to-section");
    assert_eq!(shape(&editor).len(), 1);
    assert_agree(&editor, "a tucked card");
    act(&rig.window, "undo");
    settle();
    assert_eq!(shown_view(&editor), "outline");
    assert_eq!(shape(&editor), before);
    let sketch_of = |editor: &BookEditor| {
        let session = editor.session().borrow();
        session.manuscript().outline()[1].sketch.clone()
    };
    assert_eq!(sketch_of(&editor), SKETCH);
    place_caret(&editor, 0);

    // Off again: the Outline is back with everything the cards wrote.
    switch_feature(&rig, &editor, false);
    assert_eq!(hosts.faces.ids(), ["list"]);
    assert!(!controls.is_visible(), "one face needs no switch");
    wait_until("the list again", || fields(&rig, 0).2.is_mapped());
    assert_eq!(shape(&editor), before);
    assert_eq!(sketch_of(&editor), SKETCH);
    drop(editor);
    rig.finish();
}
