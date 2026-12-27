//! Fault-injection matrix for the generalised journal (MC-02; FR-16, FR-17,
//! FR-18, NFR-01).
//!
//! Every operation that goes through the journal runs on a synthetic
//! three-chapter Unicode book. For each durable step the run reaches, an I/O
//! error is injected right after that step (`fault::fail_at(k)`, k from 1 to the
//! operation's reach count). The test then plays the part of a new process:
//! it opens a fresh [`Library`], and checks that the book is listed and never
//! damaged, that `recover_pending` finishes the operation, that the book loads
//! and that its files are byte-for-byte those of an uninterrupted run, so every
//! word the operation had flushed is still there.
//!
//! The same matrix is also driven with a second fault during recovery, with a
//! destination edited outside Stesura before recovery (both versions must be
//! kept) and with orphan `.tmp*` entries beside the book (they must be left
//! alone). Reach counts are declared per operation and compared with what a
//! counting run observes, and the number of pairs executed is compared with the
//! declared total, so a step that is silently skipped fails the suite.
//!
//! This module only exercises production code; a failure here is a defect in
//! the owning journal module, not a reason to relax the matrix.

use super::fault;
use super::record::{Intent as Record, OperationKind};
use super::*;
use crate::document::model::{DarlingId, NoteId, SectionId};
use crate::document::{
    BookDocument, Darling, DarlingKind, DarlingOrigin, LooseCard, LooseKind, Note, NoteRole,
    NoteTarget, SectionNote,
};
use crate::manuscript::{Manuscript, Position};
use crate::markdown::{parse_body, parse_item_body};
use std::collections::{BTreeMap, BTreeSet};
use std::os::unix::fs::symlink;

/// Every file of a book directory by relative path, with its bytes.
type Files = BTreeMap<String, Vec<u8>>;

/// Prose of the three fixture chapters: accents, CJK, an emoji and a dash.
const PROSE: [&str; 3] = [
    "È una città 🌱 di notte",
    "Zażółć gęślą jaźń — 你好 world",
    "naïve café ☕ end",
];

/// Identity given to the chapter that append and split create, so that every
/// run of an operation produces the same bytes.
const NEW_CHAPTER: Uuid = Uuid::from_u128(0x6a0f_3b5e_9c1d_4e7a_8b2c_5d4e_3f10_a9b8);
/// Identity of the note the document save adds.
const NOTE: Uuid = Uuid::from_u128(0x1d2c_3b4a_5968_4776_8554_6342_3120_0f1e);

/// Identities of the Darling and of the section note the item rows use.
const DARLING: Uuid = Uuid::from_u128(0x2e3d_4c5b_6a79_4887_9665_7453_4231_1020);
const SECTION: Uuid = Uuid::from_u128(0x3f4e_5d6c_7b8a_4998_a776_8564_5342_2131);

/// Identities of the fixture book and of its chapters, in manifest order.
#[derive(Clone, Copy)]
struct Ids {
    book: Uuid,
    chapters: [Uuid; 3],
}

/// One journalled operation and the number of fault points it must reach.
struct Operation {
    name: &'static str,
    /// The journal operation the row exercises.
    kind: OperationKind,
    /// Files the operation writes, creates or removes (the manifest counts as
    /// one). The reach count an uninterrupted run must show is derived from it
    /// by `fault::declared_reach`, not measured.
    writes: usize,
    /// Whether the operation keeps every word of the book on disk.
    conserves_words: bool,
    /// Brings the saved book to the state the operation starts from.
    setup: fn(&Library, &mut OpenedBook, Ids),
    /// The operation under test.
    run: fn(&Library, &mut OpenedBook, Ids) -> Result<()>,
}

fn nothing(_library: &Library, _book: &mut OpenedBook, _ids: Ids) {}

fn delete_second_chapter(library: &Library, book: &mut OpenedBook, ids: Ids) {
    library.delete_chapter(book, ids.chapters[1]).unwrap();
}

fn save_text(library: &Library, book: &mut OpenedBook, ids: Ids) -> Result<()> {
    let mut manuscript = Manuscript::from_book(book).unwrap();
    let start = |chapter| Position { chapter, offset: 0 };
    manuscript
        .replace(start(ids.chapters[0]), start(ids.chapters[0]), "Così ")
        .unwrap();
    manuscript
        .replace(start(ids.chapters[2]), start(ids.chapters[2]), "Ça va ")
        .unwrap();
    library.save_manuscript(book, &manuscript)
}

