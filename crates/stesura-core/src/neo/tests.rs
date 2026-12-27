//! A whole library of NEO, invented for the tests, from its folder to ours.

use super::*;
use crate::calendar::parse_day;
use crate::document::{CutDate, LooseCard, LooseKind, NoteRole, NoteTarget};
use crate::storage::ChapterKind;
use serde_json::json;
use std::collections::BTreeMap;
use std::fs;

const DAY: i64 = 86_400;

fn day(seconds: i64) -> Option<CutDate> {
    parse_day(crate::calendar::utc_text(seconds).get(..10)?)
}

/// A writing day that starts at four, as in the application.
fn writing_day(seconds: i64) -> Option<CutDate> {
    day(seconds - DAY / 6)
}

const OPTIONS: ImportOptions = ImportOptions {
    untitled: "Senza titolo",
    language: "en-US",
    day_of: day,
    writing_day_of: writing_day,
};

const NIGHT: &str = "book-la-notte-ab12";

struct Neo(tempfile::TempDir);

impl Neo {
    fn write(&self, path: &str, content: impl AsRef<[u8]>) {
        let path = self.0.path().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }

    fn json(&self, path: &str, content: &Value) {
        self.write(path, content.to_string());
    }

    /// A small book: a title and the text of each chapter.
    fn book(&self, name: &str, title: &str, chapters: &[&str]) {
        let order: Vec<String> = (1..=chapters.len()).map(|n| format!("c{n}")).collect();
        self.json(
            &format!("{name}/book.json"),
            &json!({ "id": name, "title": title, "author": "Anonymous", "chapterOrder": order }),
        );
        for (id, text) in order.iter().zip(chapters) {
            self.write(&format!("{name}/chapters/{id}.html"), text);
        }
    }

    fn open(&self) -> NeoLibrary {
        NeoLibrary::open(self.0.path()).unwrap()
    }
}

fn empty() -> Neo {
    Neo(tempfile::tempdir().unwrap())
}

/// Every file below `folder` with its bytes.
fn files_of(folder: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut files = BTreeMap::new();
    let mut waiting = vec![folder.to_path_buf()];
    while let Some(folder) = waiting.pop() {
        for entry in fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                waiting.push(path);
            } else {
                files.insert(path.clone(), fs::read(path).unwrap());
            }
        }
    }
    files
}

