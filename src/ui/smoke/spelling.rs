//! Smoke scenario of the spell check in the real window (LNG-03 to LNG-06,
//! FR-26). It also runs inside the Flatpak, without a network, which is where it
//! proves that the dictionaries need nothing of the host.

use adw::prelude::*;
use gettextrs::gettext;
use gtk::gio;

use super::continuous_editor::{
    act, action_enabled, assert_agree, assert_no_toolkit_warnings, buffer_text, commit,
    descendants, place_caret, select, settle, wait_until, Rig,
};
use crate::ui::book_editor::BookEditor;
use crate::ui::format_tags::{BOLD, SPELLING};
use crate::ui::spelling_tools::SpellingTools;

const LINE: &str =
    "Spelling: off at first, underline, suggest, replace with Undo, personal words, another language";

/// Runs the scenario.
///
/// # Panics
/// On the first failed assertion or toolkit warning.
pub(super) fn run_all() {
    let app = adw::Application::builder()
        .application_id("io.github.paolo_santucci.Stesura.SmokeSpelling")
        .flags(gio::ApplicationFlags::NON_UNIQUE)
        .build();
    app.register(None::<&gio::Cancellable>)
        .expect("the smoke application registers");
    underlines(&app);
    menu(&app);
    language(&app);
    println!("{LINE}");
    assert_no_toolkit_warnings();
}

/// The parts of the page that carry the tag `name`, in order.
pub(super) fn tagged(editor: &BookEditor, name: &str) -> Vec<String> {
    let buffer = editor.view().buffer();
    let tag = buffer.tag_table().lookup(name).expect("the tag");
    let mut found = Vec::new();
    let mut at = buffer.start_iter();
    // From one end of a tagged part to the next, until the end of the text.
    while at.has_tag(&tag) || at.forward_to_tag_toggle(Some(&tag)) {
        let from = at;
        if from.is_end() || !at.forward_to_tag_toggle(Some(&tag)) {
            break;
        }
        found.push(buffer.slice(&from, &at, true).into());
    }
    found
}

fn tools(rig: &Rig) -> std::rc::Rc<SpellingTools> {
    let shell = rig.state.shell.borrow();
    shell.as_ref().expect("the shell").spelling().clone()
}

/// The words with an underline once every line has been checked.
fn misspelled(rig: &Rig, editor: &BookEditor) -> Vec<String> {
    let tools = tools(rig);
    settle();
    wait_until("the check", || !tools.page().is_checking());
    tagged(editor, SPELLING)
}

/// Whether the menu entry shows the check as on.
fn is_checked(rig: &Rig) -> bool {
    let action = rig.window.lookup_action("check-spelling");
    let state = action.and_then(|action| action.state());
    state.and_then(|state| state.get()).expect("a state")
}

/// The entries of the context menu for the word at `offset`: label, action and
/// target.
fn entries(rig: &Rig, editor: &BookEditor, offset: i32) -> Vec<(String, String, String)> {
    tools(rig).fill_menu(Some(offset));
    let menu = editor.view().extra_menu().expect("the context menu");
    let mut found = Vec::new();
    for section in 0..2 {
        let section = menu.item_link(section, "section").expect("a section");
        for item in 0..section.n_items() {
            let text = |name| {
                let value = section.item_attribute_value(item, name, None);
                value.and_then(|value| value.get::<String>()).expect(name)
            };
            found.push((text("label"), text("action"), text("target")));
        }
    }
    found
}

/// Activates the entry `label` of the word at `offset`.
fn choose(rig: &Rig, editor: &BookEditor, offset: i32, label: &str) {
    let entries = entries(rig, editor, offset);
    let entry = entries.iter().find(|(found, _, _)| found == label);
    let (_, action, target) = entry.unwrap_or_else(|| panic!("no {label} in {entries:?}"));
    let name = action.strip_prefix("win.").expect("a window action");
    let action = rig.window.lookup_action(name).expect("the action");
    action.activate(Some(&target.to_variant()));
    settle();
}

/// Off when a book opens; then only the wrong words, nothing in the text, and
/// not the word being typed.
fn underlines(app: &adw::Application) {
    let rig = Rig::new(app);
    let first = "L’elisione è giusta, perché no. Una parola sbagliatta qui.";
    let (editor, _) = rig.open(&[first, "Un’altra perchè, e basta."]);
    let text = buffer_text(&editor);
    assert!(!is_checked(&rig), "off when a book opens");
    assert_eq!(misspelled(&rig, &editor), [""; 0], "no underline unasked");

    act(&rig.window, "check-spelling");
    assert!(is_checked(&rig));
    assert_eq!(misspelled(&rig, &editor), ["sbagliatta", "perchè"]);
    assert_eq!(buffer_text(&editor), text, "a check changes no text");
    assert!(!action_enabled(&rig.window, "undo"), "and records nothing");

    // The word at the caret waits until the caret leaves it.
    let end = editor.view().buffer().char_count();
    place_caret(&editor, end);
    commit(&editor, " Un erore");
    assert_eq!(misspelled(&rig, &editor), ["sbagliatta", "perchè"]);
    commit(&editor, " ");
    assert_eq!(misspelled(&rig, &editor), ["sbagliatta", "perchè", "erore"]);
    commit(&editor, "qwx");
    assert_eq!(misspelled(&rig, &editor).len(), 3);
    place_caret(&editor, 0);
    assert_eq!(
        misspelled(&rig, &editor),
        ["sbagliatta", "perchè", "erore", "qwx"]
    );

    // Undo writes the page again, and a placeholder takes a place in the line.
    act(&rig.window, "undo");
    assert!(!buffer_text(&editor).contains("qwx"));
    let placeholders = {
        let shell = rig.state.shell.borrow();
        shell.as_ref().expect("the shell").placeholders().clone()
    };
    place_caret(&editor, 2);
    act(&rig.window, "placeholder");
    let (surface, _, _) = placeholders.popover().parts();
    wait_until("the popover", || surface.is_visible());
    surface.popdown();
    wait_until("the popover to close", || !surface.is_visible());
    assert!(misspelled(&rig, &editor).starts_with(&["sbagliatta".into(), "perchè".into()]));
    assert_agree(&editor, "a checked page");

    act(&rig.window, "check-spelling");
    assert!(!is_checked(&rig));
    assert_eq!(misspelled(&rig, &editor), [""; 0]);

    // On again, then another opening of the book: off.
    act(&rig.window, "check-spelling");
    let book = editor.id;
    drop(editor);
    super::return_to_library(&rig.state);
    rig.state.open_book(book);
    settle();
    let editor = rig.state.current.borrow().clone().expect("the book");
    assert!(!is_checked(&rig));
    assert_eq!(misspelled(&rig, &editor), [""; 0]);
    drop(editor);
    rig.finish();
}

