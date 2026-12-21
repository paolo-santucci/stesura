//! The book as a whole: every chapter plus the stored records, with identifiers
//! kept unique across all of them (FR-03, FR-04).
//!
//! Chapters are held as `Arc<ChapterDocument>`, so cloning a [`BookDocument`] or
//! editing one chapter leaves every other chapter shared. In-text identifiers
//! (scene, anchor, placeholder) are unique per kind across all chapters, note
//! bodies and Darling bodies; record identifiers (`NoteId`, `DarlingId` and
//! placeholder record ids) are unique per kind. One UUID may still be used once
//! as each in-text kind.
//!
//! Two entry paths exist. [`BookDocument::new`] is the programmatic one and
//! refuses a duplicate. [`BookDocument::assemble`] is the loader's: stored text
//! may already contain a duplicate, which must survive byte for byte, so the
//! later occurrence becomes an unknown node instead of an error.

use super::model::{
    AnchorId, Block, Body, ChapterDocument, Inline, Paragraph, PlaceholderId, SceneId,
    UnknownBlock, UnknownInline,
};
use super::records::{Darling, Note, PlaceholderRecord};
use crate::{Error, Result};
use std::collections::HashSet;
use std::hash::Hash;
use std::sync::Arc;
use uuid::Uuid;

/// An in-text identifier together with its kind. The kinds are independent
/// namespaces, so the same UUID as a scene and as an anchor is not a clash.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum InTextId {
    Scene(SceneId),
    Anchor(AnchorId),
    Placeholder(PlaceholderId),
}

/// All chapters, placeholder records, notes and Darlings of one book.
///
/// The chapter list is never empty and chapter ids are distinct. Reconciling
/// records with the text they describe is not enforced here (M7).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BookDocument {
    chapters: Vec<Arc<ChapterDocument>>,
    placeholders: Vec<PlaceholderRecord>,
    notes: Vec<Note>,
    darlings: Vec<Darling>,
}

impl BookDocument {
    /// Builds a book from parts, taking ownership of them only on success.
    ///
    /// Reading order, used by [`BookDocument::assemble`] too, is the chapters in
    /// the given order, then note bodies, then Darling bodies.
    ///
    /// # Errors
    ///
    /// - [`Error::InvalidBook`]: no chapter, or a chapter id occurs twice.
    /// - [`Error::DuplicateIdentifier`]: a [`PlaceholderId`] record, `NoteId` or
    ///   `DarlingId` occurs twice, or an in-text scene, anchor or placeholder
    ///   identifier occurs twice anywhere in the chapters, note bodies and
    ///   Darling bodies.
    pub fn new(
        chapters: Vec<ChapterDocument>,
        placeholders: Vec<PlaceholderRecord>,
        notes: Vec<Note>,
        darlings: Vec<Darling>,
    ) -> Result<Self> {
        check_chapter_ids(&chapters)?;
        let chapters: Vec<Arc<ChapterDocument>> = chapters.into_iter().map(Arc::new).collect();
        check_record_ids(&placeholders, &notes, &darlings, Error::DuplicateIdentifier)?;
        check_in_text_ids(&chapters, &notes, &darlings)?;
        Ok(Self {
            chapters,
            placeholders,
            notes,
            darlings,
        })
    }

