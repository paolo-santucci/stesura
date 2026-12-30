//! Smoke scenarios of the look of the page, the help with typing and About in the
//! real window (EDT-01, EDT-02, UX-05, UX-10).

use adw::prelude::*;
use gettextrs::gettext;
use gtk::gio;
use stesura_core::page_look::PageProfile;

use super::continuous_editor::{
    act, assert_agree, assert_no_toolkit_warnings, buffer_text, commit, descendants, paste,
    place_caret, settle, wait_until, Rig,
};
use super::spelling::tagged;
use crate::ui::book_editor::BookEditor;
use crate::ui::format_tags::{BOLD, ITALIC};
use crate::ui::look;
use crate::ui::page_theme::PageTheme;

const LINE: &str =
    "Page look: profile kept and shown, a refused save goes back, panes and zoom of the last book, typing help with Undo, About";

/// Runs the scenarios.
///
/// # Panics
/// On the first failed assertion or toolkit warning.
pub(super) fn run_all() {
    let app = adw::Application::builder()
        .application_id("io.github.paolo_santucci.Stesura.SmokePageLook")
        .flags(gio::ApplicationFlags::NON_UNIQUE)
        .build();
    app.register(None::<&gio::Cancellable>)
        .expect("the smoke application registers");
    profiles(&app);
    layout_kept(&app);
    zoom_of_each_view(&app);
    interface_size(&app);
    interface_language(&app);
    typing(&app);
    about(&app);
    println!("{LINE}");
    assert_no_toolkit_warnings();
}

/// Types `keys` one by one, as a keyboard does.
pub(super) fn type_keys(keys: &str, mut key: impl FnMut(&str)) {
    let mut utf8 = [0; 4];
    for character in keys.chars() {
        key(character.encode_utf8(&mut utf8));
    }
}

fn choose_profile(rig: &Rig, id: &str) {
    let action = rig.window.lookup_action("page-profile");
    let action = action.expect("the window has the profiles");
    action.activate(Some(&id.to_variant()));
    settle();
}

fn chosen_profile(rig: &Rig) -> String {
    let action = rig.window.lookup_action("page-profile");
    let state = action.and_then(|action| action.state());
    state.and_then(|state| state.get()).expect("a profile")
}

/// A profile chosen in the menu is on the page at once and in the file of this
/// computer. One that cannot be stored is not taken.
fn profiles(app: &adw::Application) {
    let rig = Rig::with_defaults(app);
    let (editor, _) = rig.open(&["alfa"]);
    assert_eq!(chosen_profile(&rig), "system");
    choose_profile(&rig, "night");
    assert_eq!(chosen_profile(&rig), "night");
    let shown = editor.view().theme();
    assert_eq!(shown, PageTheme::current());
    assert_eq!(look::current().device.profile, Some(PageProfile::Night));
    let file = rig.device.path().join("page-look.toml");
    let stored = std::fs::read_to_string(&file).expect("the settings");
    assert!(stored.contains("profile = \"night\""), "{stored}");

    std::fs::write(&file, "damaged").expect("the settings are damaged");
    choose_profile(&rig, "light");
    assert_eq!(chosen_profile(&rig), "night", "the choice goes back");
    assert_eq!(editor.view().theme(), shown);
    std::fs::write(&file, stored).expect("the settings are back");
    choose_profile(&rig, "system");
    assert_eq!(chosen_profile(&rig), "system");
    drop(editor);
    rig.finish();
}

