//! Smoke scenarios of the screenplay (SCR-01 to SCR-07, IMP-03), in builds that have the
//! module, with the cards and the page views where those are built too.
//!
//! The keys go through the page as the keyboard sends them, so the order of MOD-07 is
//! part of what is checked. Nothing is printed; a failed check panics.

use std::fs;
use std::rc::Rc;
use std::time::Duration;

use adw::prelude::*;
use gtk::gdk::{Key, ModifierType};
use gtk::gio;
use stesura_core::manuscript::ScriptElement;
use stesura_core::storage::BookFormat;

use super::author_tools::show_view;
use super::continuous_editor::{
    act, action_enabled, assert_agree, assert_no_toolkit_warnings, buffer_text, commit, end_group,
    paste, run_loop_for, settle, switch_feature, wait_until, Rig,
};
use super::launch::find_named;
use super::output::output;
use crate::ui::book_editor::BookEditor;
use crate::ui::output_tools::Scope;
use crate::ui::page_keys::KeyPress;
use crate::ui::page_place;
use crate::ui::script_export;
use crate::ui::structure_view::STRUCTURE;

const FEATURE: &str = "screenplay";
const SOURCE: &str = "Title: Low Tide\nCredit: Written by\nAuthor: E. Marini\n\n\
    INT. OFFICE - DAY\n\nElio waits.\n\nELIO\nNot tonight.\n\nEXT. QUAY - NIGHT\n\nRain.\n";

/// Runs the scenarios.
///
/// # Panics
/// On the first failed check, and when GTK logged a warning.
pub(super) fn run_all() {
    let app = adw::Application::builder()
        .application_id("io.github.paolo_santucci.Stesura.SmokeScreenplay")
        .flags(gio::ApplicationFlags::NON_UNIQUE)
        .build();
    app.register(None::<&gio::Cancellable>)
        .expect("the smoke application registers");
    written_from_the_shelf(&app);
    imported_pasted_and_exported(&app);
    kept_without_the_module(&app);
    #[cfg(feature = "cards")]
    a_card_for_each_scene_whatever_the_switch(&app);
    assert_no_toolkit_warnings();
}

fn opened(rig: &Rig) -> Rc<BookEditor> {
    let editor = rig.state.current.borrow().clone();
    let editor = editor.expect("a book is open");
    run_loop_for(Duration::from_millis(150));
    editor
}

/// Offers a key to the page; `false` leaves it to the text.
fn key(editor: &BookEditor, key: Key) -> bool {
    let press = KeyPress {
        key,
        held: ModifierType::empty(),
    };
    let taken = editor.page().area.keys().offer(&press, false);
    settle();
    taken
}

fn type_out(editor: &BookEditor, text: &str) {
    for character in text.chars() {
        commit(editor, character.encode_utf8(&mut [0; 4]));
    }
}

/// The element of the caret.
fn element(editor: &BookEditor) -> Option<ScriptElement> {
    let caret = page_place::caret(editor)?;
    let session = editor.session().borrow();
    session.script_element(caret).map(ScriptElement::bare)
}

/// The line of the caret.
fn line(editor: &BookEditor) -> usize {
    let caret = editor.view().buffer().cursor_position();
    let before = usize::try_from(caret).unwrap_or(0);
    let text = buffer_text(editor);
    text.chars().take(before).filter(|c| *c == '\n').count()
}

