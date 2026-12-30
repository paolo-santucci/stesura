//! Smoke scenarios of the Structure view (OUT-01 to OUT-05), driven through the
//! real window: the fields of the lines, the actions of their menus, Undo.
//!
//! The keys themselves are pressed by `tests/keyboard_smoke.py`.

use std::rc::Rc;
use std::time::Duration;

use adw::prelude::*;
use gtk::glib;
use stesura_core::editing_session::StructuralRequest;
use stesura_core::manuscript::{OutlineChapter, SectionPlace};
use uuid::Uuid;

use super::author_tools::{reopened, show_view, shown_view};
use super::continuous_editor::{
    act, action_enabled, assert_agree, assert_no_toolkit_warnings, buffer_text, descendants, enter,
    place_caret, run_loop_for, settle, wait_until, Rig,
};
use super::launch::find_named;
use crate::ui::book_editor::BookEditor;
use crate::ui::structure_edit::{Edit, Line};
use crate::ui::structure_writes::run_edit;
use crate::ui::undo_toast::UndoToast;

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
        .application_id("io.github.paolo_santucci.Stesura.SmokeStructure")
        .flags(gtk::gio::ApplicationFlags::NON_UNIQUE)
        .build();
    app.register(None::<&gtk::gio::Cancellable>)
        .expect("the smoke application registers");
    outline(&app);
    back_to_the_text(&app);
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

/// The letters of the sections on screen, in reading order (OUT-02).
pub(super) fn letters(rig: &Rig) -> Vec<String> {
    let mut found = Vec::new();
    let mut waiting = vec![rig.window.clone().upcast::<gtk::Widget>()];
    // Depth-first over the window; the children go in backwards, so that the
    // first one comes out first.
    while let Some(widget) = waiting.pop() {
        if let Some(label) = widget.downcast_ref::<gtk::Label>() {
            if label.has_css_class("section-letter") && label.is_mapped() {
                found.push(label.text().to_string());
            }
        }
        let mut child = widget.last_child();
        while let Some(widget) = child {
            child = widget.prev_sibling();
            waiting.push(widget);
        }
    }
    found
}

/// The title each chapter of the list shows, empty for one that shows none.
fn titles(rig: &Rig) -> Vec<String> {
    let widgets = descendants(rig.window.upcast_ref()).into_iter();
    let labels = widgets.filter_map(|widget| widget.downcast::<gtk::Label>().ok());
    let labels = labels.filter(|label| label.has_css_class("outline-title"));
    let shown = |label: gtk::Label| match label.is_mapped() {
        true => label.text().to_string(),
        false => String::new(),
    };
    labels.map(shown).collect()
}

/// Gives a chapter a title, as Rename does.
fn rename(editor: &BookEditor, chapter: Uuid, title: &str) {
    let title = Some(title.to_owned());
    let request = StructuralRequest::Rename { chapter, title };
    let result = editor.session().borrow_mut().execute(request);
    result.expect("the title is written");
    editor.refresh_chrome();
    settle();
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
    assert!(first(&editor).ends_with(":0"), "{}", first(&editor));
    assert!(editor.view().has_focus(), "the caret is in the text");
    super::continuous_editor::commit(&editor, "x");
    settle();
    assert!(first(&editor).ends_with(":1"), "{}", first(&editor));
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
    fields(&rig, 1).2.buffer().set_text(long.trim_end());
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
        outline[0].sections[0].sketch.clone()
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
        assert_eq!(manuscript.outline()[0].sections[0].sketch, long.trim_end());
    });
    rig.finish();
}

/// A chapter that is taller than the window; synthetic.
fn tall_chapter() -> String {
    vec!["Il faro gira piano sul mare fermo."; 40].join("\n\n")
}

/// Asserts that the text shows its caret a moment after it came on screen.
fn assert_caret_on_screen(editor: &BookEditor, step: &str) {
    run_loop_for(Duration::from_millis(400));
    let surface = editor.page().area.surface();
    let caret = editor.view().buffer().cursor_position();
    let area = surface.character_area(caret);
    let area = area.expect("the caret has a place");
    let height = surface.scroll().page_size();
    assert!(
        area.y() >= 0 && f64::from(area.y() + area.height()) <= height,
        "{step}: the caret is at {area:?} in {height} px"
    );
}

