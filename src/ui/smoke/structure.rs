//! Smoke scenarios of the Structure view (OUT-01 to OUT-05), driven through the
//! real window: the fields of the lines, the actions of their menus, Undo.
//!
//! The keys themselves are pressed by `tests/keyboard_smoke.py`.

use adw::prelude::*;
use gtk::glib;
use stesura_core::manuscript::OutlineChapter;

use super::author_tools::{reopened, show_view, shown_view};
use super::continuous_editor::{
    act, assert_agree, assert_no_toolkit_warnings, buffer_text, place_caret, settle, wait_until,
    Rig,
};
use crate::ui::book_editor::BookEditor;
use crate::ui::structure_edit::Line;

/// What the author types; synthetic.
const TITLE: &str = "La lampada";
const SKETCH: &str = "Elio parte";

const LINE_OUTLINE: &str =
    "Outline: write in place, new, tuck, promote, move, go to the text, Undo in the view";

/// Runs the scenarios.
///
/// # Panics
/// On the first failed assertion or toolkit warning.
pub(super) fn run_all() {
    let app = adw::Application::builder()
        .application_id("io.github.paolosantucci.Stesura.SmokeStructure")
        .flags(gtk::gio::ApplicationFlags::NON_UNIQUE)
        .build();
    app.register(None::<&gtk::gio::Cancellable>)
        .expect("the smoke application registers");
    outline(&app);
    println!("{LINE_OUTLINE}");
    assert_no_toolkit_warnings();
}

/// The fields of line `index` of the list on screen.
pub(super) fn fields(rig: &Rig, index: usize) -> (Line, Option<gtk::Text>, gtk::TextView) {
    let shell = rig.state.shell.borrow();
    let structure = shell.as_ref().expect("the shell").structure().clone();
    let mut fields = structure.visible_face().expect("a face").fields();
    fields.swap_remove(index)
}

/// Runs an action of the context menu on the line that has the focus.
pub(super) fn on_line(rig: &Rig, action: &str) {
    let focused = gtk::prelude::GtkWindowExt::focus(&rig.window).expect("a focused field");
    focused
        .activate_action(&format!("structure.{action}"), None::<&glib::Variant>)
        .expect("the action of the view");
    settle();
}

/// Each chapter as "title(words): section words".
pub(super) fn shape(editor: &BookEditor) -> Vec<String> {
    let of = |chapter: &OutlineChapter| {
        let words = chapter.sections.iter().map(|s| s.words.to_string());
        let sections = words.collect::<Vec<_>>().join(",");
        let title = chapter.title.as_deref().unwrap_or("-");
        format!("{title}({}):{sections}", chapter.words)
    };
    let session = editor.session().borrow();
    session.manuscript().outline().iter().map(of).collect()
}

fn outline(app: &adw::Application) {
    let rig = Rig::new(app);
    let (editor, ids) = rig.open(&["uno due", "tre"]);
    let before = shape(&editor);
    place_caret(&editor, 9);
    show_view(&rig, "outline");
    wait_until("the caret's line", || {
        fields(&rig, 1).1.is_some_and(|t| t.has_focus())
    });
    assert_eq!(fields(&rig, 1).0, Line::Chapter(ids[1]));

    // A title is written when its line is left, a sketch letter by letter.
    let (_, title, sketch) = fields(&rig, 1);
    title.expect("a chapter has a title").set_text(TITLE);
    sketch.grab_focus();
    settle();
    sketch.buffer().set_text(SKETCH);
    settle();
    assert_eq!(shape(&editor), [before[0].as_str(), "La lampada(1):"]);
    let session = editor.session().borrow();
    assert_eq!(session.manuscript().outline()[1].sketch, SKETCH);
    drop(session);

    // The chapter goes under the one above: its title and sketch are kept.
    on_line(&rig, "to-section");
    assert_eq!(shape(&editor).len(), 1);
    let (line, title, sketch) = fields(&rig, 2);
    assert!(title.is_none() && matches!(line, Line::Section(place) if place.index == 1));
    assert!(sketch.has_focus(), "the caret follows the line");
    let kept = sketch.buffer();
    let kept = kept.text(&kept.start_iter(), &kept.end_iter(), false);
    assert_eq!(kept, "La lampada\nElio parte");
    assert_agree(&editor, "a tucked chapter");

    // Undo runs in the view that shows its change.
    act(&rig.window, "undo");
    settle();
    assert_eq!(shown_view(&editor), "outline");
    assert_eq!(shape(&editor), [before[0].as_str(), "La lampada(1):"]);
    assert_agree(&editor, "Undo of a tucked chapter");
    act(&rig.window, "redo");
    settle();

    // A new section, moved to the start, then a chapter again.
    on_line(&rig, "new-section");
    assert!(fields(&rig, 3).2.has_focus());
    on_line(&rig, "move-up");
    on_line(&rig, "move-up");
    assert!(
        fields(&rig, 1).2.has_focus(),
        "the moved line has the caret"
    );
    let session = editor.session().borrow();
    let words = |outline: Vec<OutlineChapter>| -> Vec<usize> {
        outline[0].sections.iter().map(|s| s.words).collect()
    };
    assert_eq!(words(session.manuscript().outline()), [0, 2, 1]);
    drop(session);
    on_line(&rig, "move-down");
    on_line(&rig, "to-chapter");
    assert_eq!(shape(&editor).len(), 2);
    assert_agree(&editor, "a promoted section");

    // Enter makes one chapter, and only one while it is untouched.
    on_line(&rig, "new-chapter");
    on_line(&rig, "new-chapter");
    assert_eq!(shape(&editor).len(), 3);

    fields(&rig, 0).1.expect("a title").grab_focus();
    settle();
    on_line(&rig, "open");
    assert_eq!(shown_view(&editor), "manuscript");
    assert!(buffer_text(&editor).starts_with("uno due"));
    // The words of the text are changed in the text.
    place_caret(&editor, 0);
    super::continuous_editor::commit(&editor, "x");
    show_view(&rig, "outline");
    act(&rig.window, "undo");
    settle();
    assert_eq!(shown_view(&editor), "manuscript");

    let expected = shape(&editor);
    let book = editor.id;
    drop(editor);
    reopened(&rig, book, |manuscript| {
        assert_eq!(manuscript.outline().len(), expected.len());
    });
    rig.finish();
}