fn save_document(library: &Library, book: &mut OpenedBook, ids: Ids) -> Result<()> {
    let mut next = book.document().clone();
    next.chapter_mut(ids.chapters[1])
        .unwrap()
        .replace(0..3, "Due")
        .unwrap();
    let note = Note {
        role: NoteRole::Page,
        id: NoteId::from_uuid(NOTE),
        target: NoteTarget::Book,
        order: 0,
        body: parse_body("da fare — ✓"),
    };
    next.set_notes(vec![note]).unwrap();
    library.save_document(book, &next)
}

/// `Library::append_chapter` with the new chapter's identity fixed, through the
/// same builder, state projection and `apply_intent` it uses.
fn append(library: &Library, book: &mut OpenedBook, _ids: Ids) -> Result<()> {
    let mut chapter = parse_chapter(NEW_CHAPTER, chapter_title(Some("Quattro — 四"))?, "");
    chapter.replace(0..0, "Quarto capitolo: più 🌿")?;
    let intent = build_append_intent(book, &chapter)?;
    let next = state_after(book, &intent)?;
    library.apply_intent(book.manifest.book.id, &mut book.baseline, &intent)?;
    (book.manifest, book.document) = next;
    Ok(())
}

fn split(library: &Library, book: &mut OpenedBook, ids: Ids) -> Result<()> {
    // Offset 6 is the start of "città": the halves cut between two words.
    library.split_chapter_as(book, ids.chapters[0], 6, NEW_CHAPTER)
}

fn merge(library: &Library, book: &mut OpenedBook, ids: Ids) -> Result<()> {
    library.merge_chapters(book, ids.chapters[1], ids.chapters[2])
}

fn delete(library: &Library, book: &mut OpenedBook, ids: Ids) -> Result<()> {
    library.delete_chapter(book, ids.chapters[1])
}

fn restore(library: &Library, book: &mut OpenedBook, ids: Ids) -> Result<()> {
    library.restore_deleted_chapter(book, ids.chapters[1])
}

fn rename(library: &Library, book: &mut OpenedBook, ids: Ids) -> Result<()> {
    library.set_chapter_title(book, ids.chapters[2], Some("Terzo — ☕"))
}

fn reorder(library: &Library, book: &mut OpenedBook, ids: Ids) -> Result<()> {
    library.move_chapter(book, ids.chapters[2], 0)
}

/// Saves the document the operation starts from, with `edit` applied.
fn save_edited(
    library: &Library,
    book: &mut OpenedBook,
    edit: impl FnOnce(&mut BookDocument),
) -> Result<()> {
    let mut next = book.document().clone();
    edit(&mut next);
    library.save_document(book, &next)
}

fn note_record(text: &str) -> Note {
    Note {
        role: NoteRole::Page,
        id: NoteId::from_uuid(NOTE),
        target: NoteTarget::Book,
        order: 0,
        body: parse_item_body(text),
    }
}

fn darling_record(ids: Ids, text: &str) -> Darling {
    Darling {
        kind: DarlingKind::Passage,
        cut: None,
        id: DarlingId::from_uuid(DARLING),
        origin: Some(DarlingOrigin {
            title: None,
            chapter: ids.chapters[0],
            section: None,
            before: "città".to_owned(),
            after: "di notte".to_owned(),
        }),
        order: 0,
        body: parse_item_body(text),
    }
}

fn section_record(text: &str) -> SectionNote {
    SectionNote {
        id: SectionId::from_uuid(SECTION),
        card: parse_item_body(text),
        dismissed: false,
    }
}

fn seed_note(library: &Library, book: &mut OpenedBook, _ids: Ids) {
    save_edited(library, book, |next| {
        next.set_notes(vec![note_record("da fare — ✓")]).unwrap();
    })
    .unwrap();
}

fn seed_darling(library: &Library, book: &mut OpenedBook, ids: Ids) {
    save_edited(library, book, |next| {
        next.set_darlings(vec![darling_record(ids, "tagliata — 🌿")])
            .unwrap();
    })
    .unwrap();
}