/// New Screenplay is on the shelf only with its module, and a scene and a speech are
/// written with Enter alone.
fn written_from_the_shelf(app: &adw::Application) {
    let rig = Rig::new(app);
    let tile = find_named(rig.window.upcast_ref(), "new-screenplay");
    let tile = tile.and_downcast::<gtk::Button>().expect("the empty cover");
    assert!(!tile.is_visible(), "the module is off");
    switch_feature(&rig, None, FEATURE, true);
    rig.state.refresh_library();
    assert!(tile.is_visible());
    tile.emit_clicked();
    let editor = opened(&rig);
    assert!(editor.session().borrow().manuscript().is_screenplay());
    assert_eq!(
        element(&editor),
        Some(ScriptElement::Action),
        "past the title page"
    );

    type_out(&editor, "int. office - day");
    assert!(matches!(
        element(&editor),
        Some(ScriptElement::SceneHeading(_))
    ));
    assert!(key(&editor, Key::Return));
    type_out(&editor, "Elio waits.");
    assert!(key(&editor, Key::Return));
    type_out(&editor, "ELIO");
    assert!(key(&editor, Key::Return));
    assert_eq!(element(&editor), Some(ScriptElement::Dialogue));
    type_out(&editor, "Not tonight.");
    end_group(&editor);
    assert!(buffer_text(&editor).ends_with("INT. OFFICE - DAY\nElio waits.\nELIO\nNot tonight."));
    assert_agree(&editor, "a scene");
    // Ctrl+4 is the fourth element, not the fourth view.
    let action = rig.window.lookup_action("script-element");
    let action = action.expect("the elements have an action");
    action.activate(Some(&"parenthetical".to_variant()));
    settle();
    assert_eq!(element(&editor), Some(ScriptElement::Parenthetical));
    act(&rig.window, "undo");
    assert_eq!(element(&editor), Some(ScriptElement::Dialogue));

    show_view(&rig, STRUCTURE);
    run_loop_for(Duration::from_millis(150));
    drop(editor);
    super::return_to_library(&rig.state);
    let books = rig.state.library.list().expect("the library").books;
    assert_eq!(books[0].manifest.book.format, BookFormat::Screenplay);
    let id = books[0].manifest.book.id;
    let pages = rig.state.library.script_pages(id).expect("a screenplay");
    assert_eq!(pages, Some(1));
    rig.finish();
}

/// A Fountain file shows its scenes before anything is written, its lines are pasted as
/// elements, and it leaves as Fountain and as Final Draft.
fn imported_pasted_and_exported(app: &adw::Application) {
    let rig = Rig::new(app);
    let folder = tempfile::tempdir().expect("a folder");
    let path = folder.path().join("low-tide.fountain");
    fs::write(&path, SOURCE).expect("the file");
    let dialog = || rig.window.visible_dialog();

    rig.state.look_at_manuscript(path.clone(), None);
    let refusal = dialog().and_downcast::<adw::AlertDialog>();
    let refusal = refusal.expect("the module is off");
    refusal.close();
    wait_until("the end of the refusal", || dialog().is_none());

    switch_feature(&rig, None, FEATURE, true);
    rig.state.look_at_manuscript(path, None);
    wait_until("the preview", || dialog().is_some());
    let preview = dialog().expect("the preview");
    assert_eq!(preview.widget_name(), "import-preview");
    let books = || rig.state.library.list().expect("the library").books;
    assert!(books().is_empty(), "nothing before Import");
    let import = preview.default_widget().and_downcast::<gtk::Button>();
    import.expect("Import").emit_clicked();
    wait_until("the book", || rig.state.current.borrow().is_some());
    let editor = opened(&rig);
    assert_eq!(books()[0].manifest.book.title, "Low Tide");

    // From scene to scene, and no further than the last.
    assert!(action_enabled(&rig.window, "next-chapter"));
    for expected in [3, 7, 7] {
        act(&rig.window, "next-chapter");
        assert_eq!(line(&editor), expected);
    }
    act(&rig.window, "previous-chapter");
    assert_eq!(line(&editor), 3);

    let buffer = editor.view().buffer();
    buffer.place_cursor(&buffer.end_iter());
    settle();
    let before = buffer_text(&editor);
    paste(&editor, "\n\nINT. BOAT - DAY\n\nMARTA\nCome.\n");
    settle();
    assert_eq!(element(&editor), Some(ScriptElement::Dialogue));
    assert!(buffer_text(&editor).ends_with("INT. BOAT - DAY\nMARTA\nCome."));
    assert_agree(&editor, "a pasted scene");
    act(&rig.window, "undo");
    assert_eq!(buffer_text(&editor), before, "one step of Undo");

    let export = output(&rig).export().clone();
    for (id, start) in [("fountain", "Title:"), ("fdx", "<?xml")] {
        let format = script_export::formats(true);
        let format = format.into_iter().find(|format| format.id == id);
        let path = folder.path().join(format!("out.{id}"));
        export.write_to(Scope::Book, format.expect("the format"), path.clone());
        wait_until(id, || !export.is_running());
        let file = fs::read_to_string(path).expect("the file");
        assert!(file.starts_with(start), "{id}: {file}");
        assert!(file.contains("EXT. QUAY - NIGHT"), "{id}: {file}");
    }
    drop(editor);
    rig.finish();
}

