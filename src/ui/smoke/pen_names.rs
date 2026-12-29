//! Smoke scenarios of the module Pen Names and Bound Shelves (LIB-04, LIB-05, BND-01 to
//! BND-04), in builds that have it: everything is done with the menus and the rows the
//! author uses, and checked on the disk.
//!
//! Nothing is printed, so the golden output of the build stays that of the shell; a
//! failed check panics.

use std::fs;

use adw::prelude::*;
use gettextrs::pgettext;
use gtk::gio;
use stesura_core::fountain;
use stesura_core::page_kind::ChapterKind;
use stesura_core::storage::{BookCovers, Library};
use uuid::Uuid;

use super::bookshelf::{run_on, titles, type_name};
use super::continuous_editor::{
    assert_no_toolkit_warnings, commit, settle, switch_feature, wait_until, Rig,
};
use super::launch::find_named;
use super::output::found;
use crate::ui::bookshelf::binding::summary;
use crate::ui::bookshelf::shelf_export::Source;
use crate::ui::cover::CoverText;
use crate::ui::export_format::{DOCUMENTS, PDF};
use crate::ui::script_export;

/// Runs the scenarios.
///
/// # Panics
/// On the first failed check, and when GTK logged a warning.
pub(super) fn run_all() {
    let app = adw::Application::builder()
        .application_id("io.github.paolo_santucci.Stesura.SmokePenNames")
        .flags(gio::ApplicationFlags::NON_UNIQUE)
        .build();
    app.register(None::<&gio::Cancellable>)
        .expect("the smoke application registers");
    names_have_their_books(&app);
    a_shelf_is_one_book(&app);
    a_screenplay_stays_beside_the_volume(&app);
    assert_no_toolkit_warnings();
}

/// A library of "E. Marini" with these books, and the module on.
fn library_of(app: &adw::Application, books: &[(&str, &str)]) -> (Rig, Vec<Uuid>) {
    let rig = Rig::new(app);
    let library = &rig.state.library;
    let ids: Vec<Uuid> = books
        .iter()
        .map(|(title, text)| {
            let mut book = library.create(title, "it-IT").expect("a book");
            let id = book.manifest.book.id;
            let first = book.manifest.chapters[0].id;
            library.save_chapter(&mut book, first, text).expect("text");
            let sign = library.change_book_details(id, |book| {
                book.author = Some("E. Marini".into());
            });
            sign.expect("signed");
            id
        })
        .collect();
    let placed = library.change_shelves(&ids, |shelves| shelves.set_author(Some("E. Marini")));
    placed.expect("the shelves");
    rig.state.refresh_library();
    assert!(
        title_button(&rig).is_none(),
        "no menu while the module is off"
    );
    switch_feature(&rig, None, "pen-names", true);
    rig.state.refresh_library();
    (rig, ids)
}

fn title_button(rig: &Rig) -> Option<gtk::MenuButton> {
    find_named(rig.window.upcast_ref(), "pen-names").and_downcast()
}

fn run(rig: &Rig, action: &str) {
    let page = rig.state.shelf.page();
    page.activate_action(action, None).expect("a command");
    settle();
}

/// The author of book `id` on disk.
fn author(library: &Library, id: Uuid) -> Option<String> {
    let book = library.load(id).expect("the book");
    book.manifest.book.author
}