/// A library with one of everything NEO keeps.
fn full() -> Neo {
    let neo = empty();
    neo.json(
        "library.json",
        &json!({
            "shelves": [
                { "id": "s1", "name": "Romanzi", "bookIds": [NIGHT, "book-film-cd34"] },
                { "id": "s2", "name": "La saga", "bookIds": ["book-cover-ef56", "book-gone-0000"],
                  "binding": { "bound": true } }
            ],
            "authorName": "Ada Prova",
            "authors": [{ "id": "a1", "name": "Ada Prova" }, { "id": "a2", "name": "A. P. Notte" }],
            "penNames": ["A. P. Notte"],
            "customWords": ["Zorgan", "farabundo"],
            "dailyGoal": 500,
            "spellLanguage": "it"
        }),
    );
    neo.json(
        &format!("{NIGHT}/book.json"),
        &json!({
            "id": NIGHT, "title": "La notte", "subtitle": "Un romanzo", "author": "Ada Prova",
            "wordGoal": 50000, "restartNumbering": true,
            "chapterOrder": ["d1", "p1", "c1", "c2", "toc", "c1", "../furto"],
            "chapterTitles": { "c1": "Il ponte", "d1": "Dedica a M." },
            "chapterKinds": { "d1": "dedication", "p1": "part", "toc": "contents" },
            "chapterNotes": { "c1": "Elisa arriva.\nNessuno la aspetta." },
            "sectionNotes": { "c1": [
                { "id": "s1", "text": "L'arrivo" },
                { "id": "s2", "text": "Il ritorno, da scrivere" }
            ] },
            "looseCards": [
                { "id": "l1", "text": "Un'idea" },
                { "id": "l2", "html": "<p>Tolta di qui.</p>", "text": "", "held": "scene" },
                { "id": "l3", "html": "<p>Capitolo messo via.</p>", "text": "Forse",
                  "held": "chapter", "title": "Fuori", "kind": "unnumbered" }
            ],
            "dailyCounts": { "2026-10-01": { "start": 0, "end": 12 } }
        }),
    );
    let page = |id: &str| format!("{NIGHT}/chapters/{id}.html");
    neo.write(&page("d1"), "<p class=\"flush\">A Marta</p>");
    neo.write(&page("p1"), "<p>Prima parte</p><p>Il fiume è alto.</p>");
    neo.write(
        &page("c1"),
        "<p data-sec-id=\"s1\">Elisa arrivò al <em>ponte</em>.</p>\
         <p>Nessuno la aspettava <span class=\"ph-mark\" data-sid=\"r1\">⚑</span>.</p>\
         <p class=\"scene-break\"></p><p>Pioveva &#128167;.</p>",
    );
    neo.write(&page("c2"), "<p>Così finì. 你好</p>");
    neo.write(
        &page("smarrita"),
        "<p>Una pagina che il libro non elenca.</p>",
    );
    neo.json(
        &format!("{NIGHT}/stickies.json"),
        &json!([
            { "id": "r1", "chapterId": "c1", "text": "chi?", "resolved": false },
            { "id": "r2", "chapterId": "c2", "text": "non più nel testo", "resolved": false },
            { "id": "r3", "chapterId": "c2", "text": "fatto", "resolved": true }
        ]),
    );
    neo.json(
        &format!("{NIGHT}/darlings.json"),
        &json!([
            { "id": "k2", "html": "<p>Un cane.</p>", "text": "Un cane.", "chapterId": "gone",
              "chapterLabel": "Il cane", "anchorPrefix": "Poi ", "anchorSuffix": "abbaiò",
              "date": "2026-10-03T23:30:00.000Z" },
            { "id": "k1", "html": null, "text": "Un gatto.", "chapterId": "c1",
              "chapterLabel": "Il ponte", "anchorPrefix": "arrivò al ponte.",
              "anchorSuffix": "Nessuno la", "date": "2026-10-01T08:00:00.000Z" }
        ]),
    );
    neo.write(&format!("{NIGHT}/notes.html"), "<p>Ricerche sui fiumi</p>");
    neo.write(
        &format!("{NIGHT}/notes-c2.html"),
        "<p>Rivedere il finale</p>",
    );
    neo.write(&format!("{NIGHT}/cover-1.png"), [137, 80, 78, 71]);
    let past = |name: &str| format!("{NIGHT}/snapshots/{name}");
    let first = past("20261001T020000Z-d-2-5-aaaa");
    neo.write(&format!("{first}/c1.html"), "<p>Elisa partì.</p>");
    neo.write(&format!("{first}/c2.html"), "<p>Così finì.</p>");
    neo.json(
        &format!("{first}/snapshot.json"),
        &json!({ "at": "2026-10-01T02:00:00.000Z", "title": "La notte", "chapterOrder": ["c1", "c2"] }),
    );
    let second = past("20261002T100000Z-k-1-6-bbbb");
    neo.write(&format!("{second}/c1.html"), "<p>Elisa arrivò subito.</p>");
    neo.json(
        &format!("{second}/snapshot.json"),
        &json!({ "at": "2026-10-02T10:00:00.000Z", "title": "La notte",
                 "chapterOrder": ["c1", "c2", "persa"], "chapterTitles": { "c1": "Il ponte" } }),
    );
    neo.write(
        &format!("{}/c1.html", past("20261003T100000Z-k-1-6-cccc")),
        "<p>a metà</p>",
    );
    neo.json(
        "book-film-cd34/book.json",
        &json!({ "title": "Il film", "format": "screenplay", "chapterOrder": ["c1"] }),
    );
    neo.write("book-film-cd34/chapters/c1.html", "<p>INT. NOTTE</p>");
    neo.json(
        "book-cover-ef56/book.json",
        &json!({ "title": "Cover — La saga", "kind": "cover", "chapterOrder": [] }),
    );
    neo.write(
        "_catalog.txt",
        "Il diario  —  book-diario-9999  —  Romanzi\n",
    );
    neo.write("book-diario-9999/chapters/ch1.html", "<p>Caro diario</p>");
    neo.write("book-diario-9999/book.json", "{ rotto");
    neo
}

