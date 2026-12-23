//! Chapter append. The typed builder and validator produce and check
//! `OperationKind::Append` intents; staging and replay belong to the parent.

use super::record::{FileWrite, Intent as Record, OperationKind};
use super::*;
use crate::document::model::ChapterDocument;
use crate::markdown::{parse_chapter, serialise_chapter};

/// Builds the intent that appends `chapter` after the last chapter of the book
/// `opened` describes (FR-13, FR-15): the new chapter file first, then the
/// manifest naming it, which is the commit point and so is written last.
///
/// The manifest entry takes the chapter's id and title; its file name is
/// derived from the id. Nothing is written to disk and `opened` is not
/// changed; the caller applies the intent and then updates its own state.
///
/// # Errors
///
/// - [`Error::DuplicateIdentifier`]: the chapter id is already in the manifest,
///   or an in-text identifier of the chapter is already used in the book.
/// - [`Error::InvalidTitle`]: the title is not stored in normalised form.
/// - [`Error::InvalidBook`]: the baseline holds no manifest text.
/// - [`Error::Serialization`]: the manifest cannot be rendered.
pub(in crate::storage) fn build_append_intent(
    opened: &OpenedBook,
    chapter: &ChapterDocument,
) -> Result<Record> {
    let id = chapter.id();
    if opened.manifest.chapters.iter().any(|old| old.id == id) {
        return Err(Error::DuplicateIdentifier);
    }
    if chapter_title(chapter.title())?.as_deref() != chapter.title() {
        return Err(Error::InvalidTitle);
    }
    // Identifier uniqueness is a property of the whole book; this copy exists
    // only for the check.
    let mut chapters: Vec<ChapterDocument> = opened.document.chapters().cloned().collect();
    chapters.push(chapter.clone());
    BookDocument::new(
        chapters,
        opened.document.notes().to_vec(),
        opened.document.darlings().to_vec(),
        opened.document.sections().to_vec(),
    )?;
    let manifest_before = opened
        .baseline
        .text(BookFile::Manifest)
        .ok_or(Error::InvalidBook)?;
    let mut manifest = opened.manifest.clone();
    manifest.chapters.push(Chapter {
        id,
        kind: ChapterKind::Chapter,
        title: chapter.title().map(str::to_owned),
        file: chapter_file(id),
    });
    let manifest_after = toml::to_string_pretty(&manifest).map_err(|_| Error::Serialization)?;
    let writes = vec![
        FileWrite {
            file: BookFile::Chapter(id),
            before: None,
            after: Some(serialise_chapter(chapter)),
        },
        FileWrite {
            file: BookFile::Manifest,
            before: Some(manifest_before.to_owned()),
            after: Some(manifest_after),
        },
    ];
    Ok(Record::new(OperationKind::Append, writes))
}

/// Re-checks the invariants [`build_append_intent`] established.
///
/// The intent must be an `Append` of exactly two writes: a new chapter file
/// (no before text) and the manifest. Both manifests must be valid, the book
/// must be the same, and the after manifest must be the before manifest plus one
/// chapter at the end, named like the written file. The chapter text must
/// survive a parse and serialise round trip unchanged.
///
/// # Errors
///
/// [`Error::CorruptJournal`] for the first violated rule.
pub(super) fn validate(intent: &Record) -> Result<()> {
    let (OperationKind::Append, [chapter_write, manifest_write]) =
        (intent.operation, intent.writes.as_slice())
    else {
        return Err(Error::CorruptJournal);
    };
    let (BookFile::Chapter(id), None, Some(source)) = (
        chapter_write.file,
        &chapter_write.before,
        &chapter_write.after,
    ) else {
        return Err(Error::CorruptJournal);
    };
    let (BookFile::Manifest, Some(before), Some(after)) = (
        manifest_write.file,
        &manifest_write.before,
        &manifest_write.after,
    ) else {
        return Err(Error::CorruptJournal);
    };
    let parse = |text: &str| {
        Manifest::parse(text)
            .and_then(|manifest| manifest.validate().map(|()| manifest))
            .map_err(|_| Error::CorruptJournal)
    };
    let (before, after) = (parse(before)?, parse(after)?);
    let Some((added, kept)) = after.chapters.split_last() else {
        return Err(Error::CorruptJournal);
    };
    if added.id != id || kept != before.chapters.as_slice() || after.book != before.book {
        return Err(Error::CorruptJournal);
    }
    if serialise_chapter(&parse_chapter(id, None, source)) != *source {
        return Err(Error::CorruptJournal);
    }
    Ok(())
}