/// A suggestion takes the place of the word in one step and keeps its look; a
/// personal word is right from then on, in every book, until it is taken away.
fn menu(app: &adw::Application) {
    let rig = Rig::new(app);
    let text = "Una parola sbagliatta. Ecco l’Zefirolda.";
    let (editor, _) = rig.open(&[text]);
    let at = 14;
    select(&editor, 11, 21);
    act(&rig.window, "bold");
    assert!(
        entries(&rig, &editor, at).is_empty(),
        "no entry while the check is off"
    );
    act(&rig.window, "check-spelling");
    assert_eq!(misspelled(&rig, &editor), ["sbagliatta", "Zefirolda"]);

    assert!(
        entries(&rig, &editor, 5).is_empty(),
        "nothing at a right word"
    );
    choose(&rig, &editor, at, "sbagliata");
    assert_eq!(
        buffer_text(&editor),
        "Una parola sbagliata. Ecco l’Zefirolda."
    );
    assert_eq!(misspelled(&rig, &editor), ["Zefirolda"]);
    assert_eq!(tagged(&editor, BOLD), ["sbagliata"], "the look stays");
    assert_agree(&editor, "a replaced word");
    act(&rig.window, "undo");
    assert_eq!(buffer_text(&editor), text, "one step");
    assert_eq!(tagged(&editor, BOLD), ["sbagliatta"]);
    assert_eq!(misspelled(&rig, &editor), ["sbagliatta", "Zefirolda"]);

    // An entry of a word that has changed since does nothing.
    let old = entries(&rig, &editor, at)[0].clone();
    place_caret(&editor, 21);
    commit(&editor, "x");
    let action = rig.window.lookup_action("replace-misspelling");
    action
        .expect("the action")
        .activate(Some(&old.2.to_variant()));
    settle();
    assert!(buffer_text(&editor).contains("sbagliattax"));
    act(&rig.window, "undo");

    let name = 32;
    choose(&rig, &editor, name, &gettext("Add to Personal Words"));
    assert_eq!(misspelled(&rig, &editor), ["sbagliatta"]);
    let settings = || rig.state.library.spelling_settings().expect("the words");
    assert!(settings().personal_words().contains("Zefirolda"));
    choose(&rig, &editor, name, &gettext("Remove From Personal Words"));
    assert_eq!(misspelled(&rig, &editor), ["sbagliatta", "Zefirolda"]);
    assert!(settings().personal_words().is_empty());
    drop(editor);
    rig.finish();
}

/// The language chosen in Preferences replaces that of the book at once, and a
/// book in a language without a dictionary asks for one.
fn language(app: &adw::Application) {
    let rig = Rig::new(app);
    let (editor, _) = rig.open(&["Una parola qui. The colour of a word."]);
    act(&rig.window, "check-spelling");
    let italian = misspelled(&rig, &editor);
    assert!(italian.contains(&"The".into()) && !italian.contains(&"parola".into()));

    act(&rig.window, "preferences");
    let row = || {
        let dialog = rig.window.visible_dialog().expect("Preferences");
        descendants(dialog.upcast_ref())
            .into_iter()
            .find_map(|widget| widget.downcast::<adw::ComboRow>().ok())
            .expect("the language row")
    };
    wait_until("Preferences", || rig.window.visible_dialog().is_some());
    assert_eq!(row().selected(), 0, "the language of the book at first");
    // English of the United States is the second dictionary, after Italian.
    row().set_selected(2);
    let english = misspelled(&rig, &editor);
    assert!(english.contains(&"parola".into()) && english.contains(&"colour".into()));
    assert!(!english.contains(&"The".into()));
    row().set_selected(0);
    assert_eq!(misspelled(&rig, &editor), italian);
    let dialog = rig.window.visible_dialog().expect("Preferences");
    dialog.force_close();
    settle();
    drop(editor);
    super::return_to_library(&rig.state);

    let german = rig.state.library.create("Die Brücke", "de-DE");
    let german = german.expect("a book").manifest.book.id;
    rig.state.refresh_library();
    rig.state.open_book(german);
    settle();
    act(&rig.window, "check-spelling");
    assert!(!is_checked(&rig), "no dictionary, no check");
    rig.finish();
}