    /// Builds a book from stored parts for the loader. Never fails on the
    /// content of the text: a duplicate in-text identifier is demoted.
    ///
    /// The first occurrence in reading order (chapters in manifest order, then
    /// note bodies in index order, then Darling bodies in index order) stays
    /// typed. Each later occurrence of the same kind and UUID becomes an
    /// `Unknown` node holding its canonical source spelling, so serialising the
    /// book reproduces the stored bytes.
    ///
    /// # Errors
    ///
    /// - [`Error::InvalidBook`]: no chapter, or a chapter id occurs twice.
    /// - [`Error::InvalidSidecar`]: a placeholder record, note or Darling
    ///   identifier occurs twice. Record duplicates are not demoted.
    pub(crate) fn assemble(
        chapters: Vec<ChapterDocument>,
        placeholders: Vec<PlaceholderRecord>,
        notes: Vec<Note>,
        darlings: Vec<Darling>,
    ) -> Result<Self> {
        check_chapter_ids(&chapters)?;
        check_record_ids(&placeholders, &notes, &darlings, Error::InvalidSidecar)?;
        let mut seen = HashSet::new();
        let mut assembled_chapters = Vec::with_capacity(chapters.len());
        for chapter in chapters {
            match demote_body(chapter.body(), &mut seen)? {
                Some(body) => {
                    let title = chapter.title().map(str::to_owned);
                    assembled_chapters.push(Arc::new(ChapterDocument::new(
                        chapter.id(),
                        title,
                        body,
                    )));
                }
                None => assembled_chapters.push(Arc::new(chapter)),
            }
        }
        let mut assembled_notes = Vec::with_capacity(notes.len());
        for mut note in notes {
            if let Some(body) = demote_body(&note.body, &mut seen)? {
                note.body = body;
            }
            assembled_notes.push(note);
        }
        let mut assembled_darlings = Vec::with_capacity(darlings.len());
        for mut darling in darlings {
            if let Some(body) = demote_body(&darling.body, &mut seen)? {
                darling.body = body;
            }
            assembled_darlings.push(darling);
        }
        Ok(Self {
            chapters: assembled_chapters,
            placeholders,
            notes: assembled_notes,
            darlings: assembled_darlings,
        })
    }

    /// The chapters in book order; never empty.
    pub fn chapters(&self) -> impl Iterator<Item = &ChapterDocument> {
        self.chapters.iter().map(Arc::as_ref)
    }

    /// The chapters as shared handles, in book order; never empty.
    ///
    /// A clone of a handle is the same allocation, so a holder can tell an
    /// unchanged chapter from an edited one by `Arc::ptr_eq`.
    pub(crate) fn chapter_arcs(&self) -> &[Arc<ChapterDocument>] {
        &self.chapters
    }

    /// Mutable access to one chapter, or `None` when no chapter has that id.
    ///
    /// Copy on write: the chapter is cloned only if its `Arc` is shared (with
    /// a clone of this book or a saved baseline). Every other chapter keeps
    /// its `Arc`, so unchanged chapters stay recognisable by pointer.
    pub fn chapter_mut(&mut self, id: Uuid) -> Option<&mut ChapterDocument> {
        let chapter = self
            .chapters
            .iter_mut()
            .find(|chapter| chapter.id() == id)?;
        Some(Arc::make_mut(chapter))
    }

    /// The placeholder records in stored order.
    #[must_use]
    pub fn placeholders(&self) -> &[PlaceholderRecord] {
        &self.placeholders
    }

    /// The notes in stored order.
    #[must_use]
    pub fn notes(&self) -> &[Note] {
        &self.notes
    }

    /// The Darlings in stored order.
    #[must_use]
    pub fn darlings(&self) -> &[Darling] {
        &self.darlings
    }

    /// Replaces the placeholder records.
    ///
    /// # Errors
    ///
    /// - [`Error::DuplicateIdentifier`]: a record id occurs twice. The book is
    ///   left unchanged.
    pub fn set_placeholders(&mut self, placeholders: Vec<PlaceholderRecord>) -> Result<()> {
        check_distinct(placeholders.iter().map(PlaceholderRecord::id))?;
        self.placeholders = placeholders;
        Ok(())
    }

    /// Replaces the notes.
    ///
    /// # Errors
    ///
    /// - [`Error::DuplicateIdentifier`]: a `NoteId` occurs twice, or an in-text
    ///   identifier in a note body clashes with another body of the book. The
    ///   book is left unchanged.
    pub fn set_notes(&mut self, notes: Vec<Note>) -> Result<()> {
        check_distinct(notes.iter().map(|note| note.id))?;
        check_in_text_ids(&self.chapters, &notes, &self.darlings)?;
        self.notes = notes;
        Ok(())
    }

