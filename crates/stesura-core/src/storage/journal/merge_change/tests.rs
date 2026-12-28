use super::*;

fn fixture() -> (tempfile::TempDir, Library, OpenedBook, Uuid, Uuid) {
    let root = tempfile::tempdir().unwrap();
    let library = Library::open(root.path()).unwrap();
    let mut book = library.create("Book", "it-IT").unwrap();
    let left = book.manifest.chapters[0].id;
    library.save_chapter(&mut book, left, "È 🌱").unwrap();
    let right = library.append_chapter(&mut book, None, " 漢字").unwrap();
    // The legacy writers above leave the baseline stale; the commands apply
    // through the generalised journal, which verifies it, so start from a load.
    let book = library.load(book.manifest.book.id).unwrap();
    (root, library, book, left, right)
}

#[test]
fn split_undo_redo_preserves_uuid_unicode_and_unrelated_edits() {
    let (_root, library, mut book, left, other) = fixture();
    let original = book.manifest.clone();
    let command = ChapterSplit::prepare(&book, left, 2).unwrap();
    let right = command.inserted_id();
    command.apply(&library, &mut book).unwrap();
    assert_eq!(book.chapter_prose(left).unwrap(), "È ");
    assert_eq!(book.chapter_prose(right).unwrap(), "🌱");
    // The legacy writer leaves the handle's baseline stale: reload after it.
    library.save_chapter(&mut book, other, "Later").unwrap();
    book = library.load(original.book.id).unwrap();
    command.revert(&library, &mut book).unwrap();
    assert_eq!(book.manifest, original);
    assert_eq!(book.chapter_prose(left).unwrap(), "È 🌱");
    command.apply(&library, &mut book).unwrap();
    let saved = library.load(original.book.id).unwrap();
    assert_eq!(saved.manifest.chapters[1].id, right);
    assert_eq!(saved.chapter_prose(right).unwrap(), "🌱");
    assert_eq!(saved.chapter_prose(other).unwrap(), "Later");
}

#[test]
fn split_undo_rejects_later_prose_and_redo_rejects_changed_archive() {
    let (_root, library, mut book, left, _) = fixture();
    let command = ChapterSplit::prepare(&book, left, 2).unwrap();
    let right = command.inserted_id();
    let id = book.manifest.book.id;
    command.apply(&library, &mut book).unwrap();
    // The legacy writer leaves the handle's baseline stale: reload after it.
    library.save_chapter(&mut book, right, "Later").unwrap();
    book = library.load(id).unwrap();
    assert!(matches!(
        command.revert(&library, &mut book),
        Err(Error::ExternalChange)
    ));
    assert!(!library.has_pending_save(id).unwrap());
    assert_eq!(
        library.load(id).unwrap().chapter_prose(right).unwrap(),
        "Later"
    );

    library.save_chapter(&mut book, right, "🌱").unwrap();
    book = library.load(id).unwrap();
    command.revert(&library, &mut book).unwrap();
    let path = library.chapter_path(id, right).unwrap();
    fs::write(&path, "External").unwrap();
    assert!(matches!(
        command.apply(&library, &mut book),
        Err(Error::ExternalChange)
    ));
    assert!(!library.has_pending_save(id).unwrap());
    assert_eq!(regular_text(&path).unwrap(), "External");
    assert_eq!(
        library.load(id).unwrap().chapter_prose(left).unwrap(),
        "È 🌱"
    );
}

#[test]
fn split_boundary_and_book_identity_are_checked() {
    let (_root, library, mut book, left, _) = fixture();
    assert!(matches!(
        ChapterSplit::prepare(&book, left, 4),
        Err(Error::InvalidLocation)
    ));
    let command = ChapterSplit::prepare(&book, left, 0).unwrap();
    let mut other = library.create("Other", "en").unwrap();
    assert!(matches!(
        command.apply(&library, &mut other),
        Err(Error::InvalidLocation)
    ));
    assert!(!library.has_pending_save(other.manifest.book.id).unwrap());
    command.apply(&library, &mut book).unwrap();
    assert_eq!(book.chapter_prose(left).unwrap(), "");
    assert_eq!(book.chapter_prose(command.inserted_id()).unwrap(), "È 🌱");
    command.revert(&library, &mut book).unwrap();

    let end = ChapterSplit::prepare(&book, left, 3).unwrap();
    end.apply(&library, &mut book).unwrap();
    assert_eq!(book.chapter_prose(end.inserted_id()).unwrap(), "");
    end.revert(&library, &mut book).unwrap();
    assert_eq!(book.chapter_prose(left).unwrap(), "È 🌱");
}

