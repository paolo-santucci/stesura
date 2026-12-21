//! Text and document saves. The typed builder and validator produce and check
//! `OperationKind::Text` and `Document` intents over a [`BookDocument`];
//! `save_manuscript` is the transitional save over a prose manuscript.
//! Staging and replay stay in the parent.

use super::record::{FileWrite, Intent as Record, OperationKind};
use super::*;
use crate::document::model::ChapterDocument;
use crate::document::BookDocument;
use crate::manuscript::Manuscript;
use crate::markdown::{serialise_body, serialise_chapter};
use crate::storage::sidecar::{
    serialize_annotations, serialize_darlings_index, serialize_notes_index, DarlingEntry,
    DarlingOriginEntry, NoteEntry, PlaceholderEntry,
};

impl Library {
    /// Save a text-only edit of the complete manuscript, through
    /// [`Library::save_document`].
    ///
    /// Transitional: the manuscript still carries prose strings, so each chapter
    /// whose prose differs from the one `opened` holds has the whole range of its
    /// visible text replaced on a clone of the document, and the clone is saved.
    /// Only plain-prose chapters can be edited this way; the other files are not
    /// rewritten. Never call this for structural changes.
    ///
    /// # Errors
    ///
    /// - [`Error::InvalidBook`]: the current manuscript cannot be read back.
    /// - [`Error::InvalidStructuralEdit`]: the chapter ids or their order differ.
    /// - [`Error::ProtectedContent`]: a changed chapter is not plain prose.
    /// - Those of [`Library::save_document`], and of the replacement (for
    ///   example [`Error::UnsupportedText`]).
    pub fn save_manuscript(&self, opened: &mut OpenedBook, manuscript: &Manuscript) -> Result<()> {
        // The manuscript layer still reports `io::Error`, which `?` would turn
        // into `Io`; each of these calls has a single cause here.
        let baseline = Manuscript::from_book(opened).map_err(|_| Error::InvalidBook)?;
        let changed = manuscript
            .changed_chapters(&baseline)
            .map_err(|_| Error::InvalidStructuralEdit)?;
        let mut next = opened.document().clone();
        for chapter in changed {
            let current = next.chapter_mut(chapter.id).ok_or(Error::InvalidLocation)?;
            if !current.body().is_plain_prose() {
                return Err(Error::ProtectedContent);
            }
            let end = current.body().offsets().len();
            current.replace(0..end, &chapter.prose)?;
        }
        self.save_document(opened, &next)
    }
}

/// Builds the intent that saves `next` over the document `opened` was loaded
/// with (FR-13, FR-15), or `None` when no file would change (FR-09).
///
/// A chapter is serialised only when it is not the same allocation as the
/// baseline chapter (pointer equality, the `Arc` sharing of
/// [`BookDocument::chapter_mut`]), and a write is kept only when its bytes
/// differ from the baseline text. A sidecar is considered only when its records
/// differ from the baseline records, so a valid file that is not in canonical
/// form is not rewritten by an unedited load. The manifest is never touched.
///
/// Writes are ordered chapters first, then each sidecar body before its index,
/// so an index never names a body that does not exist yet. The intent is
/// `Text` when only chapters change and `Document` otherwise. Note and Darling
/// body files of records dropped from `next` are left on disk: an index no
/// longer lists them, so they are never read.
///
/// # Errors
///
/// - [`Error::InvalidStructuralEdit`]: the chapter ids or their order differ
///   from the baseline document.
/// - [`Error::DuplicateIdentifier`]: an in-text or record identifier repeats.
/// - [`Error::InvalidBook`]: the baseline holds no text for a chapter.
/// - [`Error::InvalidSidecar`] or [`Error::Serialization`]: a sidecar cannot be
///   rendered.
pub(super) fn build_document_intent(
    opened: &OpenedBook,
    next: &BookDocument,
) -> Result<Option<Record>> {
    let baseline = &opened.document;
    if !next
        .chapters()
        .map(ChapterDocument::id)
        .eq(baseline.chapters().map(ChapterDocument::id))
    {
        return Err(Error::InvalidStructuralEdit);
    }
    let mut writes = Vec::new();
    for (previous, chapter) in baseline.chapters().zip(next.chapters()) {
        // `chapters()` yields the inner value of each `Arc`, so one address
        // means one shared chapter that cannot have changed.
        if std::ptr::eq(previous, chapter) {
            continue;
        }
        let file = BookFile::Chapter(chapter.id());
        let after = Some(serialise_chapter(chapter));
        writes.extend(changed_write(opened, file, after));
    }
    writes.extend(sidecar_writes(opened, next)?);
    if writes.is_empty() {
        return Ok(None);
    }
    // Identifier uniqueness is a property of the whole book, so the parts are
    // checked together; this copy exists only for the check.
    BookDocument::new(
        next.chapters().cloned().collect(),
        next.placeholders().to_vec(),
        next.notes().to_vec(),
        next.darlings().to_vec(),
    )?;
    let only_chapters = writes
        .iter()
        .all(|write| matches!(write.file, BookFile::Chapter(_)));
    let operation = if only_chapters {
        OperationKind::Text
    } else {
        OperationKind::Document
    };
    Ok(Some(Record::new(operation, writes)))
}

