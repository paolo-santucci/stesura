use super::*;
use crate::storage::journal::fault;
use crate::storage::tests::snapshot;

/// Fault points of one delete or restore: intent staged, archive staged and
/// published, manifest staged and published, intent cleared.
const STEPS: usize = 6;

fn fixture() -> (tempfile::TempDir, Library, OpenedBook, Uuid) {
    let root = tempfile::tempdir().unwrap();
    let library = Library::open(root.path()).unwrap();
    let mut book = library.create("Deletion", "it-IT").unwrap();
    let removed = library
        .append_chapter(&mut book, Some("Titolo"), "È 🌱")
        .unwrap();
    library.append_chapter(&mut book, None, "three").unwrap();
    // The legacy mutators do not refresh the baseline; reload so that it
    // describes the disk the generalised journal verifies.
    let book = library.load(book.manifest.book.id).unwrap();
    (root, library, book, removed)
}

fn book_dir(library: &Library, book: &OpenedBook) -> PathBuf {
    library.books.join(book.manifest.book.id.to_string())
}

#[test]
fn deletion_command_reverses_without_losing_later_prose() {
    let (_root, library, mut book, removed) = fixture();
    let id = book.manifest.book.id;
    let before = book.manifest.clone();
    let first = before.chapters[0].id;
    let command = ChapterDeletion::prepare(&book, removed).unwrap();
    command.apply(&library, &mut book).unwrap();
    library.save_chapter(&mut book, first, "Later 🌱").unwrap();
    book = library.load(id).unwrap();
    command.revert(&library, &mut book).unwrap();
    assert_eq!(book.manifest, before);
    assert_eq!(book.chapter_prose(first).unwrap(), "Later 🌱");
    assert_eq!(book.chapter_prose(removed).unwrap(), "È 🌱");
    // The restoration does not refresh the handle's document or baseline yet.
    book = library.load(id).unwrap();
    library
        .save_chapter(&mut book, removed, "Revised 🌱")
        .unwrap();
    book = library.load(id).unwrap();
    command.apply(&library, &mut book).unwrap();
    command.revert(&library, &mut book).unwrap();
    let saved = library.load(before.book.id).unwrap();
    assert_eq!(saved.manifest, before);
    assert_eq!(saved.chapter_prose(removed).unwrap(), "Revised 🌱");
    assert_eq!(saved.chapter_prose(first).unwrap(), "Later 🌱");
}

#[test]
fn the_document_follows_deletion_and_restoration_without_a_reload() {
    let (_root, library, mut book, removed) = fixture();
    let ids: Vec<Uuid> = book
        .manifest
        .chapters
        .iter()
        .map(|chapter| chapter.id)
        .collect();
    library.delete_chapter(&mut book, removed).unwrap();
    let after_delete: Vec<Uuid> = book
        .document()
        .chapters()
        .map(|chapter| chapter.id())
        .collect();
    assert_eq!(after_delete, [ids[0], ids[2]]);
    assert!(matches!(
        book.chapter_prose(removed),
        Err(Error::InvalidLocation)
    ));
    assert_eq!(book.chapter_prose(ids[2]).unwrap(), "three");
    library.restore_deleted_chapter(&mut book, removed).unwrap();
    let after_restore: Vec<Uuid> = book
        .document()
        .chapters()
        .map(|chapter| chapter.id())
        .collect();
    assert_eq!(after_restore, ids);
    assert_eq!(book.chapter_prose(removed).unwrap(), "È 🌱");
    assert_eq!(
        book.document().chapters().nth(1).unwrap().title(),
        Some("Titolo")
    );
    let reloaded = library.load(book.manifest.book.id).unwrap();
    assert_eq!(reloaded.document(), book.document());
}

#[test]
fn deletion_command_rejects_altered_archive_before_restoring() {
    let (_root, library, mut book, removed) = fixture();
    let id = book.manifest.book.id;
    let command = ChapterDeletion::prepare(&book, removed).unwrap();
    command.apply(&library, &mut book).unwrap();
    let detached = book.manifest.clone();
    let path = library.deleted_path(id, removed);
    let mut archive: DeletedChapter = toml::from_str(&regular_text(&path).unwrap()).unwrap();
    archive.chapter.title = Some("Altered title".into());
    let altered = toml::to_string_pretty(&archive).unwrap();
    fs::write(&path, &altered).unwrap();

    assert!(matches!(
        command.revert(&library, &mut book),
        Err(Error::ExternalChange)
    ));
    assert_eq!(library.load(id).unwrap().manifest, detached);
    assert_eq!(book.manifest, detached);
    assert_eq!(regular_text(&path).unwrap(), altered);
    assert!(!library.has_pending_save(id).unwrap());
}