#[test]
fn merge_undo_redo_restores_identity_and_preserves_unrelated_edits() {
    let (_root, library, mut book, left, right) = fixture();
    let other = library
        .append_chapter(&mut book, Some("Other"), "Before")
        .unwrap();
    let id = book.manifest.book.id;
    // The legacy writer leaves the handle's baseline stale: reload after it.
    book = library.load(id).unwrap();
    let before = book.manifest.clone();
    let command = ChapterMerge::prepare(&book, left, right).unwrap();
    command.apply(&library, &mut book).unwrap();
    assert_eq!(book.chapter_prose(left).unwrap(), "È 🌱\n 漢字");
    library.save_chapter(&mut book, other, "Later").unwrap();
    book = library.load(id).unwrap();

    command.revert(&library, &mut book).unwrap();
    assert_eq!(book.manifest, before);
    assert_eq!(book.chapter_prose(left).unwrap(), "È 🌱");
    assert_eq!(book.chapter_prose(right).unwrap(), " 漢字");
    command.apply(&library, &mut book).unwrap();
    command.revert(&library, &mut book).unwrap();
    let saved = library.load(id).unwrap();
    assert_eq!(saved.manifest, before);
    assert_eq!(saved.chapter_prose(other).unwrap(), "Later");
    assert_eq!(saved.chapter_prose(right).unwrap(), " 漢字");
}

#[test]
fn divergent_prose_is_rejected_without_staging_or_losing_edits() {
    let (_root, library, mut book, left, right) = fixture();
    let command = ChapterMerge::prepare(&book, left, right).unwrap();
    command.apply(&library, &mut book).unwrap();
    library.save_chapter(&mut book, left, "Later 🌱").unwrap();

    assert!(matches!(
        command.revert(&library, &mut book),
        Err(Error::ExternalChange)
    ));
    let id = book.manifest.book.id;
    assert!(!library.has_pending_save(id).unwrap());
    assert_eq!(
        library.load(id).unwrap().chapter_prose(left).unwrap(),
        "Later 🌱"
    );
    assert_eq!(
        regular_text(&library.chapter_path(id, right).unwrap()).unwrap(),
        command.right
    );
}

#[test]
fn changed_archive_or_stale_book_is_rejected_before_staging() {
    let (_root, library, mut book, left, right) = fixture();
    let command = ChapterMerge::prepare(&book, left, right).unwrap();
    let mut other = library.create("Other", "en").unwrap();
    assert!(matches!(
        command.apply(&library, &mut other),
        Err(Error::ExternalChange)
    ));
    command.apply(&library, &mut book).unwrap();
    let id = book.manifest.book.id;
    let path = library.chapter_path(id, right).unwrap();
    fs::write(&path, "External").unwrap();

    assert!(matches!(
        command.revert(&library, &mut book),
        Err(Error::ExternalChange)
    ));
    assert!(!library.has_pending_save(id).unwrap());
    assert_eq!(regular_text(&path).unwrap(), "External");
    assert_eq!(
        library.load(id).unwrap().chapter_prose(left).unwrap(),
        "È 🌱\n 漢字"
    );
}

#[test]
fn undo_restores_the_exact_bytes_of_every_participating_file() {
    let (_root, library, mut book, left, right) = fixture();
    let id = book.manifest.book.id;
    let path = |chapter| library.chapter_path(id, chapter).unwrap();
    // Endings the builders would rewrite: the undo must not.
    fs::write(path(left), "one\r\n").unwrap();
    fs::write(path(right), "two").unwrap();
    book = library.load(id).unwrap();
    let (text_left, text_right) = (
        regular_text(&path(left)).unwrap(),
        regular_text(&path(right)).unwrap(),
    );

    let merge = ChapterMerge::prepare(&book, left, right).unwrap();
    merge.apply(&library, &mut book).unwrap();
    merge.revert(&library, &mut book).unwrap();
    assert_eq!(regular_text(&path(left)).unwrap(), text_left);
    assert_eq!(regular_text(&path(right)).unwrap(), text_right);

    let split = ChapterSplit::prepare(&book, left, 1).unwrap();
    split.apply(&library, &mut book).unwrap();
    split.revert(&library, &mut book).unwrap();
    assert_eq!(regular_text(&path(left)).unwrap(), text_left);
    assert_eq!(book.manifest.chapters.len(), 2);
    assert!(!library.has_pending_save(id).unwrap());
    assert_eq!(library.load(id).unwrap().manifest, book.manifest);
}

// ---- Builders and validators over the generalised journal (TASK-31) ----

use crate::document::model::LineEnding;
use crate::storage::book_file::BookFile;

