//! Smoke scenario of the module More Exports (EXP-01, IMP-02), in builds that have it.
//!
//! Nothing is printed, so the golden output of the build stays that of the shell; a
//! failed check panics.

use std::fs;

use adw::prelude::*;
use gettextrs::gettext;
use gtk::gio;

use super::continuous_editor::{act, assert_no_toolkit_warnings, settle, wait_until, Rig};
use super::export_pages::{built, close, export_button, fill, open_page, row_titles};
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
        .application_id("io.github.paolo_santucci.Stesura.SmokeMoreExports")
        .flags(gio::ApplicationFlags::NON_UNIQUE)
        .build();
    app.register(None::<&gio::Cancellable>)
        .expect("the smoke application registers");
    formats_follow_the_switch(&app);
    a_manuscript_for_agents(&app);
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

/// The page Manuscript Format comes and goes with the module, keeps the details of the
/// author for every book, and writes both kinds of file.
fn a_manuscript_for_agents(app: &adw::Application) {
    let rig = Rig::new(app);
    let (editor, _) = rig.open(&["Elisa arrivò sul ponte.", "«Sono qui», disse."]);
    let title = gettext("Manuscript Format");
    let offered = || {
        act(&rig.window, "export");
        settle();
        let dialog = output(&rig).export().dialog().expect("the export dialog");
        let titles = row_titles(&dialog);
        close(&dialog);
        titles
    };
    assert!(!offered().contains(&title), "off at first");
    switch(&rig, &editor, true);
    let titles = offered();
    let place = |title: &str| titles.iter().position(|own| own == title);
    assert!(place(&title) < place(&gettext("Paperback for KDP")));

    // The name in the header follows the author, until it is written by hand.
    let dialog = open_page(&rig, &title);
    let entries = found::<adw::EntryRow>(&dialog);
    let entry = |title: &str| {
        let mut entries = entries.iter();
        let found = entries.find(|entry| entry.title() == title);
        found.expect("the entry")
    };
    let (byline, header) = (
        entry(&gettext("Author on the Title Page")),
        entry(&gettext("Name in the Header")),
    );
    fill(byline, "Anna Maria Conti");
    assert_eq!(header.text(), "Conti");
    fill(header, "CONTI");
    fill(byline, "Anna Rossi");
    assert_eq!(header.text(), "CONTI");
    fill(entry(&gettext("Email")), "anna@example.org");
    assert!(export_button(&dialog).is_sensitive());
    close(&dialog);
    let kept = rig.state.library.publishing().expect("the details");
    assert_eq!(kept.manuscript.email.as_deref(), Some("anna@example.org"));

    let folder = tempfile::tempdir().expect("a folder");
    let export = output(&rig).export().clone();
    let start: [(&str, &[u8]); 2] = [("docx", b"PK"), ("pdf", b"%PDF-")];
    for (kind, start) in start {
        let set = rig.state.library.change_publishing(|own| {
            own.manuscript.file = Some(kind.to_owned());
        });
        set.expect("the kind of file is kept");
        let page = built(&rig, &editor, "manuscript-format");
        let job = (page.job)().expect("nothing to put right");
        let path = folder.path().join(kind);
        export.write(job, path.clone());
        wait_until(kind, || !export.is_running());
        assert!(fs::read(path).expect("the file").starts_with(start));
    }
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
