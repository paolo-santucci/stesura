use super::lock::LOCK_NAME;
use super::record::{FileWrite, Intent as Record, OperationKind};
use super::*;
use crate::document::model::{DarlingId, NoteId, SectionId};
use crate::document::{
    BookDocument, Darling, DarlingKind, DarlingOrigin, Note, NoteRole, NoteTarget, SectionNote,
};
use crate::manuscript::Manuscript;
use crate::markdown::parse_item_body;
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
    assert_eq!(regular_text(&detached).unwrap(), "\n\n&#32;fine");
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

fn item_note(order: i64, text: &str) -> Note {
    Note {
        role: NoteRole::Page,
        id: NoteId::new(),
        target: NoteTarget::Book,
        order,
        body: parse_item_body(text),
    }
}

fn item_darling(order: i64, chapter: Uuid, text: &str) -> Darling {
    Darling {
        kind: DarlingKind::Passage,
        cut: None,
        id: DarlingId::new(),
        origin: Some(DarlingOrigin {
            title: None,
            chapter,
            section: None,
            before: "prima".to_owned(),
            after: String::new(),
        }),
        order,
        body: parse_item_body(text),
    }
}

fn item_section(text: &str) -> SectionNote {
    SectionNote {
        id: SectionId::new(),
        card: parse_item_body(text),
        dismissed: false,
    }
}

/// The note, Darling and section records of a document, to compare two states.
fn items(document: &BookDocument) -> (Vec<Note>, Vec<Darling>, Vec<SectionNote>) {
    (
        document.notes().to_vec(),
        document.darlings().to_vec(),
        document.sections().to_vec(),
    )
}

fn document_intent(book: &OpenedBook, next: &BookDocument) -> Record {
    text_save::build_document_intent(book, next, text_save::SectionIdentity::Assign)
        .unwrap()
        .unwrap()
        .intent
}

/// FR-34, FR-46: the post-state of an item intent is rebuilt from its creates,
/// rewrites and removes, and agrees with what a load of the applied intent reads.
#[test]
fn state_after_rebuilds_item_records_from_creates_rewrites_and_removes() {
    let (_root, library, book) = fixture();
    let id = book.manifest.book.id;
    let chapter = book.manifest.chapters[0].id;

    let mut next = book.document().clone();
    next.set_notes(vec![item_note(1, "uno"), item_note(0, "zero")])
        .unwrap();
    next.set_darlings(vec![item_darling(0, chapter, "tagliata")])
        .unwrap();
    next.set_sections(vec![item_section("scheda")]).unwrap();
    let mut book = book;
    let created = document_intent(&book, &next);
    let (manifest, document) = state_after(&book, &created).unwrap();
    assert_eq!(manifest, book.manifest);
    assert_eq!(items(&document), items(&next));
    library
        .apply_intent(id, &mut book.baseline, &created)
        .unwrap();
    let mut book = library.load(id).unwrap();
    assert_eq!(items(&document), items(book.document()));

    // One intent that rewrites a note, creates one and removes the Darling.
    let mut next = book.document().clone();
    let mut notes = next.notes().to_vec();
    notes[0].body = parse_item_body("riscritta");
    notes.push(item_note(2, "nuova"));
    next.set_notes(notes).unwrap();
    next.set_darlings(Vec::new()).unwrap();
    let changed = document_intent(&book, &next);
    let (_, document) = state_after(&book, &changed).unwrap();
    assert_eq!(items(&document), items(&next));
    library
        .apply_intent(id, &mut book.baseline, &changed)
        .unwrap();
    assert_eq!(
        items(&document),
        items(library.load(id).unwrap().document())
    );
}