/// A screenplay opens and is written with the module off: only its help is gone (MOD-02).
fn kept_without_the_module(app: &adw::Application) {
    let rig = Rig::new(app);
    let body = stesura_core::fountain::parse(SOURCE);
    let library = &rig.state.library;
    let id = library.create_screenplay(&body, "Low Tide", None, "en");
    let id = id.expect("a screenplay");
    rig.state.refresh_library();
    rig.state.open_book(id);
    let editor = opened(&rig);
    let text = buffer_text(&editor);
    assert!(rig.window.lookup_action("script-page-break").is_none());
    switch_feature(&rig, Some(&editor), FEATURE, true);
    assert!(rig.window.lookup_action("script-page-break").is_some());
    assert_eq!(buffer_text(&editor), text);
    switch_feature(&rig, Some(&editor), FEATURE, false);
    assert!(rig.window.lookup_action("script-page-break").is_none());
    let buffer = editor.view().buffer();
    buffer.place_cursor(&buffer.end_iter());
    settle();
    type_out(&editor, " Still.");
    assert_eq!(buffer_text(&editor), format!("{text} Still."));
    assert_agree(&editor, "without the module");
    drop(editor);
    super::return_to_library(&rig.state);
    let kept = rig.state.library.load(id).expect("the screenplay");
    let kept = kept.document();
    let page = kept.chapters().next().expect("its page");
    assert!(page.body().visible_text().ends_with("Rain. Still."));
    rig.finish();
}

/// Structure has a card for each scene, whether the module of the cards is on or off:
/// its switch is for the books of prose (MOD-08, ROW-06).
#[cfg(feature = "cards")]
fn a_card_for_each_scene_whatever_the_switch(app: &adw::Application) {
    let rig = Rig::new(app);
    switch_feature(&rig, None, FEATURE, true);
    let body = stesura_core::fountain::parse(SOURCE);
    let id = rig
        .state
        .library
        .create_screenplay(&body, "Low Tide", None, "en");
    rig.state.refresh_library();
    rig.state.open_book(id.expect("a screenplay"));
    let editor = opened(&rig);
    show_view(&rig, STRUCTURE);
    let scenes = || cards_of_scenes(rig.window.upcast_ref());
    wait_until("the cards with their module off", || scenes() == 2);
    for is_on in [true, false] {
        switch_feature(&rig, Some(&editor), "cards", is_on);
        run_loop_for(Duration::from_millis(150));
        assert_eq!(scenes(), 2, "the switch says {is_on}");
    }
    assert_agree(&editor, "the scenes on cards");
    drop(editor);
    rig.finish();
}

/// How many cards of a scene are on screen under `root`.
#[cfg(feature = "cards")]
fn cards_of_scenes(root: &gtk::Widget) -> usize {
    let mut found = usize::from(root.has_css_class("scene") && root.is_mapped());
    // Depth-first over the children.
    let mut child = root.first_child();
    while let Some(widget) = child {
        found += cards_of_scenes(&widget);
        child = widget.next_sibling();
    }
    found
}
