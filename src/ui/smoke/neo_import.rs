//! The import of a small invented library of NEO, from the question to the report
//! (IMP-04).

use std::fs;
use std::path::Path;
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

fn write(folder: &Path, name: &str, text: &str) -> std::io::Result<()> {
    let path = folder.join(name);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(path, text)
}

/// Two books on one shelf, and a screenplay.
fn invented_library(folder: &Path) -> std::io::Result<()> {
    write(
        folder,
        "library.json",
        r#"{"shelves":[{"id":"s","name":"Romanzi","bookIds":["book-faro-1","book-sale-2","book-film-3"]}],
            "authorName":"E. Marini","customWords":["Zorgan"],"spellLanguage":"it","dailyGoal":500}"#,
    )?;
    write(
        folder,
        "book-faro-1/book.json",
        r#"{"title":"Il faro","author":"E. Marini","wordGoal":50000,
            "dailyCounts":{"2026-10-01":{"start":0,"end":12}},"chapterOrder":["c1","c2"],
            "chapterTitles":{"c1":"La nebbia"},"chapterNotes":{"c1":"Elisa arriva"},
            "sectionNotes":{"c1":[{"id":"n1","text":"Il molo"}]}}"#,
    )?;
    write(
        folder,
        "book-faro-1/chapters/c1.html",
        "<p data-sec-id=\"n1\">Elisa <i>arrivò</i> al molo.</p><p class=\"scene-break\">***</p><p>Nebbia.</p>",
    )?;
    write(
        folder,
        "book-faro-1/chapters/c2.html",
        "<p>Il giorno dopo.</p>",
    )?;
    write(
        folder,
        "book-sale-2/book.json",
        r#"{"title":"Vie del sale","chapterOrder":["c1","c2"]}"#,
    )?;
    write(folder, "book-sale-2/chapters/c1.html", "<p>Sale.</p>")?;
    write(
        folder,
        "book-film-3/book.json",
        r#"{"title":"Il film","format":"screenplay","chapterOrder":[]}"#,
    )
}

pub(super) fn run(app: &adw::Application) -> Result<(), Box<dyn std::error::Error>> {
    let (root, neo) = (tempfile::tempdir()?, tempfile::tempdir()?);
    invented_library(neo.path())?;
    let library = Library::open(root.path())?;
    let (window, state) = scenario_window(app, library.clone());
    let alert = || window.visible_dialog().and_downcast::<adw::AlertDialog>();

    // Any other folder is refused with a word about it.
    state.look_at_neo(root.path().to_path_buf());
    wait_until("the refusal", || alert().is_some());
    let refusal = alert().expect("the refusal");
    assert!(refusal.has_response("close"));
    refusal.close();
    wait_until("the end of the refusal", || alert().is_none());

    state.look_at_neo(neo.path().to_path_buf());
    wait_until("the question", || alert().is_some());
    assert!(
        library.list()?.books.is_empty(),
        "nothing before the answer"
    );
    let question = alert().expect("the question");
    question.emit_by_name::<()>("response", &[&"import"]);
    question.force_close();
    let report = || find_named(window.upcast_ref(), "neo-report");
    wait_until("the report", || report().is_some());

    let shown: Vec<String> = state
        .shelf
        .rows()
        .into_iter()
        .filter_map(|tile| Some(tile.tooltip_text()?.into()))
        .collect();
    assert_eq!(shown, ["Il faro", "Vie del sale"]);
    let listed = library.list()?.books;
    let faro = listed.iter().find(|b| b.manifest.book.title == "Il faro");
    let faro = library.load(faro.expect("the book").manifest.book.id)?;
    let id = faro.manifest.book.id;
    assert_eq!(library.book_goal(id)?, Some(50_000));
    assert_eq!(library.day_words(id)?.values().sum::<i64>(), 12);
    assert_eq!(library.daily_goal()?, Some(500));
    let first = faro.document().chapters().next().expect("a chapter");
    assert_eq!(
        first.body().visible_text(),
        "Elisa arrivò al molo.\n\u{FFFC}\nNebbia."
    );
    window.close();
    println!("Import from NEO: refusal, question, books on their shelf and report");
    Ok(())
}