#[test]
fn deletion_command_rejects_stale_metadata_and_invalid_targets() {
    let (_root, library, mut book, removed) = fixture();
    let id = book.manifest.book.id;
    let command = ChapterDeletion::prepare(&book, removed).unwrap();
    let first = book.manifest.chapters[0].id;
    library
        .set_chapter_title(&mut book, first, Some("Changed"))
        .unwrap();
    assert!(matches!(
        command.apply(&library, &mut book),
        Err(Error::ExternalChange)
    ));
    assert_eq!(library.load(id).unwrap().manifest, book.manifest);
    assert!(matches!(
        ChapterDeletion::prepare(&book, Uuid::new_v4()),
        Err(Error::InvalidLocation)
    ));
    let mut other = library.create("Other", "en").unwrap();
    let only = other.manifest.chapters[0].id;
    assert!(matches!(
        ChapterDeletion::prepare(&other, only),
        Err(Error::InvalidStructuralEdit)
    ));
    assert!(matches!(
        command.apply(&library, &mut other),
        Err(Error::ExternalChange)
    ));
    assert!(!library.has_pending_save(id).unwrap());
}

#[test]
fn deletion_preserves_metadata_prose_and_other_ids() {
    let (_root, library, mut book, removed) = fixture();
    let id = book.manifest.book.id;
    let before = book.manifest.clone();
    let path = library.chapter_path(id, removed).unwrap();
    let source = regular_text(&path).unwrap();
    library.delete_chapter(&mut book, removed).unwrap();
    let saved = library.load(id).unwrap();
    assert_eq!(saved.manifest, book.manifest);
    assert_eq!(
        saved.manifest.chapters,
        vec![before.chapters[0].clone(), before.chapters[2].clone()]
    );
    assert_eq!(regular_text(&path).unwrap(), source);
    let archive = regular_text(&library.deleted_path(id, removed)).unwrap();
    let record: DeletedChapter = toml::from_str(&archive).unwrap();
    assert_eq!(record.schema_version, 2);
    assert_eq!(record.chapter, before.chapters[1]);
    assert_eq!(record.index, 1);
    assert!(!library.has_pending_save(id).unwrap());
    assert!(matches!(
        library.delete_chapter(&mut book, removed),
        Err(Error::InvalidLocation)
    ));
    let last = book.manifest.chapters[1].id;
    library.delete_chapter(&mut book, last).unwrap();
    let first = book.manifest.chapters[0].id;
    assert!(matches!(
        library.delete_chapter(&mut book, first),
        Err(Error::InvalidStructuralEdit)
    ));
    assert!(!library.has_pending_save(id).unwrap());
}

#[test]
fn delete_then_restore_round_trips_manifest_order_and_chapter_bytes() {
    let (_root, library, mut book, removed) = fixture();
    let id = book.manifest.book.id;
    let dir = book_dir(&library, &book);
    let manifest_bytes = fs::read(dir.join("book.toml")).unwrap();
    let chapter_path = dir.join(BookFile::Chapter(removed).relative_path());
    let chapter_bytes = fs::read(&chapter_path).unwrap();
    let before = book.manifest.clone();

    library.delete_chapter(&mut book, removed).unwrap();
    assert_eq!(book.manifest.chapters.len(), 2);
    assert_ne!(fs::read(dir.join("book.toml")).unwrap(), manifest_bytes);
    library.restore_deleted_chapter(&mut book, removed).unwrap();

    assert_eq!(book.manifest, before);
    assert_eq!(fs::read(dir.join("book.toml")).unwrap(), manifest_bytes);
    assert_eq!(fs::read(&chapter_path).unwrap(), chapter_bytes);
    assert!(!library.deleted_path(id, removed).exists());
    assert!(!library.has_pending_save(id).unwrap());
    assert_eq!(library.load(id).unwrap().manifest, before);
}

#[test]
fn delete_and_restore_reach_every_journal_fault_point() {
    let (_root, library, mut book, removed) = fixture();
    fault::fail_at(usize::MAX);
    library.delete_chapter(&mut book, removed).unwrap();
    assert_eq!(fault::points(), STEPS);
    fault::fail_at(usize::MAX);
    library.restore_deleted_chapter(&mut book, removed).unwrap();
    assert_eq!(fault::points(), STEPS);
}