fn names_have_their_books(app: &adw::Application) {
    let (rig, ids) = library_of(app, &[("Il faro", "Buio."), ("Le maree", "Sale.")]);
    let library = rig.state.library.clone();

    // A copy is another book, after its original.
    run_on(&rig.state, "Il faro", "book.duplicate");
    wait_until("the copy", || titles(&rig.state).len() == 3);
    let copy = titles(&rig.state)[1].clone();
    assert!(copy.contains("Il faro"), "{copy}");

    // A new name has a shelf of its own, empty, and signs the next book.
    run(&rig, "library.new-pen-name");
    type_name(&rig.state, "Livia Corsi");
    assert_eq!(titles(&rig.state), [""; 0]);
    assert_eq!(
        library.shelves().expect("the shelves").author(),
        Some("Livia Corsi")
    );
    let button = title_button(&rig).expect("the menu of the names");
    let popover = button.popover().expect("the names");
    let rows = || -> Vec<gtk::Button> {
        let all = found::<gtk::Button>(&popover);
        let rows = all.into_iter();
        rows.filter(|row| row.css_name() == "modelbutton").collect()
    };
    let first = rows().into_iter().next().expect("a name");
    first.emit_clicked();
    settle();
    assert_eq!(titles(&rig.state).len(), 3, "the books of the first name");

    // The book goes with its signature; the others keep theirs.
    let tiles = rig.state.shelf.rows();
    let tile = tiles
        .iter()
        .find(|tile| tile.tooltip_text().as_deref() == Some("Le maree"));
    let target = "Livia Corsi".to_variant();
    let moved = tile.expect("the tile");
    moved
        .activate_action("book.to-pen-name", Some(&target))
        .expect("the book moves");
    settle();
    assert_eq!(titles(&rig.state).len(), 2);
    assert_eq!(author(&library, ids[1]).as_deref(), Some("Livia Corsi"));
    assert_eq!(author(&library, ids[0]).as_deref(), Some("E. Marini"));

    run(&rig, "library.rename-pen-name");
    type_name(&rig.state, "Elena Marini");
    assert_eq!(author(&library, ids[0]).as_deref(), Some("Elena Marini"));

    // Removing a name deletes nothing.
    run(&rig, "library.remove-pen-name");
    let dialog = rig
        .window
        .visible_dialog()
        .and_downcast::<adw::AlertDialog>();
    dialog
        .expect("the question")
        .emit_by_name_with_details::<()>(
            "response",
            gtk::glib::Quark::from_str("remove"),
            &[&"remove"],
        );
    settle();
    assert_eq!(titles(&rig.state).len(), 3);
    assert_eq!(author(&library, ids[0]).as_deref(), Some("Livia Corsi"));
    if let Some(dialog) = rig.window.visible_dialog() {
        dialog.force_close();
    }
    settle();

    // Without the module every shelf is there, and nothing was lost.
    switch_feature(&rig, None, "pen-names", false);
    rig.state.refresh_library();
    assert!(title_button(&rig).is_none());
    assert_eq!(titles(&rig.state).len(), 3);
    rig.finish();
}

/// The titles of the lines of the volume on screen.
fn lines(dialog: &adw::Dialog) -> Vec<String> {
    let list = find_named(dialog.upcast_ref(), "volume-pages").expect("the pages");
    let rows = found::<adw::ActionRow>(&list).into_iter();
    rows.map(|row| row.title().into()).collect()
}

