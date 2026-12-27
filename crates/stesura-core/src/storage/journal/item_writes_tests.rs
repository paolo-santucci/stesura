//! Note, Darling and section files written through the journal (FR-34, FR-35,
//! FR-39, FR-41, FR-46, EC-05, EC-06, MR-18): create, rewrite and remove, the
//! refusal of a damaged item, and replay.

use super::replay;
use super::*;
use crate::document::model::{DarlingId, NoteId, SectionId};
use crate::document::{
    Darling, DarlingKind, DarlingOrigin, LooseCard, LooseKind, Note, NoteRole, NoteTarget,
    SectionNote,
};
use crate::markdown::{parse_item_body, serialise_chapter};
use crate::page_kind::ChapterKind;
use crate::storage::tests::snapshot;

/// The three-chapter fixture book, read back through `load`.
fn loaded() -> (tempfile::TempDir, Library, OpenedBook) {
    let (root, library, book) = super::tests::fixture();
    let book = library.load(book.manifest.book.id).unwrap();
    (root, library, book)
}

fn book_dir(library: &Library, book: &OpenedBook) -> PathBuf {
    library.books.join(book.manifest.book.id.to_string())
}

fn note(order: i64, text: &str) -> Note {
    Note {
        role: NoteRole::Page,
        id: NoteId::new(),
        target: NoteTarget::Book,
        order,
        body: parse_item_body(text),
    }
}

fn darling(order: i64, chapter: Uuid, text: &str) -> Darling {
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

fn section(text: &str) -> SectionNote {
    SectionNote {
        id: SectionId::new(),
        card: parse_item_body(text),
        dismissed: false,
    }
}

/// The relative names of every file below `notes/` and `darlings/`.
fn item_folder_names(dir: &Path) -> Vec<String> {
    let mut names = Vec::new();
    for folder in ["notes", "darlings", "sections", "loose"] {
        let Ok(entries) = fs::read_dir(dir.join(folder)) else {
            continue;
        };
        for entry in entries {
            names.push(format!(
                "{folder}/{}",
                entry.unwrap().file_name().to_string_lossy()
            ));
        }
    }
    names.sort();
    names
}

fn assert_no_index_file(dir: &Path) {
    for name in item_folder_names(dir) {
        assert!(!name.ends_with("index.toml"), "{name}");
    }
}

#[test]
fn a_note_is_created_rewritten_and_removed_through_the_journal() {
    let (_root, library, mut book) = loaded();
    let id = book.manifest.book.id;
    let dir = book_dir(&library, &book);
    let mut item = note(0, "prima");
    let path = dir.join(BookFile::Note(item.id.uuid()).relative_path());
    let mut next = book.document().clone();

    next.set_notes(vec![item.clone()]).unwrap();
    library.save_document(&mut book, &next).unwrap();
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        "+++\nschema_version = 2\norder = 0\ntarget = { kind = \"book\" }\n+++\n\nprima"
    );
    assert_eq!(library.load(id).unwrap().document().notes(), next.notes());

    item.order = 7;
    item.body = parse_item_body("seconda");
    next.set_notes(vec![item.clone()]).unwrap();
    library.save_document(&mut book, &next).unwrap();
    assert_eq!(library.load(id).unwrap().document().notes(), next.notes());
    assert!(fs::read_to_string(&path).unwrap().ends_with("\n\nseconda"));

    next.set_notes(Vec::new()).unwrap();
    library.save_document(&mut book, &next).unwrap();
    assert!(!path.exists());
    assert!(library.load(id).unwrap().document().notes().is_empty());
    assert_no_index_file(&dir);
    assert!(!library.has_pending_save(id).unwrap());
}

#[test]
fn a_darling_is_created_rewritten_and_removed_through_the_journal() {
    let (_root, library, mut book) = loaded();
    let id = book.manifest.book.id;
    let chapter = book.manifest.chapters[0].id;
    let dir = book_dir(&library, &book);
    let mut item = darling(1, chapter, "tagliata");
    let path = dir.join(BookFile::Darling(item.id.uuid()).relative_path());
    let mut next = book.document().clone();

    next.set_darlings(vec![item.clone()]).unwrap();
    library.save_document(&mut book, &next).unwrap();
    assert!(path.is_file());
    assert_eq!(
        library.load(id).unwrap().document().darlings(),
        next.darlings()
    );

    item.body = parse_item_body("riscritta");
    item.origin = None;
    next.set_darlings(vec![item.clone()]).unwrap();
    library.save_document(&mut book, &next).unwrap();
    assert_eq!(
        library.load(id).unwrap().document().darlings(),
        next.darlings()
    );

    next.set_darlings(Vec::new()).unwrap();
    library.save_document(&mut book, &next).unwrap();
    assert!(!path.exists());
    assert!(library.load(id).unwrap().document().darlings().is_empty());
    assert_no_index_file(&dir);
}