fn seed_section(library: &Library, book: &mut OpenedBook, _ids: Ids) {
    save_edited(library, book, |next| {
        next.set_sections(vec![section_record("scheda — 京")])
            .unwrap();
    })
    .unwrap();
}

fn note_create(library: &Library, book: &mut OpenedBook, _ids: Ids) -> Result<()> {
    save_edited(library, book, |next| {
        next.set_notes(vec![note_record("da fare — ✓")]).unwrap();
    })
}

fn note_rewrite(library: &Library, book: &mut OpenedBook, _ids: Ids) -> Result<()> {
    save_edited(library, book, |next| {
        next.set_notes(vec![note_record("rifatta — ñ")]).unwrap();
    })
}

fn note_remove(library: &Library, book: &mut OpenedBook, _ids: Ids) -> Result<()> {
    save_edited(library, book, |next| next.set_notes(Vec::new()).unwrap())
}

fn darling_create(library: &Library, book: &mut OpenedBook, ids: Ids) -> Result<()> {
    save_edited(library, book, |next| {
        next.set_darlings(vec![darling_record(ids, "tagliata — 🌿")])
            .unwrap();
    })
}

fn darling_rewrite(library: &Library, book: &mut OpenedBook, ids: Ids) -> Result<()> {
    save_edited(library, book, |next| {
        next.set_darlings(vec![darling_record(ids, "riscritta — ß")])
            .unwrap();
    })
}

fn darling_remove(library: &Library, book: &mut OpenedBook, _ids: Ids) -> Result<()> {
    save_edited(library, book, |next| next.set_darlings(Vec::new()).unwrap())
}

fn section_create(library: &Library, book: &mut OpenedBook, _ids: Ids) -> Result<()> {
    save_edited(library, book, |next| {
        next.set_sections(vec![section_record("scheda — 京")])
            .unwrap();
    })
}

fn section_rewrite(library: &Library, book: &mut OpenedBook, _ids: Ids) -> Result<()> {
    save_edited(library, book, |next| {
        next.set_sections(vec![section_record("scheda nuova — é")])
            .unwrap();
    })
}

fn section_remove(library: &Library, book: &mut OpenedBook, _ids: Ids) -> Result<()> {
    save_edited(library, book, |next| next.set_sections(Vec::new()).unwrap())
}

fn loose_record(text: &str) -> LooseCard {
    LooseCard {
        id: SECTION,
        kind: LooseKind::Section,
        order: 0,
        body: parse_item_body(text),
    }
}

fn seed_loose(library: &Library, book: &mut OpenedBook, ids: Ids) {
    loose_create(library, book, ids).unwrap();
}

fn loose_create(library: &Library, book: &mut OpenedBook, _ids: Ids) -> Result<()> {
    save_edited(library, book, |next| {
        next.set_loose(vec![loose_record("sciolta — 🌿")]).unwrap();
    })
}

fn loose_rewrite(library: &Library, book: &mut OpenedBook, _ids: Ids) -> Result<()> {
    save_edited(library, book, |next| {
        next.set_loose(vec![loose_record("riscritta — ß")]).unwrap();
    })
}

fn loose_remove(library: &Library, book: &mut OpenedBook, _ids: Ids) -> Result<()> {
    save_edited(library, book, |next| next.set_loose(Vec::new()).unwrap())
}

/// Takes a snapshot of the book and then changes it: a text, the second chapter
/// deleted, the order and a chapter more.
fn snapshot_and_change(library: &Library, book: &mut OpenedBook, ids: Ids) {
    let moment = crate::calendar::Moment {
        seconds: 0,
        day: crate::calendar::parse_day("1970-01-01").unwrap(),
    };
    library
        .take_snapshot(book, crate::storage::SnapshotKind::Manual, moment)
        .unwrap();
    save_text(library, book, ids).unwrap();
    library.delete_chapter(book, ids.chapters[1]).unwrap();
    reorder(library, book, ids).unwrap();
    append(library, book, ids).unwrap();
}