/// The panes and the zoom of a book are those of the next one, on this computer
/// alone; a book that was left as it was found writes nothing.
fn layout_kept(app: &adw::Application) {
    let rig = Rig::with_defaults(app);
    let file = rig.device.path().join("window.toml");
    let (editor, _) = rig.open(&["alfa"]);
    assert_eq!(editor.page().project.docked_panes(), Some((true, false)));
    drop(editor);
    super::return_to_library(&rig.state);
    assert!(!file.exists(), "nothing was chosen");

    let (editor, _) = rig.open(&["beta"]);
    // Libadwaita has no width for a pane that slides before the first layout.
    let area = editor.page().area.clone();
    wait_until("the page to be laid out", || area.width() > 0);
    act(&rig.window, "toggle-book-pane");
    act(&rig.window, "toggle-margin-pane");
    act(&rig.window, "zoom-in");
    drop(editor);
    super::return_to_library(&rig.state);
    let (editor, _) = rig.open(&["gamma"]);
    assert_eq!(editor.page().project.docked_panes(), Some((false, true)));
    let zoom = editor.surface().zoom();
    assert!((zoom - 1.125).abs() < f64::EPSILON, "{zoom}");

    // A file that cannot be read stops no book and is left alone.
    std::fs::write(&file, "damaged").expect("the settings are damaged");
    drop(editor);
    super::return_to_library(&rig.state);
    let (editor, _) = rig.open(&["delta"]);
    assert_eq!(editor.page().project.docked_panes(), Some((true, false)));
    act(&rig.window, "zoom-in");
    drop(editor);
    super::return_to_library(&rig.state);
    let left = std::fs::read_to_string(&file).expect("the settings");
    assert_eq!(left, "damaged");
    rig.finish();
}

/// Each view has its own zoom, which the next book opens with (EDT-06).
fn zoom_of_each_view(app: &adw::Application) {
    let rig = Rig::with_defaults(app);
    let (editor, _) = rig.open(&["alfa"]);
    let views = editor.page().hosts.views.clone();
    views.show("notes");
    settle();
    act(&rig.window, "zoom-in");
    act(&rig.window, "zoom-in");
    views.show("darlings");
    settle();
    act(&rig.window, "zoom-out");
    let zooms = |editor: &BookEditor| {
        ["manuscript", "notes", "darlings", "outline"].map(|id| editor.zoom().of(id))
    };
    assert_eq!(zooms(&editor), [1.0, 1.25, 0.875, 1.0]);
    drop((editor, views));
    super::return_to_library(&rig.state);
    let (editor, _) = rig.open(&["beta"]);
    assert_eq!(zooms(&editor), [1.0, 1.25, 0.875, 1.0]);
    drop(editor);
    rig.finish();
}

/// Opens Preferences, on the General page.
pub(super) fn open_preferences(rig: &Rig) -> adw::Dialog {
    act(&rig.window, "preferences");
    wait_until("Preferences", || rig.window.visible_dialog().is_some());
    rig.window.visible_dialog().expect("Preferences")
}

/// The rows of `dialog` with a list to choose from and this title, from the top.
pub(super) fn choice_rows(dialog: &adw::Dialog, title: &str) -> Vec<adw::ComboRow> {
    let rows = descendants(dialog.upcast_ref()).into_iter();
    let rows = rows.filter_map(|widget| widget.downcast::<adw::ComboRow>().ok());
    rows.filter(|row| row.title() == title).collect()
}

/// A size chosen in Preferences scales the type of the application at once, and
/// 100 % is the size of the system again (OPT-02).
fn interface_size(app: &adw::Application) {
    let rig = Rig::with_defaults(app);
    let (editor, _) = rig.open(&["alfa"]);
    let page = editor.page().view.clone();
    let above = page.top_margin();
    let settings = gtk::Settings::default().expect("a display");
    let system = settings.gtk_xft_dpi();
    let dialog = open_preferences(&rig);
    let row = choice_rows(&dialog, &gettext("Interface Size")).remove(0);
    row.set_selected(4);
    settle();
    assert_eq!(settings.gtk_xft_dpi(), system * 3 / 2);
    // The space for the head of a chapter grows with its type.
    let grown = f64::from(page.top_margin()) / f64::from(above);
    assert!((grown - 1.5).abs() < 0.02, "the page grew by {grown}");
    row.set_selected(1);
    settle();
    assert_eq!(settings.gtk_xft_dpi(), system);
    assert_eq!(page.top_margin(), above);
    dialog.force_close();
    settle();
    drop((editor, page));
    rig.finish();
}

