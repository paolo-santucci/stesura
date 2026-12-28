//! The import of a manuscript, from a file that is refused to the open book (IMP-01).

use std::time::{Duration, Instant};

use adw::prelude::*;
use gtk::glib;
use stesura_core::storage::Library;

use super::launch::find_named;
use super::scenario_window;

const WAIT: Duration = Duration::from_secs(10);

fn wait_until(what: &str, condition: impl Fn() -> bool) {
    let context = glib::MainContext::default();
    let started = Instant::now();
    while !condition() {
        assert!(started.elapsed() < WAIT, "timed out waiting for {what}");
        context.iteration(false);
        std::thread::sleep(Duration::from_millis(2));
    }
}

pub(super) fn run(app: &adw::Application) -> Result<(), Box<dyn std::error::Error>> {
    let (root, files) = (tempfile::tempdir()?, tempfile::tempdir()?);
    let library = Library::open(root.path())?;
    let mut shelf = None;
    library.change_shelves(&[], |shelves| {
        shelf = Some(shelves.add_shelf("Bozze")?);
        Ok(())
    })?;
    let (window, state) = scenario_window(app, library.clone());
    let alert = || window.visible_dialog().and_downcast::<adw::AlertDialog>();

    let old = files.path().join("Old Draft.doc");
    std::fs::write(&old, "x")?;
    state.look_at_manuscript(old, None);
    wait_until("the refusal", || alert().is_some());
    let refusal = alert().expect("the refusal");
    assert!(refusal
        .heading()
        .is_some_and(|text| text.contains("Old Draft.doc")));
    refusal.close();
    wait_until("the end of the refusal", || alert().is_none());

    let novel = files.path().join("acqua-bassa.md");
    std::fs::write(
        &novel,
        "# Prologo\n\nNebbia.\n\n# Il molo\n\nElisa arrivò.\n\n- una rete\n",
    )?;
    state.look_at_manuscript(novel, shelf);
    let preview = || {
        window
            .visible_dialog()
            .filter(|dialog| dialog.widget_name() == "import-preview")
    };
    wait_until("the preview", || preview().is_some());
    assert!(
        library.list()?.books.is_empty(),
        "nothing before the answer"
    );
    let shown = preview().expect("the preview");
    let accept = shown.default_widget().and_downcast::<gtk::Button>();
    let accept = accept.expect("Import");
    let title = find_named(shown.upcast_ref(), "import-title").and_downcast::<adw::EntryRow>();
    let title = title.expect("the field of the title");
    let proposed = title.text();
    assert_eq!(proposed, "Acqua bassa");
    title.set_text("  ");
    assert!(!accept.is_sensitive(), "a book needs a title");
    title.set_text(&proposed);
    accept.emit_clicked();
    wait_until("the book", || state.current.borrow().is_some());

    let books = library.list()?.books;
    assert_eq!(books.len(), 1);
    let id = books[0].manifest.book.id;
    let shelves = library.shelves()?;
    let on_shelf = shelves.all().iter().find(|kept| Some(kept.id) == shelf);
    assert_eq!(on_shelf.expect("the shelf").books, [id]);
    let book = library.load(id)?;
    assert_eq!(book.manifest.book.title, "Acqua bassa");
    let titles: Vec<_> = book
        .document()
        .chapters()
        .map(|page| page.title())
        .collect();
    assert_eq!(titles, [None, Some("Il molo")]);
    window.close();
    println!(
        "Import of a manuscript: refusal, preview, nothing before Import, book open on its shelf"
    );
    Ok(())
}