fn replace(library: &Library, book: &mut OpenedBook, ids: Ids) -> Result<()> {
    let taken = library.snapshots(ids.book)?.snapshots.remove(0);
    let snapshot = library.read_snapshot(ids.book, &taken.id)?;
    ChapterReplacement::whole_book(book, &snapshot)?.apply(library, book)
}

const OPERATIONS: [Operation; 22] = [
    Operation {
        name: "replace",
        kind: OperationKind::Replace,
        // Two texts, the archive of one chapter removed and of one written, the
        // manifest.
        writes: 5,
        conserves_words: false,
        setup: snapshot_and_change,
        run: replace,
    },
    Operation {
        name: "text",
        kind: OperationKind::Text,
        writes: 2,
        conserves_words: false,
        setup: nothing,
        run: save_text,
    },
    Operation {
        name: "document",
        kind: OperationKind::Document,
        writes: 2,
        conserves_words: false,
        setup: nothing,
        run: save_document,
    },
    Operation {
        name: "append",
        kind: OperationKind::Append,
        writes: 2,
        conserves_words: true,
        setup: nothing,
        run: append,
    },
    Operation {
        name: "split",
        kind: OperationKind::Split,
        writes: 3,
        conserves_words: true,
        setup: nothing,
        run: split,
    },
    Operation {
        name: "merge",
        kind: OperationKind::Merge,
        writes: 2,
        conserves_words: true,
        setup: nothing,
        run: merge,
    },
    Operation {
        name: "delete",
        kind: OperationKind::Delete,
        writes: 2,
        conserves_words: true,
        setup: nothing,
        run: delete,
    },
    Operation {
        name: "restore",
        kind: OperationKind::Restore,
        writes: 2,
        conserves_words: true,
        setup: delete_second_chapter,
        run: restore,
    },
    Operation {
        name: "rename",
        kind: OperationKind::Metadata,
        writes: 1,
        conserves_words: true,
        setup: nothing,
        run: rename,
    },
    Operation {
        name: "reorder",
        kind: OperationKind::Metadata,
        writes: 1,
        conserves_words: true,
        setup: nothing,
        run: reorder,
    },
    Operation {
        name: "note_create",
        kind: OperationKind::Document,
        writes: 1,
        conserves_words: true,
        setup: nothing,
        run: note_create,
    },
    Operation {
        name: "note_rewrite",
        kind: OperationKind::Document,
        writes: 1,
        conserves_words: true,
        setup: seed_note,
        run: note_rewrite,
    },
    Operation {
        name: "note_remove",
        kind: OperationKind::Document,
        writes: 1,
        conserves_words: true,
        setup: seed_note,
        run: note_remove,
    },
    Operation {
        name: "darling_create",
        kind: OperationKind::Document,
        writes: 1,
        conserves_words: true,
        setup: nothing,
        run: darling_create,
    },
    Operation {
        name: "darling_rewrite",
        kind: OperationKind::Document,
        writes: 1,
        conserves_words: true,
        setup: seed_darling,
        run: darling_rewrite,
    },
    Operation {
        name: "darling_remove",
        kind: OperationKind::Document,
        writes: 1,
        conserves_words: true,
        setup: seed_darling,
        run: darling_remove,
    },
    Operation {
        name: "section_create",
        kind: OperationKind::Document,
        writes: 1,
        conserves_words: true,
        setup: nothing,
        run: section_create,
    },
    Operation {
        name: "section_rewrite",
        kind: OperationKind::Document,
        writes: 1,
        conserves_words: true,
        setup: seed_section,
        run: section_rewrite,
    },
    Operation {
        name: "section_remove",
        kind: OperationKind::Document,
        writes: 1,
        conserves_words: true,
        setup: seed_section,
        run: section_remove,
    },
    Operation {
        name: "loose_create",
        kind: OperationKind::Document,
        writes: 1,
        conserves_words: true,
        setup: nothing,
        run: loose_create,
    },
    Operation {
        name: "loose_rewrite",
        kind: OperationKind::Document,
        writes: 1,
        conserves_words: true,
        setup: seed_loose,
        run: loose_rewrite,
    },
    Operation {
        name: "loose_remove",
        kind: OperationKind::Document,
        writes: 1,
        conserves_words: true,
        setup: seed_loose,
        run: loose_remove,
    },
];

