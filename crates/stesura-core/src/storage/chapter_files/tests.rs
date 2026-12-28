//! A screenplay on disk: its two files, and every operation that writes them (SCR-01,
//! STO-01 to STO-05, STO-09).

use crate::calendar::{parse_day, Moment};
use crate::document::model::{Block, SectionMark};
use crate::fountain;
use crate::manuscript::{Manuscript, Position};
use crate::storage::{
    journal_fault as fault, BookFormat, ChapterKind, ChapterMetadataChange, ChapterReplacement,
    Library, OpenedBook, RecoveryOutcome, SnapshotKind,
};
use crate::Error;
use std::fs;
use std::path::PathBuf;
use uuid::Uuid;

const TEXT: &str = "Title: Low Tide\nAuthor: Synthetic Author\n\n\
    EXT. HARBOUR - DAY\n\nBoats. [[weather?]]\n\nELIO\nWe are late.\n\nINT. FERRY - NIGHT\n\nDark.\n";

fn moment(seconds: i64) -> Moment {
    let day = parse_day("2026-12-28").unwrap();
    Moment { seconds, day }
}

fn script() -> (tempfile::TempDir, Library, OpenedBook) {
    let root = tempfile::tempdir().unwrap();
    let library = Library::open(root.path()).unwrap();
    let body = fountain::parse(TEXT);
    let id = library
        .create_screenplay(&body, "Low Tide", None, "en")
        .unwrap();
    let book = library.load(id).unwrap();
    (root, library, book)
}

fn files(library: &Library, book: &OpenedBook) -> [PathBuf; 2] {
    let folder = library.book_folder(book.manifest.book.id);
    [
        folder.join(&book.manifest.chapters[0].file),
        folder.join("script.toml"),
    ]
}

fn scenes(book: &OpenedBook) -> Vec<Uuid> {
    let chapter = book.document().chapters().next().unwrap();
    let marks = chapter.body().sections();
    marks
        .filter_map(|mark| match mark {
            SectionMark::Marked(id) => Some(id.uuid()),
            SectionMark::Unmarked => None,
        })
        .collect()
}

/// Types `text` at the start of the last paragraph and saves.
fn typed(library: &Library, book: &mut OpenedBook, text: &str) {
    let mut manuscript = Manuscript::from_book(book).unwrap();
    let chapter = &manuscript.chapters()[0];
    let at = Position {
        chapter: chapter.id(),
        offset: chapter.body().offsets().len() - "Dark.".len(),
    };
    manuscript.replace(at, at, text).unwrap();
    library.save_manuscript(book, &manuscript).unwrap();
}

#[test]
fn a_new_screenplay_is_a_fountain_file_that_any_application_reads() {
    let (_root, library, book) = script();
    assert_eq!(book.manifest.book.format, BookFormat::Screenplay);
    assert_eq!(book.manifest.chapters[0].kind, ChapterKind::Screenplay);
    let [text, index] = files(&library, &book);
    assert!(text.to_str().unwrap().ends_with(".fountain"));
    let text = fs::read_to_string(text).unwrap();
    assert!(text.starts_with("Title: Low Tide\n"), "{text}");
    assert!(!text.contains("[[#"), "{text}");
    assert!(fs::read_to_string(index).unwrap().contains("weather?"));
    library.verify_baseline(&book).unwrap();
}

#[test]
fn a_save_gives_scenes_an_identity_that_a_new_load_finds_again() {
    let (_root, library, mut book) = script();
    typed(&library, &mut book, "Very d");
    let known = scenes(&book);
    assert_eq!(known.len(), 2);
    let loaded = library.load(book.manifest.book.id).unwrap();
    assert_eq!(scenes(&loaded), known);
    assert_eq!(loaded.document(), book.document());
    library.verify_baseline(&book).unwrap();
}

#[test]
fn the_text_another_application_changed_keeps_the_identity_of_its_scenes() {
    let (_root, library, mut book) = script();
    typed(&library, &mut book, "Very d");
    let known = scenes(&book);
    let [text, index] = files(&library, &book);
    let source = fs::read_to_string(&text).unwrap();
    let changed = source.replace("INT. FERRY", "EXT. MARKET - DAY\n\nCrowd.\n\nINT. FERRY");
    fs::write(&text, changed).unwrap();
    let loaded = library.load(book.manifest.book.id).unwrap();
    assert_eq!(scenes(&loaded), known);
    // Without the file the text is all there, with scenes that have no identity yet.
    fs::remove_file(&index).unwrap();
    let mut loaded = library.load(book.manifest.book.id).unwrap();
    assert!(scenes(&loaded).is_empty());
    typed(&library, &mut loaded, "x");
    assert_eq!(scenes(&loaded).len(), 3);
    assert!(index.exists());
}

