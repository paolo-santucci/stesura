use super::fault;
use super::merge_change::{build_split, ChapterSource, ManifestSource};
use super::*;
use crate::manuscript::{Manuscript, Position};
use crate::markdown::serialise_chapter;
use crate::storage::book_file::BookFile;
use crate::storage::tests::snapshot;
use std::time::SystemTime;

/// The three-chapter fixture book ("one", "two" titled, "three"), freshly
/// loaded so that its baseline describes the disk.
fn loaded() -> (tempfile::TempDir, Library, OpenedBook) {
    let (root, library, book) = super::tests::fixture();
    let book = library.load(book.manifest.book.id).unwrap();
    (root, library, book)
}

fn book_dir(library: &Library, book: &OpenedBook) -> PathBuf {
    library.books.join(book.manifest.book.id.to_string())
}

fn modified(path: &Path) -> SystemTime {
    fs::metadata(path).unwrap().modified().unwrap()
}

fn chapter_ids(book: &OpenedBook) -> Vec<Uuid> {
    book.manifest.chapters.iter().map(|c| c.id).collect()
}

#[test]
fn save_document_writes_only_changed_files_and_refreshes_the_baseline() {
    let (_root, library, mut book) = loaded();
    let id = book.manifest.book.id;
    let ids = chapter_ids(&book);
    let dir = book_dir(&library, &book);
    let untouched = [
        library.chapter_path(id, ids[0]).unwrap(),
        library.chapter_path(id, ids[2]).unwrap(),
        dir.join("book.toml"),
    ];
    let stamps: Vec<_> = untouched.iter().map(|path| modified(path)).collect();

    let mut next = book.document().clone();
    next.chapter_mut(ids[1])
        .unwrap()
        .replace(0..3, "due")
        .unwrap();
    library.save_document(&mut book, &next).unwrap();

    let expected = serialise_chapter(next.chapters().nth(1).unwrap());
    let edited = library.chapter_path(id, ids[1]).unwrap();
    assert_eq!(fs::read_to_string(edited).unwrap(), expected);
    let after: Vec<_> = untouched.iter().map(|path| modified(path)).collect();
    assert_eq!(after, stamps);
    assert!(!library.has_pending_save(id).unwrap());
    book.baseline.verify(&dir).unwrap();
    assert_eq!(
        book.baseline.text(BookFile::Chapter(ids[1])),
        Some(expected.as_str())
    );
    assert_eq!(book.document(), &next);
    assert_eq!(book.chapter_prose(ids[1]).unwrap(), "due");

    // The refreshed handle can save again, and an unchanged document is a no-op.
    let same = book.document().clone();
    library.save_document(&mut book, &same).unwrap();
    next.chapter_mut(ids[2])
        .unwrap()
        .replace(0..5, "tre")
        .unwrap();
    library.save_document(&mut book, &next).unwrap();
    assert_eq!(
        library.load(id).unwrap().chapter_prose(ids[2]).unwrap(),
        "tre"
    );
}

#[test]
fn failed_save_leaves_the_baseline_and_the_document_unchanged() {
    let (_root, library, mut book) = loaded();
    let id = book.manifest.book.id;
    let ids = chapter_ids(&book);
    let dir = book_dir(&library, &book);
    let old_text = book
        .baseline
        .text(BookFile::Chapter(ids[1]))
        .unwrap()
        .to_owned();
    let old_document = book.document().clone();
    let mut next = book.document().clone();
    next.chapter_mut(ids[1])
        .unwrap()
        .replace(0..3, "due")
        .unwrap();

    // Fails right after the intent is staged: nothing has been published.
    fault::fail_at(1);
    let result = library.save_document(&mut book, &next);
    assert!(matches!(result, Err(Error::Io(_))), "{result:?}");
    assert_eq!(book.document(), &old_document);
    assert_eq!(
        book.baseline.text(BookFile::Chapter(ids[1])),
        Some(old_text.as_str())
    );
    book.baseline.verify(&dir).unwrap();
    assert!(library.has_pending_save(id).unwrap());
    assert_eq!(
        library.recover_pending(id).unwrap(),
        RecoveryOutcome::Replayed
    );
    assert_eq!(
        library.load(id).unwrap().chapter_prose(ids[1]).unwrap(),
        "due"
    );
}

