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
use super::record::Intent as Record;
use super::*;
use crate::document::model::PlaceholderId;
use crate::document::PlaceholderRecord;
use crate::manuscript::{Manuscript, Position};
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
/// Identity of the placeholder record the document save adds.
const PLACEHOLDER: Uuid = Uuid::from_u128(0x1d2c_3b4a_5968_4776_8554_6342_3120_0f1e);

/// Identities of the fixture book and of its chapters, in manifest order.
#[derive(Clone, Copy)]
struct Ids {
    book: Uuid,
    chapters: [Uuid; 3],
}

/// One journalled operation and the number of fault points it must reach.
struct Operation {
    name: &'static str,
    /// Reach count an uninterrupted run must show: `IntentStaged`, a staging and
    /// a publication per write (the manifest counts as a write), and
    /// `IntentCleared`. Derived from the writes of the operation, not measured.
    declared_reach: usize,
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
    let record = PlaceholderRecord::new(
        PlaceholderId::from_uuid(PLACEHOLDER),
        "da fare — ✓".to_owned(),
        false,
    )
    .unwrap();
    next.set_placeholders(vec![record]).unwrap();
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
    (book.manifest, book.markdown, book.document) = next;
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

const OPERATIONS: [Operation; 9] = [
    Operation {
        name: "text",
        declared_reach: 6,
        conserves_words: false,
        setup: nothing,
        run: save_text,
    },
    Operation {
        name: "document",
        declared_reach: 6,
        conserves_words: false,
        setup: nothing,
        run: save_document,
    },
    Operation {
        name: "append",
        declared_reach: 6,
        conserves_words: true,
        setup: nothing,
        run: append,
    },
    Operation {
        name: "split",
        declared_reach: 8,
        conserves_words: true,
        setup: nothing,
        run: split,
    },
    Operation {
        name: "merge",
        declared_reach: 6,
        conserves_words: true,
        setup: nothing,
        run: merge,
    },
    Operation {
        name: "delete",
        declared_reach: 6,
        conserves_words: true,
        setup: nothing,
        run: delete,
    },
    Operation {
        name: "restore",
        declared_reach: 6,
        conserves_words: true,
        setup: delete_second_chapter,
        run: restore,
    },
    Operation {
        name: "rename",
        declared_reach: 4,
        conserves_words: true,
        setup: nothing,
        run: rename,
    },
    Operation {
        name: "reorder",
        declared_reach: 4,
        conserves_words: true,
        setup: nothing,
        run: reorder,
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
/// Returns the number of (operation, step) pairs executed.
fn run_first_fault_matrix() -> usize {
    let mut pairs = 0;
    for operation in &OPERATIONS {
        let template = Template::build(operation);
        let reference = Reference::of(operation, &template);
        assert_eq!(
            reference.reach, operation.declared_reach,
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
            pairs += 1;
        }
    }
    pairs
}

#[test]
fn every_operation_recovers_at_every_journal_step() {
    let declared: usize = OPERATIONS.iter().map(|op| op.declared_reach).sum();

    let executed = run_first_fault_matrix();

    assert_eq!(executed, declared);
}

#[test]
fn declared_reach_is_one_per_stage_two_per_write_and_one_per_clear() {
    // text: 2 chapters; document: chapter and annotations; append: chapter and
    // manifest; split: 2 chapters and manifest; merge: chapter and manifest;
    // delete and restore: archive and manifest; rename and reorder: manifest.
    let writes = [2, 2, 2, 3, 2, 2, 2, 1, 1];
    let derived: Vec<usize> = writes.iter().map(|writes| 1 + 2 * writes + 1).collect();

    let declared: Vec<usize> = OPERATIONS.iter().map(|op| op.declared_reach).collect();

    assert_eq!(declared, derived);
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