#[test]
fn an_index_this_build_cannot_read_is_never_overwritten() {
    let (_root, library, book) = script();
    let [_, index] = files(&library, &book);
    for damaged in ["schema_version = 9\n", "not toml ["] {
        fs::write(&index, damaged).unwrap();
        let read = library.load(book.manifest.book.id);
        assert!(matches!(read, Err(Error::InvalidBook)), "{damaged}");
        assert_eq!(fs::read_to_string(&index).unwrap(), damaged);
    }
}

#[test]
fn an_interrupted_save_of_both_files_is_completed() {
    // Staged, then staged and published for each of the two files.
    for stop in 1..=5 {
        let (_root, library, mut book) = script();
        let id = book.manifest.book.id;
        let mut manuscript = Manuscript::from_book(&book).unwrap();
        let chapter = manuscript.chapters()[0].id();
        let at = Position { chapter, offset: 0 };
        manuscript.replace(at, at, "The ").unwrap();
        fault::fail_at(stop);
        let result = library.save_manuscript(&mut book, &manuscript);
        assert!(matches!(result, Err(Error::Io(_))), "stop {stop}");
        let outcome = library.recover_pending(id).unwrap();
        assert_eq!(outcome, RecoveryOutcome::Replayed, "stop {stop}");
        let loaded = library.load(id).unwrap();
        assert_eq!(scenes(&loaded).len(), 2, "stop {stop}");
        let [text, _] = files(&library, &loaded);
        assert!(fs::read_to_string(text).unwrap().contains("The Low Tide"));
    }
}

#[test]
fn a_snapshot_brings_back_the_text_with_its_identities() {
    let (_root, library, mut book) = script();
    typed(&library, &mut book, "Very d");
    let id = book.manifest.book.id;
    let before = book.document().clone();
    library
        .take_snapshot(&book, SnapshotKind::Manual, moment(100))
        .unwrap();
    typed(&library, &mut book, "gone ");
    let taken = library.snapshots(id).unwrap().snapshots[0].id.clone();
    let snapshot = library.read_snapshot(id, &taken).unwrap();
    assert!(snapshot.is_whole());
    let change = ChapterReplacement::whole_book(&book, &snapshot).unwrap();
    change.apply(&library, &mut book).unwrap();
    assert_eq!(book.document(), &before);
    assert_eq!(library.load(id).unwrap().document(), &before);
    change.revert(&library, &mut book).unwrap();
    let text = book
        .document()
        .chapters()
        .next()
        .unwrap()
        .body()
        .visible_text();
    assert!(text.contains("gone "));
    library.verify_baseline(&book).unwrap();
}

#[test]
fn what_could_not_be_saved_is_kept_as_fountain() {
    let (_root, library, book) = script();
    let mut manuscript = Manuscript::from_book(&book).unwrap();
    let chapter = manuscript.chapters()[0].id();
    let at = Position { chapter, offset: 0 };
    manuscript.replace(at, at, "Unsaved ").unwrap();
    let copies = library.retain_unsaved(&book, &manuscript).unwrap();
    let text = library
        .read_retained(book.manifest.book.id, &copies[0])
        .unwrap();
    assert!(text.contains("Unsaved Low Tide"), "{text}");
}

#[test]
fn a_screenplay_stays_the_only_page_of_its_book() {
    let (_root, library, mut book) = script();
    let id = book.manifest.chapters[0].id;
    let refused = |error| matches!(error, Error::InvalidStructuralEdit);
    assert!(refused(
        library.append_chapter(&mut book, None, "x").unwrap_err()
    ));
    assert!(refused(
        library.split_chapter(&mut book, id, 3).unwrap_err()
    ));
    assert!(refused(library.delete_chapter(&mut book, id).unwrap_err()));
    assert!(refused(
        ChapterMetadataChange::place(&book, id, ChapterKind::Chapter, 0).unwrap_err()
    ));
    let mut novel = library.create("Novel", "en").unwrap();
    let page = novel.manifest.chapters[0].id;
    assert!(refused(
        ChapterMetadataChange::place(&novel, page, ChapterKind::Screenplay, 0).unwrap_err()
    ));
    let mut manifest = novel.manifest.clone();
    manifest.book.format = BookFormat::Screenplay;
    assert!(manifest.validate().is_err());
    // A scene break and a stanza have no place in it.
    let body = novel.document().chapters().next().unwrap().body().clone();
    assert!(matches!(body.blocks(), [Block::Paragraph(_)]));
    library.save(&mut novel, "Prose.").unwrap();
    let body = novel.document().chapters().next().unwrap().body().clone();
    let made = library
        .create_screenplay(&body, "From prose", None, "en")
        .unwrap();
    assert!(scenes(&library.load(made).unwrap()).is_empty());
}