fn a_shelf_is_one_book(app: &adw::Application) {
    let (rig, ids) = library_of(app, &[("Il faro", "Buio."), ("Le maree", "Sale.")]);
    let library = rig.state.library.clone();
    let before: Vec<_> = ids.iter().map(|id| snapshot(&library, *id)).collect();

    let heading = find_named(rig.window.upcast_ref(), "shelf").expect("the shelf");
    heading
        .activate_action("shelf.bind", None)
        .expect("binding");
    settle();
    let volume = library.volumes().expect("the volumes")[0];
    assert_eq!(titles(&rig.state).len(), 3, "the volume and its books");
    let counted = || {
        let tile = &rig.state.shelf.rows()[0];
        let labels = found::<gtk::Label>(tile).into_iter();
        labels
            .map(|label| label.text())
            .any(|text| text == summary(2, Some(2)))
    };
    wait_until("the words of the volume", counted);

    // The dialog adds a page in its place, and moves nothing in the books.
    rig.state.shelf.rows()[0]
        .activate_action("volume.open", None)
        .expect("the dialog opens");
    settle();
    let dialog = rig.window.visible_dialog().expect("the dialog");
    let kind = ChapterKind::Epigraph.key().to_variant();
    let inside = dialog.child().expect("the content");
    inside
        .activate_action("volume.add-page", Some(&kind))
        .expect("a page");
    settle();
    let shown = lines(&dialog);
    assert_eq!(shown.len(), 5);
    assert_eq!(shown[1], pgettext("kind of page", "Epigraph"));
    assert_eq!(shown[2..4], ["Il faro", "Le maree"]);

    // Its row opens the page in the editor.
    let list = find_named(dialog.upcast_ref(), "volume-pages").expect("the pages");
    let rows = found::<adw::ActionRow>(&list);
    adw::prelude::ActionRowExt::activate(&rows[1]);
    settle();
    let editor = rig
        .state
        .current
        .borrow()
        .clone()
        .expect("the page is open");
    assert_eq!(editor.id, volume.id);
    commit(&editor, "Il mare non dorme.");
    drop(editor);
    super::return_to_library(&rig.state);
    let pages = library.volume_pages().load(volume.id).expect("the pages");
    let page = &pages.manifest.chapters[1];
    assert_eq!(page.kind, ChapterKind::Epigraph);
    let file = library
        .volume_pages()
        .book_folder(volume.id)
        .join(&page.file);
    assert_eq!(
        fs::read_to_string(file).expect("the page"),
        "Il mare non dorme."
    );

    // One file with everything: title, contents, epigraph, two Parts and two chapters.
    let folder = tempfile::tempdir().expect("a folder");
    let cover = CoverText::of_book(&pages.manifest, &BookCovers::default());
    for (format, start) in [(PDF, &b"%PDF-"[..]), (DOCUMENTS[0], &b"PK"[..])] {
        let path = folder.path().join(format.id);
        let source = Source::Volume(library.volumes().expect("it")[0], ids.clone());
        rig.state
            .write_from_shelf(source, cover.clone(), format, path.clone());
        wait_until(format.id, || !rig.state.is_exporting_from_shelf());
        let file = fs::read(path).expect("the file");
        assert!(file.starts_with(start), "{}", format.id);
        if format.id == PDF.id {
            let holds = |text: &[u8]| file.windows(text.len()).any(|part| part == text);
            assert!(holds(b"/Count 7"), "seven pages");
        }
    }

    // Undone, the books are as they always were; bound again, the page is there.
    rig.state.shelf.rows()[0]
        .activate_action("volume.unbind", None)
        .expect("unbinding");
    settle();
    assert_eq!(titles(&rig.state), ["Il faro", "Le maree"]);
    let after: Vec<_> = ids.iter().map(|id| snapshot(&library, *id)).collect();
    assert_eq!(before, after, "no file of a book changed");
    let heading = find_named(rig.window.upcast_ref(), "shelf").expect("the shelf");
    heading
        .activate_action("shelf.bind", None)
        .expect("binding");
    settle();
    let again = library.volumes().expect("the volumes")[0];
    assert_eq!(again.id, volume.id);
    rig.finish();
}

/// A screenplay on a bound shelf is no part of the volume, leaves the shelf in its own
/// formats and is copied like a book (SCR-07).
fn a_screenplay_stays_beside_the_volume(app: &adw::Application) {
    let (rig, ids) = library_of(app, &[("Il faro", "Buio.")]);
    let library = rig.state.library.clone();
    let text = "INT. BAR - NIGHT\n\nRain.\n";
    let script = library
        .create_screenplay(&fountain::parse(text), "Night Ferry", None, "en-US")
        .expect("a screenplay");
    rig.state.refresh_library();
    let heading = find_named(rig.window.upcast_ref(), "shelf").expect("the shelf");
    heading
        .activate_action("shelf.bind", None)
        .expect("binding");
    settle();
    let volume = library.volumes().expect("the volumes")[0];
    assert_eq!(rig.state.books_of(&volume), ids, "only the prose is bound");
    assert_eq!(
        titles(&rig.state).len(),
        3,
        "the screenplay is on the shelf"
    );

    let folder = tempfile::tempdir().expect("a folder");
    let path = folder.path().join("ferry.fountain");
    let cover = CoverText::of_book(
        &library.load(script).expect("it").manifest,
        &BookCovers::default(),
    );
    let format = script_export::formats(false)[0];
    rig.state
        .write_from_shelf(Source::Book(script), cover, format, path.clone());
    wait_until(format.id, || !rig.state.is_exporting_from_shelf());
    let file = fs::read_to_string(path).expect("the file");
    assert!(file.contains("INT. BAR - NIGHT"), "{file}");

    run_on(&rig.state, "Night Ferry", "book.duplicate");
    wait_until("the copy", || titles(&rig.state).len() == 4);
    rig.finish();
}

/// The manifest and the texts of book `id`, byte by byte.
fn snapshot(library: &Library, id: Uuid) -> Vec<(String, Vec<u8>)> {
    let book = library.load(id).expect("the book");
    let folder = library.book_folder(id);
    let chapters = book.manifest.chapters.iter().map(|page| page.file.clone());
    let files = std::iter::once("book.toml".to_owned()).chain(chapters);
    files
        .map(|file| {
            let bytes = fs::read(folder.join(&file)).expect("a file");
            (file, bytes)
        })
        .collect()
}
