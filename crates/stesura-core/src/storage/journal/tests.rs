use super::lock::LOCK_NAME;
use super::record::{FileWrite, Intent as Record, OperationKind};
use super::*;
use crate::manuscript::Manuscript;
use crate::storage::tests::snapshot;
use crate::storage::{ChapterDeletion, ChapterMetadataChange};

pub(super) fn fixture() -> (tempfile::TempDir, Library, OpenedBook) {
    let root = tempfile::tempdir().unwrap();
    let library = Library::open(root.path()).unwrap();
    let mut book = library.create("Journal", "it-IT").unwrap();
    library.save(&mut book, "one").unwrap();
    library
        .append_chapter(&mut book, Some("Two"), "two")
        .unwrap();
    library.append_chapter(&mut book, None, "three").unwrap();
    // The legacy mutators above leave the baseline stale; the operations
    // switched to the generalised journal verify it, so start from a load.
    let book = library.load(book.manifest.book.id).unwrap();
    (root, library, book)
}

/// A text intent over the first two chapters of the fixture book, "one" to
/// "È" and "two" to "🌱".
pub(super) fn intent(book: &OpenedBook) -> Record {
    let write = |index: usize, before: &str, after: &str| FileWrite {
        file: BookFile::Chapter(book.manifest.chapters[index].id),
        before: Some(before.into()),
        after: Some(after.into()),
    };
    Record::new(
        OperationKind::Text,
        vec![write(0, "one", "È"), write(1, "two", "🌱")],
    )
}

fn book_dir(library: &Library, book: &OpenedBook) -> PathBuf {
    library.books.join(book.manifest.book.id.to_string())
}

#[test]
fn split_preserves_identity_order_and_unicode() {
    let (_root, library, mut book) = fixture();
    let id = book.manifest.book.id;
    let first = book.manifest.chapters[0].id;
    let second = book.manifest.chapters[1].id;
    library
        .set_chapter_title(&mut book, first, Some("Original"))
        .unwrap();
    library
        .save_chapter(&mut book, first, "È🌱\n fine")
        .unwrap();
    // The legacy mutators leave the baseline stale; split verifies it.
    let mut book = library.load(id).unwrap();
    assert!(matches!(
        library.split_chapter(&mut book, first, 99),
        Err(Error::InvalidLocation)
    ));
    assert!(!library.has_pending_save(id).unwrap());
    let new_id = library.split_chapter(&mut book, first, 2).unwrap();
    let saved = library.load(id).unwrap();
    assert_eq!(saved.manifest, book.manifest);
    assert_eq!(saved.manifest.chapters[0].id, first);
    assert_eq!(
        saved.manifest.chapters[0].title.as_deref(),
        Some("Original")
    );
    assert_eq!(saved.manifest.chapters[1].id, new_id);
    assert_eq!(saved.manifest.chapters[1].title, None);
    assert_eq!(saved.manifest.chapters[2].id, second);
    assert_eq!(saved.chapter_prose(first).unwrap(), "È🌱");
    assert_eq!(saved.chapter_prose(new_id).unwrap(), "\n fine");
    assert_eq!(saved.chapter_prose(second).unwrap(), "two");
    assert!(!library.has_pending_save(id).unwrap());
}

#[test]
fn merge_preserves_prose_identity_and_detached_source() {
    let (_root, library, mut book) = fixture();
    let id = book.manifest.book.id;
    let first = book.manifest.chapters[0].id;
    let second = book.manifest.chapters[1].id;
    let third = book.manifest.chapters[2].id;
    library.save_chapter(&mut book, second, "È🌱").unwrap();
    library.save_chapter(&mut book, third, "\n fine").unwrap();
    // The legacy mutators leave the baseline stale; merge verifies it.
    let mut book = library.load(id).unwrap();
    assert!(matches!(
        library.merge_chapters(&mut book, first, third),
        Err(Error::InvalidStructuralEdit)
    ));
    assert!(matches!(
        library.merge_chapters(&mut book, first, second),
        Err(Error::InvalidStructuralEdit)
    ));
    assert!(!library.has_pending_save(id).unwrap());
    library.merge_chapters(&mut book, second, third).unwrap();
    let saved = library.load(id).unwrap();
    assert_eq!(saved.manifest, book.manifest);
    assert_eq!(saved.manifest.chapters.len(), 2);
    assert_eq!(saved.manifest.chapters[1].id, second);
    assert_eq!(saved.manifest.chapters[1].title.as_deref(), Some("Two"));
    // The merged text is the left text, the virtual newline, then the right
    // text (legacy merge concatenated the two without a separator).
    assert_eq!(saved.chapter_prose(second).unwrap(), "È🌱\n\n fine");
    assert_eq!(saved.chapter_prose(first).unwrap(), "one");
    assert!(matches!(
        saved.chapter_prose(third),
        Err(Error::InvalidLocation)
    ));
    let detached = library.chapter_path(id, third).unwrap();
    assert_eq!(
        regular_text(&detached).unwrap(),
        crate::markdown::encode("\n fine").unwrap()
    );
}