/// A loaded three-chapter book with the exact texts the builders need.
struct Loaded {
    library: Library,
    _root: tempfile::TempDir,
    id: Uuid,
    manifest: Manifest,
    manifest_text: String,
    chapters: Vec<(ChapterDocument, String)>,
}

impl Loaded {
    fn new(sources: [&str; 3]) -> Self {
        let root = tempfile::tempdir().unwrap();
        let library = Library::open(root.path()).unwrap();
        let mut book = library.create("Book", "it-IT").unwrap();
        let first = book.manifest.chapters[0].id;
        library.append_chapter(&mut book, None, "x").unwrap();
        library.append_chapter(&mut book, None, "y").unwrap();
        let id = book.manifest.book.id;
        for (chapter, source) in book.manifest.chapters.iter().zip(sources) {
            let path = library.chapter_path(id, chapter.id).unwrap();
            fs::write(path, source).unwrap();
        }
        assert_eq!(book.manifest.chapters[0].id, first);
        let mut loaded = Self {
            library,
            _root: root,
            id,
            manifest: book.manifest,
            manifest_text: String::new(),
            chapters: Vec::new(),
        };
        loaded.reload();
        loaded
    }

    /// Re-reads the manifest, the chapters and their exact texts from disk.
    fn reload(&mut self) {
        let book = self.library.load(self.id).unwrap();
        let dir = self.dir();
        self.manifest_text = BookFile::Manifest.read_text(&dir).unwrap().unwrap();
        self.chapters.clear();
        for chapter in book.document().chapters() {
            let text = BookFile::Chapter(chapter.id())
                .read_text(&dir)
                .unwrap()
                .unwrap();
            self.chapters.push((chapter.clone(), text));
        }
        self.manifest = book.manifest.clone();
    }

    fn manifest(&self) -> ManifestSource<'_> {
        ManifestSource {
            manifest: &self.manifest,
            text: &self.manifest_text,
        }
    }

    fn chapter(&self, index: usize) -> ChapterSource<'_> {
        ChapterSource {
            chapter: &self.chapters[index].0,
            text: &self.chapters[index].1,
        }
    }

    fn dir(&self) -> PathBuf {
        self.library.books.join(self.id.to_string())
    }
}

fn visible(text: &str) -> String {
    parse_body(text).visible_text()
}

fn after_of(intent: &Record, file: BookFile) -> String {
    let write = intent.writes.iter().find(|write| write.file == file);
    write.unwrap().after.clone().unwrap()
}

fn corrupt(result: Result<()>) {
    assert!(matches!(result, Err(Error::CorruptJournal)), "{result:?}");
}

#[test]
fn split_at_the_edges_gives_an_empty_half() {
    let book = Loaded::new(["È 🌱", "two", "three"]);
    let first = book.manifest.chapters[0].id;
    let at_start = build_split(book.manifest(), book.chapter(0), 0, Uuid::new_v4()).unwrap();
    assert_eq!(at_start.operation, OperationKind::Split);
    assert_eq!(visible(&after_of(&at_start, BookFile::Chapter(first))), "");
    let created = at_start.writes[1].file;
    assert_eq!(visible(&after_of(&at_start, created)), "È 🌱");
    validate_split(&at_start).unwrap();

    let at_end = build_split(book.manifest(), book.chapter(0), 3, Uuid::new_v4()).unwrap();
    let created = at_end.writes[at_end.writes.len() - 2].file;
    assert_eq!(visible(&after_of(&at_end, created)), "");
    validate_split(&at_end).unwrap();
    // The retained chapter is unchanged at the end, so it has no write.
    assert!(at_end
        .writes
        .iter()
        .all(|w| w.file != BookFile::Chapter(first)));
}

#[test]
fn split_in_the_middle_conserves_text_and_inserts_after_the_chapter() {
    let book = Loaded::new(["È 🌱", "two", "three"]);
    let first = book.manifest.chapters[0].id;
    let new_id = Uuid::new_v4();
    let intent = build_split(book.manifest(), book.chapter(0), 2, new_id).unwrap();
    assert_eq!(visible(&after_of(&intent, BookFile::Chapter(first))), "È ");
    assert_eq!(visible(&after_of(&intent, BookFile::Chapter(new_id))), "🌱");
    let last = intent.writes.last().unwrap();
    assert_eq!(last.file, BookFile::Manifest);
    let next = Manifest::parse(last.after.as_deref().unwrap()).unwrap();
    assert_eq!(next.chapters[1].id, new_id);
    assert_eq!(next.chapters.len(), 4);
    validate_split(&intent).unwrap();
}

