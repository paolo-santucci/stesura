use super::fault;
use super::record::{FileWrite, Intent as Record, OperationKind};
use super::tests::fixture;
use super::*;
use crate::storage::book_file::BookFile;
use crate::storage::tests::snapshot;

/// The first two chapter files of the fixture book, as "one" and "two".
struct Scene {
    _root: tempfile::TempDir,
    library: Library,
    id: Uuid,
    dir: PathBuf,
    files: [BookFile; 2],
    baseline: Baseline,
}

fn scene() -> Scene {
    let (root, library, book) = fixture();
    let id = book.manifest.book.id;
    let dir = library.books.join(id.to_string());
    let files = [
        BookFile::Chapter(book.manifest.chapters[0].id),
        BookFile::Chapter(book.manifest.chapters[1].id),
    ];
    let mut baseline = Baseline::default();
    for file in [BookFile::Manifest, files[0], files[1]] {
        baseline.record(file, file.read_text(&dir).unwrap());
    }
    Scene {
        _root: root,
        library,
        id,
        dir,
        files,
        baseline,
    }
}

impl Scene {
    fn path(&self, index: usize) -> PathBuf {
        self.dir.join(self.files[index].relative_path())
    }

    fn intent(&self) -> Record {
        let write = |file, before: &str, after: &str| FileWrite {
            file,
            before: Some(before.into()),
            after: Some(after.into()),
        };
        Record::new(
            OperationKind::Text,
            vec![
                write(self.files[0], "one", "È uno"),
                write(self.files[1], "two", "🌱 due"),
            ],
        )
    }

    fn text(&self, index: usize) -> String {
        fs::read_to_string(self.path(index)).unwrap()
    }

    fn pending(&self) -> bool {
        self.library.has_pending_save(self.id).unwrap()
    }
}

#[test]
fn apply_intent_publishes_after_text_clears_intent_and_refreshes_baseline() {
    let mut s = scene();
    let intent = s.intent();
    s.library
        .apply_intent(s.id, &mut s.baseline, &intent)
        .unwrap();
    assert_eq!((s.text(0), s.text(1)), ("È uno".into(), "🌱 due".into()));
    assert!(!s.pending());
    // A stale baseline would report the published files as external edits.
    s.baseline.verify(&s.dir).unwrap();
    assert!(s.library.load(s.id).is_ok());
}

#[test]
fn apply_intent_refuses_an_external_manifest_change_and_touches_nothing() {
    let mut s = scene();
    let manifest = s.dir.join("book.toml");
    let edited = format!(
        "{}# edited outside\n",
        fs::read_to_string(&manifest).unwrap()
    );
    fs::write(&manifest, edited).unwrap();
    let before = snapshot(&s.dir);
    let intent = s.intent();
    let result = s.library.apply_intent(s.id, &mut s.baseline, &intent);
    assert!(matches!(result, Err(Error::ExternalChange)));
    assert_eq!(snapshot(&s.dir), before);
}

#[test]
fn apply_intent_refuses_a_pending_intent() {
    let mut s = scene();
    let intent = s.intent();
    fault::fail_at(1);
    assert!(s
        .library
        .apply_intent(s.id, &mut s.baseline, &intent)
        .is_err());
    assert!(s.pending());
    let again = s.intent();
    let result = s.library.apply_intent(s.id, &mut s.baseline, &again);
    assert!(matches!(result, Err(Error::RecoveryRequired)));
}

#[test]
fn recover_pending_with_nothing_pending_reports_it() {
    let s = scene();
    let before = snapshot(&s.dir);
    let outcome = s.library.recover_pending(s.id).unwrap();
    assert_eq!(outcome, RecoveryOutcome::NothingPending);
    assert_eq!(snapshot(&s.dir), before);
}