#[test]
fn split_in_a_plain_chapter_creates_the_second_chapter_and_conserves_text() {
    let (_root, library, mut book) = loaded();
    let id = book.manifest.book.id;
    let ids = chapter_ids(&book);
    let dir = book_dir(&library, &book);

    let new_id = library.split_chapter(&mut book, ids[0], 1).unwrap();

    let saved = library.load(id).unwrap();
    assert_eq!(saved.manifest, book.manifest);
    assert_eq!(saved.manifest.chapters.len(), 4);
    assert_eq!(saved.manifest.chapters[0].id, ids[0]);
    assert_eq!(saved.manifest.chapters[1].id, new_id);
    assert_eq!(saved.manifest.chapters[1].title, None);
    assert_eq!(saved.chapter_prose(ids[0]).unwrap(), "o");
    assert_eq!(saved.chapter_prose(new_id).unwrap(), "ne");
    assert_eq!(saved.chapter_prose(ids[1]).unwrap(), "two");
    book.baseline.verify(&dir).unwrap();
    assert_eq!(book.document().chapters().count(), 4);

    // The same handle keeps working without a reload.
    let third = library.split_chapter(&mut book, new_id, 1).unwrap();
    assert_eq!(book.manifest.chapters.len(), 5);
    assert_eq!(book.chapter_prose(new_id).unwrap(), "n");
    assert_eq!(book.chapter_prose(third).unwrap(), "e");
    assert!(!library.has_pending_save(id).unwrap());
}

#[test]
fn merge_joins_with_the_virtual_newline_and_detaches_the_second_chapter() {
    let (_root, library, mut book) = loaded();
    let id = book.manifest.book.id;
    let ids = chapter_ids(&book);
    let dir = book_dir(&library, &book);

    library.merge_chapters(&mut book, ids[1], ids[2]).unwrap();

    let saved = library.load(id).unwrap();
    assert_eq!(saved.manifest, book.manifest);
    assert_eq!(saved.manifest.chapters.len(), 2);
    assert_eq!(saved.manifest.chapters[1].id, ids[1]);
    assert_eq!(saved.manifest.chapters[1].title.as_deref(), Some("Two"));
    let merged = saved.document().chapters().nth(1).unwrap();
    assert_eq!(merged.body().visible_text(), "two\nthree");
    let detached = library.chapter_path(id, ids[2]).unwrap();
    assert_eq!(regular_text(&detached).unwrap(), "three");
    book.baseline.verify(&dir).unwrap();
    assert_eq!(book.document().chapters().count(), 2);
    assert_eq!(
        book.document()
            .chapters()
            .nth(1)
            .unwrap()
            .body()
            .visible_text(),
        "two\nthree"
    );
}

#[test]
fn tampered_split_intent_on_disk_is_corrupt_and_kept() {
    let (_root, library, book) = loaded();
    let id = book.manifest.book.id;
    let ids = chapter_ids(&book);
    let dir = book_dir(&library, &book);
    let manifest = ManifestSource {
        manifest: &book.manifest,
        text: book.baseline.text(BookFile::Manifest).unwrap(),
    };
    let chapter = ChapterSource {
        chapter: book.document().chapters().next().unwrap(),
        text: book.baseline.text(BookFile::Chapter(ids[0])).unwrap(),
    };
    let mut intent = build_split(manifest, chapter, 1, Uuid::new_v4()).unwrap();
    // Structurally valid, but the halves no longer conserve the text.
    intent.writes[1].after = Some("lost".into());
    intent.stage(&dir).unwrap();
    let staged = fs::read(dir.join(JOURNAL_NAME)).unwrap();
    let before = snapshot(&dir);

    let result = library.recover_pending(id);
    assert!(matches!(result, Err(Error::CorruptJournal)), "{result:?}");
    assert_eq!(snapshot(&dir), before);
    assert_eq!(fs::read(dir.join(JOURNAL_NAME)).unwrap(), staged);
}

#[test]
fn apply_intent_refuses_an_intent_whose_kind_does_not_match_its_writes() {
    let (_root, library, mut book) = loaded();
    let id = book.manifest.book.id;
    let ids = chapter_ids(&book);
    let dir = book_dir(&library, &book);
    let manifest = ManifestSource {
        manifest: &book.manifest,
        text: book.baseline.text(BookFile::Manifest).unwrap(),
    };
    let chapter = ChapterSource {
        chapter: book.document().chapters().next().unwrap(),
        text: book.baseline.text(BookFile::Chapter(ids[0])).unwrap(),
    };
    let mut intent = build_split(manifest, chapter, 1, Uuid::new_v4()).unwrap();
    intent.operation = record::OperationKind::Merge;
    let before = snapshot(&dir);

    let result = library.apply_intent(id, &mut book.baseline, &intent);
    assert!(matches!(result, Err(Error::CorruptJournal)), "{result:?}");
    assert_eq!(snapshot(&dir), before);
    assert!(!library.has_pending_save(id).unwrap());
}