#[test]
fn split_inside_protected_content_builds_no_intent() {
    let scene = Uuid::new_v4();
    let source = format!("a [t](u) b\n\n*** {{#s-{scene}}}\n\nc");
    let book = Loaded::new([&source, "two", "three"]);
    // Offsets 2..8 are the raw text of the unknown link; 12 is the scene break.
    for offset in [4, 12] {
        let result = build_split(book.manifest(), book.chapter(0), offset, Uuid::new_v4());
        assert!(matches!(result, Err(Error::ProtectedContent)), "{offset}");
    }
    assert!(matches!(
        build_split(book.manifest(), book.chapter(0), 99, Uuid::new_v4()),
        Err(Error::InvalidLocation)
    ));
}

#[test]
fn split_validator_refuses_tampered_intents() {
    let book = Loaded::new(["È 🌱", "two", "three"]);
    let new_id = Uuid::new_v4();
    let intent = build_split(book.manifest(), book.chapter(0), 2, new_id).unwrap();

    let mut lost = intent.clone();
    lost.writes[1].after = Some("lost".into());
    corrupt(validate_split(&lost));
    // Nothing was staged, so there is nothing to recover.
    assert_eq!(Record::read(&book.dir()).unwrap(), None);

    let mut duplicate = intent.clone();
    duplicate.writes.insert(1, intent.writes[0].clone());
    corrupt(validate_split(&duplicate));

    let mut wrong_kind = intent.clone();
    wrong_kind.operation = OperationKind::Merge;
    corrupt(validate_split(&wrong_kind));

    let mut stray = intent.clone();
    stray.writes[0].file = BookFile::Chapter(book.manifest.chapters[1].id);
    corrupt(validate_split(&stray));

    let mut elsewhere = intent;
    let mut manifest = book.manifest.clone();
    manifest.chapters.insert(
        0,
        Chapter {
            id: new_id,
            ..manifest.chapters[0].clone()
        },
    );
    manifest.chapters[0].file = chapter_file(ChapterKind::Chapter, new_id);
    let last = elsewhere.writes.len() - 1;
    elsewhere.writes[last].after = Some(toml::to_string_pretty(&manifest).unwrap());
    corrupt(validate_split(&elsewhere));
}

#[test]
fn split_external_change_keeps_both_versions() {
    let book = Loaded::new(["one", "two", "three"]);
    let id = book.id;
    let first = book.manifest.chapters[0].id;
    let new_id = Uuid::new_v4();
    let intent = build_split(book.manifest(), book.chapter(0), 1, new_id).unwrap();
    intent.stage(&book.dir()).unwrap();
    let path = book.library.chapter_path(id, first).unwrap();
    fs::write(&path, "external").unwrap();
    let outcome = book.library.recover_pending(id).unwrap();
    assert!(
        matches!(outcome, RecoveryOutcome::KeptBoth { .. }),
        "{outcome:?}"
    );
    assert_eq!(fs::read_to_string(path).unwrap(), "external");
    assert!(!book.library.chapter_path(id, new_id).unwrap().exists());
    assert_eq!(book.library.manifest(id).unwrap(), book.manifest);
    assert_eq!(Record::read(&book.dir()).unwrap(), None);
}

#[test]
fn merge_joins_with_the_virtual_newline_and_takes_the_right_ending() {
    let book = Loaded::new(["È 🌱", "x\n", "three"]);
    let (retained, removed) = (&book.chapters[0].0, &book.chapters[1].0);
    let intent = build_merge(book.manifest(), book.chapter(0), removed).unwrap();
    assert_eq!(intent.operation, OperationKind::Merge);
    let merged = after_of(&intent, BookFile::Chapter(retained.id()));
    assert_eq!(visible(&merged), "È 🌱\nx");
    assert_eq!(parse_body(&merged).ending(), LineEnding::Newline);
    let last = intent.writes.last().unwrap();
    let next = Manifest::parse(last.after.as_deref().unwrap()).unwrap();
    assert_eq!(next.chapters.len(), 2);
    assert!(next
        .chapters
        .iter()
        .all(|chapter| chapter.id != removed.id()));
    validate_merge(&intent).unwrap();
    assert_eq!(serialise_body(&parse_body(&merged)), merged);
}

#[test]
fn merge_refuses_a_titled_nonadjacent_or_unknown_second_chapter() {
    let mut book = Loaded::new(["one", "two", "three"]);
    let third = book.chapters[2].0.clone();
    assert!(matches!(
        build_merge(book.manifest(), book.chapter(0), &third),
        Err(Error::InvalidStructuralEdit)
    ));
    book.manifest.chapters[1].title = Some("Two".into());
    let second = book.chapters[1].0.clone();
    assert!(matches!(
        build_merge(book.manifest(), book.chapter(0), &second),
        Err(Error::InvalidStructuralEdit)
    ));
    let stranger = ChapterDocument::new(Uuid::new_v4(), None, parse_body("z"));
    assert!(matches!(
        build_merge(book.manifest(), book.chapter(0), &stranger),
        Err(Error::InvalidLocation)
    ));
}

