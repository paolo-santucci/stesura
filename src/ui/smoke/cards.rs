//! Smoke scenarios of the cards: the feature is turned on and off with a book
//! open, and the cards write the same book as the Outline (OUT-01, OUT-02, ROW),
//! those beside the page too (OUT-08).
//!
//! The keys and the drag of a real pointer are in `tests/keyboard_smoke.py`.

use std::cell::RefCell;
use std::rc::Rc;

use adw::prelude::*;
use gettextrs::{gettext, pgettext};
use gtk::{gdk, glib, graphene};

use super::author_tools::{show_view, shown_view};
use super::continuous_editor::{
    act, assert_agree, assert_no_toolkit_warnings, commit, descendants, place_caret, settle,
    switch_feature, wait_until, Rig,
};
use super::structure::{fields, letters, new_section_row, on_line, shape};
use crate::ui::book_editor::BookEditor;
use crate::ui::cards::picture;
use crate::ui::chapter_label;
use crate::ui::outline_paste;
use crate::ui::structure_edit::Line;
use crate::ui::structure_face::LineFields;

/// A list of two lines; synthetic.
const LIST: &str = "Il faro\nLa barca";
/// A list of two levels, as a web page gives it; synthetic.
const HTML: &[u8] = b"<p></p><ul><li>Uno<ul><li>Due</li></ul></li></ul>";
/// What the author types; synthetic.
const SKETCH: &str = "Elio parte";

/// The space under the words of a card beside the page, in pixels (bible 6.3).
const SIDE_CARD_PADDING: f32 = 12.0;

const LINE_CARDS: &str =
    "Corkboard: off at first, on with a book open, same book as the Outline, off again";

const LINE_SIDE: &str =
    "Sections in MARGIN: follow the caret, lead it, edit a sketch, Undo in place, new section";

const LINE_LOOSE: &str =
    "Loose Cards: out of the manuscript and back, an idea, a pasted list, Darlings, one Undo each";