/// FR-34, FR-46: an intent that contradicts the baseline it is applied to, or
/// that carries an item no reader accepts, is a corrupt journal.
#[test]
fn state_after_flags_a_contradicted_baseline_and_an_unreadable_item() {
    let (_root, library, book) = fixture();
    let id = book.manifest.book.id;
    let mut next = book.document().clone();
    next.set_notes(vec![item_note(0, "presente")]).unwrap();
    let mut book = book;
    let created = document_intent(&book, &next);
    library
        .apply_intent(id, &mut book.baseline, &created)
        .unwrap();
    let book = library.load(id).unwrap();
    let present = BookFile::Note(book.document().notes()[0].id.uuid());
    let present_text = book.baseline.text(present).unwrap().to_owned();
    let absent = BookFile::Note(Uuid::new_v4());
    let document = |writes| Record::new(OperationKind::Document, writes);
    let write = |file, before: Option<&str>, after: Option<&str>| FileWrite {
        file,
        before: before.map(str::to_owned),
        after: after.map(str::to_owned),
    };

    let create_over_present = document(vec![write(
        present,
        None,
        Some("+++\nschema_version = 2\norder = 0\ntarget = { kind = \"book\" }\n+++\n\nx\n"),
    )]);
    let remove_of_absent = document(vec![write(absent, Some(&present_text), None)]);
    let unreadable = document(vec![write(absent, None, Some("not an item file"))]);
    for broken in [create_over_present, remove_of_absent, unreadable] {
        let error = state_after(&book, &broken).unwrap_err();
        assert!(
            matches!(error, Error::CorruptJournal),
            "{broken:?}: {error:?}"
        );
    }
    let legal = document(vec![write(absent, None, Some(&present_text))]);
    assert_eq!(state_after(&book, &legal).unwrap().1.notes().len(), 2);
}

/// FR-44, FR-45, MR-18: every rule of the intent shape, through the same check
/// that guards staging and recovery.
#[test]
fn intent_shape_rules_refuse_every_violation_and_accept_every_legal_write() {
    let (_root, library, book) = fixture();
    let dir = book_dir(&library, &book);
    let first = BookFile::Chapter(book.manifest.chapters[0].id);
    let note = BookFile::Note(Uuid::new_v4());
    let darling = BookFile::Darling(Uuid::new_v4());
    let write = |file, before: Option<&str>, after: Option<&str>| FileWrite {
        file,
        before: before.map(str::to_owned),
        after: after.map(str::to_owned),
    };
    let manifest_text = fs::read_to_string(dir.join("book.toml")).unwrap();
    let renamed = manifest_text.replacen("Journal", "Altro", 1);
    assert_ne!(renamed, manifest_text);
    let manifest = write(BookFile::Manifest, Some(&manifest_text), Some(&renamed));
    let chapter = write(first, Some("one"), Some("È"));
    let created = write(note, None, Some("n"));

    let corrupt = [
        // `text` holds chapter rewrites only.
        Record::new(OperationKind::Text, vec![chapter.clone(), created.clone()]),
        // `document` never holds the manifest.
        Record::new(
            OperationKind::Document,
            vec![chapter.clone(), manifest.clone()],
        ),
        // The manifest write is last when present.
        Record::new(
            OperationKind::Metadata,
            vec![manifest.clone(), chapter.clone()],
        ),
        // No repeated destination, and no write that changes nothing.
        Record::new(
            OperationKind::Document,
            vec![created.clone(), write(note, Some("n"), Some("m"))],
        ),
        Record::new(OperationKind::Document, vec![write(note, None, None)]),
        // Removals come after every creation and rewrite.
        Record::new(
            OperationKind::Document,
            vec![write(darling, Some("d"), None), created.clone()],
        ),
        // A document intent never creates or removes a chapter file.
        Record::new(
            OperationKind::Document,
            vec![write(BookFile::Chapter(Uuid::new_v4()), None, Some("c"))],
        ),
    ];
    for intent in &corrupt {
        let error = validate_operation(intent).unwrap_err();
        assert!(
            matches!(error, Error::CorruptJournal),
            "{intent:?}: {error:?}"
        );
    }

    let before = snapshot(&dir);
    for legal in [
        Record::new(OperationKind::Text, vec![chapter.clone()]),
        Record::new(
            OperationKind::Document,
            vec![
                chapter,
                created,
                write(BookFile::Section(Uuid::new_v4()), Some("a"), Some("b")),
                write(darling, Some("d"), None),
            ],
        ),
        Record::new(OperationKind::Metadata, vec![manifest]),
    ] {
        validate_operation(&legal).unwrap();
    }
    assert_eq!(snapshot(&dir), before);
}