#[cfg(test)]
mod typed_append_tests {
    use super::super::fault;
    use super::super::tests::fixture;
    use super::*;
    use crate::document::model::{
        Block, Body, Inline, LineEnding, Paragraph, ParagraphStyle, SectionId, SectionMark,
    };

    fn loaded() -> (tempfile::TempDir, Library, OpenedBook) {
        let (root, library, book) = fixture();
        let opened = library.load(book.manifest.book.id).unwrap();
        (root, library, opened)
    }

    fn new_chapter(id: Uuid, title: Option<&str>, text: &str) -> ChapterDocument {
        let paragraph =
            Paragraph::new(ParagraphStyle::Body, vec![Inline::Text(text.to_owned())]).unwrap();
        let body = Body::new(
            SectionMark::Unmarked,
            vec![Block::Paragraph(paragraph)],
            LineEnding::Newline,
        )
        .unwrap();
        ChapterDocument::new(id, title.map(str::to_owned), body)
    }

    #[test]
    fn interrupted_append_recovers_after_each_durable_checkpoint() {
        // Reaches: IntentStaged, the chapter file staged and published, the
        // manifest staged and published; the sixth point follows the clear.
        for stop in 1..=5 {
            let (root, library, mut opened) = loaded();
            let id = opened.manifest.book.id;
            let before = opened.manifest.chapters.clone();
            let new_id = Uuid::new_v4();
            let chapter = new_chapter(new_id, Some("Quattro"), "È 🌱");
            let intent = build_append_intent(&opened, &chapter).unwrap();
            fault::fail_at(stop);
            let result = library.apply_intent(id, &mut opened.baseline, &intent);
            assert!(matches!(result, Err(Error::Io(_))), "stop {stop}");
            let reopened = Library::open(root.path()).unwrap();
            assert!(matches!(reopened.load(id), Err(Error::RecoveryRequired)));
            assert_eq!(
                reopened.recover_pending(id).unwrap(),
                RecoveryOutcome::Replayed,
                "stop {stop}"
            );
            assert_eq!(
                reopened.recover_pending(id).unwrap(),
                RecoveryOutcome::NothingPending
            );
            let saved = reopened.load(id).unwrap();
            assert_eq!(saved.manifest.chapters.len(), 4);
            assert_eq!(&saved.manifest.chapters[..3], &before);
            assert_eq!(saved.manifest.chapters[3].id, new_id);
            assert_eq!(saved.manifest.chapters[3].title.as_deref(), Some("Quattro"));
            assert_eq!(saved.chapter_prose(new_id).unwrap(), "È 🌱");
        }
    }

    #[test]
    fn append_recovery_preserves_a_conflicting_destination() {
        let (_root, library, opened) = loaded();
        let id = opened.manifest.book.id;
        let new_id = Uuid::new_v4();
        let intent =
            build_append_intent(&opened, &new_chapter(new_id, Some("Quattro"), "x")).unwrap();
        intent.stage(&library.books.join(id.to_string())).unwrap();
        let path = library.chapter_path(id, new_id).unwrap();
        fs::write(&path, "external").unwrap();
        assert_eq!(
            library.recover_pending(id).unwrap(),
            RecoveryOutcome::KeptBoth { retained: 2 }
        );
        assert_eq!(fs::read_to_string(path).unwrap(), "external");
        assert_eq!(library.manifest(id).unwrap(), opened.manifest);
        assert!(!library.has_pending_save(id).unwrap());
    }