/// Runs the scenarios.
///
/// # Panics
/// On the first failed assertion or toolkit warning.
pub(super) fn run_all() {
    let app = adw::Application::builder()
        .application_id("io.github.paolo_santucci.Stesura.SmokeCards")
        .flags(gtk::gio::ApplicationFlags::NON_UNIQUE)
        .build();
    app.register(None::<&gtk::gio::Cancellable>)
        .expect("the smoke application registers");
    corkboard(&app);
    println!("{LINE_CARDS}");
    loose_cards(&app);
    println!("{LINE_LOOSE}");
    beside_the_page(&app);
    letters_beside_the_page(&app);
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

/// How many pixels of the picture of `card`, dragged as one of `count`, have the accent.
fn accent_in_picture(card: &gtk::Widget, count: usize) -> usize {
    let picture = picture(card, card.width(), (10.0, 10.0), count);
    let picture = picture.paintable.expect("the card has a picture");
    let (width, height) = (picture.intrinsic_width(), picture.intrinsic_height());
    let snapshot = gtk::Snapshot::new();
    picture.snapshot(&snapshot, f64::from(width), f64::from(height));
    let node = snapshot.to_node().expect("the picture draws something");
    let renderer = card.native().and_then(|native| native.renderer());
    let bounds = graphene::Rect::new(0.0, 0.0, width as f32, height as f32);
    let texture = renderer
        .expect("the window is drawn")
        .render_texture(node, Some(&bounds));
    let stride = usize::try_from(width).expect("a width") * 4;
    let mut pixels = vec![0; stride * usize::try_from(height).expect("a height")];
    texture.download(&mut pixels, stride);
    let accent = adw::StyleManager::default().accent_color_rgba();
    // As `download` gives them: blue, green, red, then alpha.
    let accent = [accent.blue(), accent.green(), accent.red()].map(|part| part * 255.0);
    let is_accent = |pixel: &&[u8; 4]| {
        let mut parts = pixel.iter().zip(accent);
        parts.all(|(have, want)| (f32::from(*have) - want).abs() < 2.0)
    };
    pixels.as_chunks().0.iter().filter(is_accent).count()
}

fn title_shown(rig: &Rig, index: usize) -> bool {
    let title = fields(rig, index).1.expect("the title of a chapter");
    title.is_mapped()
}

fn corkboard(app: &adw::Application) {
    let rig = Rig::new(app);
    let (editor, ids) = rig.open(&["uno due", "tre"]);
    let hosts = editor.page().hosts.clone();
    assert_eq!(hosts.faces.ids(), ["list"], "off until enabled");
    show_view(&rig, "outline");
    wait_until("the list", || fields(&rig, 0).2.is_mapped());
    let list = fields(&rig, 0).2;

    switch_feature(&rig, Some(&editor), "cards", true);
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
    second.add_css_class("selected");
    assert_eq!(
        accent_in_picture(&second, 1),
        0,
        "one card has no number, and a lifted one no outline"
    );
    assert!(
        accent_in_picture(&second, 3) > 100,
        "several dragged cards say how many they are"
    );
    second.remove_css_class("selected");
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
    switch_feature(&rig, Some(&editor), "cards", false);
    assert_eq!(hosts.faces.ids(), ["list"]);
    assert!(!controls.is_visible(), "one face needs no switch");
    wait_until("the list again", || fields(&rig, 0).2.is_mapped());
    assert_eq!(shape(&editor), before);
    assert_eq!(sketch_of(&editor), SKETCH);
    drop(editor);
    rig.finish();
}

/// Uses what the module shows, for the scenario of a closed book: the board, the pane of
/// the loose cards with a chapter in it, and an idea.
pub(super) fn use_the_board(rig: &Rig) {
    act(&rig.window, "toggle-margin-pane");
    show_view(rig, "outline");
    let controls = super::launch::find_named(rig.window.upcast_ref(), "structure-faces")
        .and_downcast::<adw::ToggleGroup>()
        .expect("the switch of the faces");
    controls.set_active_name(Some("corkboard"));
    settle();
    wait_until("the cards", || fields(rig, 0).2.is_mapped());
    fields(rig, 1).2.grab_focus();
    settle();
    on_card(rig, "across");
    wait_until("the loose chapter", || loose(rig).len() == 1);
    let pane = super::launch::find_named(rig.window.upcast_ref(), "loose-cards");
    let row = pane.and_then(|pane| pane.last_child());
    row.and_downcast::<gtk::Button>()
        .expect("the row")
        .emit_clicked();
    settle();
    wait_until("the idea", || loose(rig).len() == 2);
    act(&rig.window, "toggle-margin-pane");
}

/// The sketches of the loose cards, each with its caption.
fn loose(rig: &Rig) -> Vec<(gtk::TextView, String)> {
    let Some(pane) = super::launch::find_named(rig.window.upcast_ref(), "loose-cards") else {
        return Vec::new();
    };
    let cards = descendants(&pane);
    let cards = cards
        .iter()
        .filter(|widget| widget.has_css_class("loose-card"));
    let parts = |card: &gtk::Widget| {
        let parts = descendants(card);
        let sketch = parts.iter().find_map(|w| w.clone().downcast().ok());
        let caption = parts.iter().find(|w| w.has_css_class("loose-caption"));
        let caption = caption
            .and_then(|w| w.downcast_ref::<gtk::Label>())
            .expect("a caption");
        (sketch.expect("a sketch"), caption.text().to_string())
    };
    cards.map(parts).collect()
}

/// Runs an entry of the menu of the card with the focus.
fn on_card(rig: &Rig, action: &str) {
    let focused = gtk::prelude::GtkWindowExt::focus(&rig.window).expect("a focused field");
    let run = focused.activate_action(&format!("cards.{action}"), None);
    run.expect("the action of the cards");
    settle();
}

fn loose_cards(app: &adw::Application) {
    let rig = Rig::new(app);
    let (editor, ids) = rig.open(&["uno due", "tre"]);
    switch_feature(&rig, Some(&editor), "cards", true);
    act(&rig.window, "toggle-margin-pane");
    show_view(&rig, "outline");
    let controls = super::launch::find_named(rig.window.upcast_ref(), "structure-faces")
        .and_downcast::<adw::ToggleGroup>()
        .expect("the switch of the faces");
    controls.set_active_name(Some("corkboard"));
    settle();
    wait_until("the cards", || fields(&rig, 0).2.is_mapped());
    let before = shape(&editor);
    assert!(loose(&rig).is_empty());

    // A chapter goes out with its words, and one Undo brings it back.
    fields(&rig, 1).2.grab_focus();
    settle();
    on_card(&rig, "across");
    wait_until("the loose chapter", || loose(&rig).len() == 1);
    assert_eq!(shape(&editor).len(), 1);
    let (sketch, caption) = &loose(&rig)[0];
    // The smoke also runs in Italian; the unit tests of the pane hold the English words.
    let kind = pgettext("a loose card", "Chapter");
    assert!(caption.starts_with(&format!("{kind} · 1 ")), "{caption}");
    assert!(sketch.has_focus(), "the caret goes along");
    assert_agree(&editor, "a loose chapter");
    act(&rig.window, "undo");
    settle();
    assert_eq!(shown_view(&editor), "outline");
    assert_eq!(shape(&editor), before);
    assert!(loose(&rig).is_empty());
    act(&rig.window, "redo");
    settle();
    wait_until("the loose chapter again", || loose(&rig).len() == 1);

    // An idea is a card without words; its sketch is typed there.
    let pane = super::launch::find_named(rig.window.upcast_ref(), "loose-cards");
    let row = pane.and_then(|pane| pane.last_child());
    let row = row.and_downcast::<gtk::Button>().expect("the row");
    row.emit_clicked();
    settle();
    wait_until("the idea", || loose(&rig).len() == 2);
    let (idea, caption) = loose(&rig).swap_remove(1);
    assert_eq!(caption, pgettext("a loose card", "Idea"));
    assert!(idea.has_focus());
    idea.buffer().set_text(SKETCH);
    settle();
    let sketches = |editor: &BookEditor| {
        let session = editor.session().borrow();
        let loose = session.manuscript().loose_outline();
        loose
            .into_iter()
            .map(|card| card.sketch)
            .collect::<Vec<_>>()
    };
    assert_eq!(sketches(&editor), ["", SKETCH]);
    on_card(&rig, "move-up");
    assert_eq!(sketches(&editor), [SKETCH, ""]);

    // Each line of a pasted text is a card, after the one it was pasted on.
    editor.view().clipboard().set_text(LIST);
    settle();
    on_card(&rig, "paste");
    wait_until("the pasted cards", || loose(&rig).len() == 4);
    assert_eq!(sketches(&editor), [SKETCH, "Il faro", "La barca", ""]);
    act(&rig.window, "undo");
    settle();
    assert_eq!(sketches(&editor), [SKETCH, ""]);

    // In a field a list makes items, that of a web page too, and prose stays prose.
    let field = loose(&rig)[0].0.clone();
    let taken = Rc::new(RefCell::new(Vec::new()));
    for content in [
        gdk::ContentProvider::for_bytes("text/html", &glib::Bytes::from_static(HTML)),
        gdk::ContentProvider::for_value(&"Il molo".to_value()),
    ] {
        let set = editor.view().clipboard().set_content(Some(&content));
        set.expect("the clipboard takes it");
        settle();
        field.grab_focus();
        let into = taken.clone();
        outline_paste::paste(&field, false, move |entries| {
            into.borrow_mut().extend(entries)
        });
        settle();
    }
    wait_until("the pasted prose", || sketches(&editor)[0].contains("molo"));
    let depths: Vec<_> = taken
        .borrow()
        .iter()
        .map(|e| (e.text.clone(), e.depth))
        .collect();
    assert_eq!(depths, [("Uno".to_owned(), 0), ("Due".to_owned(), 1)]);
    act(&rig.window, "undo");
    settle();
    assert_eq!(sketches(&editor), [SKETCH, ""]);

    // Deleted words wait in the Darlings, and the sketch of an idea too (MOD-06).
    let darlings = |editor: &BookEditor| {
        let session = editor.session().borrow();
        session.manuscript().items().darlings().len()
    };
    loose(&rig)[1].0.grab_focus();
    settle();
    on_card(&rig, "delete");
    wait_until("one card less", || loose(&rig).len() == 1);
    assert_eq!(darlings(&editor), 1);
    act(&rig.window, "undo");
    settle();
    assert_eq!((loose(&rig).len(), darlings(&editor)), (2, 0));

    // The chapter comes back, after the card of the book the author was on last.
    loose(&rig)[1].0.grab_focus();
    settle();
    on_card(&rig, "across");
    wait_until("the chapter is back", || shape(&editor).len() == 2);
    assert_eq!(shape(&editor), before);
    assert_eq!(fields(&rig, 1).0, Line::Chapter(ids[1]), "the same chapter");
    assert_agree(&editor, "a chapter that came back");

    // The page shows its own MARGIN pane, and the module off hides the cards only.
    show_view(&rig, "manuscript");
    assert!(loose(&rig).is_empty());
    show_view(&rig, "outline");
    wait_until("the pane again", || loose(&rig).len() == 1);
    switch_feature(&rig, Some(&editor), "cards", false);
    assert!(loose(&rig).is_empty());
    assert_eq!(sketches(&editor), [SKETCH], "nothing is lost");
    act(&rig.window, "toggle-margin-pane");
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
    switch_feature(&rig, Some(&editor), "cards", true);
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
    switch_feature(&rig, Some(&editor), "cards", false);
    assert!(!margin.ids().contains(&"cards"));
    assert_eq!(sketch_of(&editor), SKETCH, "nothing is lost");
    assert_agree(&editor, "the cards beside the page");
    drop(editor);
    rig.finish();
}

/// The words on the card of `line` beside the page: its name, then the words in
/// place of its sketch.
fn words_on_side_card(rig: &Rig, line: usize) -> Vec<String> {
    let sketch = side(rig).0.swap_remove(line).1;
    let card = sketch.ancestor(gtk::Box::static_type()).expect("a card");
    descendants(&card)
        .into_iter()
        .filter_map(|widget| widget.downcast::<gtk::Label>().ok())
        .filter(|label| label.get_visible())
        .map(|label| label.label().to_string())
        .collect()
}

/// Whether the words in place of the sketch of `line` end above the padding of its
/// card.
fn words_fit(rig: &Rig, line: usize) -> bool {
    let sketch = side(rig).0.swap_remove(line).1;
    let card = sketch.ancestor(gtk::Box::static_type()).expect("a card");
    let prompt = descendants(&card)
        .into_iter()
        .find(|widget| widget.has_css_class("sketch-prompt"))
        .expect("the words");
    // What the words need, which is more than they are given when they are cut.
    let (needed, ..) = prompt.measure(gtk::Orientation::Vertical, prompt.width());
    let field = prompt.parent().expect("the field");
    // The bounds of a widget hold its padding; its height does not.
    let (Some(words), Some(edge)) = (prompt.compute_bounds(&card), card.compute_bounds(&card))
    else {
        return false;
    };
    let left = edge.y() + edge.height() - words.y() - needed as f32;
    prompt.width() > 0 && needed <= field.height() && left >= SIDE_CARD_PADDING
}

/// A section goes by its letter beside the page too, with or without text (OUT-08).
fn letters_beside_the_page(app: &adw::Application) {
    let rig = Rig::new(app);
    let (editor, _) = rig.open(&["uno due", "tre"]);
    switch_feature(&rig, Some(&editor), "cards", true);
    new_section_row(&rig).emit_clicked();
    settle();
    let empty = [
        chapter_label::section_alone(0),
        gettext("What happens in this section?"),
    ];
    assert_eq!(words_on_side_card(&rig, 1), empty);
    wait_until("room under the words of the card", || words_fit(&rig, 1));

    commit(
        &editor,
        "Notte di mare e di vento, con la nave che parte senza di lui",
    );
    settle();
    let words = words_on_side_card(&rig, 1);
    assert_eq!(
        words[0],
        chapter_label::section_alone(0),
        "not the words of the text"
    );
    assert!(words[1].contains("Notte di mare"), "{words:?}");
    wait_until("room under the words of the card", || words_fit(&rig, 1));

    // The sketch takes the place of the words of the text.
    side(&rig).0[1].1.buffer().set_text(SKETCH);
    settle();
    assert_eq!(words_on_side_card(&rig, 1).len(), 1);
    drop(editor);
    rig.finish();
}