fn library() -> (tempfile::TempDir, Library) {
    let root = tempfile::tempdir().unwrap();
    let library = Library::open(root.path()).unwrap();
    (root, library)
}

fn import(neo: &Neo, library: &Library) -> ImportReport {
    let source = neo.open();
    library
        .import_from_neo(&source, &OPTIONS, &mut |_| ControlFlow::Continue(()))
        .unwrap()
}

#[test]
fn a_whole_library_arrives_and_the_source_is_untouched() {
    let neo = full();
    let before = files_of(neo.0.path());
    let (_root, library) = library();
    let source = neo.open();
    assert_eq!(
        source.contents(&library),
        Contents {
            new_books: 2,
            already_here: 0,
            others: 3
        }
    );
    let mut seen = Vec::new();
    let report = library
        .import_from_neo(&source, &OPTIONS, &mut |at| {
            seen.push((at.book, at.title));
            ControlFlow::Continue(())
        })
        .unwrap();
    assert_eq!(seen.len(), 5);
    assert_eq!(seen[0], (0, "La notte".into()));
    assert_eq!(files_of(neo.0.path()), before);

    let titles: Vec<&str> = report
        .books
        .iter()
        .map(|book| book.title.as_str())
        .collect();
    assert_eq!(titles, ["La notte", "Il diario"]);
    assert_eq!(
        report.set_aside,
        [
            ("Il film".into(), SetAside::Screenplay),
            ("Cover — La saga".into(), SetAside::CoverOfBoundShelf),
            ("book-gone-0000".into(), SetAside::Unreadable),
        ]
    );
    assert_eq!(report.personal_words, 2);
    assert_eq!(report.pen_names, 1);
    assert_eq!(report.bound_shelves, ["La saga"]);

    let night = &report.books[0];
    let same = |n| Tally { in_neo: n, here: n };
    assert_eq!(
        night.inventory,
        Inventory {
            words: same(11),
            pages: same(5),
            sketches: same(5),
            notes: same(3),
            placeholders: same(1),
            darlings: same(2),
            loose_cards: same(3),
            snapshots: same(2),
        }
    );
    assert_eq!(
        night.remarks,
        [
            Remark::UnplacedReminders(1),
            Remark::IncompleteSnapshots(1),
            Remark::UnlistedPages(1),
            Remark::CoverPictures,
            Remark::SubtitleOrSeries,
            Remark::HiddenTitles(1),
            Remark::ResolvedReminders(1),
            Remark::Goals,
        ]
    );

    let shelves = library.shelves().unwrap();
    assert_eq!(shelves.author(), Some("Ada Prova"));
    let named: Vec<_> = shelves
        .all()
        .iter()
        .map(|s| (s.name.clone(), s.books.len()))
        .collect();
    assert_eq!(named, [(None, 0), (Some("Romanzi".into()), 1)]);
    assert!(library
        .spelling_settings()
        .unwrap()
        .personal_words()
        .contains("Zorgan"));
}

