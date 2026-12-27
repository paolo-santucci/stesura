//! Acceptance tests of the versioned book format (M4, TASK-39).
//!
//! These tests drive the public storage API over golden book directories kept
//! in `tests/golden/books/`: one single-chapter book per modelled element and per
//! preserved foreign syntax (the same bytes as `tests/golden/chapters/`), a
//! five-chapter `full_book` with four notes and one section file, and a
//! `darling_book` with one Darling. The books follow the ADR-15 layout: item
//! files with a `+++` header, no index files and no first-text syntax. Every book is copied into a fresh temporary
//! library, so no test reads or writes outside its own directory. All text is
//! synthetic.
//!
//! "Nothing was modified" is always asserted with a directory snapshot: the
//! relative name and the exact bytes of every file below the book, apart from
//! the advisory lock file, which loading creates and no format rule covers.

use super::book_file::BookFile;
use super::journal::record::{FileWrite, Intent, OperationKind};
use super::load_report::LoadReport;
use super::{BookState, DamageReason, Library, Manifest, OpenedBook, RecoveryOutcome};
use crate::Error;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use uuid::Uuid;

/// Name of the advisory lock file, excluded from every snapshot.
const LOCK_FILE: &str = ".write-lock";
/// Name of the pending-save intent inside a book directory.
const INTENT_FILE: &str = ".pending-save.toml";
/// Golden books that are not single-chapter element books.
const COMPOSITE_BOOKS: [&str; 2] = ["full_book", "darling_book"];
/// Element books whose chapter is plain prose; every other element book holds
/// markup or foreign syntax and must refuse prose access.
const PLAIN_ELEMENT_BOOKS: [&str; 3] = ["body_paragraphs", "escaped_text", "no_final_newline"];

/// A temporary library that golden books are copied into.
struct TempLibrary {
    root: tempfile::TempDir,
    library: Library,
}

/// One golden book installed in a [TempLibrary].
struct Installed {
    id: Uuid,
    dir: PathBuf,
}

impl TempLibrary {
    fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        let library = Library::open(root.path()).unwrap();
        Self { root, library }
    }

    /// Copies the golden book `name` into `books/<its book id>`.
    fn install(&self, name: &str) -> Installed {
        let source = golden_dir().join(name);
        let manifest = Manifest::parse(&fs::read_to_string(source.join("book.toml")).unwrap())
            .unwrap_or_else(|error| panic!("golden book {name} has no valid manifest: {error:?}"));
        let id = manifest.book.id;
        let dir = self.root.path().join("books").join(id.to_string());
        copy_tree(&source, &dir);
        Installed { id, dir }
    }
}

fn golden_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden/books")
}

/// Names of every golden book directory, sorted.
fn golden_names() -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(golden_dir())
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

/// Names of the single-chapter element books.
fn element_names() -> Vec<String> {
    golden_names()
        .into_iter()
        .filter(|name| !COMPOSITE_BOOKS.contains(&name.as_str()))
        .collect()
}

/// Recursive copy of `from` to `to`, byte for byte.
fn copy_tree(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    // Every entry of one directory level is copied; subdirectories recurse.
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_tree(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), target).unwrap();
        }
    }
}

/// Relative name and exact bytes of every file below `dir`, lock file excluded.
fn snapshot(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut files = BTreeMap::new();
    let mut pending = vec![dir.to_path_buf()];
    // Depth-first walk; each file is recorded once under its relative path.
    while let Some(current) = pending.pop() {
        for entry in fs::read_dir(current).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                pending.push(path);
            } else if path.file_name().unwrap() != LOCK_FILE {
                let relative = path.strip_prefix(dir).unwrap().to_path_buf();
                files.insert(relative, fs::read(&path).unwrap());
            }
        }
    }
    files
}

/// The relative names whose bytes differ, or that exist on one side only.
fn changed_files(
    before: &BTreeMap<PathBuf, Vec<u8>>,
    after: &BTreeMap<PathBuf, Vec<u8>>,
) -> Vec<PathBuf> {
    let mut names: Vec<&PathBuf> = before.keys().chain(after.keys()).collect();
    names.sort();
    names.dedup();
    names
        .into_iter()
        .filter(|name| before.get(*name) != after.get(*name))
        .cloned()
        .collect()
}