/// A saved library holding the fixture book in the state an operation starts
/// from. Each run works on its own copy, so every run starts from the same
/// bytes and the same identities.
struct Template {
    root: tempfile::TempDir,
    ids: Ids,
}

/// One run's private copy of the template: the library, and the book as loaded.
struct Scene {
    root: tempfile::TempDir,
    library: Library,
    book: OpenedBook,
    ids: Ids,
}

impl Template {
    fn build(operation: &Operation) -> Self {
        let root = tempfile::tempdir().unwrap();
        let library = Library::open(root.path()).unwrap();
        let mut book = library.create("Giornale — Città 🌱", "it-IT").unwrap();
        library.save(&mut book, PROSE[0]).unwrap();
        library
            .append_chapter(&mut book, Some("Due — ünï"), PROSE[1])
            .unwrap();
        library.append_chapter(&mut book, None, PROSE[2]).unwrap();
        let mut book = library.load(book.manifest.book.id).unwrap();
        let ids = Ids {
            book: book.manifest.book.id,
            chapters: [
                book.manifest.chapters[0].id,
                book.manifest.chapters[1].id,
                book.manifest.chapters[2].id,
            ],
        };
        (operation.setup)(&library, &mut book, ids);
        Self { root, ids }
    }

    /// Copies the template to a new library and loads the book from it.
    fn scene(&self) -> Scene {
        let root = tempfile::tempdir().unwrap();
        copy_tree(self.root.path(), root.path());
        let library = Library::open(root.path()).unwrap();
        let book = library.load(self.ids.book).unwrap();
        Scene {
            root,
            library,
            book,
            ids: self.ids,
        }
    }
}

impl Scene {
    fn book_dir(&self) -> PathBuf {
        self.root
            .path()
            .join("books")
            .join(self.ids.book.to_string())
    }

    /// A library opened anew on the same directory, as a restarted process would.
    fn reopened(&self) -> Library {
        Library::open(self.root.path()).unwrap()
    }
}

/// Copies the directory tree `from` to the existing directory `to`.
fn copy_tree(from: &Path, to: &Path) {
    // Every entry of one directory is visited once; directories are entered
    // recursively and regular files are copied byte for byte.
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            fs::create_dir(&target).unwrap();
            copy_tree(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), target).unwrap();
        }
    }
}

/// Every regular file below `dir` by relative path, except the advisory lock
/// and the `.tmp*` entries, which belong to no version of the book.
fn book_files(dir: &Path) -> Files {
    let mut files = Files::new();
    let mut pending = vec![dir.to_path_buf()];
    // Depth-first walk of real directories; symlinks are never followed.
    while let Some(current) = pending.pop() {
        for entry in fs::read_dir(&current).unwrap() {
            let entry = entry.unwrap();
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with(".tmp") || name == ".write-lock" {
                continue;
            }
            let kind = entry.file_type().unwrap();
            if kind.is_dir() {
                pending.push(entry.path());
            } else if kind.is_file() {
                let relative = entry.path().strip_prefix(dir).unwrap().to_owned();
                files.insert(
                    relative.to_string_lossy().into_owned(),
                    fs::read(entry.path()).unwrap(),
                );
            }
        }
    }
    files
}

/// The words of every chapter file in `files`, split on whitespace.
fn words(files: &Files) -> BTreeSet<String> {
    let mut all = BTreeSet::new();
    for (path, bytes) in files {
        if path.starts_with("manuscript/") {
            // Parsed, so that the escape of a space at the end of a chapter
            // (`&#32;`) does not make a different word.
            let source = std::str::from_utf8(bytes).unwrap();
            let text = crate::markdown::parse_body(source).visible_text();
            all.extend(text.split_whitespace().map(str::to_owned));
        }
    }
    all
}

/// What an uninterrupted run leaves behind.
struct Reference {
    files: Files,
    words_before: BTreeSet<String>,
    reach: usize,
}

impl Reference {
    fn of(operation: &Operation, template: &Template) -> Self {
        let mut scene = template.scene();
        let words_before = words(&book_files(&scene.book_dir()));
        fault::fail_at(usize::MAX);
        (operation.run)(&scene.library, &mut scene.book, scene.ids).unwrap();
        Self {
            files: book_files(&scene.book_dir()),
            words_before,
            reach: fault::points(),
        }
    }
}