    /// Replaces the Darlings.
    ///
    /// # Errors
    ///
    /// - [`Error::DuplicateIdentifier`]: a `DarlingId` occurs twice, or an in-text
    ///   identifier in a Darling body clashes with another body of the book.
    ///   The book is left unchanged.
    pub fn set_darlings(&mut self, darlings: Vec<Darling>) -> Result<()> {
        check_distinct(darlings.iter().map(|darling| darling.id))?;
        check_in_text_ids(&self.chapters, &self.notes, &darlings)?;
        self.darlings = darlings;
        Ok(())
    }
}

/// Checks that the book has a chapter and that chapter ids are distinct.
fn check_chapter_ids(chapters: &[ChapterDocument]) -> Result<()> {
    let mut ids = HashSet::new();
    let distinct = chapters.iter().all(|chapter| ids.insert(chapter.id()));
    if chapters.is_empty() || !distinct {
        return Err(Error::InvalidBook);
    }
    Ok(())
}

/// Checks that ids of each record kind are distinct, reporting `failure`.
fn check_record_ids(
    placeholders: &[PlaceholderRecord],
    notes: &[Note],
    darlings: &[Darling],
    failure: Error,
) -> Result<()> {
    let distinct = check_distinct(placeholders.iter().map(PlaceholderRecord::id)).is_ok()
        && check_distinct(notes.iter().map(|note| note.id)).is_ok()
        && check_distinct(darlings.iter().map(|darling| darling.id)).is_ok();
    if !distinct {
        return Err(failure);
    }
    Ok(())
}

/// Fails with [`Error::DuplicateIdentifier`] when `ids` repeats a value.
fn check_distinct<T: Hash + Eq>(ids: impl Iterator<Item = T>) -> Result<()> {
    let mut seen = HashSet::new();
    for id in ids {
        if !seen.insert(id) {
            return Err(Error::DuplicateIdentifier);
        }
    }
    Ok(())
}

/// Checks that no in-text identifier repeats across all chapters, note bodies
/// and Darling bodies.
fn check_in_text_ids(
    chapters: &[Arc<ChapterDocument>],
    notes: &[Note],
    darlings: &[Darling],
) -> Result<()> {
    let mut seen = HashSet::new();
    let bodies = chapters
        .iter()
        .map(|chapter| chapter.body())
        .chain(notes.iter().map(|note| &note.body))
        .chain(darlings.iter().map(|darling| &darling.body));
    for body in bodies {
        for block in body.blocks() {
            insert_block_ids(block, &mut seen)?;
        }
    }
    Ok(())
}

fn insert_block_ids(block: &Block, seen: &mut HashSet<InTextId>) -> Result<()> {
    match block {
        Block::SceneBreak(id) if !seen.insert(InTextId::Scene(*id)) => {
            Err(Error::DuplicateIdentifier)
        }
        Block::Paragraph(paragraph) => insert_inline_ids(paragraph.content(), seen),
        Block::SceneBreak(_) | Block::Unknown(_) => Ok(()),
    }
}

fn insert_inline_ids(content: &[Inline], seen: &mut HashSet<InTextId>) -> Result<()> {
    for inline in content {
        match inline {
            Inline::Anchor(id) if !seen.insert(InTextId::Anchor(*id)) => {
                return Err(Error::DuplicateIdentifier)
            }
            Inline::Placeholder(id) if !seen.insert(InTextId::Placeholder(*id)) => {
                return Err(Error::DuplicateIdentifier)
            }
            Inline::Marked(_, children) => insert_inline_ids(children, seen)?,
            Inline::Text(_) | Inline::Anchor(_) | Inline::Placeholder(_) | Inline::Unknown(_) => {}
        }
    }
    Ok(())
}