    #[test]
    fn append_writes_the_new_chapter_then_the_manifest_last() {
        let (_root, library, mut opened) = loaded();
        let book_id = opened.manifest.book.id;
        let id = Uuid::new_v4();
        let chapter = new_chapter(id, Some("Quattro"), "È 🌱");
        let intent = build_append_intent(&opened, &chapter).unwrap();
        assert_eq!(intent.operation, OperationKind::Append);
        assert_eq!(intent.writes.len(), 2);
        assert_eq!(intent.writes[0].file, BookFile::Chapter(id));
        assert_eq!(intent.writes[0].before, None);
        assert_eq!(intent.writes[0].after.as_deref(), Some("È 🌱\n"));
        let manifest = &intent.writes[1];
        assert_eq!(manifest.file, BookFile::Manifest);
        assert_eq!(
            manifest.before.as_deref(),
            opened.baseline.text(BookFile::Manifest)
        );
        validate(&intent).unwrap();
        intent.validate().unwrap();
        library
            .apply_intent(book_id, &mut opened.baseline, &intent)
            .unwrap();
        let saved = library.load(book_id).unwrap();
        assert_eq!(saved.manifest.chapters.len(), 4);
        assert_eq!(saved.manifest.chapters[3].id, id);
        assert_eq!(saved.manifest.chapters[3].title.as_deref(), Some("Quattro"));
        assert_eq!(saved.chapter_prose(id).unwrap(), "È 🌱");
    }

    #[test]
    fn append_refuses_a_known_id_an_untidy_title_and_a_repeated_scene() {
        let (_root, _library, mut opened) = loaded();
        let known = opened.manifest.chapters[0].id;
        assert!(matches!(
            build_append_intent(&opened, &new_chapter(known, None, "x")),
            Err(Error::DuplicateIdentifier)
        ));
        let untidy = new_chapter(Uuid::new_v4(), Some(" padded "), "x");
        assert!(matches!(
            build_append_intent(&opened, &untidy),
            Err(Error::InvalidTitle)
        ));
        let scene = SectionId::new();
        let first = ChapterDocument::new(
            known,
            None,
            Body::new(
                SectionMark::Unmarked,
                vec![Block::SectionBreak(SectionMark::Marked(scene))],
                LineEnding::None,
            )
            .unwrap(),
        );
        *opened.document.chapter_mut(known).unwrap() = first;
        let repeated = ChapterDocument::new(
            Uuid::new_v4(),
            None,
            Body::new(
                SectionMark::Unmarked,
                vec![Block::SectionBreak(SectionMark::Marked(scene))],
                LineEnding::None,
            )
            .unwrap(),
        );
        assert!(matches!(
            build_append_intent(&opened, &repeated),
            Err(Error::DuplicateIdentifier)
        ));
    }

    #[test]
    fn validator_rejects_tampered_append_intents() {
        let (_root, _library, opened) = loaded();
        let id = Uuid::new_v4();
        let good = build_append_intent(&opened, &new_chapter(id, Some("Quattro"), "x")).unwrap();
        validate(&good).unwrap();

        let other = Uuid::new_v4();
        let mut wrong_chapter = good.clone();
        wrong_chapter.writes[0].file = BookFile::Chapter(other);
        let mut overwrites = good.clone();
        overwrites.writes[0].before = Some("old".to_owned());
        let mut wrong_kind = good.clone();
        wrong_kind.operation = OperationKind::Text;
        let mut only_chapter = good.clone();
        only_chapter.writes.pop();
        let mut reordered = good.clone();
        reordered.writes.swap(0, 1);
        let mut second_added = good.clone();
        let mut manifest = Manifest::parse(good.writes[1].after.as_deref().unwrap()).unwrap();
        let mut extra = manifest.chapters[3].clone();
        extra.id = Uuid::new_v4();
        extra.file = chapter_file(extra.id);
        manifest.chapters.push(extra);
        second_added.writes[1].after = Some(toml::to_string_pretty(&manifest).unwrap());
        let mut moved = good.clone();
        let mut manifest = Manifest::parse(good.writes[1].after.as_deref().unwrap()).unwrap();
        manifest.chapters.swap(0, 1);
        moved.writes[1].after = Some(toml::to_string_pretty(&manifest).unwrap());
        let tampered = [
            wrong_chapter,
            overwrites,
            wrong_kind,
            only_chapter,
            reordered,
            second_added,
            moved,
        ];
        for intent in tampered {
            assert!(
                matches!(validate(&intent), Err(Error::CorruptJournal)),
                "{intent:?}"
            );
        }
    }
}