#[test]
fn the_parts_of_a_book_have_their_place() {
    let neo = full();
    let (root, library) = library();
    let id = import(&neo, &library).books[0].id;
    let book = library.load(id).unwrap();
    assert_eq!(book.manifest.book.language, "it-IT");
    assert_eq!(book.manifest.book.author.as_deref(), Some("Ada Prova"));
    assert!(book.manifest.book.restart_numbering_by_part);
    let chapters = &book.manifest.chapters;
    let pages: Vec<_> = chapters
        .iter()
        .map(|c| (c.kind, c.title.as_deref()))
        .collect();
    assert_eq!(
        pages,
        [
            (ChapterKind::Dedication, None),
            (ChapterKind::Part, Some("Prima parte")),
            (ChapterKind::Chapter, Some("Il ponte")),
            (ChapterKind::Chapter, None),
            (ChapterKind::Contents, None),
        ]
    );
    let folder = root.path().join("books").join(id.to_string());
    let text = |file: &str| fs::read_to_string(folder.join(file)).unwrap();
    assert!(text(&chapters[2].file).contains("Elisa arrivò al *ponte*."));
    assert!(text(&chapters[2].file).contains("Pioveva \u{1f4a7}."));

    let bridge = NoteTarget::Chapter(chapters[2].id);
    let outline = book
        .document()
        .notes()
        .iter()
        .find(|note| note.target == bridge);
    let outline = outline.unwrap();
    assert_eq!(outline.role, NoteRole::Outline);
    assert_eq!(
        outline.body.visible_text(),
        "Elisa arriva.\nNessuno la aspetta."
    );

    // The oldest cut first, with the words the text has around it now.
    let darlings = book.document().darlings();
    let origin = darlings[0].origin.as_ref().unwrap();
    assert_eq!(darlings[0].body.visible_text(), "Un gatto.");
    assert_eq!(origin.chapter, chapters[2].id);
    assert!(origin.before.ends_with("arrivò al ponte."), "{origin:?}");
    assert!(origin.after.starts_with("\nNessuno la"), "{origin:?}");
    let origin = darlings[1].origin.as_ref().unwrap();
    assert_eq!(origin.title.as_deref(), Some("Il cane"));
    assert_eq!(
        (origin.before.as_str(), origin.after.as_str()),
        ("Poi ", "abbaiò")
    );

    // The first was taken at two in the night, which is still the day before.
    let history = library.snapshots(id).unwrap().snapshots;
    assert_eq!(history.len(), 2);
    let records = files_of(&folder);
    let mut records = records.values().map(|bytes| String::from_utf8_lossy(bytes));
    assert!(records.any(|text| text.contains("day = \"2026-09-30\"")));
    let kept = files_of(&folder.join("imported"));
    let names: BTreeSet<_> = kept
        .keys()
        .map(|path| path.strip_prefix(&folder).unwrap().to_str().unwrap())
        .collect();
    assert_eq!(
        names,
        BTreeSet::from([
            "imported/neo/book.json",
            "imported/neo/chapters/smarrita.html",
            "imported/neo/cover-1.png",
            "imported/neo/stickies.json",
        ])
    );
    let film = root
        .path()
        .join("imported/neo-book-film-cd34/chapters/c1.html");
    assert_eq!(fs::read_to_string(film).unwrap(), "<p>INT. NOTTE</p>");
}

#[test]
fn a_loose_card_is_a_file_with_its_kind_and_its_sketch() {
    let neo = full();
    let (root, library) = library();
    let id = import(&neo, &library).books[0].id;
    let folder = root.path().join("books").join(id.to_string());
    let mut cards: Vec<(String, String)> = files_of(&folder.join("loose"))
        .into_iter()
        .map(|(path, bytes)| {
            let name = path.file_name().unwrap().to_str().unwrap().to_owned();
            (String::from_utf8(bytes).unwrap(), name)
        })
        .collect();
    cards.sort_by_key(|(text, _)| text.split("order = ").nth(1).unwrap().to_owned());
    assert!(cards[0].0.contains("kind = \"section\""));
    assert!(
        fs::read_to_string(folder.join("sections").join(&cards[0].1))
            .unwrap()
            .contains("Un'idea")
    );
    assert!(cards[1].0.contains("Tolta di qui."));
    for part in [
        "kind = \"chapter\"",
        "title = \"Fuori\"",
        "page = \"unnumbered-chapter\"",
        "Capitolo messo via.",
    ] {
        assert!(cards[2].0.contains(part), "{part}: {}", cards[2].0);
    }

    // The Corkboard reads them: an idea, a section with words, a chapter.
    let book = library.load(id).unwrap();
    let loose = book.document().loose();
    let words: Vec<String> = loose.iter().map(LooseCard::reading_text).collect();
    let words: Vec<&str> = words.iter().map(|words| words.trim()).collect();
    assert_eq!(words, ["", "Tolta di qui.", "Capitolo messo via."]);
    let page = ChapterKind::UnnumberedChapter;
    let title = Some("Fuori".to_owned());
    assert_eq!(loose[2].kind, LooseKind::Chapter { title, page });
}

