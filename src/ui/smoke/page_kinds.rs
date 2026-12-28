//! Smoke scenarios of the kinds of page and the Parts (DOC-04, DOC-05, mockups 06
//! to 08), in the real window.
//!
//! A kind is another name, look and number for a page, never another text: each
//! scenario ends with the buffer and the book in agreement. Nothing is printed; a
//! failed check panics.

use std::rc::Rc;

use adw::prelude::*;
use gettextrs::{gettext, pgettext};
use gtk::gio;
use stesura_core::page_kind::ChapterKind;

use super::author_tools::reopened;
use super::continuous_editor::{
    act, action_enabled, assert_agree, assert_no_toolkit_warnings, buffer_text, commit,
    descendants, end_group, place_caret, settle, wait_until, Rig,
};
use crate::ui::book_editor::BookEditor;
use crate::ui::format_tags::CENTRED;

/// Runs the scenarios.
///
/// # Panics
/// On the first failed check, and when GTK logged a warning.
pub(super) fn run_all() {
    let app = adw::Application::builder()
        .application_id("io.github.paolo_santucci.Stesura.SmokePageKinds")
        .flags(gio::ApplicationFlags::NON_UNIQUE)
        .build();
    app.register(None::<&gio::Cancellable>)
        .expect("the smoke application registers");
    a_dedication_starts_with_its_prompt(&app);
    empty_pages_have_their_sheets(&app);
    the_contents_follow_the_titles(&app);
    a_page_of_another_kind_keeps_its_text(&app);
    the_list_of_kinds_opens_whole_each_time(&app);
    parts_number_the_chapters(&app);
    the_pane_shows_the_row_of_a_new_page(&app);
    assert_no_toolkit_warnings();
}

/// Activates the window action `name` with the key of `kind`.
fn with_kind(rig: &Rig, name: &str, kind: ChapterKind) {
    let action = rig.window.lookup_action(name).expect("the action");
    action.activate(Some(&kind.key().to_variant()));
    settle();
}

pub(super) fn add(rig: &Rig, kind: ChapterKind) {
    with_kind(rig, "add-page", kind);
}

/// The start of a dedication, in the language of the run.
pub(super) fn prompt() -> String {
    pgettext("the start of a dedication", "For…")
}

/// The Contents of a book of two chapters without a title.
pub(super) fn titles() -> String {
    let title = |number: &str| gettext("Chapter {number}").replace("{number}", number);
    format!("{}\n{}", title("1"), title("2"))
}

fn kinds(editor: &BookEditor) -> Vec<ChapterKind> {
    let session = editor.session().borrow();
    let pages = session.manuscript().chapters().iter();
    pages.map(|page| page.kind()).collect()
}

/// The words in the place of the text of a page.
fn words_in_place(rig: &Rig) -> Vec<String> {
    let shell = rig.state.shell.borrow();
    let shown = shell.as_ref().expect("the shell").sketches().shown();
    shown.into_iter().map(|(text, _, _)| text).collect()
}

/// Whether the paragraph at `offset` is set in the middle.
fn is_centred(editor: &BookEditor, offset: i32) -> bool {
    let buffer = editor.view().buffer();
    let tag = buffer.tag_table().lookup(CENTRED).expect("the tag");
    buffer.iter_at_offset(offset).has_tag(&tag)
}

fn a_dedication_starts_with_its_prompt(app: &adw::Application) {
    let rig = Rig::new(app);
    let (editor, _) = rig.open(&["uno", "due"]);
    place_caret(&editor, 5);
    add(&rig, ChapterKind::Dedication);
    let chapter = ChapterKind::Chapter;
    assert_eq!(kinds(&editor), [ChapterKind::Dedication, chapter, chapter]);
    assert_eq!(buffer_text(&editor), "\nuno\ndue");
    assert_eq!(editor.view().buffer().cursor_position(), 0);
    wait_until("the prompt", || words_in_place(&rig) == [prompt()]);
    commit(&editor, "Per Elio");
    end_group(&editor);
    wait_until("no prompt", || words_in_place(&rig).is_empty());
    assert!(is_centred(&editor, 2) && !is_centred(&editor, 10));
    act(&rig.window, "undo");
    wait_until("the prompt again", || words_in_place(&rig) == [prompt()]);
    act(&rig.window, "undo");
    assert_eq!(buffer_text(&editor), "uno\ndue");
    assert_agree(&editor, "a dedication");
    drop(editor);
    rig.finish();
}

/// Two pages without text, one after the other: each has its whole sheet, and the
/// desk is between them.
fn empty_pages_have_their_sheets(app: &adw::Application) {
    let rig = Rig::new(app);
    let long = vec!["Elisa attraversò il ponte prima dell'alba."; 40].join("\n\n");
    let (editor, _) = rig.open(&[&long, &long]);
    add(&rig, ChapterKind::Part);
    place_caret(&editor, editor.view().buffer().char_count());
    settle();
    add(&rig, ChapterKind::Dedication);
    let view = editor.view();
    let desk = f64::from(view.theme().page_gap);
    let window = f64::from(view.visible_rect().height());
    wait_until("two whole sheets with the desk between them", || {
        let sheets = view.sheet_rect_of(0).zip(view.sheet_rect_of(1));
        sheets.is_some_and(|(first, second)| {
            first.bottom - first.top > window * 0.8 && second.top - first.bottom >= desk - 2.0
        })
    });
    drop(editor);
    rig.finish();
}

