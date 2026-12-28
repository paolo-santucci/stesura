//! Smoke scenario of the module More Exports (EXP-01, IMP-02), in builds that have it.
//!
//! Nothing is printed, so the golden output of the build stays that of the shell; a
//! failed check panics.

use std::fs;

use adw::prelude::*;
use gettextrs::gettext;
use gtk::gio;

use super::continuous_editor::{act, assert_no_toolkit_warnings, settle, wait_until, Rig};
use super::output::{format, found, output, rows};
use crate::ui::book_editor::BookEditor;
use crate::ui::feature_state::ToggleContext;
use crate::ui::output_tools::Scope;

/// Runs the scenario.
///
/// # Panics
/// On the first failed check, and when GTK logged a warning.
pub(super) fn run_all() {
    let app = adw::Application::builder()
        .application_id("io.github.paolosantucci.Stesura.SmokeMoreExports")
        .flags(gio::ApplicationFlags::NON_UNIQUE)
        .build();
    app.register(None::<&gio::Cancellable>)
        .expect("the smoke application registers");
    formats_follow_the_switch(&app);
    chapters_come_from_a_file(&app);
    assert_no_toolkit_warnings();
}

/// Turns the module on or off, as its switch in Preferences does.
fn switch(rig: &Rig, editor: &BookEditor, on: bool) {
    let hosts = editor.page().hosts.clone();
    let context = ToggleContext {
        library: &rig.state.library,
        window: &rig.window,
        app: &rig.state.app,
        hosts: Some(&hosts),
    };
    let saved = rig.state.features.set("more-exports", on, &context);
    saved.expect("the switch is saved");
    settle();
}

/// The three formats are offered under their heading while the module is on, write a
/// file each, and are gone with the switch; the last format used is then the first one.
fn formats_follow_the_switch(app: &adw::Application) {
    let rig = Rig::new(app);
    let (editor, _) = rig.open(&["Elisa arrivò sul ponte.", "«Sono qui», disse."]);
    let folder = tempfile::tempdir().expect("a folder");
    let export = output(&rig).export().clone();
    let heading = gettext("More Formats");
    let choice = || {
        act(&rig.window, "export");
        settle();
        let dialog = export.dialog().expect("the choice of the format");
        let shown = rows(&dialog);
        let groups = found::<adw::PreferencesGroup>(&dialog);
        let has_heading = groups
            .iter()
            .any(|group| group.title() == heading && group.is_visible());
        dialog.close();
        settle();
        (shown, has_heading)
    };
    let (shown, has_heading) = choice();
    assert!(shown.len() == 3 && !has_heading, "off at first");

    switch(&rig, &editor, true);
    for (id, start) in [
        ("markdown", "# "),
        ("html", "<!DOCTYPE html>"),
        ("text", "Il ponte"),
    ] {
        let path = folder.path().join(id);
        export.write_to(Scope::Book, format(&editor, id), path.clone());
        wait_until(id, || !export.is_running());
        let file = fs::read_to_string(path).expect("the file");
        assert!(file.contains("Elisa arrivò sul ponte."), "{id}: {file}");
        assert!(file.contains(start), "{id}: {file}");
    }
    let (shown, has_heading) = choice();
    assert!(shown.len() == 6 && has_heading);
    assert!(shown[5].1, "the last format used is chosen");

    switch(&rig, &editor, false);
    let (shown, has_heading) = choice();
    assert!(shown.len() == 3 && !has_heading);
    assert!(shown[0].1, "a format that is gone is not chosen");
    drop(editor);
    rig.finish();
}

/// The preview numbers the pages for their place, writes nothing before Import, and the
/// import is one step that the Undo of its toast takes back.
fn chapters_come_from_a_file(app: &adw::Application) {
    let rig = Rig::new(app);
    let (editor, _) = rig.open(&["Elisa arrivò sul ponte.", "«Sono qui», disse."]);
    let folder = tempfile::tempdir().expect("a folder");
    let path = folder.path().join("isola.md");
    let text = "# La lanterna\n\nBuio.\n\n# Le scale\n\n- uno\n";
    fs::write(&path, text).expect("the file");
    let titles = || -> Vec<Option<String>> {
        let session = editor.session().borrow();
        let pages = session.manuscript().chapters().iter();
        pages.map(|page| page.title().map(str::to_owned)).collect()
    };
    let before = titles();
    {
        let shell = rig.state.shell.borrow();
        let shell = shell.as_ref().expect("the shell");
        shell.chapter_import().look_at(path);
    }
    let preview = || {
        let dialog = rig.window.visible_dialog();
        dialog.filter(|dialog| dialog.widget_name() == "import-preview")
    };
    wait_until("the preview", || preview().is_some());
    let dialog = preview().expect("the preview");
    let place = found::<adw::ComboRow>(&dialog).remove(0);
    let numbers = || -> Vec<String> {
        let rows = found::<adw::ActionRow>(&dialog);
        let pages = rows.iter().filter(|row| row.title().starts_with("L"));
        let labels = pages.map(|row| found::<gtk::Label>(row).remove(0).text());
        labels.map(String::from).collect()
    };
    place.set_selected(1);
    settle();
    assert_eq!(numbers(), ["3", "4"]);
    place.set_selected(0);
    settle();
    assert_eq!(numbers(), ["2", "3"]);
    assert_eq!(titles(), before, "nothing before Import");
    let import = dialog.default_widget().and_downcast::<gtk::Button>();
    import.expect("Import").emit_clicked();
    settle();
    let after = titles();
    let new = [Some("La lanterna".to_owned()), Some("Le scale".to_owned())];
    assert_eq!(after.len(), before.len() + 2);
    assert_eq!(after[1..3], new);
    act(&rig.window, "undo");
    settle();
    assert_eq!(titles(), before, "one step of Undo");
    drop(editor);
    rig.finish();
}