#[test]
fn interrupted_apply_is_replayed_and_leaves_the_baseline_stale() {
    let mut s = scene();
    let intent = s.intent();
    // Reaches: IntentStaged, WriteStaged(0), WritePublished(0).
    fault::fail_at(3);
    let result = s.library.apply_intent(s.id, &mut s.baseline, &intent);
    assert!(matches!(result, Err(Error::Io(_))));
    assert_eq!((s.text(0), s.text(1)), ("È uno".into(), "two".into()));
    assert!(s.pending());
    // The caller state changes only after the intent is cleared.
    assert!(matches!(
        s.baseline.verify(&s.dir),
        Err(Error::ExternalChange)
    ));

    let outcome = s.library.recover_pending(s.id).unwrap();
    assert_eq!(outcome, RecoveryOutcome::Replayed);
    assert_eq!((s.text(0), s.text(1)), ("È uno".into(), "🌱 due".into()));
    assert!(!s.pending());
    assert!(s.library.load(s.id).is_ok());
}

#[test]
fn recovery_with_an_externally_edited_destination_keeps_both_versions() {
    let mut s = scene();
    let intent = s.intent();
    fault::fail_at(1);
    assert!(s
        .library
        .apply_intent(s.id, &mut s.baseline, &intent)
        .is_err());
    fs::write(s.path(0), "edited outside").unwrap();

    let outcome = s.library.recover_pending(s.id).unwrap();
    assert_eq!(outcome, RecoveryOutcome::KeptBoth { retained: 2 });
    assert_eq!(
        (s.text(0), s.text(1)),
        ("edited outside".into(), "two".into())
    );
    assert!(!s.pending());
    assert_eq!(s.library.retained_copies(s.id).unwrap().len(), 2);
    assert!(s.library.load(s.id).is_ok());
}

/// The public recovery entry point reports each outcome as a value.
#[test]
fn recover_pending_reports_each_outcome() {
    let idle = scene();
    assert_eq!(
        idle.library.recover_pending(idle.id).unwrap(),
        RecoveryOutcome::NothingPending
    );

    let mut interrupted = scene();
    let intent = interrupted.intent();
    fault::fail_at(3);
    assert!(interrupted
        .library
        .apply_intent(interrupted.id, &mut interrupted.baseline, &intent)
        .is_err());
    assert_eq!(
        interrupted.library.recover_pending(interrupted.id).unwrap(),
        RecoveryOutcome::Replayed
    );

    let mut diverged = scene();
    let intent = diverged.intent();
    fault::fail_at(1);
    assert!(diverged
        .library
        .apply_intent(diverged.id, &mut diverged.baseline, &intent)
        .is_err());
    fs::write(diverged.path(0), "edited outside").unwrap();
    let outcome = diverged.library.recover_pending(diverged.id).unwrap();
    assert!(
        matches!(outcome, RecoveryOutcome::KeptBoth { retained } if retained >= 1),
        "{outcome:?}"
    );
}

#[test]
fn unsupported_intent_or_manifest_version_is_refused_and_kept() {
    let s = scene();
    let path = s.dir.join(JOURNAL_NAME);
    fs::write(&path, "schema_version = 3\nfuture = true\n").unwrap();
    let result = s.library.recover_pending(s.id);
    assert!(matches!(result, Err(Error::UnsupportedVersion)));
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        "schema_version = 3\nfuture = true\n"
    );

    fs::remove_file(&path).unwrap();
    let manifest = s.dir.join("book.toml");
    let source = fs::read_to_string(&manifest).unwrap();
    fs::write(
        &manifest,
        source.replace("schema_version = 2", "schema_version = 3"),
    )
    .unwrap();
    let result = s.library.recover_pending(s.id);
    assert!(matches!(result, Err(Error::UnsupportedVersion)));
}

#[test]
fn staging_and_clearing_reach_their_fault_points() {
    let mut s = scene();
    let intent = s.intent();
    fault::fail_at(usize::MAX);
    s.library
        .apply_intent(s.id, &mut s.baseline, &intent)
        .unwrap();
    // IntentStaged, two writes (staged and published each), IntentCleared.
    assert_eq!(fault::points(), 6);
}