fn chapter_path(dir: &Path, id: Uuid) -> PathBuf {
    dir.join(BookFile::Chapter(id).relative_path())
}

// ---------------------------------------------------------------------------
// Golden books: load, protection, identical save, single-file edit
// ---------------------------------------------------------------------------

#[test]
fn every_golden_book_loads() {
    let golden = golden_names();
    assert!(golden.len() >= 25, "{golden:?}");
    for name in golden {
        let library = TempLibrary::new();
        let book = library.install(&name);

        let loaded = library.library.load(book.id);

        assert!(loaded.is_ok(), "{name}: {:?}", loaded.err());
    }
}

/// Folders whose files are items: a TOML header between `+++` fences, then a body.
const ITEM_FOLDERS: [&str; 4] = ["sections", "notes", "darlings", "loose"];

/// Every file below `dir`, relative to it, sorted.
fn relative_files(dir: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = snapshot(dir).into_keys().collect();
    files.sort();
    files
}

/// What a book directory holds that the ADR-15 layout does not allow, one line
/// per finding: an index or a first-text sidecar file, a first-text section
/// marker, a schema version other than 2, an item file without its header.
fn layout_violations(dir: &Path) -> Vec<String> {
    let forbidden_names = [first_text_sidecar_name(), "index.toml".to_owned()];
    let forbidden_marker = ["*** ", "{#s-"].concat();
    let mut violations = Vec::new();
    // Every file of the book is read once and judged by its place and its text.
    for relative in relative_files(dir) {
        let shown = relative.display().to_string();
        let name = relative.file_name().unwrap().to_string_lossy().into_owned();
        let text = fs::read_to_string(dir.join(&relative)).unwrap();
        if forbidden_names.contains(&name) {
            violations.push(format!("{shown}: file not part of the layout"));
        }
        if text.contains(forbidden_marker.as_str()) {
            violations.push(format!("{shown}: first-text section marker"));
        }
        if text.contains("schema_version = 1") {
            violations.push(format!("{shown}: schema_version = 1"));
        }
        let folder = relative.parent().unwrap().to_string_lossy().into_owned();
        let is_item = ITEM_FOLDERS.contains(&folder.as_str()) && name.ends_with(".md");
        if is_item && !text.starts_with("+++\nschema_version = 2\n") {
            violations.push(format!("{shown}: item without a version 2 header"));
        }
        if name == "book.toml" && !text.starts_with("schema_version = 2\n") {
            violations.push(format!("{shown}: manifest is not version 2"));
        }
    }
    violations
}

#[test]
fn every_golden_book_follows_the_adr_15_layout() {
    for name in golden_names() {
        let violations = layout_violations(&golden_dir().join(&name));

        assert!(violations.is_empty(), "{name}: {violations:#?}");
    }
}

#[test]
fn every_golden_book_loads_without_a_finding() {
    for name in golden_names() {
        let library = TempLibrary::new();
        let book = library.install(&name);

        let opened = library.library.load(book.id).unwrap();

        assert_eq!(*opened.load_report(), LoadReport::default(), "{name}");
    }
}

#[test]
fn the_golden_books_hold_sections_notes_and_darlings_as_item_files() {
    let mut kinds = Vec::new();
    for name in golden_names() {
        let library = TempLibrary::new();
        let book = library.install(&name);
        let opened = library.library.load(book.id).unwrap();
        for (kind, count) in [
            ("sections", opened.document().sections().len()),
            ("notes", opened.document().notes().len()),
            ("darlings", opened.document().darlings().len()),
        ] {
            let files = fs::read_dir(book.dir.join(kind)).map_or(0, |entries| entries.count());
            assert_eq!(files, count, "{name}: {kind}");
            if count > 0 {
                kinds.push(kind);
            }
        }
    }

    kinds.sort_unstable();
    kinds.dedup();
    assert_eq!(kinds, ["darlings", "notes", "sections"]);
}