#[test]
fn a_second_import_changes_nothing() {
    let neo = full();
    let (root, library) = library();
    import(&neo, &library);
    let before = files_of(root.path());
    assert_eq!(neo.open().contents(&library).new_books, 0);
    let report = import(&neo, &library);
    assert!(report.books.is_empty());
    let known = |(_, reason): &&(String, SetAside)| *reason == SetAside::AlreadyHere;
    assert_eq!(report.set_aside.iter().filter(known).count(), 2);
    assert_eq!(files_of(root.path()), before);
}

#[test]
fn what_is_damaged_is_named_and_the_rest_arrives() {
    let neo = empty();
    neo.book("book-a-1", "", &["<p>Uno due</p>", "<p>tre</p>"]);
    fs::remove_file(neo.0.path().join("book-a-1/chapters/c2.html")).unwrap();
    for file in ["stickies.json", "darlings.json"] {
        neo.write(&format!("book-a-1/{file}"), "[{ rotto");
    }
    neo.write("book-a-1/notes.html", [0xff, 0xfe]);
    neo.json("book-b-2/book.json", &json!({ "title": "Vuoto\u{7}" }));
    let (_root, library) = library();
    let report = import(&neo, &library);
    assert_eq!(report.books[0].title, "Senza titolo");
    assert_eq!(
        report.books[0].remarks,
        [
            Remark::UnreadableFile("stickies.json".into()),
            Remark::MissingText {
                pages: vec!["2".into()]
            },
            Remark::UnreadableFile("notes.html".into()),
            Remark::UnreadableFile("darlings.json".into()),
        ]
    );
    assert_eq!(
        report.books[0].inventory.words,
        Tally { in_neo: 2, here: 2 }
    );
    assert_eq!(report.books[1].title, "Vuoto");
    assert_eq!(
        library
            .load(report.books[1].id)
            .unwrap()
            .manifest
            .chapters
            .len(),
        1
    );
}

#[test]
fn text_that_loses_its_look_is_kept_beside_the_book() {
    let neo = empty();
    let source = "<p>Uno <table><tr><td>due</td></tr></table></p>";
    neo.book("book-a-1", "A", &[source]);
    let (root, library) = library();
    let report = import(&neo, &library);
    assert_eq!(
        report.books[0].remarks,
        [Remark::KeptFormatting { texts: 1 }]
    );
    let words = report.books[0].inventory.words;
    assert_eq!(words.in_neo, words.here);
    let id = report.books[0].id.to_string();
    let kept = root
        .path()
        .join("books")
        .join(id)
        .join("imported/neo/chapters/c1.html");
    assert_eq!(fs::read_to_string(kept).unwrap(), source);
}

#[test]
fn only_a_library_of_neo_opens() {
    let neo = empty();
    let refused = |neo: &Neo| matches!(NeoLibrary::open(neo.0.path()), Err(Error::InvalidSource));
    assert!(refused(&neo));
    neo.json("library.json", &json!({ "songs": [] }));
    assert!(refused(&neo));
    // The folder of the author's documents, with the library inside.
    neo.book("NEO Library/book-a-1", "A", &["<p>Uno</p>"]);
    assert_eq!(neo.open().books.len(), 1);
}