/// Runs the operation with the `k`-th fault point failing.
fn run_interrupted(operation: &Operation, scene: &mut Scene, k: usize) {
    fault::fail_at(k);
    let result = (operation.run)(&scene.library, &mut scene.book, scene.ids);
    assert!(
        matches!(result, Err(Error::Io(_))),
        "{} k={k}: {result:?}",
        operation.name
    );
}

/// The book is listed, is not damaged and is in the state `expected`.
fn assert_listed(library: &Library, ids: Ids, expected: BookState, label: &str) {
    let listing = library.list().unwrap();
    assert!(listing.damaged.is_empty(), "{label}: {:?}", listing.damaged);
    assert_eq!(listing.books.len(), 1, "{label}");
    assert_eq!(listing.books[0].manifest.book.id, ids.book, "{label}");
    assert_eq!(listing.books[0].state, expected, "{label}");
}

/// The recovered book loads and holds the bytes and words of the reference run.
fn assert_matches_reference(
    operation: &Operation,
    library: &Library,
    scene: &Scene,
    reference: &Reference,
    label: &str,
) {
    library.load(scene.ids.book).unwrap();
    let files = book_files(&scene.book_dir());
    assert_eq!(files, reference.files, "{label}: bytes differ");
    let after = words(&files);
    assert_eq!(after, words(&reference.files), "{label}: words differ");
    if operation.conserves_words {
        let lost: Vec<_> = reference.words_before.difference(&after).collect();
        assert!(lost.is_empty(), "{label}: words lost {lost:?}");
    }
}

/// The state a book is listed in after the `k`-th fault of `reach`: the last
/// fault point comes after the record was cleared.
fn state_after_fault(k: usize, reach: usize) -> BookState {
    if k == reach {
        BookState::Openable
    } else {
        BookState::RecoveryPending
    }
}

/// What recovery reports after the `k`-th fault of `reach`.
fn outcome_after_fault(k: usize, reach: usize) -> RecoveryOutcome {
    if k == reach {
        RecoveryOutcome::NothingPending
    } else {
        RecoveryOutcome::Replayed
    }
}

/// Interrupts every operation at every fault point it reaches and recovers.
/// Returns the (operation, step) pairs executed.
fn run_first_fault_matrix() -> BTreeSet<(&'static str, usize)> {
    let mut pairs = BTreeSet::new();
    for operation in &OPERATIONS {
        let template = Template::build(operation);
        let reference = Reference::of(operation, &template);
        assert_eq!(
            reference.reach,
            fault::declared_reach(operation.writes),
            "{}: reach count",
            operation.name
        );
        for k in 1..=reference.reach {
            let label = format!("{} k={k}", operation.name);
            let mut scene = template.scene();
            run_interrupted(operation, &mut scene, k);
            let library = scene.reopened();
            assert_listed(
                &library,
                scene.ids,
                state_after_fault(k, reference.reach),
                &label,
            );
            let outcome = library.recover_pending(scene.ids.book).unwrap();
            assert_eq!(outcome, outcome_after_fault(k, reference.reach), "{label}");
            assert_matches_reference(operation, &library, &scene, &reference, &label);
            let again = library.recover_pending(scene.ids.book).unwrap();
            assert_eq!(again, RecoveryOutcome::NothingPending, "{label}: second");
            assert_eq!(book_files(&scene.book_dir()), reference.files, "{label}");
            pairs.insert((operation.name, k));
        }
    }
    pairs
}

#[test]
fn every_operation_recovers_at_every_journal_step() {
    let declared: usize = OPERATIONS
        .iter()
        .map(|op| fault::declared_reach(op.writes))
        .sum();

    let executed = run_first_fault_matrix();

    assert_eq!(executed.len(), declared);
}