/// The language of the interface is kept for the next start, and one that cannot be
/// stored is not taken (LNG-01).
fn interface_language(app: &adw::Application) {
    let rig = Rig::with_defaults(app);
    let (editor, _) = rig.open(&["alfa"]);
    let file = rig.device.path().join("interface.toml");
    let dialog = open_preferences(&rig);
    let row = choice_rows(&dialog, &gettext("Language")).remove(0);
    assert_eq!(row.selected(), 0, "Follow System");
    assert!(!file.exists(), "nothing was chosen");
    row.set_selected(2);
    let stored = std::fs::read_to_string(&file).expect("the settings");
    assert!(stored.contains("\"it\""), "{stored}");
    std::fs::write(&file, "damaged").expect("the settings are damaged");
    row.set_selected(1);
    assert_eq!(
        row.selected(),
        0,
        "a file that cannot be read has no choice"
    );
    let left = std::fs::read_to_string(&file).expect("the settings");
    assert_eq!(left, "damaged");
    std::fs::write(&file, stored).expect("the settings are back");
    row.set_selected(1);
    row.set_selected(0);
    dialog.force_close();
    settle();
    let dialog = open_preferences(&rig);
    let row = choice_rows(&dialog, &gettext("Language")).remove(0);
    assert_eq!(row.selected(), 0);
    dialog.force_close();
    settle();
    drop(editor);
    rig.finish();
}

/// What is typed gets the typography of the language of the book and Markdown
/// emphasis; one Undo gives back what was typed; imported text stays as it is.
fn typing(app: &adw::Application) {
    let rig = Rig::with_defaults(app);
    let (editor, _) = rig.open(&["l'uno \"due\"", ""]);
    let imported = "l'uno \"due\"\n";
    let end = i32::try_from(imported.chars().count()).unwrap_or(0);
    let written = |editor: &BookEditor| buffer_text(editor).replacen(imported, "", 1);
    place_caret(&editor, end);
    type_keys("\"l'eco -- *sì*, **no**...\"", |key| commit(&editor, key));
    assert_eq!(written(&editor), "«L’eco — sì, no…»");
    assert_agree(&editor, "typed with help");
    assert_eq!(tagged(&editor, ITALIC), ["sì"]);
    assert_eq!(tagged(&editor, BOLD), ["no"], "the dots are plain");
    act(&rig.window, "undo");
    assert_eq!(written(&editor), "«L’eco — sì, no…\"", "the key as typed");
    act(&rig.window, "redo");
    assert_eq!(written(&editor), "«L’eco — sì, no…»");

    paste(&editor, " *a* l'b");
    assert_eq!(written(&editor), "«L’eco — sì, no…» a l'b");
    act(&rig.window, "undo");
    assert_eq!(written(&editor), "«L’eco — sì, no…» *a* l'b");
    assert_agree(&editor, "pasted emphasis");
    drop(editor);
    rig.finish();
}

/// About opens over the book. Full screen needs a window manager, which the display of
/// this smoke does not have: the keyboard smoke presses F11.
fn about(app: &adw::Application) {
    let rig = Rig::with_defaults(app);
    let (editor, _) = rig.open(&["alfa"]);
    act(&rig.window, "about");
    wait_until("About", || rig.window.visible_dialog().is_some());
    let dialog = rig.window.visible_dialog().expect("About");
    assert!(dialog.is::<adw::AboutDialog>());
    let donate = gettext("_Donate on Ko-fi");
    let links = || {
        let shown = descendants(dialog.upcast_ref());
        let rows = shown
            .into_iter()
            .filter_map(|w| w.downcast::<adw::ActionRow>().ok());
        rows.filter(|row| row.title() == donate).collect::<Vec<_>>()
    };
    let mut inside = descendants(dialog.upcast_ref()).into_iter();
    let pages = inside.find_map(|widget| widget.downcast::<adw::NavigationView>().ok());
    pages.expect("About has pages").push_by_tag("details");
    wait_until("the link for donations", || !links().is_empty());
    let addresses: Vec<_> = links().iter().map(WidgetExt::tooltip_text).collect();
    assert_eq!(addresses, [Some("https://ko-fi.com/paolosantucci".into())]);
    dialog.force_close();
    settle();
    drop(editor);
    rig.finish();
}