#[test]
fn interrupted_deletion_recovers_at_every_journal_step() {
    for step in 1..=STEPS {
        let (root, library, mut book, removed) = fixture();
        let id = book.manifest.book.id;
        let before = book.manifest.clone();
        let archive = Library::deletion_intent(&book, removed).unwrap().0.writes[0]
            .after
            .clone()
            .unwrap();
        fault::fail_at(step);
        assert!(
            matches!(
                library.delete_chapter(&mut book, removed),
                Err(Error::Io(_))
            ),
            "step {step}"
        );
        // A failed run leaves the caller's state describing the disk it started from.
        assert_eq!(book.manifest, before, "step {step}");
        let reopened = Library::open(root.path()).unwrap();
        // The last fault point comes after the intent was cleared.
        if step < STEPS {
            assert!(matches!(reopened.load(id), Err(Error::RecoveryRequired)));
            assert_eq!(
                reopened.recover_pending(id).unwrap(),
                RecoveryOutcome::Replayed,
                "step {step}"
            );
        }
        assert_eq!(
            reopened.recover_pending(id).unwrap(),
            RecoveryOutcome::NothingPending
        );
        let saved = reopened.load(id).unwrap();
        assert_eq!(saved.manifest.chapters.len(), 2);
        assert!(matches!(
            saved.chapter_prose(removed),
            Err(Error::InvalidLocation)
        ));
        let record = regular_text(&reopened.deleted_path(id, removed)).unwrap();
        assert_eq!(record, archive);
        let source = regular_text(&reopened.chapter_path(id, removed).unwrap()).unwrap();
        assert_eq!(source, "È 🌱");
    }
}

#[test]
fn deletion_recovery_keeps_both_versions_of_a_diverged_archive() {
    let (_root, library, mut book, removed) = fixture();
    let id = book.manifest.book.id;
    let before = book.manifest.clone();
    fault::fail_at(1);
    assert!(library.delete_chapter(&mut book, removed).is_err());
    let path = library.deleted_path(id, removed);
    fs::write(&path, "external").unwrap();

    assert_eq!(
        library.recover_pending(id).unwrap(),
        RecoveryOutcome::KeptBoth { retained: 2 }
    );
    assert_eq!(regular_text(&path).unwrap(), "external");
    assert_eq!(library.manifest(id).unwrap(), before);
    assert!(!library.has_pending_save(id).unwrap());
    assert_eq!(library.load(id).unwrap().manifest, before);
}

#[test]
fn deletion_recovery_never_rewrites_an_externally_edited_chapter_file() {
    let (_root, library, mut book, removed) = fixture();
    let id = book.manifest.book.id;
    fault::fail_at(1);
    assert!(library.delete_chapter(&mut book, removed).is_err());
    let path = library.chapter_path(id, removed).unwrap();
    fs::write(&path, "external").unwrap();

    assert_eq!(
        library.recover_pending(id).unwrap(),
        RecoveryOutcome::Replayed
    );
    assert_eq!(regular_text(&path).unwrap(), "external");
    assert_eq!(library.load(id).unwrap().manifest.chapters.len(), 2);
}

#[test]
fn restoration_preserves_identity_title_prose_and_later_edits() {
    let (_root, library, mut book, removed) = fixture();
    let id = book.manifest.book.id;
    let before = book.manifest.clone();
    let chapter_path = library.chapter_path(id, removed).unwrap();
    let source = regular_text(&chapter_path).unwrap();
    library.delete_chapter(&mut book, removed).unwrap();
    let first = book.manifest.chapters[0].id;
    library
        .save_chapter(&mut book, first, "Later edit")
        .unwrap();
    book = library.load(id).unwrap();
    library.restore_deleted_chapter(&mut book, removed).unwrap();
    assert_eq!(book.manifest, before);
    assert_eq!(book.chapter_prose(first).unwrap(), "Later edit");
    assert_eq!(book.chapter_prose(removed).unwrap(), "È 🌱");
    assert_eq!(regular_text(&chapter_path).unwrap(), source);
    assert!(!library.deleted_path(id, removed).exists());
    assert!(!library.has_pending_save(id).unwrap());
    assert!(matches!(
        library.restore_deleted_chapter(&mut book, removed),
        Err(Error::Io(_))
    ));
    let saved = library.load(id).unwrap();
    assert_eq!(saved.manifest, before);
    // The restoration does not refresh the handle's baseline yet.
    book = saved;
    library
        .set_chapter_title(&mut book, removed, Some("New title"))
        .unwrap();
    library.move_chapter(&mut book, removed, 2).unwrap();
    book = library.load(id).unwrap();
    library.delete_chapter(&mut book, removed).unwrap();
    library.restore_deleted_chapter(&mut book, removed).unwrap();
    assert_eq!(book.manifest.chapters[2].id, removed);
    assert_eq!(
        book.manifest.chapters[2].title.as_deref(),
        Some("New title")
    );
}