/// EC-39: a pending first-text intent that names a file kind the format no
/// longer has is never replayed with a guessed kind: it is kept, the book stays
/// blocked, and no file changes.
#[test]
fn a_pending_intent_naming_a_removed_kind_is_corrupt_kept_and_never_replayed() {
    let (_root, library, book) = fixture();
    let id = book.manifest.book.id;
    let dir = book_dir(&library, &book);
    let path = dir.join(JOURNAL_NAME);
    let source = toml::to_string(&intent(&book)).unwrap();
    assert!(source.contains("kind = \"chapter\""), "{source}");

    for kind in ["annotations", "notes-index", "darlings-index"] {
        let record = source.replace("kind = \"chapter\"", &format!("kind = \"{kind}\""));
        fs::write(&path, &record).unwrap();
        let before = snapshot(&dir);
        assert!(matches!(library.load(id), Err(Error::RecoveryRequired)));
        assert!(matches!(
            library.recover_pending(id),
            Err(Error::CorruptJournal)
        ));
        assert_eq!(snapshot(&dir), before, "{kind}");
        assert_eq!(fs::read_to_string(&path).unwrap(), record);
    }
}

/// FR-47: a pending item intent blocks loading and every mutation of its book
/// without changing a file, until it is recovered.
#[test]
fn a_pending_item_intent_blocks_load_and_mutation_until_recovered() {
    let (_root, library, mut book) = fixture();
    let id = book.manifest.book.id;
    let dir = book_dir(&library, &book);
    let mut next = book.document().clone();
    next.set_notes(vec![item_note(0, "in attesa")]).unwrap();
    document_intent(&book, &next).stage(&dir).unwrap();
    let before = snapshot(&dir);

    assert!(matches!(library.load(id), Err(Error::RecoveryRequired)));
    assert!(matches!(
        library.save_document(&mut book, &next),
        Err(Error::RecoveryRequired)
    ));
    let first = book.manifest.chapters[0].id;
    assert!(matches!(
        library.split_chapter(&mut book, first, 1),
        Err(Error::RecoveryRequired)
    ));
    assert_eq!(snapshot(&dir), before);

    assert_eq!(
        library.recover_pending(id).unwrap(),
        RecoveryOutcome::Replayed
    );
    assert_eq!(library.load(id).unwrap().document().notes().len(), 1);
}

/// The book directory's `conflicts` entry replaced by `damage`, with an
/// intent whose first destination was edited outside: recovery must refuse
/// without writing anything and keep the intent (EC-41, MR-19).
fn assert_unusable_conflicts_keeps_the_intent(damage: impl FnOnce(&Path, &Path)) {
    let (root, library, book) = fixture();
    let id = book.manifest.book.id;
    let dir = book_dir(&library, &book);
    intent(&book).stage(&dir).unwrap();
    let first = dir.join(BookFile::Chapter(book.manifest.chapters[0].id).relative_path());
    fs::write(&first, "edited outside").unwrap();
    let outside = root.path().join("outside");
    fs::create_dir(&outside).unwrap();
    damage(&dir.join("conflicts"), &outside);
    let before = snapshot(&dir);

    assert!(matches!(
        library.recover_pending(id),
        Err(Error::CorruptJournal)
    ));
    assert!(library.has_pending_save(id).unwrap());
    assert!(matches!(library.load(id), Err(Error::RecoveryRequired)));
    assert_eq!(snapshot(&dir), before);
    assert_eq!(fs::read_dir(&outside).unwrap().count(), 0);
}