#[test]
fn a_changed_byte_in_a_golden_item_file_is_reported_by_the_layout_check() {
    let library = TempLibrary::new();
    let book = library.install("full_book");
    let section = relative_files(&book.dir)
        .into_iter()
        .find(|path| path.starts_with("sections"))
        .expect("full_book has a section file");
    let path = book.dir.join(section);
    let text = fs::read_to_string(&path).unwrap();
    fs::write(
        &path,
        text.replacen("schema_version = 2", "schema_version = 1", 1),
    )
    .unwrap();

    let violations = layout_violations(&book.dir);

    assert_eq!(violations.len(), 2, "{violations:#?}");
}

#[test]
fn plain_element_books_expose_their_prose() {
    for name in PLAIN_ELEMENT_BOOKS {
        let library = TempLibrary::new();
        let book = library.install(name);
        let opened = library.library.load(book.id).unwrap();

        let prose = opened.prose();

        assert!(prose.is_ok(), "{name}: {prose:?}");
    }
}

#[test]
fn non_plain_element_books_refuse_prose_as_protected_content() {
    for name in element_names() {
        if PLAIN_ELEMENT_BOOKS.contains(&name.as_str()) {
            continue;
        }
        let library = TempLibrary::new();
        let book = library.install(&name);
        let opened = library.library.load(book.id).unwrap();

        let prose = opened.prose();

        assert!(
            matches!(prose, Err(Error::ProtectedContent)),
            "{name}: {prose:?}"
        );
    }
}

#[test]
fn saving_the_loaded_document_unchanged_leaves_every_file_identical() {
    for name in golden_names() {
        let library = TempLibrary::new();
        let book = library.install(&name);
        let mut opened = library.library.load(book.id).unwrap();
        let unchanged = opened.document().clone();
        let before = snapshot(&book.dir);

        let result = library.library.save_document(&mut opened, &unchanged);

        assert!(result.is_ok(), "{name}: {result:?}");
        assert_eq!(snapshot(&book.dir), before, "{name}");
    }
}

#[test]
fn saving_the_loaded_document_unchanged_stages_no_intent() {
    for name in golden_names() {
        let library = TempLibrary::new();
        let book = library.install(&name);
        let mut opened = library.library.load(book.id).unwrap();
        let unchanged = opened.document().clone();

        library
            .library
            .save_document(&mut opened, &unchanged)
            .unwrap();

        assert!(!book.dir.join(INTENT_FILE).exists(), "{name}");
    }
}

#[test]
fn an_edit_in_chapter_two_changes_only_that_chapter_file() {
    let library = TempLibrary::new();
    let book = library.install("full_book");
    let mut opened = library.library.load(book.id).unwrap();
    let second = opened.manifest.chapters[1].id;
    let before = snapshot(&book.dir);

    library
        .library
        .save_chapter(
            &mut opened,
            second,
            "Secondo capitolo, riscritto: è già sera.",
        )
        .unwrap();

    let changed = changed_files(&before, &snapshot(&book.dir));
    assert_eq!(
        changed,
        vec![BookFile::Chapter(second).relative_path()],
        "only the edited chapter file may change"
    );
}

#[test]
fn the_edit_in_chapter_two_is_what_a_reload_reads() {
    let library = TempLibrary::new();
    let book = library.install("full_book");
    let mut opened = library.library.load(book.id).unwrap();
    let second = opened.manifest.chapters[1].id;
    let text = "Secondo capitolo, riscritto: è già sera.";

    library
        .library
        .save_chapter(&mut opened, second, text)
        .unwrap();

    let reloaded = library.library.load(book.id).unwrap();
    assert_eq!(reloaded.chapter_prose(second).unwrap(), text);
}

// ---------------------------------------------------------------------------
// External-change matrix (FR-19, FR-20)
// ---------------------------------------------------------------------------

/// A mutation of an opened book. The ids are those of the four chapters of
/// `full_book` in manifest order.
type Mutation = fn(&Library, &mut OpenedBook, [Uuid; 4]) -> crate::Result<()>;

/// An outside change to the files of the book directory.
type ExternalEdit = fn(&Path, [Uuid; 4]);