#[test]
fn interrupted_restoration_recovers_at_every_journal_step() {
    for step in 1..=STEPS {
        let (root, library, mut book, removed) = fixture();
        let id = book.manifest.book.id;
        let before = book.manifest.clone();
        library.delete_chapter(&mut book, removed).unwrap();
        let detached = book.manifest.clone();
        fault::fail_at(step);
        assert!(
            matches!(
                library.restore_deleted_chapter(&mut book, removed),
                Err(Error::Io(_))
            ),
            "step {step}"
        );
        assert_eq!(book.manifest, detached, "step {step}");
        let reopened = Library::open(root.path()).unwrap();
        // The last fault point comes after the intent was cleared.
        if step < STEPS {
            assert!(matches!(reopened.load(id), Err(Error::RecoveryRequired)));
            assert_eq!(
                reopened.recover_pending(id).unwrap(),
                RecoveryOutcome::Replayed,
                "step {step}"
            );
        }
        assert_eq!(
            reopened.recover_pending(id).unwrap(),
            RecoveryOutcome::NothingPending
        );
        let saved = reopened.load(id).unwrap();
        assert_eq!(saved.manifest, before);
        assert_eq!(saved.chapter_prose(removed).unwrap(), "È 🌱");
        assert!(!reopened.deleted_path(id, removed).exists());
    }
}

#[test]
fn restoration_recovery_keeps_both_versions_of_a_diverged_archive() {
    let (_root, library, mut book, removed) = fixture();
    let id = book.manifest.book.id;
    library.delete_chapter(&mut book, removed).unwrap();
    fault::fail_at(1);
    assert!(library.restore_deleted_chapter(&mut book, removed).is_err());
    let path = library.deleted_path(id, removed);
    fs::write(&path, "external").unwrap();

    assert_eq!(
        library.recover_pending(id).unwrap(),
        RecoveryOutcome::KeptBoth { retained: 1 }
    );
    assert_eq!(regular_text(&path).unwrap(), "external");
    assert_eq!(library.manifest(id).unwrap(), book.manifest);
    assert!(!library.has_pending_save(id).unwrap());
    assert_eq!(library.load(id).unwrap().manifest, book.manifest);
}

#[test]
fn restoration_recovery_never_rewrites_an_externally_edited_chapter_file() {
    let (_root, library, mut book, removed) = fixture();
    let id = book.manifest.book.id;
    let before = book.manifest.clone();
    library.delete_chapter(&mut book, removed).unwrap();
    fault::fail_at(1);
    assert!(library.restore_deleted_chapter(&mut book, removed).is_err());
    let path = library.chapter_path(id, removed).unwrap();
    fs::write(&path, "external").unwrap();

    assert_eq!(
        library.recover_pending(id).unwrap(),
        RecoveryOutcome::Replayed
    );
    assert_eq!(regular_text(&path).unwrap(), "external");
    assert_eq!(library.load(id).unwrap().manifest, before);
}

#[test]
fn builders_write_the_archive_then_the_manifest_and_never_a_chapter() {
    let (_root, library, mut book, removed) = fixture();
    let dir = book_dir(&library, &book);
    let chapter_path = dir.join(BookFile::Chapter(removed).relative_path());
    let chapter_bytes = fs::read(&chapter_path).unwrap();

    let (delete, _) = Library::deletion_intent(&book, removed).unwrap();
    assert_eq!(delete.operation, OperationKind::Delete);
    let files: Vec<_> = delete.writes.iter().map(|write| write.file).collect();
    assert_eq!(
        files,
        vec![BookFile::DeletedChapter(removed), BookFile::Manifest]
    );
    delete.validate().unwrap();
    validate_delete(&delete).unwrap();

    library.delete_chapter(&mut book, removed).unwrap();
    let restore = library.restoration(&book, removed).unwrap().intent;
    assert_eq!(restore.operation, OperationKind::Restore);
    let files: Vec<_> = restore.writes.iter().map(|write| write.file).collect();
    assert_eq!(
        files,
        vec![BookFile::DeletedChapter(removed), BookFile::Manifest]
    );
    assert!(restore.writes[0].after.is_none());
    restore.validate().unwrap();
    validate_restore(&restore).unwrap();
    assert_eq!(fs::read(&chapter_path).unwrap(), chapter_bytes);
}