#[cfg(unix)]
#[test]
fn links_in_the_source_are_never_followed() {
    let neo = empty();
    neo.book("book-a-1", "A", &["<p>Uno</p>"]);
    let outside = tempfile::tempdir().unwrap();
    fs::write(outside.path().join("secret.html"), "<p>segreto</p>").unwrap();
    let page = neo.0.path().join("book-a-1/chapters/c1.html");
    fs::remove_file(&page).unwrap();
    std::os::unix::fs::symlink(outside.path().join("secret.html"), &page).unwrap();
    std::os::unix::fs::symlink(outside.path(), neo.0.path().join("book-b-2")).unwrap();
    let (root, library) = library();
    let report = import(&neo, &library);
    assert_eq!(report.books.len(), 1);
    assert!(matches!(
        report.books[0].remarks[..],
        [Remark::MissingText { .. }]
    ));
    for (path, bytes) in files_of(root.path()) {
        assert!(
            !String::from_utf8_lossy(&bytes).contains("segreto"),
            "{path:?}"
        );
    }
}

#[test]
fn a_copy_of_the_library_keeps_what_was_imported() {
    let neo = full();
    let (root, library) = library();
    import(&neo, &library);
    let (other_root, other) = self::library();
    other.copy_books_from(&library).unwrap();
    let kept = |root: &Path| -> Vec<Vec<u8>> {
        let files = files_of(&root.join("imported"));
        files.into_values().collect()
    };
    assert!(!kept(root.path()).is_empty());
    assert_eq!(kept(other_root.path()), kept(root.path()));
}

#[test]
fn the_goals_and_the_words_of_each_day_arrive() {
    let neo = full();
    let (root, library) = library();
    let report = import(&neo, &library);
    let id = report.books[0].id;
    let first = CutDate::new(2026, 10, 1).unwrap();
    assert_eq!(library.book_goal(id).unwrap(), Some(50_000));
    assert_eq!(
        library.day_words(id).unwrap(),
        BTreeMap::from([(first, 12)])
    );
    assert_eq!(library.daily_goal().unwrap(), Some(500));
    assert_eq!(report.daily_goal, Some(DailyGoal::Taken(500)));
    let progress = |id: uuid::Uuid| root.path().join(format!("books/{id}/progress"));
    // Not under the device: two that import into a shared library write one file.
    assert!(progress(id).join("6e656f00.toml").is_file());
    assert!(!progress(report.books[1].id).exists());

    // A second import adds nothing to the days and does not ask about the same goal.
    let again = import(&neo, &library);
    assert_eq!(again.daily_goal, None);
    assert_eq!(library.day_words(id).unwrap()[&first], 12);
    library.set_daily_goal(Some(900)).unwrap();
    assert_eq!(import(&neo, &library).daily_goal, Some(DailyGoal::Kept));
    assert_eq!(library.daily_goal().unwrap(), Some(900));
}

#[test]
fn goals_in_characters_are_kept_and_not_used() {
    let neo = empty();
    neo.json(
        "library.json",
        &json!({ "shelves": [], "countUnit": "chars", "dailyGoal": 2000 }),
    );
    neo.json(
        "book-a-1/book.json",
        &json!({ "title": "Uno", "chapterOrder": ["c1"], "wordGoal": 100_000,
                 "dailyCounts": { "2026-10-01": { "start": 0, "end": 900 } } }),
    );
    neo.write("book-a-1/chapters/c1.html", "<p>Elisa.</p>");
    let (root, library) = library();
    let report = import(&neo, &library);
    let id = report.books[0].id;
    assert_eq!(report.books[0].remarks, [Remark::GoalsInCharacters]);
    assert_eq!(report.daily_goal, Some(DailyGoal::Kept));
    assert_eq!(library.daily_goal().unwrap(), None);
    assert_eq!(library.book_goal(id).unwrap(), None);
    assert!(library.day_words(id).unwrap().is_empty());
    let kept = root
        .path()
        .join(format!("books/{id}/imported/neo/book.json"));
    assert!(fs::read_to_string(kept).unwrap().contains("dailyCounts"));
}