/// Moves a chapter from the view of the structure and comes back to the text,
/// after the command, after Undo and after Redo: the author is where the caret
/// is, and no page was written again (OUT-04, FR-07).
pub(super) fn come_back_from_the_structure(rig: &Rig, editor: &Rc<BookEditor>, ids: &[Uuid]) {
    let undo_toast = UndoToast::new(Rc::new(|_: &adw::Toast| {}));
    let run = |edit| {
        run_edit(editor, &undo_toast, edit).expect("the command runs");
        settle();
    };
    let into_the_first = Edit::ChapterToSection {
        chapter: ids[1],
        into: ids[0],
    };
    show_view(rig, "outline");
    run(into_the_first);
    let section = SectionPlace {
        chapter: ids[0],
        index: 1,
    };
    // At the end of the book, with a chapter between the two places.
    run(Edit::SectionToOwnChapter {
        section,
        above: ids[3],
    });
    assert_agree(editor, "a section as the last chapter");
    show_view(rig, "manuscript");
    assert_caret_on_screen(editor, "the command");
    for name in ["undo", "redo", "undo", "redo"] {
        show_view(rig, "outline");
        act(&rig.window, name);
        settle();
        assert_agree(editor, name);
        show_view(rig, "manuscript");
        assert_caret_on_screen(editor, name);
    }
    assert_eq!(shape(editor).len(), 4);
}

fn back_to_the_text(app: &adw::Application) {
    let rig = Rig::new(app);
    let tall = tall_chapter();
    let (editor, ids) = rig.open(&[&tall, &tall, &tall, &tall]);
    place_caret(&editor, i32::try_from(tall.len()).expect("a length") + 40);
    come_back_from_the_structure(&rig, &editor, &ids);

    // Nothing changed behind the view: the author's place in the text is kept.
    let scroll = editor.surface().scroll();
    scroll.set_value(0.0);
    run_loop_for(Duration::from_millis(200));
    show_view(&rig, "outline");
    run_loop_for(Duration::from_millis(200));
    show_view(&rig, "manuscript");
    run_loop_for(Duration::from_millis(400));
    assert_eq!(scroll.value(), 0.0, "a look at the outline scrolls nothing");
    drop(editor);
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
    wait_until("the caret's line", || fields(&rig, 1).2.has_focus());
    assert_eq!(fields(&rig, 1).0, Line::Chapter(ids[1]));

    // The list asks what happens and nothing else: a title is shown, not asked for.
    let (_, title, sketch) = fields(&rig, 1);
    assert!(title.is_none(), "no field for the title of a chapter");
    assert_eq!(
        titles(&rig),
        [""; 2],
        "no words for a title that is not there"
    );
    rename(&editor, ids[1], TITLE);
    assert_eq!(titles(&rig), ["", TITLE]);
    assert!(sketch.has_focus(), "the caret stays in the sketch");
    sketch.buffer().set_text(SKETCH);
    settle();
    assert_eq!(shape(&editor), [before[0].as_str(), "La lampada(1):"]);
    let session = editor.session().borrow();
    assert_eq!(session.manuscript().outline()[1].sketch, SKETCH);
    drop(session);

    // The chapter goes under the one above: its title and sketch are kept.
    on_line(&rig, "to-section");
    assert_eq!(shape(&editor).len(), 1);
    let (line, title, sketch) = fields(&rig, 1);
    assert!(title.is_none() && matches!(line, Line::Section(place) if place.index == 1));
    assert!(sketch.has_focus(), "the caret follows the line");
    let kept = sketch.buffer();
    let kept = kept.text(&kept.start_iter(), &kept.end_iter(), false);
    assert_eq!(kept, "La lampada\nElio parte");
    assert_agree(&editor, "a tucked chapter");
    assert_eq!(letters(&rig), ["A"], "one chapter makes one section");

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
    assert!(fields(&rig, 2).2.has_focus());
    on_line(&rig, "move-up");
    // The text of the chapter stays before its sections.
    on_line(&rig, "move-up");
    assert!(
        fields(&rig, 1).2.has_focus(),
        "the moved line has the caret"
    );
    let session = editor.session().borrow();
    let words = |outline: Vec<OutlineChapter>| -> Vec<usize> {
        outline[0].sections.iter().map(|s| s.words).collect()
    };
    assert_eq!(words(session.manuscript().outline()), [0, 1]);
    drop(session);
    assert_eq!(letters(&rig), ["A", "B"], "by place, not by section");
    on_line(&rig, "move-down");
    on_line(&rig, "move-up");
    // The section after it goes along.
    on_line(&rig, "to-chapter");
    assert_eq!(shape(&editor).len(), 2);
    assert_agree(&editor, "a promoted section");

    // Enter makes one chapter, and only one while it is untouched.
    on_line(&rig, "new-chapter");
    on_line(&rig, "new-chapter");
    assert_eq!(shape(&editor).len(), 3);

    fields(&rig, 0).2.grab_focus();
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