#[test]
fn refused_structural_requests_report_their_cause_and_write_nothing() {
    let (_root, library, mut book) = fixture();
    let id = book.manifest.book.id;
    let [first, second, third] = [0, 1, 2].map(|index| book.manifest.chapters[index].id);
    let unknown = Uuid::new_v4();
    let before = snapshot(&book_dir(&library, &book));

    // `first` and `third` are not adjacent; `second` is titled.
    for (retained, removed) in [(first, third), (first, second)] {
        assert!(matches!(
            ChapterMerge::prepare(&book, retained, removed),
            Err(Error::InvalidStructuralEdit)
        ));
        assert!(matches!(
            library.merge_chapters(&mut book, retained, removed),
            Err(Error::InvalidStructuralEdit)
        ));
    }
    assert!(matches!(
        ChapterDeletion::prepare(&book, unknown),
        Err(Error::InvalidLocation)
    ));
    assert!(matches!(
        library.delete_chapter(&mut book, unknown),
        Err(Error::InvalidLocation)
    ));
    assert!(matches!(
        ChapterMetadataChange::rename(&book, unknown, None),
        Err(Error::InvalidLocation)
    ));
    assert!(matches!(
        ChapterMetadataChange::reorder(&book, first, 3),
        Err(Error::InvalidLocation)
    ));
    assert!(matches!(
        library.move_chapter(&mut book, first, 3),
        Err(Error::InvalidLocation)
    ));
    assert!(matches!(
        ChapterSplit::prepare(&book, first, 4),
        Err(Error::InvalidLocation)
    ));
    assert!(matches!(
        library.split_chapter(&mut book, first, 4),
        Err(Error::InvalidLocation)
    ));
    assert!(matches!(
        ChapterMetadataChange::rename(&book, first, Some("a\u{7}b")),
        Err(Error::InvalidTitle)
    ));
    assert!(matches!(
        library.append_chapter(&mut book, Some("a\u{7}b"), ""),
        Err(Error::InvalidTitle)
    ));
    let fewer = Manuscript::new(
        Manuscript::from_book(&book).unwrap().chapters()[..1]
            .iter()
            .map(|chapter| crate::document::model::ChapterDocument::clone(chapter))
            .collect(),
    )
    .unwrap();
    assert!(matches!(
        library.save_manuscript(&mut book, &fewer),
        Err(Error::InvalidStructuralEdit)
    ));
    assert_eq!(snapshot(&book_dir(&library, &book)), before);
    assert!(!library.has_pending_save(id).unwrap());

    let mut single = library.create("Single", "en").unwrap();
    let only = single.manifest.chapters[0].id;
    assert!(matches!(
        ChapterDeletion::prepare(&single, only),
        Err(Error::InvalidStructuralEdit)
    ));
    assert!(matches!(
        library.delete_chapter(&mut single, only),
        Err(Error::InvalidStructuralEdit)
    ));
}

#[test]
fn ordinary_save_and_structural_operations_refuse_pending_intent() {
    let (_root, library, mut book) = fixture();
    let id = book.manifest.book.id;
    let first = book.manifest.chapters[0].id;
    intent(&book).stage(&book_dir(&library, &book)).unwrap();
    assert!(matches!(
        library.save_chapter(&mut book, first, "local"),
        Err(Error::RecoveryRequired)
    ));
    assert!(matches!(
        library.set_chapter_title(&mut book, first, Some("New")),
        Err(Error::RecoveryRequired)
    ));
    assert!(matches!(
        library.move_chapter(&mut book, first, 1),
        Err(Error::RecoveryRequired)
    ));
    assert!(matches!(
        library.append_chapter(&mut book, None, "new"),
        Err(Error::RecoveryRequired)
    ));
    assert!(library.has_pending_save(id).unwrap());
}

/// EC-25: a record published after a negative pending check still blocks.
#[test]
fn intent_published_after_the_pending_check_requires_recovery() {
    let (_root, library, book) = fixture();
    let id = book.manifest.book.id;
    assert!(!library.has_pending_save(id).unwrap());
    intent(&book).stage(&book_dir(&library, &book)).unwrap();
    assert!(matches!(library.load(id), Err(Error::RecoveryRequired)));
    assert_eq!(
        library.recover_pending(id).unwrap(),
        RecoveryOutcome::Replayed
    );
    let saved = library.load(id).unwrap();
    let first = book.manifest.chapters[0].id;
    assert_eq!(saved.chapter_prose(first).unwrap(), "È");
}