/// Every mutator of an opened book, with the name used in failure messages.
/// The legacy `save` needs a one-chapter book and is covered on its own.
fn mutations() -> Vec<(&'static str, Mutation)> {
    vec![
        ("save_chapter", |library, opened, ids| {
            library.save_chapter(opened, ids[1], "nuovo testo")
        }),
        ("save_document", |library, opened, ids| {
            let mut next = opened.document().clone();
            let chapter = next.chapter_mut(ids[1]).ok_or(Error::InvalidLocation)?;
            let end = chapter.body().offsets().len();
            chapter.replace(0..end, "nuovo testo")?;
            library.save_document(opened, &next)
        }),
        ("append_chapter", |library, opened, _| {
            library
                .append_chapter(opened, Some("Nuovo"), "testo")
                .map(drop)
        }),
        ("split_chapter", |library, opened, ids| {
            library.split_chapter(opened, ids[0], 3).map(drop)
        }),
        ("merge_chapters", |library, opened, ids| {
            library.merge_chapters(opened, ids[0], ids[1])
        }),
        ("delete_chapter", |library, opened, ids| {
            library.delete_chapter(opened, ids[1])
        }),
        ("restore_deleted_chapter", |library, opened, ids| {
            library.restore_deleted_chapter(opened, ids[2])
        }),
        ("set_chapter_title", |library, opened, ids| {
            library.set_chapter_title(opened, ids[1], Some("Titolo"))
        }),
        ("move_chapter", |library, opened, ids| {
            library.move_chapter(opened, ids[1], 0)
        }),
    ]
}

/// `full_book` loaded, with its third chapter deleted so that
/// `restore_deleted_chapter` has something to restore.
fn matrix_book() -> (TempLibrary, Installed, OpenedBook, [Uuid; 4]) {
    let library = TempLibrary::new();
    let book = library.install("full_book");
    let mut opened = library.library.load(book.id).unwrap();
    let ids = [0, 1, 2, 3].map(|index| opened.manifest.chapters[index].id);
    library.library.delete_chapter(&mut opened, ids[2]).unwrap();
    (library, book, opened, ids)
}

/// Applies `edit` behind the back of every mutator in turn and requires each
/// to refuse with `ExternalChange`, with no intent and no file touched.
fn assert_every_mutation_refuses(edit: ExternalEdit) {
    for (name, mutation) in mutations() {
        let (library, book, mut opened, ids) = matrix_book();
        edit(&book.dir, ids);
        let before = snapshot(&book.dir);

        let result = mutation(&library.library, &mut opened, ids);

        assert!(
            matches!(result, Err(Error::ExternalChange)),
            "{name}: {result:?}"
        );
        assert_eq!(snapshot(&book.dir), before, "{name}: a file was modified");
        assert!(
            !book.dir.join(INTENT_FILE).exists(),
            "{name}: intent staged"
        );
    }
}

#[test]
fn an_edited_chapter_blocks_every_mutation() {
    assert_every_mutation_refuses(|dir, ids| {
        let path = chapter_path(dir, ids[0]);
        let mut text = fs::read_to_string(&path).unwrap();
        text.push_str("Aggiunta esterna.\n");
        fs::write(path, text).unwrap();
    });
}

#[test]
fn an_edited_manifest_blocks_every_mutation() {
    assert_every_mutation_refuses(|dir, _| {
        let path = dir.join("book.toml");
        let mut text = fs::read_to_string(&path).unwrap();
        text.push_str("# modificato fuori\n");
        fs::write(path, text).unwrap();
    });
}

#[test]
fn an_edited_item_file_blocks_every_mutation() {
    // The golden notes are still first-text files without a header: damaged
    // items, whose bytes are in the baseline all the same (MR-10).
    assert_every_mutation_refuses(|dir, _| {
        let path = dir.join("notes/00000000-0000-4000-8000-000005000001.md");
        let mut text = fs::read_to_string(&path).unwrap();
        text.push_str("# modificato fuori\n");
        fs::write(path, text).unwrap();
    });
}

#[test]
fn a_foreign_file_added_to_an_item_folder_blocks_every_mutation() {
    assert_every_mutation_refuses(|dir, _| {
        fs::create_dir(dir.join("darlings")).unwrap();
        fs::write(dir.join("darlings/index.toml"), "schema_version = 2\n").unwrap();
    });
}

#[test]
fn a_deleted_item_file_blocks_every_mutation() {
    assert_every_mutation_refuses(|dir, _| {
        fs::remove_file(dir.join("notes/00000000-0000-4000-8000-000005000004.md")).unwrap();
    });
}