#[test]
fn a_symlinked_conflicts_directory_fails_recovery_and_keeps_the_intent() {
    assert_unusable_conflicts_keeps_the_intent(|conflicts, outside| {
        std::os::unix::fs::symlink(outside, conflicts).unwrap();
    });
}

#[test]
fn a_conflicts_regular_file_fails_recovery_and_keeps_the_intent() {
    assert_unusable_conflicts_keeps_the_intent(|conflicts, _| {
        fs::write(conflicts, "not a directory").unwrap();
    });
}

/// FR-57: an orphan `.tmp*` entry is neither content nor damage, and nothing
/// reads or removes it.
#[test]
fn orphan_temporary_entries_do_not_affect_load_list_or_recovery() {
    let (root, library, book) = fixture();
    let id = book.manifest.book.id;
    let dir = book_dir(&library, &book);
    let orphans = [
        dir.join(".tmpStale"),
        dir.join("manuscript/.tmpStale"),
        dir.join("manuscript/.tmpDir"),
        dir.join("manuscript/.tmpLink"),
    ];
    fs::write(&orphans[0], "x").unwrap();
    fs::write(&orphans[1], "x").unwrap();
    fs::create_dir(&orphans[2]).unwrap();
    std::os::unix::fs::symlink(root.path().join("nowhere"), &orphans[3]).unwrap();

    assert_eq!(library.list().unwrap().books.len(), 1);
    assert!(library.load(id).is_ok());
    intent(&book).stage(&dir).unwrap();
    assert_eq!(
        library.recover_pending(id).unwrap(),
        RecoveryOutcome::Replayed
    );
    assert!(library.load(id).is_ok());
    for orphan in &orphans {
        assert!(fs::symlink_metadata(orphan).is_ok(), "{orphan:?}");
    }
}

/// FR-54, EC-50: a retained copy survives later operations and a second
/// conflict on the same destination is stored beside it, never over it.
#[test]
fn retained_copies_survive_later_operations_and_later_conflicts() {
    let (_root, library, mut book) = fixture();
    let id = book.manifest.book.id;
    let dir = book_dir(&library, &book);
    let first = dir.join(BookFile::Chapter(book.manifest.chapters[0].id).relative_path());
    intent(&book).stage(&dir).unwrap();
    fs::write(&first, "edited outside").unwrap();
    assert_eq!(
        library.recover_pending(id).unwrap(),
        RecoveryOutcome::KeptBoth { retained: 2 }
    );
    let kept = library.retained_copies(id).unwrap();
    let bytes: Vec<String> = kept
        .iter()
        .map(|copy| library.read_retained(id, copy).unwrap())
        .collect();

    book = library.load(id).unwrap();
    let mut next = book.document().clone();
    next.set_notes(vec![item_note(0, "dopo")]).unwrap();
    library.save_document(&mut book, &next).unwrap();
    let second = book.manifest.chapters[1].id;
    library.split_chapter(&mut book, second, 1).unwrap();
    assert_eq!(
        library.recover_pending(id).unwrap(),
        RecoveryOutcome::NothingPending
    );
    assert_eq!(library.retained_copies(id).unwrap(), kept);

    // A second conflict on the same destination gets its own directory.
    let after_split = library.load(id).unwrap();
    let write = |text: &str| FileWrite {
        file: BookFile::Chapter(after_split.manifest.chapters[0].id),
        before: Some(text.into()),
        after: Some("again".into()),
    };
    let current = fs::read_to_string(&first).unwrap();
    Record::new(OperationKind::Text, vec![write(&current)])
        .stage(&dir)
        .unwrap();
    fs::write(&first, "edited once more").unwrap();
    assert_eq!(
        library.recover_pending(id).unwrap(),
        RecoveryOutcome::KeptBoth { retained: 1 }
    );
    let all = library.retained_copies(id).unwrap();
    assert_eq!(all.len(), kept.len() + 1);
    assert!(kept.iter().all(|copy| all.contains(copy)));
    for (copy, text) in kept.iter().zip(&bytes) {
        assert_eq!(&library.read_retained(id, copy).unwrap(), text);
    }
}