#[test]
fn untrusted_records_and_lock_are_corrupt_and_left_unchanged() {
    let (_root, library, book) = fixture();
    let id = book.manifest.book.id;
    let dir = book_dir(&library, &book);
    let path = dir.join(JOURNAL_NAME);
    let assert_corrupt = |error: Error| {
        assert!(matches!(error, Error::CorruptJournal), "{error:?}");
        assert!(!format!("{error} {error:?}").contains("SEGRETO-7f3a"));
    };

    fs::create_dir(&path).unwrap();
    assert_corrupt(library.has_pending_save(id).unwrap_err());
    assert_corrupt(library.load(id).err().unwrap());
    assert_corrupt(library.recover_pending(id).unwrap_err());
    assert!(path.is_dir());
    fs::remove_dir(&path).unwrap();

    // Malformed text, a record in the shape of the retired version 1 (it has
    // no `schema_version`) and a negative version.
    for record in [
        "title = SEGRETO-7f3a [",
        "version = 1\nchapters = []\n",
        "schema_version = -1\n",
    ] {
        fs::write(&path, record).unwrap();
        let before = snapshot(&dir);
        assert!(matches!(library.load(id), Err(Error::RecoveryRequired)));
        assert_corrupt(library.recover_pending(id).unwrap_err());
        assert_eq!(snapshot(&dir), before);
    }
    fs::remove_file(&path).unwrap();

    fs::remove_file(dir.join(LOCK_NAME)).unwrap();
    fs::create_dir(dir.join(LOCK_NAME)).unwrap();
    assert_corrupt(library.load(id).err().unwrap());
    assert_corrupt(library.recover_pending(id).unwrap_err());
}

#[test]
fn untrusted_intent_content_is_corrupt_and_nothing_is_written() {
    let (_root, library, book) = fixture();
    let id = book.manifest.book.id;
    let dir = book_dir(&library, &book);
    let first = BookFile::Chapter(book.manifest.chapters[0].id);
    let write = |file, before: &str, after: &str| FileWrite {
        file,
        before: Some(before.into()),
        after: Some(after.into()),
    };

    let empty = Record::new(OperationKind::Text, Vec::new());
    let duplicated = Record::new(
        OperationKind::Text,
        vec![write(first, "one", "È"), write(first, "È", "🌱")],
    );
    // A text write never removes a chapter file.
    let removing = Record::new(
        OperationKind::Text,
        vec![FileWrite {
            file: first,
            before: Some("one".into()),
            after: None,
        }],
    );
    // An append is a new chapter file and a manifest, not one chapter write.
    let wrong_shape = Record::new(OperationKind::Append, vec![write(first, "one", "È")]);
    let manifest_first = Record::new(
        OperationKind::Text,
        vec![
            write(BookFile::Manifest, "old", "new"),
            write(first, "one", "È"),
        ],
    );
    let manifest_text = fs::read_to_string(dir.join("book.toml")).unwrap();
    let garbled_archive = Record::new(
        OperationKind::Restore,
        vec![
            write(
                BookFile::DeletedChapter(Uuid::new_v4()),
                "SEGRETO-7f3a [",
                "",
            ),
            write(BookFile::Manifest, "old", &manifest_text),
        ],
    );

    for broken in [
        empty,
        duplicated,
        removing,
        wrong_shape,
        manifest_first,
        garbled_archive,
    ] {
        let record = toml::to_string(&broken).unwrap();
        fs::write(dir.join(JOURNAL_NAME), record).unwrap();
        let before = snapshot(&dir);
        let error = library.recover_pending(id).unwrap_err();
        assert!(matches!(error, Error::CorruptJournal), "{error:?}");
        assert!(!format!("{error} {error:?}").contains("SEGRETO-7f3a"));
        assert_eq!(snapshot(&dir), before);
    }
}

#[test]
fn malformed_journal_is_preserved_without_writes() {
    let (_root, library, book) = fixture();
    let id = book.manifest.book.id;
    let path = library.intent_path(id).unwrap();
    fs::write(&path, "broken = [").unwrap();
    assert!(matches!(
        library.recover_pending(id),
        Err(Error::CorruptJournal)
    ));
    assert_eq!(fs::read_to_string(path).unwrap(), "broken = [");
    let first = library
        .chapter_path(id, book.manifest.chapters[0].id)
        .unwrap();
    assert_eq!(fs::read_to_string(first).unwrap(), "one");
}
