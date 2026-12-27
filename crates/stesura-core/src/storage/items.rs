//! Reading the four item folders of a book: `sections/`, `notes/`, `darlings/`
//! and `loose/` (FR-30 to FR-33, FR-39 to FR-41, MR-10).
//!
//! Each canonical file name (`<uuid>.md`, lowercase and hyphenated) is read once.
//! The name set of every folder and the text of every file that could be read go
//! into the [`Baseline`], so a later change by another program is an external
//! change. A file that cannot be read as an item is **damaged**: it is entered in
//! the [`LoadReport`], its text stays in the baseline when it has one, and
//! nothing opens it for writing or removes it. Damage never stops the book from
//! loading. A name that is not canonical (an uppercase UUID, a title,
//! `index.toml`, an editor's temporary file) belongs to no item and is ignored,
//! though it is part of the name set. A folder that is not a real directory is
//! reported as unreadable and is not entered; an absent folder is the empty set
//! and is never created here (FR-39).

use super::baseline::Baseline;
use super::book_file::{parse_canonical_uuid, BookDir, BookFile};
use super::item_file;
use super::item_headers::{parse_darling, parse_loose, parse_note, parse_section};
use super::load_report::{DamagedItem, ItemDamage, ItemKind, LoadReport, TomlSource, UnknownKeys};
use crate::document::model::{DarlingId, NoteId, SectionId};
use crate::document::{Darling, LooseCard, Note, SectionNote};
use crate::markdown::parse_item_body;
use crate::{Error, Result};
use std::ffi::OsStr;
use std::path::Path;
use uuid::Uuid;

/// The records of every item file that could be read.
pub(super) struct Items {
    /// Section files, by file name.
    pub(super) sections: Vec<SectionNote>,
    /// Note files, by file name; the document sorts them by `(order, id)`.
    pub(super) notes: Vec<Note>,
    /// Darling files, by file name; the document sorts them by `(order, id)`.
    pub(super) darlings: Vec<Darling>,
    /// Loose cards, by file name; the document sorts them by `(order, id)`.
    pub(super) loose: Vec<LooseCard>,
}

/// Reads the four item folders below `book_dir` and records what it saw in
/// `baseline` and `report`.
///
/// # Errors
///
/// An OS failure other than "not found" on a folder or on a file that is a
/// regular UTF-8 candidate ([`Error::Io`]). A damaged file or folder is not an
/// error: it is in `report`.
pub(super) fn read(
    book_dir: &Path,
    baseline: &mut Baseline,
    report: &mut LoadReport,
) -> Result<Items> {
    let sections = read_kind(
        ItemKind::Section,
        book_dir,
        baseline,
        report,
        |id, header, body| {
            let parsed = parse_section(header)?;
            let card = SectionNote {
                id: SectionId::from_uuid(id),
                card: parse_item_body(body),
                dismissed: parsed.value,
            };
            Ok((card, parsed.unknown_keys))
        },
    )?;
    let notes = read_kind(
        ItemKind::Note,
        book_dir,
        baseline,
        report,
        |id, header, body| {
            let parsed = parse_note(header)?;
            let note = Note {
                role: parsed.value.role,
                id: NoteId::from_uuid(id),
                target: parsed.value.target,
                order: parsed.value.order,
                body: parse_item_body(body),
            };
            Ok((note, parsed.unknown_keys))
        },
    )?;
    let darlings = read_kind(
        ItemKind::Darling,
        book_dir,
        baseline,
        report,
        |id, header, body| {
            let parsed = parse_darling(header)?;
            let darling = Darling {
                kind: parsed.value.kind,
                cut: parsed.value.cut,
                id: DarlingId::from_uuid(id),
                origin: parsed.value.origin,
                order: parsed.value.order,
                body: parse_item_body(body),
            };
            Ok((darling, parsed.unknown_keys))
        },
    )?;
    let loose = read_kind(
        ItemKind::Loose,
        book_dir,
        baseline,
        report,
        |id, header, body| {
            let parsed = parse_loose(header)?;
            let card = LooseCard {
                id,
                kind: parsed.value.kind,
                order: parsed.value.order,
                body: parse_item_body(body),
            };
            Ok((card, parsed.unknown_keys))
        },
    )?;
    Ok(Items {
        sections,
        notes,
        darlings,
        loose,
    })
}