#[test]
fn archive_differing_from_the_intent_is_corrupt() {
    let (_root, library, mut book, removed) = fixture();
    let (delete, _) = Library::deletion_intent(&book, removed).unwrap();
    let archive_of = |intent: &record::Intent, index: usize| -> DeletedChapter {
        let source = intent.writes[index]
            .before
            .as_deref()
            .or(intent.writes[index].after.as_deref());
        toml::from_str(source.unwrap()).unwrap()
    };
    let retitled = |mut intent: record::Intent, index: usize| {
        let mut archive = archive_of(&intent, 0);
        if index == 0 {
            archive.chapter.title = Some("Altered title".into());
        } else {
            archive.index = 0;
        }
        let source = archive.to_source().unwrap();
        if intent.operation == OperationKind::Delete {
            intent.writes[0].after = Some(source);
        } else {
            intent.writes[0].before = Some(source);
        }
        intent
    };
    for index in [0, 1] {
        assert!(
            matches!(
                validate_delete(&retitled(delete.clone(), index)),
                Err(Error::CorruptJournal)
            ),
            "delete {index}"
        );
    }
    let mut swapped = delete.clone();
    swapped.writes.swap(0, 1);
    assert!(matches!(
        validate_delete(&swapped),
        Err(Error::CorruptJournal)
    ));
    assert!(matches!(
        validate_restore(&delete),
        Err(Error::CorruptJournal)
    ));

    library.delete_chapter(&mut book, removed).unwrap();
    let restore = library.restoration(&book, removed).unwrap().intent;
    for index in [0, 1] {
        assert!(
            matches!(
                validate_restore(&retitled(restore.clone(), index)),
                Err(Error::CorruptJournal)
            ),
            "restore {index}"
        );
    }
    assert!(matches!(
        validate_delete(&restore),
        Err(Error::CorruptJournal)
    ));
}

#[test]
fn archive_of_another_version_is_unsupported() {
    let (_root, library, mut book, removed) = fixture();
    let id = book.manifest.book.id;
    let (mut delete, _) = Library::deletion_intent(&book, removed).unwrap();
    let archive = delete.writes[0].after.clone().unwrap();
    assert!(archive.contains("schema_version = 2"));
    let third = archive.replace("schema_version = 2", "schema_version = 3");
    delete.writes[0].after = Some(third.clone());
    assert!(matches!(
        validate_delete(&delete),
        Err(Error::UnsupportedVersion)
    ));

    library.delete_chapter(&mut book, removed).unwrap();
    let path = library.deleted_path(id, removed);
    fs::write(&path, &third).unwrap();
    let dir = book_dir(&library, &book);
    let untouched = snapshot(&dir);
    assert!(matches!(
        library.restore_deleted_chapter(&mut book, removed),
        Err(Error::UnsupportedVersion)
    ));
    assert_eq!(snapshot(&dir), untouched);
    assert!(!library.has_pending_save(id).unwrap());

    let mut restore = {
        fs::write(&path, &archive).unwrap();
        library.restoration(&book, removed).unwrap().intent
    };
    restore.writes[0].before = Some(third);
    assert!(matches!(
        validate_restore(&restore),
        Err(Error::UnsupportedVersion)
    ));
}

#[test]
fn external_manifest_change_refuses_delete_and_restore_without_writing() {
    let (_root, library, mut book, removed) = fixture();
    let dir = book_dir(&library, &book);
    let manifest_path = dir.join("book.toml");
    let edit_manifest = || {
        let mut source = fs::read_to_string(&manifest_path).unwrap();
        source.push_str("# edited elsewhere\n");
        fs::write(&manifest_path, source).unwrap();
    };

    edit_manifest();
    let untouched = snapshot(&dir);
    assert!(matches!(
        library.delete_chapter(&mut book, removed),
        Err(Error::ExternalChange)
    ));
    assert_eq!(snapshot(&dir), untouched);
    assert_eq!(book.manifest.chapters.len(), 3);

    let (_root, library, mut book, removed) = fixture();
    let dir = book_dir(&library, &book);
    let manifest_path = dir.join("book.toml");
    library.delete_chapter(&mut book, removed).unwrap();
    let mut source = fs::read_to_string(&manifest_path).unwrap();
    source.push_str("# edited elsewhere\n");
    fs::write(&manifest_path, source).unwrap();
    let untouched = snapshot(&dir);
    assert!(matches!(
        library.restore_deleted_chapter(&mut book, removed),
        Err(Error::ExternalChange)
    ));
    assert_eq!(snapshot(&dir), untouched);
    assert_eq!(book.manifest.chapters.len(), 2);
}
