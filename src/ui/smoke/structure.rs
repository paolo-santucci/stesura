//! Smoke scenarios of the Structure view (OUT-01 to OUT-05), driven through the
//! real window: the fields of the lines, the actions of their menus, Undo.
//!
//! The keys themselves are pressed by `tests/keyboard_smoke.py`.

use adw::prelude::*;
use gtk::glib;
use stesura_core::manuscript::OutlineChapter;

use super::author_tools::{reopened, show_view, shown_view};
use super::continuous_editor::{
    act, action_enabled, assert_agree, assert_no_toolkit_warnings, buffer_text, enter, place_caret,
    settle, wait_until, Rig,
};
use super::launch::find_named;
use crate::ui::book_editor::BookEditor;
use crate::ui::structure_edit::Line;

/// What the author types; synthetic.
const TITLE: &str = "La lampada";
const SKETCH: &str = "Elio parte";

const LINE_OUTLINE: &str =
    "Outline: write in place, new, tuck, promote, move, go to the text, Undo in the view";
const LINE_NEW_SECTION: &str =
    "New Section: a section after the caret's, one Undo step, no group in MARGIN without cards";

const LINE_ON_THE_PAGE: &str =
    "Sketch on the page: in place of the text, under it, dismissed, Undo, never in the text";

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
    new_section(&app);
    println!("{LINE_NEW_SECTION}");
    on_the_page(&app);
    println!("{LINE_ON_THE_PAGE}");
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

/// The row at the bottom of the MARGIN pane, which is opened for it.
pub(super) fn new_section_row(rig: &Rig) -> gtk::Button {
    let row = find_named(rig.window.upcast_ref(), "new-section")
        .and_downcast::<gtk::Button>()
        .expect("the row");
    if !row.is_mapped() {
        act(&rig.window, "toggle-margin-pane");
        wait_until("the pane", || row.is_mapped());
    }
    row
}

/// Without a group in the pane, the author goes on in the section on the page.
fn new_section(app: &adw::Application) {
    let rig = Rig::new(app);
    let (editor, _) = rig.open(&["uno due", "tre"]);
    let row = new_section_row(&rig);
    {
        let shell = rig.state.shell.borrow();
        let sections = shell.as_ref().expect("the shell").sections().clone();
        assert!(sections.face().is_none(), "the cards are off");
    }
    let before = shape(&editor);
    place_caret(&editor, 3);
    row.emit_clicked();
    settle();
    let first = |editor: &BookEditor| shape(editor).swap_remove(0);
    assert!(first(&editor).ends_with(":2,0"), "{}", first(&editor));
    assert!(editor.view().has_focus(), "the caret is in the text");
    super::continuous_editor::commit(&editor, "x");
    settle();
    assert!(first(&editor).ends_with(":2,1"), "{}", first(&editor));
    assert_agree(&editor, "a new section");
    act(&rig.window, "undo");
    act(&rig.window, "undo");
    settle();
    assert_eq!(shape(&editor), before);

    // The view of the structure has its own way to add one.
    show_view(&rig, "outline");
    assert!(!row.is_visible());
    show_view(&rig, "manuscript");
    assert!(row.is_visible());
    drop(editor);
    rig.finish();
}

/// The one sketch on the page: its text, its area in the view and its button.
fn sketch_on_page(rig: &Rig) -> Option<(String, gtk::graphene::Rect, gtk::Button)> {
    let shell = rig.state.shell.borrow();
    let mut shown = shell.as_ref().expect("the shell").sketches().shown();
    assert!(shown.len() <= 1, "one section has a sketch");
    let (text, area, button) = shown.pop()?;
    let view = area.parent()?;
    let bounds = area.compute_bounds(&view)?;
    Some((text, bounds, button))
}

/// The top and the bottom of the line of the caret, in the coordinates of the view.
fn caret_line(editor: &BookEditor) -> (f32, f32) {
    let view = editor.view();
    let caret = view.buffer().iter_at_mark(&view.buffer().get_insert());
    let line = view.iter_location(&caret);
    let (_, top) = view.buffer_to_window_coords(gtk::TextWindowType::Widget, 0, line.y());
    (top as f32, (top + line.height()) as f32)
}