/// The write that takes `file` from its baseline text to `after`, or `None`
/// when the bytes are already equal (FR-09).
fn changed_write(opened: &OpenedBook, file: BookFile, after: Option<String>) -> Option<FileWrite> {
    let before = opened.baseline.text(file).map(str::to_owned);
    if before == after {
        return None;
    }
    Some(FileWrite {
        file,
        before,
        after,
    })
}

/// The writes of every sidecar and body file whose records changed, in the
/// order described on [`build_document_intent`].
fn sidecar_writes(opened: &OpenedBook, next: &BookDocument) -> Result<Vec<FileWrite>> {
    let baseline = &opened.document;
    let mut writes = Vec::new();
    if baseline.placeholders() != next.placeholders() {
        let entries: Vec<PlaceholderEntry> = next
            .placeholders()
            .iter()
            .map(|record| PlaceholderEntry {
                id: record.id().uuid(),
                text: record.text().to_owned(),
                resolved: record.resolved(),
            })
            .collect();
        let after = Some(serialize_annotations(&entries)?);
        writes.extend(changed_write(opened, BookFile::Annotations, after));
    }
    if baseline.notes() != next.notes() {
        for note in next.notes() {
            let unchanged = baseline.notes().iter().any(|old| old == note);
            if !unchanged {
                let after = Some(serialise_body(&note.body));
                writes.extend(changed_write(opened, BookFile::Note(note.id.uuid()), after));
            }
        }
        let entries: Vec<NoteEntry> = next
            .notes()
            .iter()
            .map(|note| NoteEntry {
                id: note.id.uuid(),
                target: match note.target {
                    NoteTarget::Book => NoteTargetEntry::Book {},
                    NoteTarget::Chapter(id) => NoteTargetEntry::Chapter { id },
                    NoteTarget::Anchor(id) => NoteTargetEntry::Anchor { id: id.uuid() },
                },
            })
            .collect();
        let after = Some(serialize_notes_index(&entries)?);
        writes.extend(changed_write(opened, BookFile::NotesIndex, after));
    }
    if baseline.darlings() != next.darlings() {
        for darling in next.darlings() {
            let unchanged = baseline.darlings().iter().any(|old| old == darling);
            if !unchanged {
                let after = Some(serialise_body(&darling.body));
                writes.extend(changed_write(
                    opened,
                    BookFile::Darling(darling.id.uuid()),
                    after,
                ));
            }
        }
        let entries: Vec<DarlingEntry> = next
            .darlings()
            .iter()
            .map(|darling| DarlingEntry {
                id: darling.id.uuid(),
                origin: darling.origin.map(|origin| DarlingOriginEntry {
                    chapter: origin.chapter,
                    anchor: origin.anchor.map(|anchor| anchor.uuid()),
                }),
            })
            .collect();
        let after = Some(serialize_darlings_index(&entries)?);
        writes.extend(changed_write(opened, BookFile::DarlingsIndex, after));
    }
    Ok(writes)
}