/// The folder of `kind`.
fn folder(kind: ItemKind) -> BookDir {
    match kind {
        ItemKind::Section => BookDir::Sections,
        ItemKind::Note => BookDir::Notes,
        ItemKind::Darling => BookDir::Darlings,
        ItemKind::Loose => BookDir::Loose,
    }
}

/// The file of the `kind` item `id`.
fn file(kind: ItemKind, id: Uuid) -> BookFile {
    match kind {
        ItemKind::Section => BookFile::Section(id),
        ItemKind::Note => BookFile::Note(id),
        ItemKind::Darling => BookFile::Darling(id),
        ItemKind::Loose => BookFile::Loose(id),
    }
}

/// The identifier in a canonical item file name, or `None` for any other name.
fn canonical_id(name: &OsStr) -> Option<Uuid> {
    let stem = name.to_str()?.strip_suffix(".md")?;
    parse_canonical_uuid(stem)
}

/// Reads every canonical file of one folder. `parse` turns the header and body
/// text of a file into a record and the number of unknown header keys, or says
/// why the header is damaged.
fn read_kind<T>(
    kind: ItemKind,
    book_dir: &Path,
    baseline: &mut Baseline,
    report: &mut LoadReport,
    parse: impl Fn(Uuid, &str, &str) -> std::result::Result<(T, usize), ItemDamage>,
) -> Result<Vec<T>> {
    let dir = folder(kind);
    let names = match dir.read_names(book_dir) {
        Ok(names) => names,
        // A symlink or a plain file where the folder should be: nothing below
        // it is read, listed or written.
        Err(Error::InvalidBook) => {
            report.unreadable_folders.push(kind);
            return Ok(Vec::new());
        }
        Err(error) => return Err(error),
    };
    // Names are sorted, so the records and the report come out in file-name
    // order on every load.
    let mut records = Vec::new();
    for name in &names {
        let Some(id) = canonical_id(name) else {
            continue;
        };
        let item_file = file(kind, id);
        let text = match item_file.read_text(book_dir) {
            Ok(Some(text)) => text,
            Ok(None) => return Err(Error::InvalidBook),
            // The text of a link, a FIFO, a directory or a non-UTF-8 file
            // cannot be recorded; the folder's name set still guards the name.
            Err(Error::InvalidBook) => {
                report.damaged_items.push(DamagedItem {
                    kind,
                    id,
                    reason: ItemDamage::NotRegular,
                });
                continue;
            }
            Err(Error::InvalidEncoding) => {
                report.damaged_items.push(DamagedItem {
                    kind,
                    id,
                    reason: ItemDamage::NotUtf8,
                });
                continue;
            }
            Err(error) => return Err(error),
        };
        let outcome = item_file::split(&text).and_then(|parts| parse(id, parts.header, parts.body));
        match outcome {
            Ok((record, unknown)) => {
                records.push(record);
                if unknown > 0 {
                    report.unknown_keys.push(UnknownKeys {
                        source: TomlSource::Item(kind, id),
                        count: unknown,
                    });
                }
            }
            Err(reason) => report.damaged_items.push(DamagedItem { kind, id, reason }),
        }
        baseline.record(item_file, Some(text));
    }
    baseline.record_folder(dir, names);
    Ok(records)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::model::{NoteId, SectionId};
    use crate::document::{LooseKind, NoteTarget};
    use crate::page_kind::ChapterKind;
    use crate::storage::{
        BookState, DamagedItem, ItemDamage, ItemKind, Library, LoadReport, OpenedBook, TomlSource,
        UnknownKeys,
    };
    use std::fs;
    use std::os::unix::ffi::OsStrExt;
    use std::os::unix::fs::symlink;
    use std::path::PathBuf;

    struct Fixture {
        _root: tempfile::TempDir,
        library: Library,
        id: Uuid,
        dir: PathBuf,
    }

    fn fixture() -> Fixture {
        let root = tempfile::tempdir().unwrap();
        let library = Library::open(root.path()).unwrap();
        let book = library.create("Il ponte", "it").unwrap();
        let id = book.manifest.book.id;
        let dir = library.books.join(id.to_string());
        Fixture {
            _root: root,
            library,
            id,
            dir,
        }
    }

    impl Fixture {
        fn load(&self) -> OpenedBook {
            self.library.load(self.id).unwrap()
        }

        fn path(&self, folder: &str, id: Uuid) -> PathBuf {
            self.dir.join(folder).join(format!("{id}.md"))
        }

        fn put(&self, folder: &str, id: Uuid, text: &str) -> PathBuf {
            fs::create_dir_all(self.dir.join(folder)).unwrap();
            let path = self.path(folder, id);
            fs::write(&path, text).unwrap();
            path
        }
    }

    /// Every entry below `dir` without following links: bytes of a regular file, the
    /// target of a symlink, a label for anything else (a FIFO is never opened).
    fn tree(dir: &Path) -> Vec<(PathBuf, String)> {
        let mut entries = Vec::new();
        let mut pending = vec![dir.to_path_buf()];
        while let Some(current) = pending.pop() {
            for entry in fs::read_dir(current).unwrap() {
                let path = entry.unwrap().path();
                let kind = fs::symlink_metadata(&path).unwrap().file_type();
                let text = if kind.is_symlink() {
                    format!("link {:?}", fs::read_link(&path).unwrap())
                } else if kind.is_dir() {
                    pending.push(path.clone());
                    "dir".to_owned()
                } else if kind.is_file() {
                    format!("{:?}", fs::read(&path).unwrap())
                } else {
                    "other".to_owned()
                };
                if !path.ends_with(".write-lock") {
                    entries.push((path, text));
                }
            }
        }
        entries.sort();
        entries
    }

    fn uid(n: u128) -> Uuid {
        Uuid::from_u128(n)
    }

    fn note_file(order: i64, target: &str, body: &str) -> String {
        format!("+++\nschema_version = 2\norder = {order}\ntarget = {target}\n+++\n\n{body}")
    }

    fn damaged(report: &LoadReport) -> Vec<DamagedItem> {
        report.damaged_items.clone()
    }

    #[test]
    fn a_note_a_darling_and_a_section_file_load_into_the_model() {
        let f = fixture();
        let chapter = f.load().manifest.chapters[0].id;
        f.put(
            "notes",
            uid(1),
            &note_file(
                5,
                &format!("{{ kind = \"chapter\", id = \"{chapter}\" }}"),
                "Una nota.\n",
            ),
        );
        f.put(
            "darlings",
            uid(2),
            &format!(
                "+++\nschema_version = 2\norder = 1\n[origin]\nchapter = \"{chapter}\"\nbefore = \"prima\"\n+++\n\nTagliata.\n"
            ),
        );
        f.put(
            "sections",
            uid(3),
            "+++\nschema_version = 2\n+++\n\nScheda.\n",
        );
        let book = f.load();
        let document = book.document();
        assert_eq!(document.notes().len(), 1);
        assert_eq!(document.notes()[0].id, NoteId::from_uuid(uid(1)));
        assert_eq!(document.notes()[0].order, 5);
        assert_eq!(document.notes()[0].target, NoteTarget::Chapter(chapter));
        assert_eq!(document.darlings().len(), 1);
        let origin = document.darlings()[0].origin.clone().unwrap();
        assert_eq!((origin.chapter, origin.before.as_str()), (chapter, "prima"));
        assert_eq!(document.sections().len(), 1);
        assert_eq!(document.sections()[0].id, SectionId::from_uuid(uid(3)));
        // The section file's marker is in no chapter: kept, and listed as an orphan.
        assert_eq!(book.load_report().orphan_sections, vec![uid(3)]);
        assert_eq!(
            *book.load_report(),
            LoadReport {
                orphan_sections: vec![uid(3)],
                ..LoadReport::default()
            }
        );
        f.library.verify_baseline(&book).unwrap();
    }

    #[test]
    fn loose_cards_load_in_order_and_keep_the_sketches_they_hold() {
        let f = fixture();
        let inside = uid(9);
        let card = |keys: &str, body: &str| format!("+++\nschema_version = 2\n{keys}+++\n\n{body}");
        let chapter = "order = 1\nkind = \"chapter\"\ntitle = \"Il molo\"\npage = \"prologue\"\n";
        f.put(
            "loose",
            uid(1),
            &card(
                chapter,
                &format!("Uno.\n\n::: {{#s-{inside}}}\n:::\n\n* * *\n"),
            ),
        );
        f.put(
            "loose",
            uid(2),
            &card("order = 0\nkind = \"section\"\nmood = 1\n", ""),
        );
        for section in [uid(2), uid(3)] {
            f.put(
                "sections",
                section,
                "+++\nschema_version = 2\n+++\n\nIdea.\n",
            );
        }
        let book = f.load();
        let loose = book.document().loose();
        let kinds: Vec<_> = loose
            .iter()
            .map(|card| (card.id, card.kind.clone()))
            .collect();
        let prologue = LooseKind::Chapter {
            title: Some("Il molo".to_owned()),
            page: ChapterKind::Prologue,
        };
        assert_eq!(kinds, [(uid(2), LooseKind::Section), (uid(1), prologue)]);
        assert!(loose[1].reading_text().starts_with("Uno."));
        // Only the sketch whose section is nowhere is an orphan.
        assert_eq!(book.load_report().orphan_sections, [uid(3)]);
        assert_eq!(book.load_report().unknown_keys.len(), 1);
        f.library.verify_baseline(&book).unwrap();
    }

    #[test]
    fn notes_of_equal_order_list_by_uuid_on_every_call() {
        let f = fixture();
        for n in [30, 10, 20] {
            f.put("notes", uid(n), &note_file(1, "{ kind = \"book\" }", ""));
        }
        let ids = |book: &OpenedBook| -> Vec<Uuid> {
            book.document()
                .notes()
                .iter()
                .map(|note| note.id.uuid())
                .collect()
        };
        let first = ids(&f.load());
        assert_eq!(first, vec![uid(10), uid(20), uid(30)]);
        assert_eq!(ids(&f.load()), first);
    }

    #[test]
    fn a_note_whose_target_chapter_is_missing_is_still_listed() {
        let f = fixture();
        let gone = uid(99);
        let path = f.put(
            "notes",
            uid(1),
            &note_file(
                0,
                &format!("{{ kind = \"chapter\", id = \"{gone}\" }}"),
                "x",
            ),
        );
        let before = fs::read(&path).unwrap();
        let book = f.load();
        assert_eq!(book.document().notes()[0].target, NoteTarget::Chapter(gone));
        assert!(book
            .document()
            .chapters()
            .all(|chapter| chapter.id() != gone));
        assert_eq!(*book.load_report(), LoadReport::default());
        assert_eq!(fs::read(path).unwrap(), before);
    }

    fn damage_cases(f: &Fixture, folder: &str) -> Vec<(Uuid, ItemDamage)> {
        let other = f.dir.join("elsewhere.md");
        fs::write(&other, "+++\nschema_version = 2\n+++\n").unwrap();
        fs::create_dir_all(f.dir.join(folder)).unwrap();
        let mut cases = Vec::new();
        symlink(&other, f.path(folder, uid(1))).unwrap();
        cases.push((uid(1), ItemDamage::NotRegular));
        let fifo = f.path(folder, uid(2));
        assert!(std::process::Command::new("mkfifo")
            .arg(&fifo)
            .status()
            .unwrap()
            .success());
        cases.push((uid(2), ItemDamage::NotRegular));
        fs::create_dir(f.path(folder, uid(3))).unwrap();
        cases.push((uid(3), ItemDamage::NotRegular));
        fs::write(
            f.path(folder, uid(4)),
            b"+++\nschema_version = 2\n+++\n\n\xff\xfe",
        )
        .unwrap();
        cases.push((uid(4), ItemDamage::NotUtf8));
        f.put(folder, uid(5), "");
        cases.push((uid(5), ItemDamage::MissingHeader));
        f.put(folder, uid(6), "+++\r\nschema_version = 2\r\n+++\r\n");
        cases.push((uid(6), ItemDamage::MissingHeader));
        f.put(folder, uid(7), "+++\nschema_version = [\n+++\n\nbody");
        cases.push((uid(7), ItemDamage::InvalidHeader));
        f.put(
            folder,
            uid(8),
            "+++\nschema_version = 2\nno closing fence\n",
        );
        cases.push((uid(8), ItemDamage::InvalidHeader));
        f.put(
            folder,
            uid(9),
            "+++\nschema_version = 3\norder = 1\n+++\n\nbody",
        );
        cases.push((uid(9), ItemDamage::UnsupportedVersion));
        cases
    }

    fn kind_of(folder: &str) -> ItemKind {
        match folder {
            "sections" => ItemKind::Section,
            "notes" => ItemKind::Note,
            "loose" => ItemKind::Loose,
            _ => ItemKind::Darling,
        }
    }

    #[test]
    fn every_damaged_file_is_reported_and_the_book_still_opens() {
        for folder in ["sections", "notes", "darlings", "loose"] {
            let f = fixture();
            let cases = damage_cases(&f, folder);
            let snapshot = tree(&f.dir);
            let book = f.load();
            let expected: Vec<DamagedItem> = cases
                .iter()
                .map(|(id, reason)| DamagedItem {
                    kind: kind_of(folder),
                    id: *id,
                    reason: *reason,
                })
                .collect();
            assert_eq!(damaged(book.load_report()), expected, "{folder}");
            assert!(book.document().notes().is_empty());
            assert!(book.document().darlings().is_empty());
            assert!(book.document().sections().is_empty());
            assert!(book.load_report().unreadable_folders.is_empty());
            assert_eq!(tree(&f.dir), snapshot, "load wrote {folder}");
        }
    }

    #[test]
    fn a_damaged_file_survives_a_chapter_save_byte_for_byte() {
        let f = fixture();
        let path = f.put("notes", uid(1), "+++\nschema_version = [\n+++\n\nbody");
        let healthy = f.put(
            "darlings",
            uid(2),
            "+++\nschema_version = 2\norder = 0\n+++\n\nd\n",
        );
        let mut book = f.load();
        f.library.save(&mut book, "Nuovo testo.").unwrap();
        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            "+++\nschema_version = [\n+++\n\nbody"
        );
        assert!(healthy.exists());
        let again = f.load();
        assert_eq!(again.prose().unwrap(), "Nuovo testo.");
        assert_eq!(again.load_report().damaged_items.len(), 1);
    }

    #[test]
    fn the_text_of_a_readable_damaged_file_is_in_the_baseline() {
        let f = fixture();
        let path = f.put("notes", uid(1), "+++\nschema_version = [\n+++\n\nbody");
        let book = f.load();
        f.library.verify_baseline(&book).unwrap();
        fs::write(&path, "+++\nschema_version = [\n+++\n\nbody edited").unwrap();
        assert!(matches!(
            f.library.verify_baseline(&book),
            Err(crate::Error::ExternalChange)
        ));
    }

    #[test]
    fn an_item_folder_that_is_not_a_directory_is_unreadable_and_untouched() {
        let f = fixture();
        let outside = f.dir.join("outside");
        fs::create_dir(&outside).unwrap();
        fs::write(
            outside.join(format!("{}.md", uid(1))),
            note_file(0, "{ kind = \"book\" }", ""),
        )
        .unwrap();
        symlink(&outside, f.dir.join("notes")).unwrap();
        fs::write(f.dir.join("darlings"), "not a folder").unwrap();
        let snapshot = tree(&f.dir);
        let book = f.load();
        assert_eq!(
            book.load_report().unreadable_folders,
            vec![ItemKind::Note, ItemKind::Darling]
        );
        assert!(book.document().notes().is_empty());
        assert!(book.load_report().damaged_items.is_empty());
        assert_eq!(tree(&f.dir), snapshot);
        assert!(fs::symlink_metadata(f.dir.join("notes"))
            .unwrap()
            .file_type()
            .is_symlink());
    }

    #[test]
    fn unknown_header_keys_are_counted_and_the_file_is_untouched() {
        let f = fixture();
        let path = f.put(
            "notes",
            uid(1),
            "+++\nschema_version = 2\norder = 0\nmood = 1\ntarget = { kind = \"book\", note = 2 }\n+++\n\nx",
        );
        let before = fs::read(&path).unwrap();
        let book = f.load();
        assert_eq!(book.document().notes().len(), 1);
        assert_eq!(
            book.load_report().unknown_keys,
            vec![UnknownKeys {
                source: TomlSource::Item(ItemKind::Note, uid(1)),
                count: 2
            }]
        );
        assert_eq!(fs::read(path).unwrap(), before);
    }

    #[test]
    fn unknown_manifest_keys_are_counted_in_the_report() {
        let f = fixture();
        let path = f.dir.join("book.toml");
        let text = fs::read_to_string(&path).unwrap();
        fs::write(&path, format!("extra = 1\n{text}")).unwrap();
        let book = f.load();
        assert_eq!(
            book.load_report().unknown_keys,
            vec![UnknownKeys {
                source: TomlSource::Manifest,
                count: 1
            }]
        );
    }

    #[test]
    fn a_section_header_that_repeats_its_identifier_is_damaged() {
        let f = fixture();
        f.put(
            "sections",
            uid(3),
            &format!("+++\nschema_version = 2\nid = \"{}\"\n+++\n", uid(3)),
        );
        let book = f.load();
        assert!(book.document().sections().is_empty());
        assert_eq!(
            damaged(book.load_report()),
            vec![DamagedItem {
                kind: ItemKind::Section,
                id: uid(3),
                reason: ItemDamage::InvalidHeader
            }]
        );
    }

    #[test]
    fn missing_item_folders_are_empty_sets_and_are_not_created() {
        let f = fixture();
        let book = f.load();
        assert_eq!(*book.load_report(), LoadReport::default());
        for folder in ["sections", "notes", "darlings"] {
            assert!(!f.dir.join(folder).exists(), "{folder}");
        }
        f.library.verify_baseline(&book).unwrap();
    }

    #[test]
    fn names_that_are_not_canonical_item_files_are_ignored() {
        let f = fixture();
        let upper = uid(0xabc).to_string().to_uppercase();
        fs::create_dir(f.dir.join("notes")).unwrap();
        for name in [
            format!("{upper}.md"),
            "index.toml".to_owned(),
            "Chapter one.md".to_owned(),
            format!("{}.md.bak", uid(7)),
            format!("{}.txt", uid(7)),
            format!(".tmp{}", uid(7)),
            format!("{{{}}}.md", uid(7)),
        ] {
            fs::write(f.dir.join("notes").join(name), "ignored").unwrap();
        }
        fs::write(
            f.dir
                .join("notes")
                .join(std::ffi::OsStr::from_bytes(b"\xff.md")),
            "x",
        )
        .unwrap();
        let book = f.load();
        assert_eq!(*book.load_report(), LoadReport::default());
        assert!(book.document().notes().is_empty());
    }

    #[test]
    fn index_files_are_no_longer_read() {
        let f = fixture();
        f.put(
            "notes",
            uid(1),
            &note_file(0, "{ kind = \"book\" }", "kept"),
        );
        fs::write(f.dir.join("notes/index.toml"), "this is not toml [").unwrap();
        let book = f.load();
        assert_eq!(book.document().notes().len(), 1);
        assert_eq!(*book.load_report(), LoadReport::default());
    }

    #[test]
    fn a_book_with_only_damaged_item_files_is_listed_healthy() {
        let f = fixture();
        damage_cases(&f, "notes");
        fs::write(f.dir.join("sections"), "not a folder").unwrap();
        let listing = f.library.list().unwrap();
        assert!(listing.damaged.is_empty(), "{listing:?}");
        assert_eq!(listing.books.len(), 1);
        assert_eq!(listing.books[0].state, BookState::Openable);
    }

    #[test]
    fn saved_notes_and_darlings_read_back_and_keep_unknown_header_keys() {
        use crate::document::{Darling, DarlingKind, DarlingOrigin, Note, NoteRole};
        use crate::markdown::parse_item_body;
        let f = fixture();
        let mut book = f.load();
        let chapter = book.manifest.chapters[0].id;
        let note = Note {
            role: NoteRole::Page,
            id: NoteId::from_uuid(uid(1)),
            target: NoteTarget::Chapter(chapter),
            order: 2,
            body: parse_item_body("Una nota."),
        };
        let darling = Darling {
            kind: DarlingKind::Passage,
            cut: None,
            id: crate::document::model::DarlingId::from_uuid(uid(2)),
            origin: Some(DarlingOrigin {
                title: None,
                chapter,
                section: None,
                before: "prima".to_owned(),
                after: String::new(),
            }),
            order: 0,
            body: parse_item_body("Tagliata."),
        };
        let mut next = book.document().clone();
        next.set_notes(vec![note.clone()]).unwrap();
        next.set_darlings(vec![darling.clone()]).unwrap();
        f.library.save_document(&mut book, &next).unwrap();
        assert!(!f.dir.join("notes/index.toml").exists());
        let reloaded = f.load();
        assert_eq!(reloaded.document().notes(), std::slice::from_ref(&note));
        assert_eq!(reloaded.document().darlings(), [darling]);
        assert_eq!(*reloaded.load_report(), LoadReport::default());

        // An edit of the note keeps the key this build does not know.
        let path = f.path("notes", uid(1));
        let text = fs::read_to_string(&path).unwrap();
        fs::write(
            &path,
            text.replacen("order = 2\n", "order = 2\nmood = \"calm\"\n", 1),
        )
        .unwrap();
        let mut book = f.load();
        let mut edited = note;
        edited.order = 5;
        let mut next = book.document().clone();
        next.set_notes(vec![edited.clone()]).unwrap();
        f.library.save_document(&mut book, &next).unwrap();
        let rewritten = fs::read_to_string(&path).unwrap();
        assert!(rewritten.contains("mood = \"calm\""), "{rewritten}");
        let reloaded = f.load();
        assert_eq!(reloaded.document().notes(), [edited]);
        assert_eq!(reloaded.load_report().unknown_keys.len(), 1);
    }

    #[test]
    fn a_pending_intent_book_is_recoverable_not_damaged() {
        let f = fixture();
        f.put("notes", uid(1), "");
        fs::write(f.dir.join(".pending-save.toml"), "x").unwrap();
        let listing = f.library.list().unwrap();
        assert!(listing.damaged.is_empty(), "{listing:?}");
        assert_eq!(listing.books[0].state, BookState::RecoveryPending);
    }
}