#[test]
fn a_deleted_chapter_file_blocks_every_mutation() {
    assert_every_mutation_refuses(|dir, ids| {
        fs::remove_file(chapter_path(dir, ids[0])).unwrap();
    });
}

#[test]
fn legacy_save_refuses_an_outside_change_and_writes_nothing() {
    let edits: [(&str, ExternalEdit); 3] = [
        ("edited chapter", |dir, ids| {
            fs::write(chapter_path(dir, ids[0]), "Fuori.\n").unwrap();
        }),
        ("edited manifest", |dir, _| {
            let path = dir.join("book.toml");
            let mut text = fs::read_to_string(&path).unwrap();
            text.push_str("# modificato fuori\n");
            fs::write(path, text).unwrap();
        }),
        ("deleted chapter", |dir, ids| {
            fs::remove_file(chapter_path(dir, ids[0])).unwrap();
        }),
    ];
    for (name, edit) in edits {
        let library = TempLibrary::new();
        let book = library.install("body_paragraphs");
        let mut opened = library.library.load(book.id).unwrap();
        let chapter = opened.manifest.chapters[0].id;
        edit(&book.dir, [chapter; 4]);
        let before = snapshot(&book.dir);

        let result = library.library.save(&mut opened, "Testo locale.");

        assert!(
            matches!(result, Err(Error::ExternalChange)),
            "{name}: {result:?}"
        );
        assert_eq!(snapshot(&book.dir), before, "{name}");
    }
}

/// EC-34: two handles on one book. The first save wins; the second handle's
/// every mutation is refused and touches nothing.
#[test]
fn a_second_handle_on_a_saved_book_is_refused_by_every_mutation() {
    for (name, mutation) in mutations() {
        let library = TempLibrary::new();
        let book = library.install("full_book");
        let mut setup = library.library.load(book.id).unwrap();
        let ids = [0, 1, 2, 3].map(|index| setup.manifest.chapters[index].id);
        // The third chapter is deleted first so that a restore has a target.
        library.library.delete_chapter(&mut setup, ids[2]).unwrap();
        let mut first = library.library.load(book.id).unwrap();
        let mut second = library.library.load(book.id).unwrap();
        library
            .library
            .save_chapter(&mut first, ids[0], "Scritto dal primo handle.")
            .unwrap();
        let before = snapshot(&book.dir);

        let result = mutation(&library.library, &mut second, ids);

        assert!(
            matches!(result, Err(Error::ExternalChange)),
            "{name}: {result:?}"
        );
        assert_eq!(snapshot(&book.dir), before, "{name}: a file was modified");
    }
}

#[test]
fn the_handle_that_saved_first_stays_usable() {
    let library = TempLibrary::new();
    let book = library.install("full_book");
    let mut first = library.library.load(book.id).unwrap();
    let _second = library.library.load(book.id).unwrap();
    let chapter = first.manifest.chapters[0].id;
    library
        .library
        .save_chapter(&mut first, chapter, "Prima versione.")
        .unwrap();

    let result = library
        .library
        .save_chapter(&mut first, chapter, "Seconda versione.");

    assert!(result.is_ok(), "{result:?}");
}

// ---------------------------------------------------------------------------
// Listing (FR-24 to FR-26)
// ---------------------------------------------------------------------------

/// A pending text intent that replaces the first chapter of `opened` with
/// `after`, written to `dir` as the record an interrupted save leaves.
fn write_recoverable_intent(dir: &Path, opened: &OpenedBook, after: &str) {
    let file = BookFile::Chapter(opened.manifest.chapters[0].id);
    let intent = Intent::new(
        OperationKind::Text,
        vec![FileWrite {
            file,
            before: file.read_text(dir).unwrap(),
            after: Some(after.into()),
        }],
    );
    fs::write(dir.join(INTENT_FILE), toml::to_string(&intent).unwrap()).unwrap();
}