#[test]
fn merge_validator_refuses_tampered_intents() {
    let book = Loaded::new(["one", "two", "three"]);
    let removed = &book.chapters[1].0;
    let intent = build_merge(book.manifest(), book.chapter(0), removed).unwrap();

    let mut lost = intent.clone();
    lost.writes[0].after = Some("lost".into());
    corrupt(validate_merge(&lost));
    assert_eq!(Record::read(&book.dir()).unwrap(), None);

    let mut duplicate = intent.clone();
    duplicate.writes.insert(1, intent.writes[0].clone());
    corrupt(validate_merge(&duplicate));

    let mut other = intent.clone();
    let mut manifest = book.manifest.clone();
    manifest.chapters.remove(2);
    let last = other.writes.len() - 1;
    other.writes[last].after = Some(toml::to_string_pretty(&manifest).unwrap());
    corrupt(validate_merge(&other));

    let mut wrong_kind = intent;
    wrong_kind.operation = OperationKind::Split;
    corrupt(validate_merge(&wrong_kind));
}

#[test]
fn merge_external_change_is_never_overwritten() {
    let book = Loaded::new(["one", "two", "three"]);
    let id = book.id;
    let (first, second) = (book.manifest.chapters[0].id, book.manifest.chapters[1].id);
    let intent = build_merge(book.manifest(), book.chapter(0), &book.chapters[1].0).unwrap();

    // The detached chapter is not written, so an edit to it is caught by the
    // baseline before anything is staged.
    let mut opened = book.library.load(id).unwrap();
    let detached = book.library.chapter_path(id, second).unwrap();
    fs::write(&detached, "external").unwrap();
    let result = book.library.apply_intent(id, &mut opened.baseline, &intent);
    assert!(matches!(result, Err(Error::ExternalChange)), "{result:?}");
    assert_eq!(Record::read(&book.dir()).unwrap(), None);
    assert_eq!(fs::read_to_string(detached).unwrap(), "external");

    // A destination edited after staging keeps both versions.
    intent.stage(&book.dir()).unwrap();
    let retained = book.library.chapter_path(id, first).unwrap();
    fs::write(&retained, "external").unwrap();
    let outcome = book.library.recover_pending(id).unwrap();
    assert!(
        matches!(outcome, RecoveryOutcome::KeptBoth { .. }),
        "{outcome:?}"
    );
    assert_eq!(fs::read_to_string(retained).unwrap(), "external");
    assert_eq!(book.library.manifest(id).unwrap(), book.manifest);
}

#[test]
fn built_intents_apply_and_load_back() {
    let mut book = Loaded::new(["È 🌱", "x", "three"]);
    let id = book.id;
    let mut opened = book.library.load(id).unwrap();
    let split = build_split(book.manifest(), book.chapter(0), 2, Uuid::new_v4()).unwrap();
    book.library
        .apply_intent(id, &mut opened.baseline, &split)
        .unwrap();
    book.reload();
    assert_eq!(book.manifest.chapters.len(), 4);
    assert_eq!(book.chapters[0].0.body().visible_text(), "È ");
    assert_eq!(book.chapters[1].0.body().visible_text(), "🌱");
    let merge = build_merge(book.manifest(), book.chapter(0), &book.chapters[1].0).unwrap();
    let mut opened = book.library.load(id).unwrap();
    book.library
        .apply_intent(id, &mut opened.baseline, &merge)
        .unwrap();
    let merged = book.library.load(id).unwrap();
    let text = merged
        .document()
        .chapters()
        .next()
        .unwrap()
        .body()
        .visible_text();
    assert_eq!(text, "È \n🌱");
}

// ---- Section-aware split and merge (MR-20, EC-32) ----

use crate::document::model::{Block, SectionId, SectionMark};

/// The first-text spelling of the marker of section number `n`.
fn marker(n: u128) -> String {
    format!("[]{{#s-{}}}", Uuid::from_u128(n).hyphenated())
}

fn section(n: u128) -> SectionMark {
    SectionMark::Marked(SectionId::from_uuid(Uuid::from_u128(n)))
}

fn has_break(text: &str) -> bool {
    parse_body(text)
        .blocks()
        .iter()
        .any(|block| matches!(block, Block::SectionBreak(_)))
}