#[test]
fn save_manuscript_writes_only_the_edited_plain_chapter() {
    let (_root, library, mut book) = loaded();
    let id = book.manifest.book.id;
    let ids = chapter_ids(&book);
    let dir = book_dir(&library, &book);
    let untouched = [
        library.chapter_path(id, ids[0]).unwrap(),
        library.chapter_path(id, ids[2]).unwrap(),
        dir.join("book.toml"),
    ];
    let stamps: Vec<_> = untouched.iter().map(|path| modified(path)).collect();

    let mut manuscript = Manuscript::from_book(&book).unwrap();
    let at = |chapter, offset| Position { chapter, offset };
    manuscript
        .replace(at(ids[1], 1), at(ids[1], 1), "X")
        .unwrap();
    library.save_manuscript(&mut book, &manuscript).unwrap();

    let edited = library.chapter_path(id, ids[1]).unwrap();
    assert_eq!(fs::read_to_string(edited).unwrap(), "tXwo");
    let after: Vec<_> = untouched.iter().map(|path| modified(path)).collect();
    assert_eq!(after, stamps);
    book.baseline.verify(&dir).unwrap();
    assert!(!library.has_pending_save(id).unwrap());

    // A second save on the same handle sees the refreshed state.
    let mut again = Manuscript::from_book(&book).unwrap();
    again.replace(at(ids[2], 0), at(ids[2], 0), "Y").unwrap();
    library.save_manuscript(&mut book, &again).unwrap();
    let saved = library.load(id).unwrap();
    assert_eq!(saved.chapter_prose(ids[1]).unwrap(), "tXwo");
    assert_eq!(saved.chapter_prose(ids[2]).unwrap(), "Ythree");
}

#[test]
fn an_item_added_after_loading_blocks_a_text_save_before_any_write() {
    for folder in ["sections", "notes", "darlings", "loose"] {
        let (_root, library, mut book) = loaded();
        let ids = chapter_ids(&book);
        let dir = book_dir(&library, &book);
        fs::create_dir(dir.join(folder)).unwrap();
        fs::write(
            dir.join(folder).join(format!("{}.md", Uuid::new_v4())),
            "sync",
        )
        .unwrap();
        let before = snapshot(&dir);

        let mut next = book.document().clone();
        next.chapter_mut(ids[1])
            .unwrap()
            .replace(0..3, "due")
            .unwrap();
        let error = library.save_document(&mut book, &next).unwrap_err();

        assert!(
            matches!(error, Error::ExternalChange),
            "{folder}: {error:?}"
        );
        assert_eq!(snapshot(&dir), before, "{folder}");
    }
}

#[test]
fn a_foreign_folder_in_a_book_is_never_read_modified_or_deleted() {
    let (_root, library, book) = loaded();
    let id = book.manifest.book.id;
    let ids = chapter_ids(&book);
    let dir = book_dir(&library, &book);
    let foreign = dir.join(["lo", "ose"].concat());
    fs::create_dir(&foreign).unwrap();
    fs::write(foreign.join("sentinel.md"), "keep \u{1f331}").unwrap();
    fs::write(foreign.join("not-utf8.bin"), [0xff, 0xfe]).unwrap();
    let before = snapshot(&foreign);
    // The snapshot helper follows links, so the dangling one is checked apart.
    std::os::unix::fs::symlink("missing-target", foreign.join("link")).unwrap();

    // Load, text save, split, merge, append and delete all leave it alone.
    let mut book = library.load(id).unwrap();
    let mut next = book.document().clone();
    next.chapter_mut(ids[1])
        .unwrap()
        .replace(0..3, "due")
        .unwrap();
    library.save_document(&mut book, &next).unwrap();
    let new_id = library.split_chapter(&mut book, ids[0], 1).unwrap();
    library.merge_chapters(&mut book, ids[0], new_id).unwrap();
    library.append_chapter(&mut book, None, "four").unwrap();
    let book = library.load(id).unwrap();
    assert!(book.manifest.chapters.len() >= 4);

    assert_eq!(
        fs::read_link(foreign.join("link")).unwrap(),
        PathBuf::from("missing-target")
    );
    fs::remove_file(foreign.join("link")).unwrap();
    assert_eq!(snapshot(&foreign), before);
}