/// A library with one book in each state the listing distinguishes. Returns
/// the library and the ids of the healthy, recoverable, version-1, damaged
/// and untrusted-journal books.
fn mixed_library() -> (TempLibrary, [Uuid; 5]) {
    let library = TempLibrary::new();
    let healthy = library.install("emphasis");
    let version_one = library.install("strike");
    let damaged = library.install("underline");
    let untrusted = library.install("flush");

    let mut recoverable = library.library.create("Recuperabile", "it").unwrap();
    library.library.save(&mut recoverable, "uno").unwrap();
    let recoverable_dir = library
        .root
        .path()
        .join("books")
        .join(recoverable.manifest.book.id.to_string());
    write_recoverable_intent(&recoverable_dir, &recoverable, "due\n");

    let manifest = fs::read_to_string(version_one.dir.join("book.toml")).unwrap();
    fs::write(
        version_one.dir.join("book.toml"),
        manifest.replacen("schema_version = 2", "schema_version = 1", 1),
    )
    .unwrap();
    fs::write(damaged.dir.join("book.toml"), "not = [toml").unwrap();
    fs::create_dir(untrusted.dir.join(INTENT_FILE)).unwrap();

    let ids = [
        healthy.id,
        recoverable.manifest.book.id,
        version_one.id,
        damaged.id,
        untrusted.id,
    ];
    (library, ids)
}

#[test]
fn listing_reports_the_healthy_and_the_recoverable_book_with_their_state() {
    let (library, [healthy, recoverable, ..]) = mixed_library();

    let listing = library.library.list().unwrap();

    let books: Vec<(Uuid, BookState)> = listing
        .books
        .iter()
        .map(|book| (book.manifest.book.id, book.state))
        .collect();
    assert_eq!(
        books,
        vec![
            (healthy, BookState::Openable),
            (recoverable, BookState::RecoveryPending)
        ]
    );
}

#[test]
fn listing_names_each_damaged_book_with_its_reason() {
    let (library, [_, _, version_one, damaged, untrusted]) = mixed_library();

    let listing = library.library.list().unwrap();

    let reasons: BTreeMap<Uuid, DamageReason> = listing
        .damaged
        .iter()
        .map(|book| (book.id, book.reason))
        .collect();
    assert_eq!(
        reasons,
        BTreeMap::from([
            (version_one, DamageReason::UnsupportedVersion),
            (damaged, DamageReason::InvalidManifest),
            (untrusted, DamageReason::UntrustedJournal),
        ])
    );
}

#[test]
fn listing_writes_nothing() {
    let (library, _) = mixed_library();
    let before = snapshot(library.root.path());

    library.library.list().unwrap();

    assert_eq!(snapshot(library.root.path()), before);
}

#[test]
fn recovery_started_from_the_listing_finishes_the_write_and_the_book_opens() {
    let (library, [_, recoverable, ..]) = mixed_library();
    let listed = library.library.list().unwrap();
    assert!(listed.books.iter().any(
        |book| book.manifest.book.id == recoverable && book.state == BookState::RecoveryPending
    ));

    // The typed recovery the listing hands over to.
    let recovered = library.library.recover_pending(recoverable).unwrap();

    let opened = library.library.load(recoverable).unwrap();
    let first = opened.manifest.chapters[0].id;
    assert_eq!(recovered, RecoveryOutcome::Replayed);
    assert_eq!(opened.chapter_prose(first).unwrap(), "due");
}

#[test]
fn a_recovered_book_is_listed_as_openable() {
    let (library, [_, recoverable, ..]) = mixed_library();
    library.library.recover_pending(recoverable).unwrap();

    let listing = library.library.list().unwrap();

    let state = listing
        .books
        .iter()
        .find(|book| book.manifest.book.id == recoverable)
        .map(|book| book.state);
    assert_eq!(state, Some(BookState::Openable));
}

// ---------------------------------------------------------------------------
// Retained copies (FR-21, FR-23)
// ---------------------------------------------------------------------------

const INTENDED_FIRST: &str = "Voluto per il primo. 🌱\n";
const INTENDED_SECOND: &str = "Voluto per il secondo.\n";