#[test]
fn split_inside_a_section_with_no_later_break_leaves_the_new_chapter_unmarked() {
    let source = format!("{}\n\nab\n\ncd", marker(1));
    let book = Loaded::new([&source, "two", "three"]);
    let first = book.manifest.chapters[0].id;
    let new_id = Uuid::new_v4();
    let intent = build_split(book.manifest(), book.chapter(0), 3, new_id).unwrap();
    let left = parse_body(&after_of(&intent, BookFile::Chapter(first)));
    let right = parse_body(&after_of(&intent, BookFile::Chapter(new_id)));
    assert_eq!(left.first_section(), section(1));
    assert_eq!(right.first_section(), SectionMark::Unmarked);
    assert_eq!(right.visible_text(), "cd");
    validate_split(&intent).unwrap();
}

#[test]
fn split_inside_a_section_with_a_later_break_marks_the_new_chapter_freshly() {
    let source = format!("ab\n\ncd\n\n***\n\n{}\n\nef", marker(2));
    let book = Loaded::new([&source, "two", "three"]);
    let first = book.manifest.chapters[0].id;
    let new_id = Uuid::new_v4();
    let intent = build_split(book.manifest(), book.chapter(0), 3, new_id).unwrap();
    let left = after_of(&intent, BookFile::Chapter(first));
    let right_text = after_of(&intent, BookFile::Chapter(new_id));
    let right = parse_body(&right_text);
    assert_eq!(parse_body(&left).first_section(), SectionMark::Unmarked);
    assert_eq!(
        right.first_section(),
        SectionMark::Marked(SectionId::from_uuid(new_id))
    );
    assert_eq!(right.visible_text(), "cd\n\u{FFFC}\nef");
    // The break after the cut keeps its own mark.
    assert!(right.sections().any(|mark| mark == section(2)));
    assert_eq!(serialise_body(&right), right_text);
    validate_split(&intent).unwrap();
    // Rebuilding with the same new id gives the same bytes, which redo needs.
    let again = build_split(book.manifest(), book.chapter(0), 3, new_id).unwrap();
    assert_eq!(after_of(&again, BookFile::Chapter(new_id)), right_text);
}

#[test]
fn split_exactly_at_a_break_moves_its_mark_to_the_new_chapter_and_drops_the_break() {
    let source = format!("ab\n\n***\n\n{}\n\ncd", marker(7));
    let book = Loaded::new([&source, "two", "three"]);
    let first = book.manifest.chapters[0].id;
    let new_id = Uuid::new_v4();
    let intent = build_split(book.manifest(), book.chapter(0), 3, new_id).unwrap();
    let left = after_of(&intent, BookFile::Chapter(first));
    let right_text = after_of(&intent, BookFile::Chapter(new_id));
    let right = parse_body(&right_text);
    assert_eq!(left, "ab");
    assert_eq!(right.first_section(), section(7));
    assert_eq!(right_text, format!("{}\n\ncd", marker(7)));
    assert!(!has_break(&left) && !has_break(&right_text));
    validate_split(&intent).unwrap();
}

#[test]
fn split_at_an_unmarked_break_or_at_the_edge_chapters_stays_well_formed() {
    // An unmarked break gives an unmarked new chapter; a break with nothing after
    // it gives a chapter that is only its marker, or an empty one.
    let book = Loaded::new([
        "ab\n\n***\n\ncd",
        "ab\n\n***",
        "***\n\n[]{#s-00000000-0000-0000-0000-00000000000a}\n\ncd",
    ]);
    let new_id = Uuid::new_v4();
    let unmarked = build_split(book.manifest(), book.chapter(0), 3, new_id).unwrap();
    let right = parse_body(&after_of(&unmarked, BookFile::Chapter(new_id)));
    assert_eq!(
        (right.first_section(), right.visible_text()),
        (SectionMark::Unmarked, "cd".into())
    );
    validate_split(&unmarked).unwrap();

    let trailing = build_split(book.manifest(), book.chapter(1), 3, new_id).unwrap();
    let right = parse_body(&after_of(&trailing, BookFile::Chapter(new_id)));
    assert_eq!(right.visible_text(), "");
    validate_split(&trailing).unwrap();

    let leading = build_split(book.manifest(), book.chapter(2), 0, new_id).unwrap();
    let first = book.manifest.chapters[2].id;
    assert_eq!(visible(&after_of(&leading, BookFile::Chapter(first))), "");
    let right = parse_body(&after_of(&leading, BookFile::Chapter(new_id)));
    assert_eq!(right.first_section(), section(10));
    assert_eq!(right.visible_text(), "cd");
    validate_split(&leading).unwrap();
}