#[test]
fn a_section_file_is_created_rewritten_and_removed_through_the_journal() {
    let (_root, library, mut book) = loaded();
    let id = book.manifest.book.id;
    let dir = book_dir(&library, &book);
    let mut item = section("scheda");
    let path = dir.join(BookFile::Section(item.id.uuid()).relative_path());
    let mut next = book.document().clone();

    next.set_sections(vec![item.clone()]).unwrap();
    library.save_document(&mut book, &next).unwrap();
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        "+++\nschema_version = 2\n+++\n\nscheda"
    );
    assert_eq!(
        library.load(id).unwrap().document().sections(),
        next.sections()
    );

    item.card = parse_item_body("scheda riscritta");
    next.set_sections(vec![item.clone()]).unwrap();
    library.save_document(&mut book, &next).unwrap();
    assert_eq!(
        library.load(id).unwrap().document().sections(),
        next.sections()
    );

    next.set_sections(Vec::new()).unwrap();
    library.save_document(&mut book, &next).unwrap();
    assert!(!path.exists());
    assert!(library.load(id).unwrap().document().sections().is_empty());
    assert_no_index_file(&dir);
}

#[test]
fn a_loose_card_is_written_kept_by_every_change_of_the_chapters_and_removed() {
    let (_root, library, mut book) = loaded();
    let id = book.manifest.book.id;
    let ids: Vec<Uuid> = book.manifest.chapters.iter().map(|c| c.id).collect();
    let mut card = LooseCard {
        id: Uuid::new_v4(),
        kind: LooseKind::Chapter {
            title: Some("Il molo".to_owned()),
            page: ChapterKind::Chapter,
        },
        order: 0,
        body: parse_item_body("Pioveva."),
    };
    let path = book_dir(&library, &book).join(BookFile::Loose(card.id).relative_path());
    let mut next = book.document().clone();
    next.set_loose(vec![card.clone()]).unwrap();
    library.save_document(&mut book, &next).unwrap();
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        "+++\nschema_version = 2\norder = 0\nkind = \"chapter\"\ntitle = \"Il molo\"\n+++\n\nPioveva."
    );

    // Every change of the list of chapters leaves the loose cards alone.
    library
        .set_chapter_title(&mut book, ids[0], Some("Uno"))
        .unwrap();
    library.move_chapter(&mut book, ids[2], 0).unwrap();
    library.append_chapter(&mut book, None, "coda").unwrap();
    library.delete_chapter(&mut book, ids[1]).unwrap();
    library.restore_deleted_chapter(&mut book, ids[1]).unwrap();
    library.split_chapter(&mut book, ids[1], 1).unwrap();
    let last: Vec<Uuid> = book.manifest.chapters.iter().map(|c| c.id).collect();
    let [.., before, after] = last.as_slice() else {
        panic!("five chapters");
    };
    library.merge_chapters(&mut book, *before, *after).unwrap();
    assert_eq!(book.document().loose(), [card.clone()]);
    assert_eq!(library.load(id).unwrap().document(), book.document());

    card.kind = LooseKind::Section;
    let mut next = book.document().clone();
    next.set_loose(vec![card]).unwrap();
    library.save_document(&mut book, &next).unwrap();
    assert!(!fs::read_to_string(&path).unwrap().contains("title"));
    assert_eq!(library.load(id).unwrap().document().loose(), next.loose());

    next.set_loose(Vec::new()).unwrap();
    library.save_document(&mut book, &next).unwrap();
    assert!(!path.exists());
}

#[test]
fn the_first_item_write_creates_the_folder_and_the_book_reloads() {
    let (_root, library, mut book) = loaded();
    let id = book.manifest.book.id;
    let dir = book_dir(&library, &book);
    assert!(!dir.join("sections").exists());
    let first = section("uno");
    let second = section("due");
    let mut next = book.document().clone();

    next.set_sections(vec![first.clone()]).unwrap();
    library.save_document(&mut book, &next).unwrap();
    assert!(dir.join("sections").is_dir());
    assert_eq!(library.load(id).unwrap().document().sections().len(), 1);

    // The handle needs no reload for the next write into the new folder.
    next.set_sections(vec![first, second]).unwrap();
    library.save_document(&mut book, &next).unwrap();
    assert_eq!(library.load(id).unwrap().document().sections().len(), 2);
}

