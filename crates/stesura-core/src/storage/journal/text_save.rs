//! Text and document saves. The typed builder and validator produce and check
//! `OperationKind::Text` and `Document` intents over a [`BookDocument`];
//! `save_manuscript` saves the chapters a manuscript edited, found by pointer.
//! The builder is also where section identity is decided (FR-09, FR-12, FR-13,
//! MR-08): it asks `section_identity::assign` about the chapters it is about to
//! write, and about no other. Staging and replay stay in the parent.

use super::record::{FileWrite, Intent as Record, OperationKind};
use super::*;
use crate::document::model::{ChapterDocument, DarlingId, NoteId, SectionId};
use crate::document::section_identity;
use crate::document::{BookDocument, Darling, LooseCard, Note, SectionNote};
use crate::manuscript::Manuscript;
use crate::markdown::{parse_item_body, serialise_body};
use crate::storage::chapter_files::files_of;
use crate::storage::item_file;
use crate::storage::item_headers::{
    parse_darling, parse_loose, parse_note, parse_section, render_darling, render_loose,
    render_note, render_section,
};
use crate::storage::load_report::{ItemKind, LoadReport, SectionReassignment};
use std::collections::{HashMap, HashSet};

/// Whether a document save gives identity to the sections of the chapters it
/// writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::storage) enum SectionIdentity<'a> {
    /// An edit: bare sections get an identifier and later duplicates a new one
    /// (FR-09, FR-12), unless a sync copy of the chapter defers the duplicates
    /// (FR-13).
    Assign,
    /// Undo and Redo: the chapter bytes are written exactly as given, so Undo
    /// restores the bytes before the edit and Redo the identifiers the edit
    /// persisted (MR-08).
    Keep,
    /// An edit that identifies only some chapters: a written chapter whose id
    /// is in the set is treated as with [`SectionIdentity::Assign`], any other
    /// as with [`SectionIdentity::Keep`] (MR-08).
    AssignOnly(&'a HashSet<Uuid>),
}

/// What [`build_document_intent`] decided for one save.
#[derive(Debug)]
pub(super) struct DocumentSave {
    /// The intent to apply.
    pub(super) intent: Record,
    /// The document the handle holds once the intent is applied: the caller's,
    /// with the identity the builder gave to the chapters it wrote, and a
    /// section note for every section file it copied.
    pub(super) document: BookDocument,
    /// The duplicates that were given a new identifier, in reading order.
    pub(super) reassignments: Vec<SectionReassignment>,
}

impl Library {
    /// Save a text-only edit of the complete manuscript, through
    /// [`Library::save_document`].
    ///
    /// The chapters to save are those of `manuscript` that are not the same
    /// allocation as the chapters `opened` holds ([`Manuscript::changed_chapters`]),
    /// each copied into a clone of the document, and the clone is saved. The other
    /// chapters keep their allocation, so `save_document` serialises only the
    /// edited ones, and writes only those whose bytes differ. No other file is
    /// rewritten. Never call this for structural changes.
    ///
    /// A manuscript read from another load of the same book shares nothing with
    /// `opened`: every chapter is then compared by bytes, which stays correct.
    ///
    /// The chapters written are given section identity (FR-09, FR-12): see
    /// [`Library::save_document`]. `opened` then holds the identified chapters
    /// and [`OpenedBook::section_reassignments`] lists the duplicates that were
    /// reassigned.
    ///
    /// # Errors
    ///
    /// - [`Error::InvalidBook`]: the document of `opened` does not match its manifest.
    /// - [`Error::InvalidStructuralEdit`]: the chapter ids or their order differ.
    /// - Those of [`Library::save_document`], for example
    ///   [`Error::ExternalChange`] when a file changed on disk.
    pub fn save_manuscript(&self, opened: &mut OpenedBook, manuscript: &Manuscript) -> Result<()> {
        let next = manuscript_document(opened, manuscript)?;
        self.write_document(opened, &next, SectionIdentity::Assign)
    }

    /// Writes `manuscript` exactly as given, for Undo and Redo.
    ///
    /// Like [`Library::save_manuscript`], except that no section gets an
    /// identity: the chapter bytes are the manuscript's own, so Undo restores
    /// the bytes of the history and Redo the identifiers the edit persisted
    /// (MR-08). A section file the edit copied is not touched, so after Undo it
    /// can be an orphan, which is kept and listed (MR-12).
    ///
    /// # Errors
    ///
    /// Those of [`Library::save_manuscript`].
    pub(crate) fn restore_manuscript(
        &self,
        opened: &mut OpenedBook,
        manuscript: &Manuscript,
    ) -> Result<()> {
        let next = manuscript_document(opened, manuscript)?;
        self.write_document(opened, &next, SectionIdentity::Keep)
    }
}

/// A clone of the document of `opened` in which every chapter that
/// `manuscript` edited is replaced by the edited one, with the notes and the
/// Darlings of `manuscript` when an edit touched them.
///
/// # Errors
///
/// - [`Error::InvalidBook`]: the document of `opened` does not match its manifest.
/// - [`Error::InvalidStructuralEdit`]: the chapter ids or their order differ.
pub(super) fn manuscript_document(
    opened: &OpenedBook,
    manuscript: &Manuscript,
) -> Result<BookDocument> {
    let baseline = Manuscript::from_book(opened)?;
    let changed = manuscript.changed_chapters(&baseline)?;
    let mut next = opened.document().clone();
    for chapter in changed {
        let current = next
            .chapter_mut(chapter.id())
            .ok_or(Error::InvalidStructuralEdit)?;
        *current = ChapterDocument::clone(chapter);
    }
    if !manuscript.items().shares(baseline.items()) {
        next.set_items(manuscript.items().clone());
    }
    Ok(next)
}