#[test]
fn merge_with_a_marked_second_chapter_inserts_its_mark_as_a_break_at_the_join() {
    let second = format!("{}\n\ncd", marker(3));
    let book = Loaded::new(["ab", &second, "three"]);
    let first = book.manifest.chapters[0].id;
    let intent = build_merge(book.manifest(), book.chapter(0), &book.chapters[1].0).unwrap();
    let merged = after_of(&intent, BookFile::Chapter(first));
    assert_eq!(visible(&merged), "ab\n\u{FFFC}\ncd");
    assert_eq!(merged, format!("ab\n\n***\n\n{}\n\ncd", marker(3)));
    let sections: Vec<SectionMark> = parse_body(&merged).sections().collect();
    assert_eq!(sections, vec![SectionMark::Unmarked, section(3)]);
    validate_merge(&intent).unwrap();
}

#[test]
fn merge_with_an_unmarked_second_chapter_inserts_no_break() {
    let book = Loaded::new(["ab", "cd", "three"]);
    let first = book.manifest.chapters[0].id;
    let intent = build_merge(book.manifest(), book.chapter(0), &book.chapters[1].0).unwrap();
    let merged = after_of(&intent, BookFile::Chapter(first));
    assert_eq!(visible(&merged), "ab\ncd");
    assert!(!has_break(&merged));
}

#[test]
fn merging_a_chapter_that_is_only_a_marker_keeps_the_mark_as_a_trailing_break() {
    let only_marker = marker(4);
    let book = Loaded::new(["ab", &only_marker, "three"]);
    let first = book.manifest.chapters[0].id;
    let intent = build_merge(book.manifest(), book.chapter(0), &book.chapters[1].0).unwrap();
    let merged = after_of(&intent, BookFile::Chapter(first));
    assert_eq!(visible(&merged), "ab\n\u{FFFC}");
    assert_eq!(parse_body(&merged).sections().last(), Some(section(4)));
    validate_merge(&intent).unwrap();
}

/// Applies a command's two directions on a loaded book and returns the bytes of
/// the chapter files of `ids` after each step.
fn chapter_bytes(book: &Loaded, ids: &[Uuid]) -> Vec<Option<String>> {
    let dir = book.dir();
    ids.iter()
        .map(|id| BookFile::Chapter(*id).read_text(&dir).unwrap())
        .collect()
}

#[test]
fn merge_of_chapters_sharing_an_anchor_refuses_and_writes_nothing() {
    let anchor = "[]{#a-00000000-0000-4000-8000-000000000002}";
    let (left, right) = (format!("ab{anchor}"), format!("cd{anchor}"));
    let book = Loaded::new(["ab", "cd", "three"]);
    let ids: Vec<Uuid> = book.manifest.chapters.iter().map(|c| c.id).collect();
    let before = chapter_bytes(&book, &ids);
    let manifest_before = fs::read_to_string(book.dir().join("book.toml")).unwrap();

    // The loader demotes a stray anchor, so the two documents are parsed directly.
    let first = crate::markdown::parse_chapter(ids[0], None, &left);
    let second = crate::markdown::parse_chapter(ids[1], None, &right);
    let retained = ChapterSource {
        chapter: &first,
        text: &left,
    };
    let result = build_merge(book.manifest(), retained, &second);
    assert!(
        matches!(result, Err(Error::DuplicateIdentifier)),
        "{result:?}"
    );

    assert_eq!(chapter_bytes(&book, &ids), before);
    assert_eq!(
        fs::read_to_string(book.dir().join("book.toml")).unwrap(),
        manifest_before
    );
    assert_eq!(Record::read(&book.dir()).unwrap(), None);
}

#[test]
fn split_at_a_break_then_merge_restores_the_exact_bytes() {
    let source = format!("ab\n\n***\n\n{}\n\ncd", marker(7));
    let book = Loaded::new([&source, "two", "three"]);
    let first = book.manifest.chapters[0].id;
    let mut opened = book.library.load(book.id).unwrap();
    let split = ChapterSplit::prepare(&opened, first, 3).unwrap();
    let new_id = split.inserted_id();
    split.apply(&book.library, &mut opened).unwrap();
    assert_eq!(opened.chapter_prose(first).unwrap(), "ab");
    let merge = ChapterMerge::prepare(&opened, first, new_id).unwrap();
    merge.apply(&book.library, &mut opened).unwrap();
    assert_eq!(chapter_bytes(&book, &[first]), vec![Some(source.clone())]);
    // Undoing the merge brings the split halves back byte for byte.
    merge.revert(&book.library, &mut opened).unwrap();
    assert_eq!(
        chapter_bytes(&book, &[first, new_id]),
        vec![Some("ab".to_owned()), Some(format!("{}\n\ncd", marker(7)))]
    );
    split.revert(&book.library, &mut opened).unwrap();
    assert_eq!(chapter_bytes(&book, &[first]), vec![Some(source)]);
}