fn the_contents_follow_the_titles(app: &adw::Application) {
    let rig = Rig::new(app);
    let (editor, _) = rig.open(&["uno", "due"]);
    let book = editor.session().borrow().manifest().book.id;
    add(&rig, ChapterKind::Contents);
    wait_until("the list", || words_in_place(&rig) == [titles()]);
    commit(&editor, "x");
    assert_eq!(buffer_text(&editor), "\nuno\ndue", "never typed");
    assert_agree(&editor, "the contents");
    add(&rig, ChapterKind::Epilogue);
    let list = format!("{}\n{}", titles(), pgettext("kind of page", "Epilogue"));
    wait_until("the new title", || words_in_place(&rig) == [list.clone()]);
    // A book has one: the second is refused.
    add(&rig, ChapterKind::Contents);
    let expected = [
        ChapterKind::Contents,
        ChapterKind::Chapter,
        ChapterKind::Chapter,
        ChapterKind::Epilogue,
    ];
    assert_eq!(kinds(&editor), expected);
    drop(editor);
    reopened(&rig, book, |book| {
        let found: Vec<_> = book.chapters().iter().map(|page| page.kind()).collect();
        assert_eq!(found, expected, "saved with the book");
    });
    rig.finish();
}

fn a_page_of_another_kind_keeps_its_text(app: &adw::Application) {
    let rig = Rig::new(app);
    let (editor, _) = rig.open(&["uno", "due"]);
    place_caret(&editor, 1);
    with_kind(&rig, "set-page-kind", ChapterKind::Epigraph);
    assert_eq!(kinds(&editor)[0], ChapterKind::Epigraph);
    assert!(is_centred(&editor, 0), "set as the new kind at once");
    with_kind(&rig, "set-page-kind", ChapterKind::Contents);
    assert_eq!(kinds(&editor)[0], ChapterKind::Epigraph, "it has text");
    act(&rig.window, "undo");
    assert_eq!(kinds(&editor)[0], ChapterKind::Chapter);
    assert!(!is_centred(&editor, 0), "Undo gives the look back");
    assert_eq!(buffer_text(&editor), "uno\ndue");
    assert_agree(&editor, "another kind");
    drop(editor);
    rig.finish();
}

/// The list shows its last kinds the second time too, without a scroll.
fn the_list_of_kinds_opens_whole_each_time(app: &adw::Application) {
    let rig = Rig::new(app);
    let (editor, _) = rig.open(&["uno", "due"]);
    let area = &editor.page().area;
    for time in 1..=3 {
        act(&rig.window, "page-kind");
        let open = || {
            let mut found = descendants(area.upcast_ref()).into_iter();
            found.find(|child| child.widget_name() == "page-kinds" && child.is_mapped())
        };
        wait_until("the list of kinds", || open().is_some());
        settle();
        let list = open().and_downcast::<gtk::Popover>().expect("a popover");
        let mut inside = descendants(list.upcast_ref()).into_iter();
        let scrolled = inside.find_map(|child| child.downcast::<gtk::ScrolledWindow>().ok());
        let scroll = scrolled.expect("the items").vadjustment();
        assert!(
            scroll.upper() <= scroll.page_size(),
            "time {time}: {} of {} shown",
            scroll.page_size(),
            scroll.upper()
        );
        list.popdown();
        wait_until("the list is closed", || open().is_none());
    }
    drop(editor);
    rig.finish();
}

fn parts_number_the_chapters(app: &adw::Application) {
    let rig = Rig::new(app);
    let (editor, _) = rig.open(&["uno", "due"]);
    place_caret(&editor, 5);
    add(&rig, ChapterKind::Part);
    let numbers = || -> Vec<Option<usize>> {
        let session = editor.session().borrow();
        let roles = session.manuscript().page_roles();
        roles.into_iter().map(|role| role.number).collect()
    };
    assert_eq!(numbers(), [Some(1), Some(1), Some(2)]);
    assert!(action_enabled(&rig.window, "number-by-part"), "on a Part");
    act(&rig.window, "number-by-part");
    assert_eq!(numbers(), [Some(1), Some(1), Some(1)]);
    act(&rig.window, "undo");
    assert_eq!(numbers(), [Some(1), Some(1), Some(2)]);
    place_caret(&editor, 0);
    settle();
    assert!(!action_enabled(&rig.window, "number-by-part"));
    assert_agree(&editor, "a Part");
    drop(editor);
    rig.finish();
}

fn the_pane_shows_the_row_of_a_new_page(app: &adw::Application) {
    let rig = Rig::new(app);
    let (editor, _) = rig.open(&["uno"; 60]);
    let is_selected_in_view = |editor: &Rc<BookEditor>| {
        let pane = editor.page().book_pane.widget().clone();
        let mut lists = descendants(&pane).into_iter();
        let list = lists.find_map(|child| child.downcast::<gtk::ListBox>().ok());
        let row = list.and_then(|list| list.selected_row())?;
        let window = row.ancestor(gtk::ScrolledWindow::static_type())?;
        let bounds = row.compute_bounds(&window)?;
        Some(bounds.y() >= 0.0 && bounds.y() + bounds.height() <= window.height() as f32)
    };
    for kind in [ChapterKind::Epilogue, ChapterKind::Dedication] {
        add(&rig, kind);
        wait_until("the new row in the pane", || {
            is_selected_in_view(&editor) == Some(true)
        });
    }
    drop(editor);
    rig.finish();
}