/// A recovery whose first destination diverged. The intent was prepared
/// against text that is no longer on disk, as when a file is edited outside
/// between the check of the baseline and the publication. Returns the
/// library, the book, its chapter ids, the intent id and the snapshot of the
/// book before the recovery.
fn diverged_recovery() -> (
    TempLibrary,
    Installed,
    [Uuid; 4],
    Uuid,
    BTreeMap<PathBuf, Vec<u8>>,
) {
    let library = TempLibrary::new();
    let book = library.install("full_book");
    let mut opened = library.library.load(book.id).unwrap();
    let ids = [0, 1, 2, 3].map(|index| opened.manifest.chapters[index].id);
    let second_on_disk = fs::read_to_string(chapter_path(&book.dir, ids[1])).unwrap();
    let intent = Intent::new(
        OperationKind::Text,
        vec![
            FileWrite {
                file: BookFile::Chapter(ids[0]),
                before: Some("Testo che non è più su disco.\n".into()),
                after: Some(INTENDED_FIRST.into()),
            },
            FileWrite {
                file: BookFile::Chapter(ids[1]),
                before: Some(second_on_disk),
                after: Some(INTENDED_SECOND.into()),
            },
        ],
    );
    let before = snapshot(&book.dir);

    let result = library
        .library
        .apply_intent(book.id, &mut opened.baseline, &intent);

    assert!(
        matches!(result, Err(Error::ExternalChange)),
        "a diverged destination must be reported: {result:?}"
    );
    (library, book, ids, intent.id, before)
}

#[test]
fn diverged_recovery_keeps_every_file_on_disk_as_it_was() {
    let (_library, book, _, _, before) = diverged_recovery();

    let after = snapshot(&book.dir);

    let outside_conflicts: Vec<PathBuf> = changed_files(&before, &after)
        .into_iter()
        .filter(|name| !name.starts_with("conflicts"))
        .collect();
    assert_eq!(outside_conflicts, Vec::<PathBuf>::new());
}

#[test]
fn diverged_recovery_clears_the_intent() {
    let (_library, book, ..) = diverged_recovery();

    assert!(!book.dir.join(INTENT_FILE).exists());
}

#[test]
fn diverged_recovery_writes_the_intended_bytes_under_conflicts_of_the_intent() {
    let (_library, book, ids, intent, _) = diverged_recovery();
    let retained = book
        .dir
        .join("conflicts")
        .join(intent.hyphenated().to_string());

    let first = fs::read_to_string(retained.join(BookFile::Chapter(ids[0]).relative_path()));
    let second = fs::read_to_string(retained.join(BookFile::Chapter(ids[1]).relative_path()));

    assert_eq!(
        (first.unwrap(), second.unwrap()),
        (INTENDED_FIRST.to_string(), INTENDED_SECOND.to_string())
    );
}

#[test]
fn retained_copies_are_listed_in_write_order_with_their_reason() {
    let (library, book, ids, intent, _) = diverged_recovery();

    let copies = library.library.retained_copies(book.id).unwrap();

    let listed: Vec<(Uuid, BookFile, String)> = copies
        .iter()
        .map(|copy| (copy.intent, copy.file, format!("{:?}", copy.reason)))
        .collect();
    assert_eq!(
        listed,
        vec![
            (intent, BookFile::Chapter(ids[0]), "Diverged".to_string()),
            (intent, BookFile::Chapter(ids[1]), "NotApplied".to_string()),
        ]
    );
}

#[test]
fn read_retained_returns_the_intended_text_of_each_copy() {
    let (library, book, ..) = diverged_recovery();
    let copies = library.library.retained_copies(book.id).unwrap();

    let texts: Vec<String> = copies
        .iter()
        .map(|copy| library.library.read_retained(book.id, copy).unwrap())
        .collect();

    assert_eq!(
        texts,
        vec![INTENDED_FIRST.to_string(), INTENDED_SECOND.to_string()]
    );
}

#[test]
fn later_saves_listing_and_loading_never_touch_retained_copies() {
    let (library, book, ids, intent, _) = diverged_recovery();
    let retained = book
        .dir
        .join("conflicts")
        .join(intent.hyphenated().to_string());
    let kept = snapshot(&retained);

    let mut opened = library.library.load(book.id).unwrap();
    library
        .library
        .save_chapter(&mut opened, ids[1], "Una nuova versione.")
        .unwrap();
    library
        .library
        .append_chapter(&mut opened, Some("Dopo"), "In fondo.")
        .unwrap();
    library.library.list().unwrap();
    library.library.load(book.id).unwrap();

    assert_eq!(snapshot(&retained), kept);
}

