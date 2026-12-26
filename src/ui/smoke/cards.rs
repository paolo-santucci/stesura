//! Smoke scenarios of the cards: the feature is turned on and off with a book
//! open, and the cards write the same book as the Outline (OUT-01, OUT-02, ROW),
//! those beside the page too (OUT-08).
//!
//! The keys and the drag of a real pointer are in `tests/keyboard_smoke.py`.

use adw::prelude::*;

use super::author_tools::{show_view, shown_view};
use super::continuous_editor::{
    act, assert_agree, assert_no_toolkit_warnings, descendants, place_caret, settle, wait_until,
    Rig,
};
use super::structure::{fields, letters, new_section_row, on_line, shape};
use crate::ui::book_editor::BookEditor;
use crate::ui::feature_state::ToggleContext;
use crate::ui::structure_edit::Line;
use crate::ui::structure_face::LineFields;

/// What the author types; synthetic.
const SKETCH: &str = "Elio parte";

const LINE_CARDS: &str =
    "Corkboard: off at first, on with a book open, same book as the Outline, off again";

const LINE_SIDE: &str =
    "Sections in MARGIN: follow the caret, lead it, edit a sketch, Undo in place, new section";

/// Runs the scenarios.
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
    beside_the_page(&app);
    println!("{LINE_SIDE}");
    assert_no_toolkit_warnings();
}

/// The card at `index`.
fn card_of(rig: &Rig, index: usize) -> gtk::Widget {
    let mut widget = fields(rig, index).2.upcast::<gtk::Widget>();
    while !widget.has_css_class("book-card") {
        widget = widget.parent().expect("the sketch is on a card");
    }
    widget
}

/// The buttons of a card.
fn tools_of(card: &gtk::Widget) -> Vec<gtk::Button> {
    let buttons = descendants(card)
        .into_iter()
        .filter_map(|widget| widget.downcast().ok());
    buttons
        .filter(|button: &gtk::Button| button.has_css_class("card-tool"))
        .collect()
}

fn title_shown(rig: &Rig, index: usize) -> bool {
    let title = fields(rig, index).1.expect("the title of a chapter");
    title.is_mapped()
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
    let (line, _, sketch) = fields(&rig, 1);
    assert_eq!(line, Line::Chapter(ids[1]));
    sketch.grab_focus();
    settle();
    let (first, second) = (card_of(&rig, 0), card_of(&rig, 1));
    wait_until("the cards have their places", || second.width() > 0);
    let at_rest = second.width();
    assert!(
        !title_shown(&rig, 0),
        "no words for a title that is not there"
    );
    sketch.buffer().set_text(SKETCH);
    settle();
    wait_until("the card grows", || second.width() > at_rest);
    assert!(second.has_css_class("open") && !first.has_css_class("open"));
    assert!(
        title_shown(&rig, 1),
        "an open card has a place for the title"
    );
    let tools = tools_of(&second);
    assert_eq!(tools.len(), 2);
    assert_eq!(
        tools[0].width(),
        tools[1].width(),
        "neighbours have one width"
    );
    for tool in &tools {
        // The height of a widget leaves out its padding; its bounds do not.
        let bounds = tool.compute_bounds(tool).expect("a button on screen");
        assert!(bounds.height() >= 34.0, "a comfortable target");
        assert!(tool.uses_underline(), "an access key");
    }
    fields(&rig, 0).2.grab_focus();
    settle();
    wait_until("only the card with the focus is large", || {
        first.width() > at_rest && second.width() == at_rest
    });
    assert!(!title_shown(&rig, 1));
    sketch.grab_focus();
    settle();
    on_line(&rig, "to-section");
    assert_eq!(shape(&editor).len(), 1);
    assert_agree(&editor, "a tucked card");
    assert_eq!(letters(&rig), ["A"], "one chapter makes one section");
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

/// The lines and the sketches on the MARGIN pane, and the one that is outlined.
fn side(rig: &Rig) -> (Vec<(Line, gtk::TextView)>, Vec<usize>) {
    let shell = rig.state.shell.borrow();
    let sections = shell.as_ref().expect("the shell").sections().clone();
    let fields = sections.face().expect("the group").fields();
    let outlined = |(index, (_, _, sketch)): (usize, &LineFields)| {
        let card = sketch.ancestor(gtk::Box::static_type()).expect("a card");
        card.has_css_class("current").then_some(index)
    };
    let current = fields.iter().enumerate().filter_map(outlined).collect();
    let fields = fields.into_iter().map(|(line, _, sketch)| (line, sketch));
    (fields.collect(), current)
}

fn beside_the_page(app: &adw::Application) {
    let rig = Rig::new(app);
    let (editor, ids) = rig.open(&["uno due", "tre"]);
    let row = new_section_row(&rig);
    let margin = editor.page().margin_pane.host().clone();
    assert!(!margin.ids().contains(&"cards"), "off until enabled");
    switch_feature(&rig, &editor, true);
    assert_eq!(margin.ids().first(), Some(&"cards"), "the first group");
    let lines = |rig: &Rig| {
        side(rig)
            .0
            .iter()
            .map(|(line, _)| *line)
            .collect::<Vec<_>>()
    };
    assert_eq!(lines(&rig), [Line::Chapter(ids[0])]);

    // A new section goes after the caret's, and its card has the caret.
    row.emit_clicked();
    settle();
    let (cards, current) = side(&rig);
    assert_eq!((cards.len(), current), (2, vec![1]));
    assert!(cards[1].1.has_focus());
    cards[1].1.buffer().set_text(SKETCH);
    settle();
    let sketch_of = |editor: &BookEditor| {
        let session = editor.session().borrow();
        let outline = session.manuscript().outline();
        outline[0].sections[0].sketch.clone()
    };
    assert_eq!(sketch_of(&editor), SKETCH);

    // The cards follow the caret, and a card that is entered brings it along.
    place_caret(&editor, 0);
    settle();
    assert!(side(&rig).1.is_empty(), "in the text of the chapter itself");
    editor.view().grab_focus();
    side(&rig).0[1].1.grab_focus();
    settle();
    assert_eq!(side(&rig).1, [1]);
    place_caret(&editor, editor.view().buffer().char_count());
    settle();
    assert_eq!(lines(&rig), [Line::Chapter(ids[1])]);

    // Undo shows the change beside the page, where it was made.
    act(&rig.window, "undo");
    settle();
    assert_eq!(shown_view(&editor), "manuscript");
    assert_eq!(sketch_of(&editor), "");
    let (cards, current) = side(&rig);
    assert_eq!((cards.len(), current), (2, vec![1]));
    assert!(cards[1].1.has_focus());
    act(&rig.window, "redo");
    settle();
    assert_eq!(sketch_of(&editor), SKETCH);

    show_view(&rig, "outline");
    assert!(!cards[1].1.is_mapped(), "the view shows the same sections");
    show_view(&rig, "manuscript");
    switch_feature(&rig, &editor, false);
    assert!(!margin.ids().contains(&"cards"));
    assert_eq!(sketch_of(&editor), SKETCH, "nothing is lost");
    assert_agree(&editor, "the cards beside the page");
    drop(editor);
    rig.finish();
}