#[test]
fn split_inside_a_section_then_merge_adds_one_break_only_when_the_new_chapter_is_marked() {
    let source = format!("ab\n\ncd\n\n***\n\n{}\n\nef", marker(2));
    let book = Loaded::new([&source, "two", "three"]);
    let first = book.manifest.chapters[0].id;
    let mut opened = book.library.load(book.id).unwrap();
    let original_visible = visible(&source);
    let split = ChapterSplit::prepare(&opened, first, 3).unwrap();
    let new_id = split.inserted_id();
    split.apply(&book.library, &mut opened).unwrap();
    let right_after_split = chapter_bytes(&book, &[new_id]);
    let merge = ChapterMerge::prepare(&opened, first, new_id).unwrap();
    merge.apply(&book.library, &mut opened).unwrap();
    let merged = chapter_bytes(&book, &[first]).remove(0).unwrap();
    // The text is the original plus the one break the marked second half brings.
    let breaks = |text: &str| text.chars().filter(|c| *c == '\u{FFFC}').count();
    assert_eq!(breaks(&visible(&merged)), breaks(&original_visible) + 1);
    // The left half ends in the empty paragraph a cut at a paragraph start leaves.
    assert_eq!(visible(&merged), "ab\n\n\u{FFFC}\ncd\n\u{FFFC}\nef");
    merge.revert(&book.library, &mut opened).unwrap();
    assert_eq!(chapter_bytes(&book, &[new_id]), right_after_split);
    split.revert(&book.library, &mut opened).unwrap();
    assert_eq!(chapter_bytes(&book, &[first]), vec![Some(source.clone())]);
    // Redo rebuilds the same fresh mark.
    split.apply(&book.library, &mut opened).unwrap();
    assert_eq!(chapter_bytes(&book, &[new_id]), right_after_split);
}

#[test]
fn merge_of_marked_chapters_reverts_to_the_stored_bytes() {
    let (left, right) = (
        format!("{}\n\nab", marker(5)),
        format!("{}\n\ncd", marker(6)),
    );
    let book = Loaded::new([&left, &right, "three"]);
    let (first, second) = (book.manifest.chapters[0].id, book.manifest.chapters[1].id);
    let mut opened = book.library.load(book.id).unwrap();
    let merge = ChapterMerge::prepare(&opened, first, second).unwrap();
    merge.apply(&book.library, &mut opened).unwrap();
    let merged = chapter_bytes(&book, &[first]).remove(0).unwrap();
    let sections: Vec<SectionMark> = parse_body(&merged).sections().collect();
    assert_eq!(sections, vec![section(5), section(6)]);
    merge.revert(&book.library, &mut opened).unwrap();
    assert_eq!(
        chapter_bytes(&book, &[first, second]),
        vec![Some(left), Some(right)]
    );
}

#[test]
fn marker_free_chapters_split_and_merge_as_before() {
    let book = Loaded::new(["ab\n\ncd", "ef", "three"]);
    let first = book.manifest.chapters[0].id;
    let new_id = Uuid::new_v4();
    let intent = build_split(book.manifest(), book.chapter(0), 3, new_id).unwrap();
    assert_eq!(after_of(&intent, BookFile::Chapter(first)), "ab\n\n");
    assert_eq!(after_of(&intent, BookFile::Chapter(new_id)), "cd");
}

#[test]
fn unknown_keys_of_the_book_survive_split_merge_and_their_undo() {
    let root = tempfile::tempdir().unwrap();
    let library = Library::open(root.path()).unwrap();
    let mut book = library.create("Journal", "it-IT").unwrap();
    library.save(&mut book, "one two").unwrap();
    let id = book.manifest.book.id;
    let path = library.books.join(id.to_string()).join("book.toml");
    let source = fs::read_to_string(&path).unwrap();
    let marked = source.replacen("title = ", "# mine\npen = \"red\"\ntitle = ", 1);
    fs::write(&path, &marked).unwrap();
    let mut book = library.load(id).unwrap();
    let check = |step: &str| {
        let text = fs::read_to_string(&path).unwrap();
        assert!(text.contains("# mine\npen = \"red\""), "{step}:\n{text}");
    };

    let first = book.manifest.chapters[0].id;
    let split = ChapterSplit::prepare(&book, first, 4).unwrap();
    split.apply(&library, &mut book).unwrap();
    check("split");
    split.revert(&library, &mut book).unwrap();
    check("split undone");
    split.apply(&library, &mut book).unwrap();
    let second = book.manifest.chapters[1].id;
    let merge = ChapterMerge::prepare(&book, first, second).unwrap();
    merge.apply(&library, &mut book).unwrap();
    check("merge");
    merge.revert(&library, &mut book).unwrap();
    check("merge undone");
}