/// Every journal operation kind. The exhaustive `match` makes a new
/// `OperationKind` variant a compile error here until it is listed, so it
/// cannot join the journal without a decision about its matrix rows.
fn every_operation_kind() -> [OperationKind; 9] {
    let all = [
        OperationKind::Text,
        OperationKind::Document,
        OperationKind::Append,
        OperationKind::Split,
        OperationKind::Merge,
        OperationKind::Delete,
        OperationKind::Restore,
        OperationKind::Metadata,
        OperationKind::Replace,
    ];
    for kind in all {
        match kind {
            OperationKind::Text
            | OperationKind::Document
            | OperationKind::Append
            | OperationKind::Split
            | OperationKind::Merge
            | OperationKind::Delete
            | OperationKind::Restore
            | OperationKind::Metadata
            | OperationKind::Replace => {}
        }
    }
    all
}

/// The (operation, step) pairs the matrix must cover: for every row, steps 1 to
/// the reach count derived from its write count.
fn expected_pairs() -> BTreeSet<(&'static str, usize)> {
    let mut pairs = BTreeSet::new();
    for operation in &OPERATIONS {
        for k in 1..=fault::declared_reach(operation.writes) {
            pairs.insert((operation.name, k));
        }
    }
    pairs
}

#[test]
fn matrix_covers_exactly_the_expected_operation_step_pairs() {
    let executed = run_first_fault_matrix();

    assert_eq!(executed, expected_pairs());
}

#[test]
fn every_journal_operation_kind_has_at_least_one_row() {
    for kind in every_operation_kind() {
        assert!(
            OPERATIONS.iter().any(|operation| operation.kind == kind),
            "{kind:?} has no row in the matrix"
        );
    }
}

#[test]
fn every_item_kind_has_a_create_a_rewrite_and_a_remove_row() {
    for item in ["note", "darling", "section"] {
        for verb in ["create", "rewrite", "remove"] {
            let name = format!("{item}_{verb}");
            let rows = OPERATIONS.iter().filter(|op| op.name == name).count();
            assert_eq!(rows, 1, "{name}: expected exactly one row");
        }
    }
}

#[test]
fn row_names_are_unique() {
    let names: BTreeSet<_> = OPERATIONS.iter().map(|operation| operation.name).collect();

    assert_eq!(names.len(), OPERATIONS.len());
}

#[test]
fn second_fault_during_recovery_still_converges_to_the_uninterrupted_state() {
    let mut pairs = 0;
    for operation in &OPERATIONS {
        let template = Template::build(operation);
        let reference = Reference::of(operation, &template);
        // The last first-fault leaves nothing to recover, so it has no second fault.
        for k in 1..reference.reach {
            let mut probe = template.scene();
            run_interrupted(operation, &mut probe, k);
            let probe_library = probe.reopened();
            fault::fail_at(usize::MAX);
            probe_library.recover_pending(probe.ids.book).unwrap();
            let recovery_reach = fault::points();
            assert!(recovery_reach >= 1, "{} k={k}", operation.name);

            for j in 1..=recovery_reach {
                let label = format!("{} k={k} j={j}", operation.name);
                let mut scene = template.scene();
                run_interrupted(operation, &mut scene, k);
                let library = scene.reopened();
                fault::fail_at(j);
                let second = library.recover_pending(scene.ids.book);
                assert!(matches!(second, Err(Error::Io(_))), "{label}: {second:?}");
                assert_listed(
                    &library,
                    scene.ids,
                    state_after_fault(j, recovery_reach),
                    &label,
                );
                let outcome = library.recover_pending(scene.ids.book).unwrap();
                assert_eq!(outcome, outcome_after_fault(j, recovery_reach), "{label}");
                assert_matches_reference(operation, &library, &scene, &reference, &label);
                pairs += 1;
            }
        }
    }
    assert!(pairs > 0);
}

/// Appends bytes to `path` (creating it when absent) as an external editor
/// would; the suffix keeps TOML files parseable.
fn edit_outside(path: &Path) -> Vec<u8> {
    let mut bytes = fs::read(path).unwrap_or_default();
    let suffix: &[u8] = if path.extension().is_some_and(|ext| ext == "toml") {
        b"\n# edited outside\n"
    } else {
        b"\nedited outside\n"
    };
    bytes.extend_from_slice(suffix);
    // An item folder is created on demand and may be gone after a removal.
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, &bytes).unwrap();
    bytes
}