/// The sketch of a section, written before its text, on the page (OUT-08).
fn on_the_page(app: &adw::Application) {
    let rig = Rig::new(app);
    let (editor, _) = rig.open(&["uno due", "tre"]);
    place_caret(&editor, 3);
    new_section_row(&rig).emit_clicked();
    settle();
    let place = editor.view().buffer().cursor_position();
    assert!(sketch_on_page(&rig).is_none(), "nothing is said about it");
    assert!(!action_enabled(&rig.window, "dismiss-sketch"));
    // Long enough for more lines than the one of the empty section.
    let long = "Elio parte senza deciderlo e Marta lo guarda dal molo. ".repeat(6);
    show_view(&rig, "outline");
    fields(&rig, 2).2.buffer().set_text(long.trim_end());
    settle();
    show_view(&rig, "manuscript");
    place_caret(&editor, place);
    let before = buffer_text(&editor);
    wait_until("the sketch in the empty section", || {
        let line = caret_line(&editor);
        sketch_on_page(&rig).is_some_and(|(_, area, button)| {
            !button.is_visible() && area.y() <= line.0 && area.y() + area.height() > line.1 + 30.0
        })
    });
    let bottom = |rig: &Rig| {
        let area = sketch_on_page(rig).expect("the sketch").1;
        area.y() + area.height()
    };
    let sheet_bottom = |editor: &BookEditor| {
        let rect = editor.view().sheet_rect_of(0).expect("a sheet");
        let window = gtk::TextWindowType::Widget;
        let view = editor.view();
        view.buffer_to_window_coords(window, 0, rect.bottom as i32)
            .1 as f32
    };
    assert!(
        bottom(&rig) < sheet_bottom(&editor),
        "it stays on the paper"
    );

    // The first letter sends it under the text, where it follows the last line.
    super::continuous_editor::commit(&editor, "Notte");
    let is_under = |rig: &Rig, editor: &BookEditor| {
        let line = caret_line(editor);
        sketch_on_page(rig)
            .is_some_and(|(_, area, button)| button.is_visible() && area.y() >= line.1)
    };
    wait_until("the sketch under the text", || is_under(&rig, &editor));
    let first = sketch_on_page(&rig).expect("the sketch").1.y();
    enter(&editor);
    super::continuous_editor::commit(&editor, "Mare");
    wait_until("the sketch under the new paragraph", || {
        is_under(&rig, &editor) && sketch_on_page(&rig).is_some_and(|s| s.1.y() > first)
    });
    assert!(bottom(&rig) < sheet_bottom(&editor));
    assert_agree(&editor, "a sketch on the page");
    assert!(!buffer_text(&editor).contains("Elio"), "never in the text");
    assert!(!before.contains("Elio"));

    // Closed: gone from the page, kept in the book, back with Undo.
    act(&rig.window, "dismiss-sketch");
    settle();
    assert!(sketch_on_page(&rig).is_none());
    assert!(!action_enabled(&rig.window, "dismiss-sketch"));
    let kept = |editor: &BookEditor| {
        let session = editor.session().borrow();
        let outline = session.manuscript().outline();
        outline[0].sections[1].sketch.clone()
    };
    assert_eq!(kept(&editor), long.trim_end());
    act(&rig.window, "undo");
    settle();
    assert_eq!(shown_view(&editor), "manuscript");
    let (_, _, button) = sketch_on_page(&rig).expect("Undo shows it again");
    button.emit_clicked();
    settle();
    assert!(sketch_on_page(&rig).is_none());
    let book = editor.id;
    drop(editor);
    reopened(&rig, book, |manuscript| {
        assert_eq!(manuscript.page_sketches(), []);
        assert_eq!(manuscript.outline()[0].sections[1].sketch, long.trim_end());
    });
    rig.finish();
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