#[test]
fn a_retained_copy_is_still_readable_after_later_saves() {
    let (library, book, ids, ..) = diverged_recovery();
    let mut opened = library.library.load(book.id).unwrap();
    library
        .library
        .save_chapter(&mut opened, ids[1], "Una nuova versione.")
        .unwrap();

    let copies = library.library.retained_copies(book.id).unwrap();

    let first = library.library.read_retained(book.id, &copies[0]).unwrap();
    assert_eq!(first, INTENDED_FIRST);
}

// ---------------------------------------------------------------------------
// First-text vocabulary removal (M4 rework, ADR-15)
// ---------------------------------------------------------------------------

/// Name of the file the first text of the format kept placeholders in. Built at
/// run time so that this test does not itself contain the removed vocabulary.
fn first_text_sidecar_name() -> String {
    ["annotations", ".toml"].concat()
}

#[test]
fn item_writes_never_touch_or_add_index_files() {
    for (name, folder) in [("full_book", "notes"), ("darling_book", "darlings")] {
        let library = TempLibrary::new();
        let book = library.install(name);
        // A leftover index of an earlier build, planted before the load: the
        // golden books have none.
        let index = book.dir.join(folder).join("index.toml");
        fs::create_dir_all(book.dir.join(folder)).unwrap();
        fs::write(&index, "schema_version = 2\n").unwrap();
        let mut opened = library.library.load(book.id).unwrap();
        let index_bytes = fs::read(&index).unwrap();
        let mut next = opened.document().clone();
        let chapter = opened.manifest.chapters[0].id;
        next.set_notes(vec![crate::document::Note {
            role: crate::document::NoteRole::Page,
            id: crate::document::model::NoteId::new(),
            target: crate::document::NoteTarget::Chapter(chapter),
            order: 0,
            body: crate::markdown::parse_item_body("nuova"),
        }])
        .unwrap();

        library.library.save_document(&mut opened, &next).unwrap();

        assert_eq!(fs::read(&index).unwrap(), index_bytes, "{name}");
        let reloaded = library.library.load(book.id).unwrap();
        assert_eq!(reloaded.document().notes(), next.notes(), "{name}");
    }
}

#[test]
fn a_stray_first_text_sidecar_is_never_read_or_written() {
    let library = TempLibrary::new();
    let book = library.install("body_paragraphs");
    let stray = book.dir.join(first_text_sidecar_name());
    let bytes: &[u8] = b"not toml [\xff\n";
    fs::write(&stray, bytes).unwrap();
    let mut opened = library.library.load(book.id).unwrap();
    let chapter = opened.manifest.chapters[0].id;

    // Changing the stray file after the load must not count as an external change.
    fs::write(&stray, b"changed behind the back\n").unwrap();
    let outside: &[u8] = b"changed behind the back\n";
    library
        .library
        .save_chapter(&mut opened, chapter, "nuovo testo")
        .unwrap();

    assert_eq!(fs::read(&stray).unwrap(), outside);
    let reloaded = library.library.load(book.id).unwrap();
    assert_eq!(reloaded.chapter_prose(chapter).unwrap(), "nuovo testo");
    assert_eq!(fs::read(&stray).unwrap(), outside);
}

#[test]
fn no_first_text_vocabulary() {
    let removed = [
        ["Placeholder", "Record"].concat(),
        first_text_sidecar_name(),
        ["BookFile::", "Annotations"].concat(),
        ["Notes", "Index"].concat(),
        ["Darlings", "Index"].concat(),
        ["mod ", "sidecar"].concat(),
        ["sidecar", "::"].concat(),
        ["re", "solved"].concat(),
    ];
    let mut pending = vec![Path::new(env!("CARGO_MANIFEST_DIR")).join("src")];
    let mut hits = Vec::new();
    // Every source file below src is searched once for each removed name.
    while let Some(dir) = pending.pop() {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            // The import from NEO reads the files of NEO, which have these names.
            if path.ends_with("neo") || path.ends_with("neo.rs") {
                continue;
            }
            if path.is_dir() {
                pending.push(path);
                continue;
            }
            let source = fs::read_to_string(&path).unwrap();
            for name in &removed {
                if source.contains(name.as_str()) {
                    hits.push(format!("{} in {}", name, path.display()));
                }
            }
        }
    }
    hits.sort();
    assert!(hits.is_empty(), "{hits:#?}");
}