#[test]
fn an_item_folder_that_sync_removed_while_empty_does_not_block_the_write() {
    let (_root, library, book) = loaded();
    let dir = book_dir(&library, &book);
    fs::create_dir(dir.join("notes")).unwrap();
    let mut book = library.load(book.manifest.book.id).unwrap();
    fs::remove_dir(dir.join("notes")).unwrap();
    let mut next = book.document().clone();
    next.set_notes(vec![note(0, "x")]).unwrap();

    library.save_document(&mut book, &next).unwrap();

    assert_eq!(item_folder_names(&dir).len(), 1);
}

#[test]
fn an_item_folder_replaced_by_a_file_is_an_external_change() {
    let (_root, library, mut book) = loaded();
    let dir = book_dir(&library, &book);
    fs::write(dir.join("sections"), "not a folder").unwrap();
    let mut next = book.document().clone();
    next.set_sections(vec![section("x")]).unwrap();
    let before = snapshot(&dir);

    let result = library.save_document(&mut book, &next);

    assert!(matches!(result, Err(Error::ExternalChange)), "{result:?}");
    assert_eq!(snapshot(&dir), before);
    assert!(!library.has_pending_save(book.manifest.book.id).unwrap());
}

/// The three kinds, each with a function that adds an item of the given id to a
/// document and the damaged bytes written under that id.
type Damage = (&'static str, fn(&mut BookDocument, Uuid), &'static [u8]);

fn damaged_cases() -> [Damage; 3] {
    [
        (
            "notes",
            |next, id| {
                let mut item = note(0, "x");
                item.id = NoteId::from_uuid(id);
                next.set_notes(vec![item]).unwrap();
            },
            b"",
        ),
        (
            "darlings",
            |next, id| {
                let mut item = darling(0, Uuid::new_v4(), "x");
                item.id = DarlingId::from_uuid(id);
                next.set_darlings(vec![item]).unwrap();
            },
            b"\xff\xfe",
        ),
        (
            "sections",
            |next, id| {
                let mut item = section("x");
                item.id = SectionId::from_uuid(id);
                next.set_sections(vec![item]).unwrap();
            },
            b"+++\nnot toml [\n+++\n",
        ),
    ]
}

#[test]
fn a_write_that_targets_a_damaged_item_is_refused_and_changes_no_file() {
    for (folder, add, bytes) in damaged_cases() {
        let (_root, library, book) = loaded();
        let dir = book_dir(&library, &book);
        let item = Uuid::new_v4();
        fs::create_dir(dir.join(folder)).unwrap();
        fs::write(dir.join(folder).join(format!("{item}.md")), bytes).unwrap();
        let mut book = library.load(book.manifest.book.id).unwrap();
        assert_eq!(book.load_report().damaged_items.len(), 1, "{folder}");
        let chapter = book.manifest.chapters[0].id;
        let mut next = book.document().clone();
        // The chapter edit is part of the same save: it must not be published either.
        next.chapter_mut(chapter)
            .unwrap()
            .replace(0..1, "")
            .unwrap();
        add(&mut next, item);
        let before = snapshot(&dir);

        let result = library.save_document(&mut book, &next);

        assert!(
            matches!(result, Err(Error::InvalidItem)),
            "{folder}: {result:?}"
        );
        assert_eq!(snapshot(&dir), before, "{folder}");
        assert!(!library.has_pending_save(book.manifest.book.id).unwrap());
    }
}

#[test]
fn a_write_into_an_item_folder_that_is_not_a_directory_is_refused() {
    let (_root, library, book) = loaded();
    let dir = book_dir(&library, &book);
    let outside = tempfile::tempdir().unwrap();
    std::os::unix::fs::symlink(outside.path(), dir.join("notes")).unwrap();
    let mut book = library.load(book.manifest.book.id).unwrap();
    let mut next = book.document().clone();
    next.set_notes(vec![note(0, "x")]).unwrap();

    let result = library.save_document(&mut book, &next);

    assert!(matches!(result, Err(Error::InvalidItem)), "{result:?}");
    assert_eq!(fs::read_dir(outside.path()).unwrap().count(), 0);
    assert!(fs::symlink_metadata(dir.join("notes"))
        .unwrap()
        .is_symlink());
}