/// Re-checks the invariants [`build_document_intent`] established, for an
/// intent read back from disk or built by a caller that is not trusted.
///
/// A `Text` intent holds only writes that replace an existing chapter file. A
/// `Document` intent may also write the three sidecar indexes, which must
/// parse, and note and Darling body files. Neither may touch the manifest,
/// create or remove a chapter, or remove any file. The intent does not carry the
/// manifest, so that the chapters belong to the book is checked at replay by
/// each write's `before` text.
///
/// # Errors
///
/// [`Error::CorruptJournal`] for the first violated rule.
pub(super) fn validate(intent: &Record) -> Result<()> {
    let sidecars_allowed = match intent.operation {
        OperationKind::Text => false,
        OperationKind::Document => true,
        _ => return Err(Error::CorruptJournal),
    };
    for write in &intent.writes {
        let Some(after) = write.after.as_deref() else {
            return Err(Error::CorruptJournal);
        };
        let parsed = match write.file {
            BookFile::Chapter(_) if write.before.is_some() => Ok(()),
            BookFile::Annotations if sidecars_allowed => parse_annotations(after).map(drop),
            BookFile::NotesIndex if sidecars_allowed => parse_notes_index(after).map(drop),
            BookFile::DarlingsIndex if sidecars_allowed => parse_darlings_index(after).map(drop),
            BookFile::Note(_) | BookFile::Darling(_) if sidecars_allowed => Ok(()),
            _ => Err(Error::CorruptJournal),
        };
        parsed.map_err(|_| Error::CorruptJournal)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::fault;
    use super::super::tests::{fixture, intent};
    use super::*;
    use crate::manuscript::Position;

    #[test]
    fn interrupted_batch_recovers_after_each_durable_write() {
        // Reaches: IntentStaged, then staged and published for each of the two
        // chapters; the sixth point, after the clear, leaves nothing to recover.
        for stop in 1..=5 {
            let (root, library, mut book) = fixture();
            let id = book.manifest.book.id;
            let ids = [0, 1, 2].map(|index| book.manifest.chapters[index].id);
            let intent = intent(&book);
            fault::fail_at(stop);
            let result = library.apply_intent(id, &mut book.baseline, &intent);
            assert!(matches!(result, Err(Error::Io(_))), "stop {stop}");
            let reopened = Library::open(root.path()).unwrap();
            assert!(reopened.has_pending_save(id).unwrap());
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
            assert_eq!(saved.chapter_prose(ids[0]).unwrap(), "È");
            assert_eq!(saved.chapter_prose(ids[1]).unwrap(), "🌱");
            assert_eq!(saved.chapter_prose(ids[2]).unwrap(), "three");
            assert_eq!(saved.manifest, book.manifest);
        }
    }

    #[test]
    fn divergence_keeps_both_versions_before_replacing_other_destinations() {
        let (_root, library, book) = fixture();
        let id = book.manifest.book.id;
        let intent = intent(&book);
        intent.stage(&library.books.join(id.to_string())).unwrap();
        let second = library
            .chapter_path(id, book.manifest.chapters[1].id)
            .unwrap();
        fs::write(&second, "external").unwrap();
        assert_eq!(
            library.recover_pending(id).unwrap(),
            RecoveryOutcome::KeptBoth { retained: 2 }
        );
        assert_eq!(fs::read_to_string(second).unwrap(), "external");
        let first = library
            .chapter_path(id, book.manifest.chapters[0].id)
            .unwrap();
        assert_eq!(fs::read_to_string(first).unwrap(), "one");
        assert!(!library.has_pending_save(id).unwrap());
        assert_eq!(library.retained_copies(id).unwrap().len(), 2);
    }

    #[test]
    fn successful_batch_persists_only_changed_chapters() {
        let (_root, library, mut book) = fixture();
        let id = book.manifest.book.id;
        let first = book.manifest.chapters[0].id;
        let second = book.manifest.chapters[1].id;
        let third = book.manifest.chapters[2].id;
        let unchanged = library.chapter_path(id, third).unwrap();
        let before = fs::metadata(&unchanged).unwrap().modified().unwrap();
        let mut manuscript = Manuscript::from_book(&book).unwrap();
        manuscript
            .replace(
                Position {
                    chapter: first,
                    offset: 1,
                },
                Position {
                    chapter: second,
                    offset: 1,
                },
                "È",
            )
            .unwrap();
        library.save_manuscript(&mut book, &manuscript).unwrap();
        assert_eq!(
            Manuscript::from_book(&library.load(id).unwrap()).unwrap(),
            manuscript
        );
        assert_eq!(fs::metadata(unchanged).unwrap().modified().unwrap(), before);
        assert!(!library.has_pending_save(id).unwrap());
    }
}

#[cfg(test)]
mod document_intent_tests {
    use super::super::tests::fixture;
    use super::*;
    use crate::document::model::PlaceholderId;
    use crate::document::model::{
        Block, Body, ChapterDocument, Inline, LineEnding, Paragraph, ParagraphStyle, SceneId,
    };
    use crate::document::PlaceholderRecord;
    use crate::markdown::serialise_chapter;

    /// A book of three chapters read back through `load`, so its document and
    /// baseline describe the same bytes.
    fn loaded() -> (tempfile::TempDir, Library, OpenedBook) {
        let (root, library, book) = fixture();
        let opened = library.load(book.manifest.book.id).unwrap();
        (root, library, opened)
    }

    fn chapter_with(id: Uuid, title: Option<&str>, blocks: Vec<Block>) -> ChapterDocument {
        let body = Body::new(blocks, LineEnding::None).unwrap();
        ChapterDocument::new(id, title.map(str::to_owned), body)
    }

    fn prose(text: &str) -> Vec<Block> {
        let paragraph =
            Paragraph::new(ParagraphStyle::Body, vec![Inline::Text(text.to_owned())]).unwrap();
        vec![Block::Paragraph(paragraph)]
    }

    #[test]
    fn edit_confined_to_one_chapter_writes_only_that_chapter() {
        let (_root, _library, opened) = loaded();
        let id = opened.manifest.chapters[1].id;
        let mut next = opened.document().clone();
        *next.chapter_mut(id).unwrap() = chapter_with(id, Some("Two"), prose("due 🌱"));
        let intent = build_document_intent(&opened, &next).unwrap().unwrap();
        assert_eq!(intent.operation, OperationKind::Text);
        assert_eq!(intent.writes.len(), 1);
        let write = &intent.writes[0];
        assert_eq!(write.file, BookFile::Chapter(id));
        assert_eq!(write.before.as_deref(), Some("two"));
        let edited = next.chapters().nth(1).unwrap();
        assert_eq!(
            write.after.as_deref(),
            Some(serialise_chapter(edited).as_str())
        );
        assert_eq!(write.after.as_deref(), Some("due 🌱"));
        validate(&intent).unwrap();
        intent.validate().unwrap();
    }

    #[test]
    fn unchanged_document_and_equal_reparse_produce_no_intent() {
        let (root, library, book) = fixture();
        let id = book.manifest.book.id;
        // A valid sidecar that is not in canonical form must survive untouched.
        fs::write(
            root.path()
                .join("books")
                .join(id.to_string())
                .join("annotations.toml"),
            "# kept as written\nschema_version = 2\n",
        )
        .unwrap();
        let opened = library.load(id).unwrap();
        assert!(build_document_intent(&opened, &opened.document().clone())
            .unwrap()
            .is_none());
        let first = opened.manifest.chapters[0].id;
        let mut next = opened.document().clone();
        *next.chapter_mut(first).unwrap() = chapter_with(first, None, prose("one"));
        assert!(build_document_intent(&opened, &next).unwrap().is_none());
    }

    #[test]
    fn changed_sidecar_joins_the_intent_and_unchanged_ones_are_omitted() {
        let (_root, _library, opened) = loaded();
        let id = opened.manifest.chapters[2].id;
        let mut next = opened.document().clone();
        *next.chapter_mut(id).unwrap() = chapter_with(id, None, prose("tre"));
        let record =
            PlaceholderRecord::new(PlaceholderId::new(), "da fare".to_owned(), false).unwrap();
        next.set_placeholders(vec![record]).unwrap();
        let intent = build_document_intent(&opened, &next).unwrap().unwrap();
        assert_eq!(intent.operation, OperationKind::Document);
        let files: Vec<BookFile> = intent.writes.iter().map(|write| write.file).collect();
        assert_eq!(files, [BookFile::Chapter(id), BookFile::Annotations]);
        let annotations = &intent.writes[1];
        assert_eq!(annotations.before, None);
        assert!(annotations.after.as_deref().unwrap().contains("da fare"));
        validate(&intent).unwrap();
        intent.validate().unwrap();
    }

    #[test]
    fn duplicate_identifier_across_chapters_is_refused() {
        let (_root, _library, opened) = loaded();
        let scene = SceneId::new();
        let mut next = opened.document().clone();
        for index in [0, 1] {
            let id = opened.manifest.chapters[index].id;
            *next.chapter_mut(id).unwrap() = chapter_with(id, None, vec![Block::SceneBreak(scene)]);
        }
        assert!(matches!(
            build_document_intent(&opened, &next),
            Err(Error::DuplicateIdentifier)
        ));
    }

    #[test]
    fn changed_chapter_order_is_an_invalid_structural_edit() {
        let (_root, _library, opened) = loaded();
        let mut chapters: Vec<ChapterDocument> = opened.document().chapters().cloned().collect();
        chapters.reverse();
        let next = BookDocument::new(chapters, Vec::new(), Vec::new(), Vec::new()).unwrap();
        assert!(matches!(
            build_document_intent(&opened, &next),
            Err(Error::InvalidStructuralEdit)
        ));
        let shorter = BookDocument::new(
            vec![opened.document().chapters().next().unwrap().clone()],
            Vec::new(),
            Vec::new(),
            Vec::new(),
        )
        .unwrap();
        assert!(matches!(
            build_document_intent(&opened, &shorter),
            Err(Error::InvalidStructuralEdit)
        ));
    }

    #[test]
    fn validator_rejects_tampered_intents() {
        let (_root, _library, opened) = loaded();
        let id = opened.manifest.chapters[1].id;
        let mut next = opened.document().clone();
        *next.chapter_mut(id).unwrap() = chapter_with(id, None, prose("due"));
        let good = build_document_intent(&opened, &next).unwrap().unwrap();
        let wrong_kind = Record {
            operation: OperationKind::Append,
            ..good.clone()
        };
        let mut removes = good.clone();
        removes.writes[0].after = None;
        let mut created = good.clone();
        created.writes[0].before = None;
        let mut manifest = good.clone();
        manifest.writes[0].file = BookFile::Manifest;
        let mut sidecar_in_text = good.clone();
        sidecar_in_text.writes[0].file = BookFile::Annotations;
        let mut bad_sidecar = good.clone();
        bad_sidecar.operation = OperationKind::Document;
        bad_sidecar.writes[0].file = BookFile::Annotations;
        bad_sidecar.writes[0].after = Some("not = [valid".to_owned());
        for tampered in [
            wrong_kind,
            removes,
            created,
            manifest,
            sidecar_in_text,
            bad_sidecar,
        ] {
            assert!(
                matches!(validate(&tampered), Err(Error::CorruptJournal)),
                "{tampered:?}"
            );
        }
    }
}