#[test]
fn destination_edited_outside_keeps_both_versions_at_every_pending_step() {
    for operation in &OPERATIONS {
        let template = Template::build(operation);
        let reach = Reference::of(operation, &template).reach;
        for k in 1..reach {
            let label = format!("{} k={k}", operation.name);
            let mut scene = template.scene();
            run_interrupted(operation, &mut scene, k);
            let library = scene.reopened();
            let book_dir = scene.book_dir();
            let intent = Record::read(&book_dir).unwrap().unwrap();
            let diverged = intent.writes[0].file;
            let external = edit_outside(&book_dir.join(diverged.relative_path()));
            let intended: Vec<_> = intent.writes.iter().filter(|w| w.after.is_some()).collect();

            let outcome = library.recover_pending(scene.ids.book).unwrap();

            assert_eq!(
                outcome,
                RecoveryOutcome::KeptBoth {
                    retained: intended.len()
                },
                "{label}"
            );
            assert!(
                !library.has_pending_save(scene.ids.book).unwrap(),
                "{label}"
            );
            let outside = fs::read(book_dir.join(diverged.relative_path())).unwrap();
            assert_eq!(outside, external, "{label}: external edit overwritten");
            let mut listed: Vec<PathBuf> = library
                .retained_copies(scene.ids.book)
                .unwrap()
                .iter()
                .map(|copy| copy.file.relative_path())
                .collect();
            let mut expected: Vec<PathBuf> = intended
                .iter()
                .map(|write| write.file.relative_path())
                .collect();
            listed.sort();
            expected.sort();
            assert_eq!(listed, expected, "{label}: retained_copies");
            let kept = book_dir
                .join("conflicts")
                .join(intent.id.hyphenated().to_string());
            for write in &intended {
                let copy = fs::read_to_string(kept.join(write.file.relative_path())).unwrap();
                assert_eq!(Some(copy), write.after, "{label}: retained bytes");
            }
            library.load(scene.ids.book).unwrap();
        }
    }
}

/// Plants the orphans a crash between staging and publication leaves: a file, a
/// directory with a file in it, and a dangling symlink, each named `.tmp*`.
/// Returns what to compare afterwards: path and a description of its content.
fn plant_orphans(directory: &Path) -> Vec<(PathBuf, String)> {
    let file = directory.join(".tmpOrphanFile");
    fs::write(&file, "half-written 🌱").unwrap();
    let stray = directory.join(".tmpStrayDir");
    fs::create_dir(&stray).unwrap();
    fs::write(stray.join("inner"), "inner").unwrap();
    let link = directory.join(".tmpDanglingLink");
    symlink("/nonexistent/stesura-fault-matrix", &link).unwrap();
    vec![
        (file, "file:half-written 🌱".to_owned()),
        (stray.join("inner"), "file:inner".to_owned()),
        (link, "link:/nonexistent/stesura-fault-matrix".to_owned()),
    ]
}

/// Describes an orphan the way `plant_orphans` recorded it.
fn describe(path: &Path) -> String {
    let kind = fs::symlink_metadata(path).unwrap().file_type();
    if kind.is_symlink() {
        return format!("link:{}", fs::read_link(path).unwrap().display());
    }
    format!("file:{}", fs::read_to_string(path).unwrap())
}

#[test]
fn orphan_tmp_entries_never_damage_block_or_vanish_at_any_step() {
    for operation in &OPERATIONS {
        let template = Template::build(operation);
        let reference = Reference::of(operation, &template);
        for k in 1..=reference.reach {
            let label = format!("{} k={k}", operation.name);
            let mut scene = template.scene();
            run_interrupted(operation, &mut scene, k);
            let book_dir = scene.book_dir();
            let mut orphans = plant_orphans(&book_dir);
            orphans.extend(plant_orphans(&book_dir.join("manuscript")));
            orphans.extend(plant_orphans(&scene.root.path().join("books")));
            let library = scene.reopened();

            assert_listed(
                &library,
                scene.ids,
                state_after_fault(k, reference.reach),
                &label,
            );
            let outcome = library.recover_pending(scene.ids.book).unwrap();
            assert_eq!(outcome, outcome_after_fault(k, reference.reach), "{label}");
            assert_matches_reference(operation, &library, &scene, &reference, &label);
            for (path, expected) in &orphans {
                assert_eq!(&describe(path), expected, "{label}: {}", path.display());
            }
        }
    }
}