#[test]
fn cutting_text_to_a_darling_leaves_no_mark_in_the_chapter() {
    let (_root, library, mut book) = loaded();
    let chapter = book.manifest.chapters[0].id;
    let dir = book_dir(&library, &book);
    let item = darling(0, chapter, "o");
    let mut next = book.document().clone();
    next.chapter_mut(chapter)
        .unwrap()
        .replace(0..1, "")
        .unwrap();
    next.set_darlings(vec![item.clone()]).unwrap();

    library.save_document(&mut book, &next).unwrap();

    let text = fs::read_to_string(dir.join(BookFile::Chapter(chapter).relative_path())).unwrap();
    assert_eq!(text, "ne");
    assert_eq!(text, serialise_chapter(next.chapters().next().unwrap()));
    assert!(!text.contains(&item.id.uuid().to_string()));
}

#[test]
fn creations_and_rewrites_come_before_removals() {
    let (_root, library, mut book) = loaded();
    let removed = note(0, "tolta");
    let mut next = book.document().clone();
    next.set_notes(vec![removed.clone()]).unwrap();
    library.save_document(&mut book, &next).unwrap();
    let chapter = book.manifest.chapters[0].id;
    next.set_notes(Vec::new()).unwrap();
    next.set_darlings(vec![darling(0, chapter, "nuova")])
        .unwrap();
    next.set_sections(vec![section("nuova")]).unwrap();

    let intent = text_save::build_document_intent(&book, &next, text_save::SectionIdentity::Assign)
        .unwrap()
        .unwrap()
        .intent;

    let last = intent.writes.last().unwrap();
    assert_eq!(last.file, BookFile::Note(removed.id.uuid()));
    assert!(last.after.is_none());
    assert!(intent.writes[..intent.writes.len() - 1]
        .iter()
        .all(|write| write.after.is_some()));
    assert_eq!(intent.operation, record::OperationKind::Document);
}

#[test]
fn removing_an_item_that_changed_outside_is_an_external_change() {
    let (_root, library, mut book) = loaded();
    let dir = book_dir(&library, &book);
    let item = note(0, "mia");
    let mut next = book.document().clone();
    next.set_notes(vec![item.clone()]).unwrap();
    library.save_document(&mut book, &next).unwrap();
    let path = dir.join(BookFile::Note(item.id.uuid()).relative_path());
    fs::write(
        &path,
        "+++\nschema_version = 2\norder = 0\ntarget = { kind = \"book\" }\n+++\n\naltrui",
    )
    .unwrap();
    next.set_notes(Vec::new()).unwrap();

    let result = library.save_document(&mut book, &next);

    assert!(matches!(result, Err(Error::ExternalChange)), "{result:?}");
    assert!(path.is_file());
}

#[test]
fn replaying_an_item_intent_any_number_of_times_gives_the_same_files() {
    let (_root, library, mut book) = loaded();
    let id = book.manifest.book.id;
    let dir = book_dir(&library, &book);
    let chapter = book.manifest.chapters[0].id;
    let mut next = book.document().clone();
    next.set_notes(vec![note(0, "n")]).unwrap();
    next.set_darlings(vec![darling(0, chapter, "d")]).unwrap();
    next.set_sections(vec![section("s")]).unwrap();
    library.save_document(&mut book, &next).unwrap();

    // Rewrite the Darling, create a note and remove the section in one intent.
    let mut rewritten = next.darlings()[0].clone();
    rewritten.body = parse_item_body("riscritta");
    next.set_darlings(vec![rewritten]).unwrap();
    let mut notes = next.notes().to_vec();
    notes.push(note(1, "altra"));
    next.set_notes(notes).unwrap();
    next.set_sections(Vec::new()).unwrap();
    let intent = text_save::build_document_intent(&book, &next, text_save::SectionIdentity::Assign)
        .unwrap()
        .unwrap()
        .intent;
    library
        .apply_intent(id, &mut book.baseline, &intent)
        .unwrap();
    let applied = snapshot(&dir);

    for _ in 0..3 {
        assert_eq!(
            replay::apply(&dir, &intent).unwrap(),
            RecoveryOutcome::Replayed
        );
        assert_eq!(snapshot(&dir), applied);
    }
}