/// Records the identifiers of `body` in reading order in `seen` and returns a
/// rebuilt body where every identifier already in `seen` is an unknown node,
/// or `None` when the body had no duplicate (so it is not cloned).
fn demote_body(body: &Body, seen: &mut HashSet<InTextId>) -> Result<Option<Body>> {
    let mut rebuilt: Option<Vec<Block>> = None;
    for (index, block) in body.blocks().iter().enumerate() {
        let replacement = demote_block(block, seen)?;
        match (replacement, rebuilt.as_mut()) {
            (Some(new), Some(blocks)) => blocks.push(new),
            (Some(new), None) => {
                let mut blocks = body.blocks()[..index].to_vec();
                blocks.push(new);
                rebuilt = Some(blocks);
            }
            (None, Some(blocks)) => blocks.push(block.clone()),
            (None, None) => {}
        }
    }
    rebuilt
        .map(|blocks| Body::new(blocks, body.ending()))
        .transpose()
}

/// The replacement for `block` when it, or an inline inside it, is a duplicate.
fn demote_block(block: &Block, seen: &mut HashSet<InTextId>) -> Result<Option<Block>> {
    match block {
        // Spelling of serialise.rs for a scene break; a test pins it to the original bytes.
        Block::SceneBreak(id) if !seen.insert(InTextId::Scene(*id)) => Ok(Some(Block::Unknown(
            UnknownBlock::new(format!("*** {{#s-{}}}", id.uuid().hyphenated())),
        ))),
        Block::Paragraph(paragraph) => match demote_inlines(paragraph.content(), seen) {
            Some(content) => Ok(Some(Block::Paragraph(Paragraph::new(
                paragraph.style(),
                content,
            )?))),
            None => Ok(None),
        },
        Block::SceneBreak(_) | Block::Unknown(_) => Ok(None),
    }
}