/// Builds the intent that saves `next` over the document `opened` was loaded
/// with (FR-13, FR-15), or `None` when no file would change (FR-09).
///
/// A chapter is serialised only when it is not the same allocation as the
/// baseline chapter (pointer equality, the `Arc` sharing of
/// [`BookDocument::chapter_mut`]), and a write is kept only when its bytes
/// differ from the baseline text. A note or Darling is considered only when its
/// record differs from the baseline record, so a valid file that is not in
/// canonical form is not rewritten by an unedited load. The manifest is never
/// touched.
///
/// With [`SectionIdentity::Assign`], a chapter whose bytes change is handed to
/// `section_identity::assign` before it is written (MR-08); a chapter whose
/// bytes do not change, and every chapter that is not written, is not. Duplicate
/// reassignment waits for a chapter that has a sync-conflict copy in
/// `manuscript/` (`LoadReport::chapters_with_sync_copy`), while its bare
/// sections are still marked (FR-13). A duplicate whose old identifier has a
/// readable section file also gets a byte copy of that file under the new
/// identifier, in the same intent, and a matching section note in the returned
/// document; a duplicate without one is reassigned and nothing is created
/// (FR-12).
///
/// Writes are ordered chapters first, then the creations and rewrites of
/// section, note and Darling files, then the removals of the item files whose
/// records `next` drops, and the manifest is never among them. The intent is
/// `Text` when only chapters change and `Document` otherwise (MR-18).
///
/// # Errors
///
/// - [`Error::InvalidStructuralEdit`]: the chapter ids or their order differ
///   from the baseline document.
/// - [`Error::DuplicateIdentifier`]: an anchor, placeholder or record
///   identifier repeats. A repeated section identifier is not an error: it is
///   what the file says, and is reassigned or left as the rules above decide.
/// - [`Error::InvalidBook`]: the baseline holds no text for a chapter.
/// - [`Error::InvalidItem`]: a record of `next` would be written over a
///   damaged item file, or into an item folder that is not a real directory
///   (FR-41). Nothing has been written, and no write of the intent is built.
pub(super) fn build_document_intent(
    opened: &OpenedBook,
    next: &BookDocument,
    identity: SectionIdentity<'_>,
) -> Result<Option<DocumentSave>> {
    let baseline = &opened.document;
    if !next
        .chapters()
        .map(ChapterDocument::id)
        .eq(baseline.chapters().map(ChapterDocument::id))
    {
        return Err(Error::InvalidStructuralEdit);
    }
    // The document the handle will hold: `next`, with the chapters identified
    // below swapped in as they are written, so a later chapter sees the
    // identifiers an earlier one has just been given.
    let mut document = next.clone();
    let mut writes = Vec::new();
    let mut section_copies = Vec::new();
    let mut copied_notes = Vec::new();
    let mut reassignments = Vec::new();
    for (previous, chapter) in baseline.chapters().zip(next.chapters()) {
        // `chapters()` yields the inner value of each `Arc`, so one address
        // means one shared chapter that cannot have changed.
        if std::ptr::eq(previous, chapter) {
            continue;
        }
        let mut files = files_of(chapter)?;
        let mut held = files.iter();
        let is_edited = held.any(|(file, after)| opened.baseline.text(*file) != Some(after));
        let assign = match identity {
            SectionIdentity::Assign => true,
            SectionIdentity::Keep => false,
            SectionIdentity::AssignOnly(identified) => identified.contains(&chapter.id()),
        };
        if assign && is_edited {
            let defer_duplicates = opened
                .report
                .chapters_with_sync_copy
                .contains(&chapter.id());
            let (body, assigned) = section_identity::assign(
                &document,
                chapter.id(),
                chapter.body().clone(),
                defer_duplicates,
                &mut SectionId::new,
            );
            if !assigned.is_empty() {
                let identified = chapter.with_body(body)?;
                files = files_of(&identified)?;
                *document
                    .chapter_mut(chapter.id())
                    .ok_or(Error::InvalidStructuralEdit)? = identified;
            }
            // Only a duplicate had an identifier before; a bare section that
            // was marked has nothing to copy and is not a reassignment.
            for assignment in &assigned {
                let Some(old) = assignment.copied_from else {
                    continue;
                };
                // A section file that could not be read has no note and is not
                // copied: the copy would be as damaged as the original.
                let readable = baseline.sections().iter().find(|note| note.id == old);
                let card_text = opened.baseline.text(BookFile::Section(old.uuid()));
                let data_copied = if let (Some(note), Some(text)) = (readable, card_text) {
                    section_copies.push(FileWrite {
                        file: BookFile::Section(assignment.new.uuid()),
                        before: None,
                        after: Some(text.to_owned()),
                    });
                    copied_notes.push(SectionNote {
                        id: assignment.new,
                        card: note.card.clone(),
                        dismissed: note.dismissed,
                    });
                    true
                } else {
                    false
                };
                reassignments.push(SectionReassignment {
                    chapter: chapter.id(),
                    from: old.uuid(),
                    to: assignment.new.uuid(),
                    data_copied,
                });
            }
        }
        for (file, after) in files {
            writes.extend(changed_write(opened, file, Some(after)));
        }
    }
    writes.extend(section_copies);
    writes.extend(item_writes(opened, &document)?);
    if writes.is_empty() {
        return Ok(None);
    }
    // Unchanged lists stay the allocation of the session, which tells by it that
    // nothing is left to write.
    if !copied_notes.is_empty() {
        let mut sections = document.sections().to_vec();
        sections.extend(copied_notes);
        document.set_sections(sections)?;
    }
    // Identifier uniqueness is a property of the whole book, so the parts are
    // checked together; this copy exists only for the check. The item lists were
    // checked when they were made.
    document.with_repeating_chapters(document.chapters().cloned().collect())?;
    let only_chapters = writes.iter().all(|write| {
        matches!(
            write.file,
            BookFile::Chapter(_) | BookFile::Script(_) | BookFile::ScriptIndex
        )
    });
    let operation = if only_chapters {
        OperationKind::Text
    } else {
        OperationKind::Document
    };
    Ok(Some(DocumentSave {
        intent: Record::new(operation, writes),
        document,
        reassignments,
    }))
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

/// The writes of every section, note, Darling and loose card file whose record changed
/// or was dropped, in the order of [`build_document_intent`]: all creations and
/// rewrites, then all removals.
///
/// Each file is written whole, as an item file: the header of the record and
/// then its body. A header already on disk is edited rather than replaced, so
/// the keys this build does not know survive (FR-28). A record is compared with
/// the baseline record of the same identifier, so a valid file that is not in
/// canonical form is not rewritten by an unedited load. A record the baseline
/// holds and `next` lacks has its file removed (FR-34).
///
/// # Errors
///
/// [`Error::InvalidItem`] when a write would target a damaged item file or
/// an item folder that is not a real directory; the load report names both
/// (FR-41, MR-10). It is raised before any write is built, so a save that
/// touches a damaged item changes nothing, chapters included.
fn item_writes(opened: &OpenedBook, next: &BookDocument) -> Result<Vec<FileWrite>> {
    let baseline = &opened.document;
    let report = &opened.report;
    let mut saved = Vec::new();
    let mut removed = Vec::new();

    let old_sections: HashMap<Uuid, &SectionNote> = baseline
        .sections()
        .iter()
        .map(|old| (old.id.uuid(), old))
        .collect();
    for section in next.sections() {
        if old_sections.get(&section.id.uuid()) == Some(&section) {
            continue;
        }
        let file = BookFile::Section(section.id.uuid());
        if targets_damage(report, ItemKind::Section, section.id.uuid()) {
            return Err(Error::InvalidItem);
        }
        let header = render_section(section, opened.baseline.text(file));
        let after = Some(item_file::join(&header, &serialise_body(&section.card)));
        saved.extend(changed_write(opened, file, after));
    }
    let kept: HashSet<Uuid> = next.sections().iter().map(|new| new.id.uuid()).collect();
    for old in baseline.sections() {
        if !kept.contains(&old.id.uuid()) {
            removed.extend(changed_write(
                opened,
                BookFile::Section(old.id.uuid()),
                None,
            ));
        }
    }

    let old_notes: HashMap<Uuid, &Note> = baseline
        .notes()
        .iter()
        .map(|old| (old.id.uuid(), old))
        .collect();
    for note in next.notes() {
        if old_notes.get(&note.id.uuid()) == Some(&note) {
            continue;
        }
        let file = BookFile::Note(note.id.uuid());
        if targets_damage(report, ItemKind::Note, note.id.uuid()) {
            return Err(Error::InvalidItem);
        }
        let header = render_note(note, opened.baseline.text(file));
        let after = Some(item_file::join(&header, &serialise_body(&note.body)));
        saved.extend(changed_write(opened, file, after));
    }
    let kept: HashSet<Uuid> = next.notes().iter().map(|new| new.id.uuid()).collect();
    for old in baseline.notes() {
        if !kept.contains(&old.id.uuid()) {
            removed.extend(changed_write(opened, BookFile::Note(old.id.uuid()), None));
        }
    }

    let old_darlings: HashMap<Uuid, &Darling> = baseline
        .darlings()
        .iter()
        .map(|old| (old.id.uuid(), old))
        .collect();
    for darling in next.darlings() {
        if old_darlings.get(&darling.id.uuid()) == Some(&darling) {
            continue;
        }
        let file = BookFile::Darling(darling.id.uuid());
        if targets_damage(report, ItemKind::Darling, darling.id.uuid()) {
            return Err(Error::InvalidItem);
        }
        let header = render_darling(darling, opened.baseline.text(file));
        let after = Some(item_file::join(&header, &serialise_body(&darling.body)));
        saved.extend(changed_write(opened, file, after));
    }
    let kept: HashSet<Uuid> = next.darlings().iter().map(|new| new.id.uuid()).collect();
    for old in baseline.darlings() {
        if !kept.contains(&old.id.uuid()) {
            removed.extend(changed_write(
                opened,
                BookFile::Darling(old.id.uuid()),
                None,
            ));
        }
    }

    let old_loose: HashMap<Uuid, &LooseCard> =
        baseline.loose().iter().map(|old| (old.id, old)).collect();
    for card in next.loose() {
        if old_loose.get(&card.id) == Some(&card) {
            continue;
        }
        let file = BookFile::Loose(card.id);
        if targets_damage(report, ItemKind::Loose, card.id) {
            return Err(Error::InvalidItem);
        }
        let header = render_loose(card, opened.baseline.text(file));
        let after = Some(item_file::join(&header, &serialise_body(&card.body)));
        saved.extend(changed_write(opened, file, after));
    }
    let kept: HashSet<Uuid> = next.loose().iter().map(|new| new.id).collect();
    for old in baseline.loose() {
        if !kept.contains(&old.id) {
            removed.extend(changed_write(opened, BookFile::Loose(old.id), None));
        }
    }

    saved.extend(removed);
    Ok(saved)
}

/// The section record an item file's text holds: the inverse of
/// [`render_section`] and the read of `items::read`.
///
/// # Errors
///
/// [`Error::CorruptJournal`] when the text is not a readable section file: an
/// intent carries text this build wrote, so damage means a tampered record.
pub(super) fn section_record(id: Uuid, text: &str) -> Result<SectionNote> {
    let parts = item_file::split(text).map_err(|_| Error::CorruptJournal)?;
    let parsed = parse_section(parts.header).map_err(|_| Error::CorruptJournal)?;
    Ok(SectionNote {
        id: SectionId::from_uuid(id),
        card: parse_item_body(parts.body),
        dismissed: parsed.value,
    })
}

/// The note record an item file's text holds (see [`section_record`]).
///
/// # Errors
///
/// [`Error::CorruptJournal`] when the text is not a readable note file.
pub(super) fn note_record(id: Uuid, text: &str) -> Result<Note> {
    let parts = item_file::split(text).map_err(|_| Error::CorruptJournal)?;
    let parsed = parse_note(parts.header).map_err(|_| Error::CorruptJournal)?;
    Ok(Note {
        role: parsed.value.role,
        id: NoteId::from_uuid(id),
        target: parsed.value.target,
        order: parsed.value.order,
        body: parse_item_body(parts.body),
    })
}

/// The Darling record an item file's text holds (see [`section_record`]).
///
/// # Errors
///
/// [`Error::CorruptJournal`] when the text is not a readable Darling file.
pub(super) fn darling_record(id: Uuid, text: &str) -> Result<Darling> {
    let parts = item_file::split(text).map_err(|_| Error::CorruptJournal)?;
    let parsed = parse_darling(parts.header).map_err(|_| Error::CorruptJournal)?;
    Ok(Darling {
        kind: parsed.value.kind,
        cut: parsed.value.cut,
        id: DarlingId::from_uuid(id),
        origin: parsed.value.origin,
        order: parsed.value.order,
        body: parse_item_body(parts.body),
    })
}

/// The loose card an item file's text holds (see [`section_record`]).
///
/// # Errors
///
/// [`Error::CorruptJournal`] when the text is not a readable loose card.
pub(super) fn loose_record(id: Uuid, text: &str) -> Result<LooseCard> {
    let parts = item_file::split(text).map_err(|_| Error::CorruptJournal)?;
    let parsed = parse_loose(parts.header).map_err(|_| Error::CorruptJournal)?;
    Ok(LooseCard {
        id,
        kind: parsed.value.kind,
        order: parsed.value.order,
        body: parse_item_body(parts.body),
    })
}

/// Whether a write of the `kind` item `id` must be refused: its file was found
/// damaged at load, or its whole folder is not a real directory.
fn targets_damage(report: &LoadReport, kind: ItemKind, id: Uuid) -> bool {
    report.unreadable_folders.contains(&kind)
        || report
            .damaged_items
            .iter()
            .any(|damaged| damaged.kind == kind && damaged.id == id)
}

/// Re-checks the invariants [`build_document_intent`] established, for an
/// intent read back from disk or built by a caller that is not trusted.
///
/// A `Text` intent holds only writes that replace the existing files of a chapter. A
/// `Document` intent may also create, rewrite or remove section, note,
/// Darling and loose card files, all removals after every creation and rewrite. Neither may
/// touch the manifest, create or remove a chapter, or name a file that is not
/// part of the format: a file kind that does not exist cannot be read back at
/// all, so such a record never reaches this check. The intent does not carry the
/// manifest, so that the chapters belong to the book is checked at replay by
/// each write's `before` text.
///
/// # Errors
///
/// [`Error::CorruptJournal`] for the first violated rule.
pub(super) fn validate(intent: &Record) -> Result<()> {
    let items_allowed = match intent.operation {
        OperationKind::Text => false,
        OperationKind::Document => true,
        _ => return Err(Error::CorruptJournal),
    };
    // Set at the first removal; a later creation or rewrite is out of order.
    let mut removing = false;
    for write in &intent.writes {
        match write.file {
            BookFile::Chapter(_) | BookFile::Script(_)
                if write.before.is_some() && write.after.is_some() => {}
            // It can be missing: another application knows only the text.
            BookFile::ScriptIndex if write.after.is_some() => {}
            BookFile::Section(_)
            | BookFile::Note(_)
            | BookFile::Darling(_)
            | BookFile::Loose(_)
                if items_allowed =>
            {
                removing = removing || write.after.is_none();
                if removing && write.after.is_some() {
                    return Err(Error::CorruptJournal);
                }
            }
            _ => return Err(Error::CorruptJournal),
        }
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
    use crate::document::model::{
        AnchorId, Block, Body, ChapterDocument, Inline, LineEnding, NoteId, Paragraph,
        ParagraphStyle, SectionMark,
    };
    use crate::document::{Note, NoteRole, NoteTarget};
    use crate::markdown::{parse_body, serialise_chapter};

    /// A book of three chapters read back through `load`, so its document and
    /// baseline describe the same bytes.
    fn loaded() -> (tempfile::TempDir, Library, OpenedBook) {
        let (root, library, book) = fixture();
        let opened = library.load(book.manifest.book.id).unwrap();
        (root, library, opened)
    }

    fn chapter_with(id: Uuid, title: Option<&str>, blocks: Vec<Block>) -> ChapterDocument {
        let body = Body::new(SectionMark::Unmarked, blocks, LineEnding::None).unwrap();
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
        let intent = build_document_intent(&opened, &next, SectionIdentity::Assign)
            .unwrap()
            .unwrap()
            .intent;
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
        // A foreign file in an item folder is no item: it is never read or written.
        let notes_dir = root.path().join("books").join(id.to_string()).join("notes");
        fs::create_dir(&notes_dir).unwrap();
        fs::write(
            notes_dir.join("index.toml"),
            "# kept as written\nschema_version = 2\n",
        )
        .unwrap();
        let opened = library.load(id).unwrap();
        assert!(build_document_intent(
            &opened,
            &opened.document().clone(),
            SectionIdentity::Assign
        )
        .unwrap()
        .is_none());
        let first = opened.manifest.chapters[0].id;
        let mut next = opened.document().clone();
        *next.chapter_mut(first).unwrap() = chapter_with(first, None, prose("one"));
        assert!(
            build_document_intent(&opened, &next, SectionIdentity::Assign)
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn changed_note_joins_the_intent_as_an_item_file_and_unchanged_ones_are_omitted() {
        let (_root, _library, opened) = loaded();
        let id = opened.manifest.chapters[2].id;
        let mut next = opened.document().clone();
        *next.chapter_mut(id).unwrap() = chapter_with(id, None, prose("tre"));
        let note = Note {
            role: NoteRole::Page,
            id: NoteId::new(),
            target: NoteTarget::Book,
            order: 0,
            body: parse_body("da fare"),
        };
        next.set_notes(vec![note.clone()]).unwrap();
        let intent = build_document_intent(&opened, &next, SectionIdentity::Assign)
            .unwrap()
            .unwrap()
            .intent;
        assert_eq!(intent.operation, OperationKind::Document);
        let files: Vec<BookFile> = intent.writes.iter().map(|write| write.file).collect();
        assert_eq!(
            files,
            [BookFile::Chapter(id), BookFile::Note(note.id.uuid())]
        );
        let body = &intent.writes[1];
        assert_eq!(body.before, None);
        assert_eq!(
            body.after.as_deref(),
            Some(
                "+++\nschema_version = 2\norder = 0\ntarget = { kind = \"book\" }\n+++\n\nda fare"
            )
        );
        validate(&intent).unwrap();
        intent.validate().unwrap();
    }

    #[test]
    fn duplicate_identifier_across_chapters_is_refused() {
        let (_root, _library, opened) = loaded();
        let anchor = AnchorId::new();
        let mut next = opened.document().clone();
        for index in [0, 1] {
            let id = opened.manifest.chapters[index].id;
            let paragraph = Paragraph::new(ParagraphStyle::Body, vec![Inline::Anchor(anchor)]);
            *next.chapter_mut(id).unwrap() =
                chapter_with(id, None, vec![Block::Paragraph(paragraph.unwrap())]);
        }
        assert!(matches!(
            build_document_intent(&opened, &next, SectionIdentity::Assign),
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
            build_document_intent(&opened, &next, SectionIdentity::Assign),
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
            build_document_intent(&opened, &shorter, SectionIdentity::Assign),
            Err(Error::InvalidStructuralEdit)
        ));
    }

    #[test]
    fn validator_rejects_tampered_intents() {
        let (_root, _library, opened) = loaded();
        let id = opened.manifest.chapters[1].id;
        let mut next = opened.document().clone();
        *next.chapter_mut(id).unwrap() = chapter_with(id, None, prose("due"));
        let good = build_document_intent(&opened, &next, SectionIdentity::Assign)
            .unwrap()
            .unwrap()
            .intent;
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
        let item_write = |before: Option<&str>, after: Option<&str>| FileWrite {
            file: BookFile::Note(Uuid::new_v4()),
            before: before.map(str::to_owned),
            after: after.map(str::to_owned),
        };
        let mut item_in_text = good.clone();
        item_in_text.writes.push(item_write(None, Some("n")));
        let mut manifest_in_document = good.clone();
        manifest_in_document.operation = OperationKind::Document;
        manifest_in_document.writes[0].file = BookFile::Manifest;
        let mut created_chapter = good.clone();
        created_chapter.operation = OperationKind::Document;
        created_chapter.writes[0].before = None;
        let mut creation_after_removal = good.clone();
        creation_after_removal.operation = OperationKind::Document;
        creation_after_removal
            .writes
            .push(item_write(Some("n"), None));
        creation_after_removal
            .writes
            .push(item_write(None, Some("m")));
        for tampered in [
            wrong_kind,
            removes,
            created,
            manifest,
            item_in_text,
            manifest_in_document,
            created_chapter,
            creation_after_removal,
        ] {
            assert!(
                matches!(validate(&tampered), Err(Error::CorruptJournal)),
                "{tampered:?}"
            );
        }
    }

    #[test]
    fn validator_accepts_item_creations_rewrites_and_removals_in_order() {
        let (_root, _library, opened) = loaded();
        let id = opened.manifest.chapters[1].id;
        let mut next = opened.document().clone();
        *next.chapter_mut(id).unwrap() = chapter_with(id, None, prose("due"));
        let mut intent = build_document_intent(&opened, &next, SectionIdentity::Assign)
            .unwrap()
            .unwrap()
            .intent;
        intent.operation = OperationKind::Document;
        let write = |file, before: Option<&str>, after: Option<&str>| FileWrite {
            file,
            before: before.map(str::to_owned),
            after: after.map(str::to_owned),
        };
        intent.writes.extend([
            write(BookFile::Section(Uuid::new_v4()), None, Some("s")),
            write(BookFile::Note(Uuid::new_v4()), Some("a"), Some("b")),
            write(BookFile::Darling(Uuid::new_v4()), Some("d"), None),
            write(BookFile::Note(Uuid::new_v4()), Some("n"), None),
        ]);
        validate(&intent).unwrap();
        intent.validate().unwrap();
    }
}

#[cfg(test)]
mod identity_tests {
    use super::super::tests::fixture;
    use super::*;
    use crate::document::model::SectionMark;
    use crate::manuscript::Position;
    use crate::markdown::{parse_body, parse_chapter};
    use crate::storage::tests::snapshot;
    use crate::storage::{ReportedDuplicate, SectionReassignment};

    const BARE: &str = "a\n\n***\n\nb";
    const OLD_CARD: &str = "+++\nschema_version = 2\nfuture_key = true\n+++\n\ncard";

    struct Book {
        root: tempfile::TempDir,
        library: Library,
        id: Uuid,
        chapters: [Uuid; 3],
    }

    impl Book {
        /// The three-chapter fixture whose chapter files hold `texts`, not yet loaded.
        fn written(texts: [&str; 3]) -> Self {
            let (root, library, book) = fixture();
            let id = book.manifest.book.id;
            let chapters = [0, 1, 2].map(|index| book.manifest.chapters[index].id);
            let this = Self {
                root,
                library,
                id,
                chapters,
            };
            for (chapter, text) in chapters.iter().zip(texts) {
                this.put(&format!("manuscript/{chapter}.md"), text);
            }
            this
        }

        /// Two chapters opening with the same section marker; `card` is the
        /// section file of that marker, when it has one.
        fn duplicated(card: Option<&str>) -> (Self, SectionId) {
            let shared = SectionId::new();
            let book = Self::written([
                &format!("{}\n\none", marker(shared)),
                &format!("{}\n\ntwo", marker(shared)),
                "three",
            ]);
            if let Some(card) = card {
                book.put(&format!("sections/{}.md", shared.uuid()), card);
            }
            (book, shared)
        }

        fn dir(&self) -> PathBuf {
            self.root.path().join("books").join(self.id.to_string())
        }

        fn put(&self, relative: &str, text: &str) {
            let path = self.dir().join(relative);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }

        fn read(&self, relative: &str) -> String {
            fs::read_to_string(self.dir().join(relative)).unwrap()
        }

        fn chapter_text(&self, index: usize) -> String {
            self.read(&format!("manuscript/{}.md", self.chapters[index]))
        }

        fn load(&self) -> OpenedBook {
            self.library.load(self.id).unwrap()
        }

        /// `opened`'s document with chapter `index` replaced by `text`, parsed.
        fn edited(&self, opened: &OpenedBook, index: usize, text: &str) -> BookDocument {
            let id = self.chapters[index];
            let mut next = opened.document().clone();
            let chapter = next.chapter_mut(id).unwrap();
            *chapter = parse_chapter(id, chapter.title().map(str::to_owned), text);
            next
        }

        /// Types one letter at the start of chapter `index` and saves.
        fn type_in(&self, opened: &mut OpenedBook, index: usize) {
            let position = Position {
                chapter: self.chapters[index],
                offset: 0,
            };
            let mut manuscript = Manuscript::from_book(opened).unwrap();
            manuscript.replace(position, position, "X").unwrap();
            self.library.save_manuscript(opened, &manuscript).unwrap();
        }
    }

    fn marker(id: SectionId) -> String {
        format!("[]{{#s-{}}}", id.uuid().hyphenated())
    }

    fn marks(text: &str) -> Vec<SectionMark> {
        parse_body(text).sections().collect()
    }

    fn files(save: &DocumentSave) -> Vec<BookFile> {
        save.intent.writes.iter().map(|write| write.file).collect()
    }

    #[test]
    fn a_changed_chapter_with_a_bare_break_is_saved_with_both_markers() {
        let book = Book::written([BARE, BARE, "three"]);
        let mut opened = book.load();

        book.type_in(&mut opened, 0);

        let saved = marks(&book.chapter_text(0));
        assert_eq!(saved.len(), 2);
        assert!(saved
            .iter()
            .all(|mark| matches!(mark, SectionMark::Marked(_))));
        assert_eq!(book.chapter_text(1), BARE, "an unedited chapter stays bare");
        let held: Vec<SectionMark> = opened
            .document()
            .chapters()
            .next()
            .unwrap()
            .body()
            .sections()
            .collect();
        assert_eq!(held, saved, "the handle holds what was written");
        assert!(opened.section_reassignments().is_empty());
        assert!(book
            .library
            .load(book.id)
            .unwrap()
            .load_report()
            .duplicate_sections
            .is_empty());
    }

    #[test]
    fn only_the_changed_chapter_is_in_the_intent() {
        let book = Book::written([BARE, BARE, "three"]);
        let opened = book.load();
        let next = book.edited(&opened, 0, "Xa\n\n***\n\nb");

        let save = build_document_intent(&opened, &next, SectionIdentity::Assign)
            .unwrap()
            .unwrap();

        assert_eq!(files(&save), [BookFile::Chapter(book.chapters[0])]);
        assert_eq!(save.intent.operation, OperationKind::Text);
        assert_eq!(
            marks(save.intent.writes[0].after.as_deref().unwrap()).len(),
            2
        );
    }

    #[test]
    fn keeping_identity_writes_the_chapter_as_given() {
        let book = Book::written([BARE, BARE, "three"]);
        let opened = book.load();
        let next = book.edited(&opened, 0, "Xa\n\n***\n\nb");

        let save = build_document_intent(&opened, &next, SectionIdentity::Keep)
            .unwrap()
            .unwrap();

        assert_eq!(
            save.intent.writes[0].after.as_deref(),
            Some("Xa\n\n***\n\nb")
        );
        assert!(save.reassignments.is_empty());
    }

    #[test]
    fn loading_and_an_unedited_save_write_nothing() {
        let (book, _) = Book::duplicated(Some(OLD_CARD));
        book.put(&format!("manuscript/{}.md", book.chapters[2]), BARE);
        let mut opened = book.load();
        let before = snapshot(&book.dir());

        let same = Manuscript::from_book(&opened).unwrap();
        book.library.save_manuscript(&mut opened, &same).unwrap();
        let rebuilt = book.edited(&opened, 2, BARE);
        assert!(
            build_document_intent(&opened, &rebuilt, SectionIdentity::Assign)
                .unwrap()
                .is_none()
        );
        book.library.save_document(&mut opened, &rebuilt).unwrap();
        book.load();

        assert_eq!(snapshot(&book.dir()), before);
    }

    #[test]
    fn a_duplicate_with_a_section_file_gets_a_byte_copy_in_the_same_intent() {
        let (book, shared) = Book::duplicated(Some(OLD_CARD));
        let opened = book.load();
        assert_eq!(
            opened.load_report().duplicate_sections,
            [ReportedDuplicate {
                section: shared.uuid(),
                chapter: book.chapters[1],
                boundary: 0
            }]
        );
        let next = book.edited(&opened, 1, &format!("{}\n\nXtwo", marker(shared)));

        let save = build_document_intent(&opened, &next, SectionIdentity::Assign)
            .unwrap()
            .unwrap();

        let [reassignment] = save.reassignments[..] else {
            panic!("one reassignment expected: {:?}", save.reassignments);
        };
        assert_eq!(
            reassignment,
            SectionReassignment {
                chapter: book.chapters[1],
                from: shared.uuid(),
                to: reassignment.to,
                data_copied: true
            }
        );
        assert_ne!(reassignment.to, shared.uuid());
        assert_eq!(
            files(&save),
            [
                BookFile::Chapter(book.chapters[1]),
                BookFile::Section(reassignment.to)
            ]
        );
        assert_eq!(save.intent.operation, OperationKind::Document);
        let copy = &save.intent.writes[1];
        assert_eq!(copy.before, None);
        assert_eq!(copy.after.as_deref(), Some(OLD_CARD));
        validate(&save.intent).unwrap();
    }

    #[test]
    fn a_saved_duplicate_leaves_the_first_holder_and_its_file_alone() {
        let (book, shared) = Book::duplicated(Some(OLD_CARD));
        let mut opened = book.load();
        let first = book.chapter_text(0);

        book.type_in(&mut opened, 1);

        let [reassignment] = opened.section_reassignments() else {
            panic!("one reassignment expected");
        };
        assert_eq!(reassignment.from, shared.uuid());
        assert!(reassignment.data_copied);
        assert_eq!(book.chapter_text(0), first);
        assert_eq!(
            book.read(&format!("sections/{}.md", shared.uuid())),
            OLD_CARD
        );
        assert_eq!(
            book.read(&format!("sections/{}.md", reassignment.to)),
            OLD_CARD
        );
        assert!(book
            .chapter_text(1)
            .contains(&marker(SectionId::from_uuid(reassignment.to))));
        let reloaded = book.load();
        let report = reloaded.load_report();
        assert!(report.duplicate_sections.is_empty());
        assert!(report.orphan_sections.is_empty());
        assert_eq!(reloaded.document().sections().len(), 2);
        let by_id = |book: &OpenedBook| {
            let mut sections = book.document().sections().to_vec();
            sections.sort_by_key(|section| section.id.uuid());
            sections
        };
        assert_eq!(by_id(&opened), by_id(&reloaded));
        // The next write replaces what the last one reported.
        book.type_in(&mut opened, 1);
        assert!(opened.section_reassignments().is_empty());
    }

    #[test]
    fn a_duplicate_without_a_section_file_is_reassigned_without_a_create() {
        let (book, shared) = Book::duplicated(None);
        let opened = book.load();
        let next = book.edited(&opened, 1, &format!("{}\n\nXtwo", marker(shared)));

        let save = build_document_intent(&opened, &next, SectionIdentity::Assign)
            .unwrap()
            .unwrap();

        assert_eq!(files(&save), [BookFile::Chapter(book.chapters[1])]);
        assert_eq!(save.intent.operation, OperationKind::Text);
        let [reassignment] = save.reassignments[..] else {
            panic!("one reassignment expected");
        };
        assert!(!reassignment.data_copied);
    }

    #[test]
    fn a_damaged_section_file_is_not_copied() {
        let (book, shared) = Book::duplicated(Some("not a section file"));
        let opened = book.load();
        let next = book.edited(&opened, 1, &format!("{}\n\nXtwo", marker(shared)));

        let save = build_document_intent(&opened, &next, SectionIdentity::Assign)
            .unwrap()
            .unwrap();

        assert_eq!(files(&save), [BookFile::Chapter(book.chapters[1])]);
        assert!(!save.reassignments[0].data_copied);
    }

    #[test]
    fn only_the_saved_chapter_is_assigned() {
        let (book, shared) = Book::duplicated(Some(OLD_CARD));
        let opened = book.load();
        let next = book.edited(
            &opened,
            0,
            &format!("{}\n\nXone\n\n***\n\nmore", marker(shared)),
        );

        let save = build_document_intent(&opened, &next, SectionIdentity::Assign)
            .unwrap()
            .unwrap();

        assert_eq!(files(&save), [BookFile::Chapter(book.chapters[0])]);
        assert!(save.reassignments.is_empty());
        let saved = marks(save.intent.writes[0].after.as_deref().unwrap());
        assert_eq!(saved[0], SectionMark::Marked(shared));
        assert!(matches!(saved[1], SectionMark::Marked(_)));
    }

    fn with_sibling(name: &str) -> (Book, DocumentSave) {
        let (book, shared) = Book::duplicated(Some(OLD_CARD));
        let second = book.chapters[1];
        book.put(
            &format!(
                "manuscript/{}",
                name.replace("<chapter>", &second.to_string())
            ),
            "x",
        );
        let opened = book.load();
        let text = format!("{}\n\nXtwo\n\n***\n\nthree", marker(shared));
        let next = book.edited(&opened, 1, &text);
        let save = build_document_intent(&opened, &next, SectionIdentity::Assign)
            .unwrap()
            .unwrap();
        (book, save)
    }

    #[test]
    fn a_sync_copy_of_the_chapter_defers_duplicates_but_not_bare_sections() {
        let (book, save) = with_sibling("<chapter>.sync-conflict-20261222-1200-ABC.md");

        assert_eq!(
            book.load().load_report().chapters_with_sync_copy,
            [book.chapters[1]]
        );
        assert!(save.reassignments.is_empty());
        assert_eq!(files(&save), [BookFile::Chapter(book.chapters[1])]);
        let saved = marks(save.intent.writes[0].after.as_deref().unwrap());
        assert_eq!(saved.len(), 2);
        assert!(saved
            .iter()
            .all(|mark| matches!(mark, SectionMark::Marked(_))));
        assert_eq!(
            book.load().load_report().duplicate_sections.len(),
            1,
            "the duplicate stays reported"
        );
    }

    #[test]
    fn other_names_do_not_defer_a_duplicate() {
        let other = Uuid::new_v4();
        for name in [
            format!("{other}.sync-conflict-x.md"),
            "<chapter>.conflict".to_owned(),
            "<chapter>.sync-conflict".to_owned(),
            "x.<chapter>.sync-conflict-x.md".to_owned(),
        ] {
            let (book, save) = with_sibling(&name);
            assert!(
                book.load().load_report().chapters_with_sync_copy.is_empty(),
                "{name}"
            );
            assert_eq!(save.reassignments.len(), 1, "{name}");
        }
    }

    #[test]
    fn a_sync_copy_of_another_chapter_defers_only_that_chapter() {
        let (book, shared) = Book::duplicated(Some(OLD_CARD));
        book.put(
            &format!("manuscript/{}.sync-conflict-x.md", book.chapters[2]),
            "x",
        );
        let opened = book.load();
        assert_eq!(
            opened.load_report().chapters_with_sync_copy,
            [book.chapters[2]]
        );
        let next = book.edited(&opened, 1, &format!("{}\n\nXtwo", marker(shared)));

        let save = build_document_intent(&opened, &next, SectionIdentity::Assign)
            .unwrap()
            .unwrap();

        assert_eq!(save.reassignments.len(), 1);
    }

    #[test]
    fn a_sync_copy_that_appears_after_loading_is_an_external_change() {
        let (book, shared) = Book::duplicated(Some(OLD_CARD));
        let mut opened = book.load();
        book.put(
            &format!("manuscript/{}.sync-conflict-x.md", book.chapters[1]),
            "x",
        );
        let next = book.edited(&opened, 1, &format!("{}\n\nXtwo", marker(shared)));

        let result = book.library.save_document(&mut opened, &next);

        assert!(matches!(result, Err(Error::ExternalChange)), "{result:?}");
    }
}
