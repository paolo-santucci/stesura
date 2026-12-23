//! Session tests for the choice after an external change (FR-26, EC-38,
//! EC-39). The rig and the polling helpers are those of the failure tests.

use super::failure::{drain, ms, rig, Rig};
use super::*;

/// A rig whose chapter 2 was changed by another writer after the session
/// typed into chapters 1 and 2, and whose flush met that change.
fn failed_on_external_change() -> Rig {
    let mut rig = rig(&["one", "two", "three"]);
    rig.type_at(0, 3, " mine");
    rig.type_at(1, 3, " mine too");
    let mut theirs = rig.library.load(rig.id).unwrap();
    rig.library
        .save_chapter(&mut theirs, rig.chapters[1], "two by them")
        .unwrap();
    rig.interval();
    drain(&mut rig.session);
    assert!(matches!(rig.failure(), StorageFailure::ExternalChange));
    rig
}

fn retained_text(rig: &Rig, copy: &crate::storage::RetainedCopy) -> String {
    rig.library.read_retained(rig.id, copy).unwrap()
}

#[test]
fn keep_mine_retains_the_session_text_and_continues_from_the_disk() {
    let mut rig = failed_on_external_change();
    let external = fs::read(rig.chapter_file(1)).unwrap();
    assert!(rig.session.can_undo());

    let outcome = rig.session.reconcile(Reconcile::KeepMine).unwrap();

    let Some(Reconciled::KeptMine { retained }) = outcome else {
        panic!("expected KeptMine, got {outcome:?}");
    };
    let mut kept: Vec<String> = retained
        .iter()
        .map(|copy| retained_text(&rig, copy))
        .collect();
    kept.sort();
    assert_eq!(kept, ["one mine", "two mine too"]);
    assert_eq!(fs::read(rig.chapter_file(1)).unwrap(), external);
    assert_eq!(rig.on_disk(0), "one");
    assert_eq!(rig.in_memory(), "one\ntwo by them\nthree");
    assert!(matches!(rig.session.flush_state(), FlushState::Clean));
    assert!(!rig.session.can_undo());
    assert!(!rig.session.can_redo());
    assert_eq!(rig.session.manifest().chapters.len(), 3);
    // The session works on from the disk text.
    rig.type_at(2, 5, "!");
    rig.session.flush_and_wait().unwrap();
    assert_eq!(rig.on_disk(2), "three!");
}

#[test]
fn reload_and_reapply_puts_session_only_text_back_and_retains_the_conflict() {
    let mut rig = failed_on_external_change();
    let external = fs::read(rig.chapter_file(1)).unwrap();

    let outcome = rig.session.reconcile(Reconcile::ReloadAndReapply).unwrap();

    let Some(Reconciled::Reapplied { conflicts }) = outcome else {
        panic!("expected Reapplied, got {outcome:?}");
    };
    assert_eq!(conflicts.len(), 1);
    assert_eq!(conflicts[0].chapter, rig.chapters[1]);
    assert_eq!(retained_text(&rig, &conflicts[0].retained), "two mine too");
    assert_eq!(fs::read(rig.chapter_file(1)).unwrap(), external);
    assert_eq!(rig.in_memory(), "one mine\ntwo by them\nthree");
    assert!(!rig.session.can_undo());
    // The reapplied chapter 1 is ahead of the disk and one flush writes it.
    assert!(matches!(rig.session.flush_state(), FlushState::Dirty));
    rig.interval();
    drain(&mut rig.session);
    assert!(matches!(rig.session.flush_state(), FlushState::Clean));
    assert_eq!(rig.on_disk(0), "one mine");
    assert_eq!(rig.on_disk(1), "two by them");
}

#[test]
fn reload_and_reapply_retains_a_chapter_the_other_writer_removed() {
    let mut rig = rig(&["one", "two", "three"]);
    rig.type_at(1, 3, " mine");
    let mut theirs = rig.library.load(rig.id).unwrap();
    rig.library
        .delete_chapter(&mut theirs, rig.chapters[1])
        .unwrap();
    rig.interval();
    drain(&mut rig.session);
    assert!(matches!(rig.failure(), StorageFailure::ExternalChange));

    let outcome = rig.session.reconcile(Reconcile::ReloadAndReapply).unwrap();

    let Some(Reconciled::Reapplied { conflicts }) = outcome else {
        panic!("expected Reapplied, got {outcome:?}");
    };
    assert_eq!(conflicts.len(), 1);
    assert_eq!(retained_text(&rig, &conflicts[0].retained), "two mine");
    assert_eq!(rig.in_memory(), "one\nthree");
    assert_eq!(rig.session.manifest().chapters.len(), 2);
    assert!(matches!(rig.session.flush_state(), FlushState::Clean));
}

#[test]
fn reconcile_outside_an_external_change_is_none_and_touches_nothing() {
    let mut rig = rig(&["one"]);
    let before = snapshot(rig.root.path());
    for choice in [Reconcile::KeepMine, Reconcile::ReloadAndReapply] {
        assert!(rig.session.reconcile(choice).unwrap().is_none());
        rig.type_at(0, 3, "A");
        assert!(rig.session.reconcile(choice).unwrap().is_none());
        assert!(matches!(rig.session.flush_state(), FlushState::Dirty));
        assert!(undo(&mut rig.session));
        rig.session.flush_and_wait().unwrap();
        assert_eq!(snapshot(rig.root.path()), before);
    }
}

#[test]
fn a_failed_reconcile_changes_neither_the_prose_nor_the_history_nor_the_files() {
    let mut rig = failed_on_external_change();
    // A symlinked conflicts area is never followed (EC-38 family).
    let outside = rig.root.path().join("outside");
    fs::create_dir(&outside).unwrap();
    std::os::unix::fs::symlink(&outside, rig.book_dir().join("conflicts")).unwrap();
    let files = snapshot(rig.root.path());
    let text = rig.in_memory();

    for choice in [Reconcile::KeepMine, Reconcile::ReloadAndReapply] {
        let failure = rig.session.reconcile(choice).unwrap_err();
        assert!(failure.requires_reopen(), "{choice:?}: {failure:?}");
        assert_eq!(rig.in_memory(), text);
        assert!(rig.session.can_undo());
        assert!(matches!(rig.failure(), StorageFailure::ExternalChange));
    }
    assert_eq!(snapshot(rig.root.path()), files);
    assert_eq!(fs::read_dir(&outside).unwrap().count(), 0);
    // The author may choose again; flushing without a choice fails as before.
    let again = rig.session.flush_and_wait().unwrap_err();
    assert!(matches!(again, StorageFailure::ExternalChange));
    rig.clock.advance(ms(10_000));
}