#[test]
fn an_import_that_stops_goes_on_the_next_time() {
    let neo = full();
    let (_root, library) = library();
    let source = neo.open();
    let mut stop_after_one = |at: Progress| match at.book {
        0 => ControlFlow::Continue(()),
        _ => ControlFlow::Break(()),
    };
    let report = library.import_from_neo(&source, &OPTIONS, &mut stop_after_one);
    let report = report.unwrap();
    assert!(report.is_stopped);
    assert_eq!(report.books.len(), 1);
    let report = import(&neo, &library);
    assert!(!report.is_stopped);
    assert_eq!(report.books[0].title, "Il diario");
    assert_eq!(library.list().unwrap().books.len(), 2);
}

/// Text and lists as no version of NEO should write them, and an old one may have.
#[test]
fn a_strange_book_arrives_all_the_same() {
    let neo = empty();
    let order = ["c1", "c2", "c3", "t1", "t2"];
    neo.json(
        "book-a-1/book.json",
        &json!({
            "title": "Uno\ndue \u{fffc}", "author": 7, "chapterOrder": order,
            "chapterTitles": { "c1": "Riga\nrotta\t\u{0}", "c2": ["no"] },
            "chapterKinds": { "t1": "contents", "t2": "contents", "c3": "part", "c2": "nuovo" },
            "chapterNotes": { "c1": "a\u{fffc}b\r\nc", "gone": "di nessuno" },
            "sectionNotes": {
                "c1": [{ "id": "s", "text": "uno" }, { "id": "s", "text": "due" }, 4],
                "c2": [{ "id": "s", "text": "tre" }]
            },
            "looseCards": [{ "id": "l", "text": "x" }, { "id": "l", "html": "<p>y</p>" }, {}],
            "dailyCounts": [], "wordGoal": "molte"
        }),
    );
    let texts = [
        "<p data-sec-id=\"s\">a\u{0}\u{fffc}\r\nb<b> c </b><i><b></b></i></p>\
         <p>*** {#s-1} [x]{.flush} ^[no]</p><p>***</p><p>+++</p><p>``` litrpg</p>",
        "<p class=\"poetry\"><i> <b> z </b></i></p><p class=\"litrpg\">```</p>\
         <p><span class=\"ph-mark\" data-sid=\"r\">x</span><span class=\"ph-mark\" data-sid=\"r\">x</span></p>",
        "<p><b>Parte</b></p><p>altro</p>",
        "<p>Indice a mano</p>",
        "senza paragrafo <b>aperto",
    ];
    for (name, text) in order.iter().zip(texts) {
        neo.write(&format!("book-a-1/chapters/{name}.html"), text);
    }
    neo.json(
        "book-a-1/stickies.json",
        &json!([{ "id": "r", "text": "a\n]b\"" }, { "id": "r", "text": "due" }, null]),
    );
    neo.json(
        "book-a-1/darlings.json",
        &json!([
            { "id": "d", "html": "", "date": "ieri" },
            { "id": "d", "html": "<p>***</p>", "chapterId": "c1", "anchorPrefix": "\u{0}\n" },
            { "text": "t", "chapterLabel": "", "date": "2026-02-31T00:00:00.000Z" }
        ]),
    );
    let past = "book-a-1/snapshots/20261002T100000Z-r-1-6-bbbb";
    neo.write(&format!("{past}/c1.html"), texts[0]);
    neo.json(
        &format!("{past}/snapshot.json"),
        &json!({ "at": 5, "title": "\u{1}", "chapterOrder": ["c1", "c1", "t1", "t2"],
                 "chapterKinds": { "t1": "contents", "t2": "contents" } }),
    );
    let (_root, library) = library();
    let report = import(&neo, &library);
    assert_eq!(report.set_aside, []);
    let inventory = &report.books[0].inventory;
    assert!(inventory.matches(), "{inventory:?}");
    let id = report.books[0].id;
    let book = library.load(id).unwrap();
    assert_eq!(book.document().darlings().len(), 3);
    let snapshots = library.snapshots(id).unwrap().snapshots;
    assert!(library.read_snapshot(id, &snapshots[0].id).is_ok());
}