/// Like [`demote_body`] for one sibling list: `None` when nothing changed.
fn demote_inlines(content: &[Inline], seen: &mut HashSet<InTextId>) -> Option<Vec<Inline>> {
    let mut rebuilt: Option<Vec<Inline>> = None;
    for (index, inline) in content.iter().enumerate() {
        // Spellings of serialise.rs for an anchor and a placeholder.
        let replacement = match inline {
            Inline::Anchor(id) if !seen.insert(InTextId::Anchor(*id)) => Some(Inline::Unknown(
                UnknownInline::new(format!("[]{{#a-{}}}", id.uuid().hyphenated())),
            )),
            Inline::Placeholder(id) if !seen.insert(InTextId::Placeholder(*id)) => {
                Some(Inline::Unknown(UnknownInline::new(format!(
                    "[]{{#p-{}}}",
                    id.uuid().hyphenated()
                ))))
            }
            Inline::Marked(mark, children) => {
                demote_inlines(children, seen).map(|children| Inline::Marked(*mark, children))
            }
            Inline::Text(_) | Inline::Anchor(_) | Inline::Placeholder(_) | Inline::Unknown(_) => {
                None
            }
        };
        match (replacement, rebuilt.as_mut()) {
            (Some(new), Some(inlines)) => inlines.push(new),
            (Some(new), None) => {
                let mut inlines = content[..index].to_vec();
                inlines.push(new);
                rebuilt = Some(inlines);
            }
            (None, Some(inlines)) => inlines.push(inline.clone()),
            (None, None) => {}
        }
    }
    rebuilt
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::model::{DarlingId, LineEnding, Mark, NoteId, ParagraphStyle};
    use crate::document::records::{DarlingOrigin, NoteTarget};

    fn paragraph(content: Vec<Inline>) -> Block {
        Block::Paragraph(Paragraph::new(ParagraphStyle::Body, content).unwrap())
    }

    fn body(blocks: Vec<Block>) -> Body {
        Body::new(blocks, LineEnding::None).unwrap()
    }

    fn text(value: &str) -> Inline {
        Inline::Text(value.to_owned())
    }

    fn chapter(blocks: Vec<Block>) -> ChapterDocument {
        ChapterDocument::new(Uuid::new_v4(), None, body(blocks))
    }

    fn note(blocks: Vec<Block>) -> Note {
        Note {
            id: NoteId::new(),
            target: NoteTarget::Book,
            body: body(blocks),
        }
    }

    fn darling(blocks: Vec<Block>) -> Darling {
        Darling {
            id: DarlingId::new(),
            origin: None::<DarlingOrigin>,
            body: body(blocks),
        }
    }

    fn record(id: PlaceholderId) -> PlaceholderRecord {
        PlaceholderRecord::new(id, "label".to_owned(), false).unwrap()
    }

    fn with_anchor(id: AnchorId) -> Vec<Block> {
        vec![paragraph(vec![text("a"), Inline::Anchor(id)])]
    }

    fn build(
        chapters: Vec<ChapterDocument>,
        notes: Vec<Note>,
        darlings: Vec<Darling>,
    ) -> Result<BookDocument> {
        BookDocument::new(chapters, vec![], notes, darlings)
    }

    fn anchor_spelling(id: AnchorId) -> String {
        format!("[]{{#a-{}}}", id.uuid().hyphenated())
    }

    #[test]
    fn new_needs_a_chapter_and_distinct_chapter_ids() {
        assert!(matches!(
            build(vec![], vec![], vec![]),
            Err(Error::InvalidBook)
        ));
        let id = Uuid::new_v4();
        let twin =
            |id| ChapterDocument::new(id, None, body(vec![Block::SceneBreak(SceneId::new())]));
        let result = build(vec![twin(id), twin(id)], vec![], vec![]);
        assert!(matches!(result, Err(Error::InvalidBook)));
    }

    #[test]
    fn new_accepts_distinct_parts_and_exposes_them() {
        let (one, two) = (
            chapter(vec![Block::SceneBreak(SceneId::new())]),
            chapter(vec![Block::SceneBreak(SceneId::new())]),
        );
        let ids = [one.id(), two.id()];
        let record = record(PlaceholderId::new());
        let note = note(with_anchor(AnchorId::new()));
        let darling = darling(with_anchor(AnchorId::new()));
        let book = BookDocument::new(
            vec![one, two],
            vec![record.clone()],
            vec![note.clone()],
            vec![darling.clone()],
        )
        .unwrap();
        assert_eq!(
            book.chapters().map(ChapterDocument::id).collect::<Vec<_>>(),
            ids
        );
        assert_eq!(book.placeholders(), [record]);
        assert_eq!(book.notes(), [note]);
        assert_eq!(book.darlings(), [darling]);
    }

    #[test]
    fn new_refuses_an_in_text_identifier_repeated_anywhere() {
        let anchor = AnchorId::new();
        let placeholder = PlaceholderId::new();
        let scene = SceneId::new();
        let with_placeholder = || vec![paragraph(vec![Inline::Placeholder(placeholder)])];
        let cases = [
            (
                "two chapters",
                build(
                    vec![chapter(with_anchor(anchor)), chapter(with_anchor(anchor))],
                    vec![],
                    vec![],
                ),
            ),
            (
                "chapter and note",
                build(
                    vec![chapter(with_placeholder())],
                    vec![note(with_placeholder())],
                    vec![],
                ),
            ),
            (
                "note and Darling",
                build(
                    vec![chapter(vec![Block::SceneBreak(SceneId::new())])],
                    vec![note(vec![Block::SceneBreak(scene)])],
                    vec![darling(vec![Block::SceneBreak(scene)])],
                ),
            ),
        ];
        for (name, result) in cases {
            assert!(matches!(result, Err(Error::DuplicateIdentifier)), "{name}");
        }
    }

    #[test]
    fn new_refuses_repeated_record_identifiers() {
        let note_id = NoteId::new();
        let darling_id = DarlingId::new();
        let placeholder = PlaceholderId::new();
        let one = || chapter(vec![Block::SceneBreak(SceneId::new())]);
        let mut first = note(vec![Block::SceneBreak(SceneId::new())]);
        first.id = note_id;
        let mut second = note(vec![Block::SceneBreak(SceneId::new())]);
        second.id = note_id;
        let notes = BookDocument::new(vec![one()], vec![], vec![first, second], vec![]);
        let mut d1 = darling(vec![Block::SceneBreak(SceneId::new())]);
        d1.id = darling_id;
        let mut d2 = darling(vec![Block::SceneBreak(SceneId::new())]);
        d2.id = darling_id;
        let darlings = BookDocument::new(vec![one()], vec![], vec![], vec![d1, d2]);
        let records = BookDocument::new(
            vec![one()],
            vec![record(placeholder), record(placeholder)],
            vec![],
            vec![],
        );
        for (name, result) in [("note", notes), ("darling", darlings), ("record", records)] {
            assert!(matches!(result, Err(Error::DuplicateIdentifier)), "{name}");
        }
    }

    #[test]
    fn one_uuid_may_serve_once_as_each_kind() {
        let shared = Uuid::new_v4();
        let blocks = vec![
            Block::SceneBreak(SceneId::from_uuid(shared)),
            paragraph(vec![
                Inline::Anchor(AnchorId::from_uuid(shared)),
                Inline::Placeholder(PlaceholderId::from_uuid(shared)),
            ]),
        ];
        assert!(build(vec![chapter(blocks)], vec![], vec![]).is_ok());
    }

    #[test]
    fn set_methods_refuse_duplicates_and_leave_the_book_unchanged() {
        let anchor = AnchorId::new();
        let mut book = build(
            vec![chapter(with_anchor(anchor))],
            vec![note(vec![Block::SceneBreak(SceneId::new())])],
            vec![darling(vec![Block::SceneBreak(SceneId::new())])],
        )
        .unwrap();
        let before = book.clone();
        let placeholder = PlaceholderId::new();
        let duplicate_records =
            book.set_placeholders(vec![record(placeholder), record(placeholder)]);
        let clash_note = book.set_notes(vec![note(with_anchor(anchor))]);
        let repeated = note(vec![Block::SceneBreak(SceneId::new())]);
        let repeated_notes = book.set_notes(vec![repeated.clone(), repeated]);
        let clash_darling = book.set_darlings(vec![darling(with_anchor(anchor))]);
        let repeated = darling(vec![Block::SceneBreak(SceneId::new())]);
        let repeated_darlings = book.set_darlings(vec![repeated.clone(), repeated]);
        for result in [
            duplicate_records,
            clash_note,
            repeated_notes,
            clash_darling,
            repeated_darlings,
        ] {
            assert!(matches!(result, Err(Error::DuplicateIdentifier)));
        }
        assert_eq!(book, before);
    }

    #[test]
    fn set_methods_replace_the_records_when_valid() {
        let mut book = build(vec![chapter(with_anchor(AnchorId::new()))], vec![], vec![]).unwrap();
        let records = vec![record(PlaceholderId::new())];
        let notes = vec![note(with_anchor(AnchorId::new()))];
        let darlings = vec![darling(with_anchor(AnchorId::new()))];
        book.set_placeholders(records.clone()).unwrap();
        book.set_notes(notes.clone()).unwrap();
        book.set_darlings(darlings.clone()).unwrap();
        assert_eq!(book.placeholders(), records);
        assert_eq!(book.notes(), notes);
        assert_eq!(book.darlings(), darlings);
    }

    #[test]
    fn assemble_demotes_later_duplicates_in_reading_order() {
        let (anchor, placeholder, scene) = (AnchorId::new(), PlaceholderId::new(), SceneId::new());
        let first = chapter(vec![
            paragraph(vec![
                Inline::Anchor(anchor),
                text("x"),
                Inline::Marked(Mark::Emphasis, vec![Inline::Placeholder(placeholder)]),
            ]),
            Block::SceneBreak(scene),
        ]);
        let second = chapter(vec![
            Block::SceneBreak(scene),
            paragraph(vec![Inline::Marked(
                Mark::Strike,
                vec![Inline::Placeholder(placeholder)],
            )]),
            paragraph(vec![Inline::Anchor(anchor), text("y")]),
        ]);
        let book = BookDocument::assemble(
            vec![first.clone(), second],
            vec![],
            vec![note(with_anchor(anchor))],
            vec![darling(with_anchor(anchor))],
        )
        .unwrap();

        let chapters: Vec<&ChapterDocument> = book.chapters().collect();
        assert_eq!(chapters[0], &first, "first occurrences stay typed");

        let scene_raw = format!("*** {{#s-{}}}", scene.uuid().hyphenated());
        let placeholder_raw = format!("[]{{#p-{}}}", placeholder.uuid().hyphenated());
        let second_blocks = chapters[1].body().blocks();
        let Block::Paragraph(marked) = &second_blocks[1] else {
            panic!("paragraph expected");
        };
        let Block::Paragraph(anchored) = &second_blocks[2] else {
            panic!("paragraph expected");
        };
        assert_eq!(
            second_blocks[0],
            Block::Unknown(UnknownBlock::new(scene_raw))
        );
        assert_eq!(
            marked.content(),
            [Inline::Marked(
                Mark::Strike,
                vec![Inline::Unknown(UnknownInline::new(placeholder_raw))]
            )]
        );
        let spelled = Inline::Unknown(UnknownInline::new(anchor_spelling(anchor)));
        assert_eq!(anchored.content(), [spelled.clone(), text("y")]);
        for body in [&book.notes()[0].body, &book.darlings()[0].body] {
            let Block::Paragraph(demoted) = &body.blocks()[0] else {
                panic!("paragraph expected");
            };
            assert_eq!(demoted.content(), [text("a"), spelled.clone()]);
        }
        assert!(check_in_text_ids(&book.chapters, book.notes(), book.darlings()).is_ok());
    }

    #[test]
    fn assemble_leaves_a_book_without_duplicates_unchanged() {
        let one = chapter(with_anchor(AnchorId::new()));
        let two = chapter(vec![Block::SceneBreak(SceneId::new())]);
        let expected = [one.clone(), two.clone()];
        let book = BookDocument::assemble(vec![one, two], vec![], vec![], vec![]).unwrap();
        assert!(book.chapters().zip(expected.iter()).all(|(a, b)| a == b));
    }

    #[test]
    fn assemble_refuses_bad_chapters_and_duplicate_records() {
        let one = || chapter(vec![Block::SceneBreak(SceneId::new())]);
        let none = BookDocument::assemble(vec![], vec![], vec![], vec![]);
        assert!(matches!(none, Err(Error::InvalidBook)));
        let placeholder = PlaceholderId::new();
        let records = BookDocument::assemble(
            vec![one()],
            vec![record(placeholder), record(placeholder)],
            vec![],
            vec![],
        );
        assert!(matches!(records, Err(Error::InvalidSidecar)));
        let repeated = note(vec![Block::SceneBreak(SceneId::new())]);
        let notes = BookDocument::assemble(
            vec![one()],
            vec![],
            vec![repeated.clone(), repeated],
            vec![],
        );
        assert!(matches!(notes, Err(Error::InvalidSidecar)));
        let repeated = darling(vec![Block::SceneBreak(SceneId::new())]);
        let darlings = BookDocument::assemble(
            vec![one()],
            vec![],
            vec![],
            vec![repeated.clone(), repeated],
        );
        assert!(matches!(darlings, Err(Error::InvalidSidecar)));
    }

    #[test]
    fn chapter_mut_copies_only_the_edited_chapter() {
        let (one, two, three) = (
            chapter(with_anchor(AnchorId::new())),
            chapter(with_anchor(AnchorId::new())),
            chapter(with_anchor(AnchorId::new())),
        );
        let target = two.id();
        let mut book = build(vec![one, two, three], vec![], vec![]).unwrap();
        let baseline = book.clone();
        let edited = book.chapter_mut(target).expect("known chapter");
        *edited = ChapterDocument::new(target, Some("Renamed".to_owned()), edited.body().clone());
        for (index, (now, before)) in book.chapters.iter().zip(&baseline.chapters).enumerate() {
            assert_eq!(Arc::ptr_eq(now, before), index != 1, "chapter {index}");
        }
        assert_eq!(book.chapters().nth(1).unwrap().title(), Some("Renamed"));
        assert_eq!(baseline.chapters().nth(1).unwrap().title(), None);
        assert!(book.chapter_mut(Uuid::new_v4()).is_none());
    }
}
