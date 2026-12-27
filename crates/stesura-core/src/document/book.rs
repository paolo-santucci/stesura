//! The book as a whole: every chapter plus the stored records, with identifiers
//! kept unique where the format needs it (FR-03, FR-04, MR-07).
//!
//! Chapters are held as `Arc<ChapterDocument>`, so cloning a [`BookDocument`] or
//! editing one chapter leaves every other chapter shared. In-text identifiers
//! (section, anchor, placeholder) are unique per kind across the chapters. The
//! one exception is a section identifier that a stored book already repeats
//! (FR-11): the text save checks the book it writes with
//! [`BookDocument::new_with_section_repeats`], because the file says so, the
//! load report names it and the save reassigns it (FR-12) or defers it (FR-13).
//! Notes, Darlings and section notes are items: an item owns no identifier of
//! the text, so its body holds no typed anchor, placeholder or section marker
//! (it was read with `parse_item_body`) and it joins no uniqueness check.
//! Record identifiers (`NoteId`, `DarlingId` and the `SectionId` of a
//! [`SectionNote`]) are unique per kind. One UUID may still be used once as each
//! in-text kind.
//!
//! Notes and Darlings are kept and listed by `(order, id)`, so the listing is the
//! same on every call whatever order the parts were given in (FR-32).
//!
//! Two entry paths exist. [`BookDocument::new`] is the programmatic one and
//! refuses a duplicate. [`BookDocument::assemble`] is the loader's: stored text
//! may already contain a duplicate, which must survive byte for byte, so the
//! later occurrence becomes an unknown node instead of an error.

use super::items::ItemLists;
use super::model::{Block, Body, ChapterDocument, Inline, SectionId, SectionMark};
use super::records::{Darling, LooseCard, Note, SectionNote};
use crate::markdown::demote::{demote_body, InTextId, Seen};
use crate::{Error, Result};
use std::collections::HashSet;
use std::hash::Hash;
use std::sync::Arc;
use uuid::Uuid;

/// A section identifier that occurs again after its first holder.
///
/// Duplicates are derived from the text, never stored (MR-06): model equality
/// stays semantic.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DuplicateSection {
    /// The repeated identifier.
    pub id: SectionId,
    /// The chapter that holds the later section.
    pub chapter: Uuid,
    /// Which section of that chapter: `0` is the one that opens the chapter,
    /// `n` the one after its n-th break.
    pub boundary: usize,
}

/// What the section identifiers of a book report about themselves.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SectionIssues {
    /// The later holders of every repeated identifier, in manuscript order. The
    /// first holder keeps the identifier and is not listed (FR-11).
    pub duplicates: Vec<DuplicateSection>,
    /// The section notes whose marker is in no chapter, in stored order. They
    /// are kept and never deleted (FR-37).
    pub orphans: Vec<SectionId>,
}

/// All chapters, notes, Darlings and section notes of one book.
///
/// The chapter list is never empty and chapter ids are distinct. Reconciling
/// records with the text they describe is not enforced here (M7).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BookDocument {
    chapters: Vec<Arc<ChapterDocument>>,
    /// The notes, the Darlings and the section notes, shared with the manuscript.
    items: ItemLists,
}

impl BookDocument {
    /// Builds a book from parts, taking ownership of them only on success.
    ///
    /// Notes and Darlings are stored sorted by `(order, id)`; section notes keep
    /// the given order.
    ///
    /// # Errors
    ///
    /// - [`Error::InvalidBook`]: no chapter, or a chapter id occurs twice.
    /// - [`Error::DuplicateIdentifier`]: a `NoteId`, `DarlingId` or section note
    ///   id occurs twice, or an in-text section, anchor or placeholder
    ///   identifier occurs twice across the chapters.
    /// - [`Error::InvalidDocument`]: an item body holds a typed anchor,
    ///   placeholder or marked section.
    pub fn new(
        chapters: Vec<ChapterDocument>,
        notes: Vec<Note>,
        darlings: Vec<Darling>,
        sections: Vec<SectionNote>,
    ) -> Result<Self> {
        Self::checked(chapters, notes, darlings, sections, false)
    }

    /// Like [`BookDocument::new`], except that a section identifier may occur
    /// more than once across the chapters. Only the text save uses it, to check
    /// a book whose stored text already repeats one (FR-11): the repeat is
    /// reported at load and reassigned or deferred by the save, never refused.
    /// Anchors, placeholders and records stay unique.
    ///
    /// # Errors
    ///
    /// The errors of [`BookDocument::new`] other than a repeated section.
    pub(crate) fn new_with_section_repeats(
        chapters: Vec<ChapterDocument>,
        notes: Vec<Note>,
        darlings: Vec<Darling>,
        sections: Vec<SectionNote>,
    ) -> Result<Self> {
        Self::checked(chapters, notes, darlings, sections, true)
    }

    fn checked(
        chapters: Vec<ChapterDocument>,
        notes: Vec<Note>,
        darlings: Vec<Darling>,
        sections: Vec<SectionNote>,
        section_repeats: bool,
    ) -> Result<Self> {
        check_chapter_ids(&chapters)?;
        check_record_ids(&notes, &darlings, &sections, Error::DuplicateIdentifier)?;
        let chapters: Vec<Arc<ChapterDocument>> = chapters.into_iter().map(Arc::new).collect();
        check_in_text_ids(&chapters, section_repeats)?;
        check_item_bodies(&notes, &darlings, &sections)?;
        Ok(Self {
            chapters,
            items: ItemLists::from_checked(notes, darlings, sections),
        })
    }

    /// Builds a book from stored parts for the loader. Never fails on the
    /// content of the text: a duplicate in-text identifier is demoted.
    ///
    /// The first occurrence in reading order (chapters in manifest order) stays
    /// typed. Each later occurrence of the same kind and UUID becomes an
    /// `Unknown` node holding its canonical source spelling, so serialising the
    /// book reproduces the stored bytes. Item bodies are not walked: the loader
    /// reads them with `parse_item_body`, which leaves nothing to demote.
    ///
    /// # Errors
    ///
    /// - [`Error::InvalidBook`]: no chapter, or a chapter id occurs twice.
    /// - [`Error::InvalidItem`]: a note, Darling or section note identifier
    ///   occurs twice. Record duplicates are not demoted.
    /// - [`Error::InvalidDocument`]: an item body holds a typed identifier, which
    ///   means the caller did not read it as an item (a programming error, not
    ///   stored text).
    pub(crate) fn assemble(
        chapters: Vec<ChapterDocument>,
        notes: Vec<Note>,
        darlings: Vec<Darling>,
        sections: Vec<SectionNote>,
    ) -> Result<Self> {
        check_chapter_ids(&chapters)?;
        check_record_ids(&notes, &darlings, &sections, Error::InvalidItem)?;
        check_item_bodies(&notes, &darlings, &sections)?;
        let mut seen = Seen::new();
        let mut assembled_chapters = Vec::with_capacity(chapters.len());
        for chapter in chapters {
            match demote_body(chapter.body(), &mut seen)? {
                Some(body) => assembled_chapters.push(Arc::new(chapter.with_body(body)?)),
                None => assembled_chapters.push(Arc::new(chapter)),
            }
        }
        Ok(Self {
            chapters: assembled_chapters,
            items: ItemLists::from_checked(notes, darlings, sections),
        })
    }

    /// This book with other chapters and the same notes, Darlings, sketches and
    /// loose cards.
    ///
    /// # Errors
    ///
    /// Those of [`BookDocument::new`] about chapters.
    pub(crate) fn with_chapters(&self, chapters: Vec<ChapterDocument>) -> Result<Self> {
        self.with_checked_chapters(chapters, false)
    }

    /// Like [`BookDocument::with_chapters`], except that a section identifier may
    /// repeat, as for [`BookDocument::new_with_section_repeats`].
    ///
    /// # Errors
    ///
    /// Those of [`BookDocument::with_chapters`] other than a repeated section.
    pub(crate) fn with_repeating_chapters(&self, chapters: Vec<ChapterDocument>) -> Result<Self> {
        self.with_checked_chapters(chapters, true)
    }

    fn with_checked_chapters(
        &self,
        chapters: Vec<ChapterDocument>,
        section_repeats: bool,
    ) -> Result<Self> {
        check_chapter_ids(&chapters)?;
        let chapters: Vec<Arc<ChapterDocument>> = chapters.into_iter().map(Arc::new).collect();
        check_in_text_ids(&chapters, section_repeats)?;
        Ok(Self {
            chapters,
            items: self.items.clone(),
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

    /// What the section identifiers report, derived on each call.
    ///
    /// Chapters are walked in book order and the sections of each in reading
    /// order. The first holder of an identifier keeps it; every later holder is
    /// listed in `duplicates`, whether it is in the same chapter or a later one
    /// (FR-11). A section note whose identifier no chapter marks and no
    /// loose card holds is listed in `orphans` (FR-37). Note and Darling bodies are not walked (MR-07).
    #[must_use]
    #[allow(dead_code)] // Read by the load report added in a later M4 task.
    pub fn section_issues(&self) -> SectionIssues {
        let mut marked: HashSet<SectionId> = HashSet::new();
        let mut duplicates = Vec::new();
        for chapter in &self.chapters {
            for (boundary, mark) in chapter.body().sections().enumerate() {
                if let SectionMark::Marked(id) = mark {
                    if !marked.insert(id) {
                        duplicates.push(DuplicateSection {
                            id,
                            chapter: chapter.id(),
                            boundary,
                        });
                    }
                }
            }
        }
        // A sketch whose section waits outside the manuscript is no orphan.
        let waiting: HashSet<InTextId> = self
            .items
            .loose()
            .iter()
            .flat_map(LooseCard::identifiers)
            .collect();
        // `marked` now holds every identifier some chapter marks.
        let orphans = self
            .sections()
            .iter()
            .map(|section| section.id)
            .filter(|id| !marked.contains(id) && !waiting.contains(&InTextId::Section(*id)))
            .collect();
        SectionIssues {
            duplicates,
            orphans,
        }
    }

    /// A book of chapters only that keeps a repeated section identifier typed,
    /// as the loader will (FR-11). Tests use it until `assemble` does.
    #[cfg(test)]
    pub(crate) fn from_chapters_keeping_duplicates(chapters: Vec<ChapterDocument>) -> Self {
        Self {
            chapters: chapters.into_iter().map(Arc::new).collect(),
            items: ItemLists::default(),
        }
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

    /// The notes, Darlings and section notes as one shared value.
    pub(crate) fn items(&self) -> &ItemLists {
        &self.items
    }

    /// Replaces the notes, the Darlings and the section notes together.
    pub(crate) fn set_items(&mut self, items: ItemLists) {
        self.items = items;
    }

    /// The notes, listed by `(order, id)`.
    #[must_use]
    pub fn notes(&self) -> &[Note] {
        self.items.notes()
    }

    /// The Darlings, listed by `(order, id)`.
    #[must_use]
    pub fn darlings(&self) -> &[Darling] {
        self.items.darlings()
    }

    /// The section notes in stored order.
    #[must_use]
    pub fn sections(&self) -> &[SectionNote] {
        self.items.sections()
    }

    /// The loose cards, listed by `(order, id)`.
    #[must_use]
    pub fn loose(&self) -> &[LooseCard] {
        self.items.loose()
    }

    /// Replaces the loose cards; they are then listed by `(order, id)`.
    ///
    /// # Errors
    ///
    /// - [`Error::DuplicateIdentifier`]: an identifier occurs twice.
    /// - [`Error::InvalidDocument`]: a body holds a typed identifier.
    ///
    /// The book is left unchanged on error.
    pub fn set_loose(&mut self, loose: Vec<LooseCard>) -> Result<()> {
        self.items = self.items.with_loose(loose)?;
        Ok(())
    }

    /// Replaces the notes; they are then listed by `(order, id)`.
    ///
    /// # Errors
    ///
    /// - [`Error::DuplicateIdentifier`]: a `NoteId` occurs twice.
    /// - [`Error::InvalidDocument`]: a note body holds a typed identifier.
    ///
    /// The book is left unchanged on error.
    pub fn set_notes(&mut self, notes: Vec<Note>) -> Result<()> {
        self.items = self.items.with_notes(notes)?;
        Ok(())
    }

    /// Replaces the Darlings; they are then listed by `(order, id)`.
    ///
    /// # Errors
    ///
    /// - [`Error::DuplicateIdentifier`]: a `DarlingId` occurs twice.
    /// - [`Error::InvalidDocument`]: a Darling body holds a typed identifier.
    ///
    /// The book is left unchanged on error.
    pub fn set_darlings(&mut self, darlings: Vec<Darling>) -> Result<()> {
        self.items = self.items.with_darlings(darlings)?;
        Ok(())
    }

    /// Replaces the section notes, keeping the given order.
    ///
    /// # Errors
    ///
    /// - [`Error::DuplicateIdentifier`]: a section note id occurs twice.
    /// - [`Error::InvalidDocument`]: a card body holds a typed identifier.
    ///
    /// The book is left unchanged on error.
    pub fn set_sections(&mut self, sections: Vec<SectionNote>) -> Result<()> {
        self.items = self.items.with_sections(sections)?;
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
    notes: &[Note],
    darlings: &[Darling],
    sections: &[SectionNote],
    failure: Error,
) -> Result<()> {
    let distinct = check_distinct(notes.iter().map(|note| note.id)).is_ok()
        && check_distinct(darlings.iter().map(|darling| darling.id)).is_ok()
        && check_distinct(sections.iter().map(|section| section.id)).is_ok();
    if !distinct {
        return Err(failure);
    }
    Ok(())
}

/// Fails with [`Error::DuplicateIdentifier`] when `ids` repeats a value.
pub(super) fn check_distinct<T: Hash + Eq>(ids: impl Iterator<Item = T>) -> Result<()> {
    let mut seen = HashSet::new();
    for id in ids {
        if !seen.insert(id) {
            return Err(Error::DuplicateIdentifier);
        }
    }
    Ok(())
}

/// Checks that no in-text identifier repeats across the chapters. Item bodies
/// own no identifier and are not part of this check (MR-07).
fn check_in_text_ids(chapters: &[Arc<ChapterDocument>], section_repeats: bool) -> Result<()> {
    let mut seen = HashSet::new();
    for chapter in chapters {
        for block in chapter.body().blocks() {
            insert_block_ids(block, &mut seen, section_repeats)?;
        }
    }
    Ok(())
}

fn insert_block_ids(
    block: &Block,
    seen: &mut HashSet<InTextId>,
    section_repeats: bool,
) -> Result<()> {
    match block {
        Block::SectionBreak(SectionMark::Marked(id))
            if !section_repeats && !seen.insert(InTextId::Section(*id)) =>
        {
            Err(Error::DuplicateIdentifier)
        }
        Block::Paragraph(paragraph) => insert_inline_ids(paragraph.content(), seen),
        Block::Verse(verse) => {
            for line in verse.lines() {
                insert_inline_ids(line, seen)?;
            }
            Ok(())
        }
        Block::SectionBreak(_) | Block::Unknown(_) => Ok(()),
    }
}

fn insert_inline_ids(content: &[Inline], seen: &mut HashSet<InTextId>) -> Result<()> {
    for inline in content {
        match inline {
            Inline::Anchor(id) if !seen.insert(InTextId::Anchor(*id)) => {
                return Err(Error::DuplicateIdentifier)
            }
            Inline::Placeholder { id, .. } if !seen.insert(InTextId::Placeholder(*id)) => {
                return Err(Error::DuplicateIdentifier)
            }
            Inline::Marked(_, children) | Inline::Span(_, children) => {
                insert_inline_ids(children, seen)?
            }
            Inline::Text(_)
            | Inline::Anchor(_)
            | Inline::Placeholder { .. }
            | Inline::Unknown(_) => {}
        }
    }
    Ok(())
}

/// Checks that no item body holds a typed anchor, placeholder or marked section.
///
/// # Errors
///
/// [`Error::InvalidDocument`] for the first body that does.
pub(super) fn check_item_bodies(
    notes: &[Note],
    darlings: &[Darling],
    sections: &[SectionNote],
) -> Result<()> {
    let bodies = notes
        .iter()
        .map(|note| &note.body)
        .chain(darlings.iter().map(|darling| &darling.body))
        .chain(sections.iter().map(|section| &section.card));
    check_bodies(bodies)
}

/// [`check_item_bodies`] over the bodies themselves.
///
/// # Errors
///
/// [`Error::InvalidDocument`] for the first body that holds a typed identifier.
pub(super) fn check_bodies<'a>(bodies: impl IntoIterator<Item = &'a Body>) -> Result<()> {
    for body in bodies {
        if body_holds_typed_identifier(body) {
            return Err(Error::InvalidDocument);
        }
    }
    Ok(())
}

/// Whether `body` has a marked section or a typed anchor or placeholder anywhere.
fn body_holds_typed_identifier(body: &Body) -> bool {
    if matches!(body.first_section(), SectionMark::Marked(_)) {
        return true;
    }
    body.blocks().iter().any(|block| match block {
        Block::SectionBreak(mark) => matches!(mark, SectionMark::Marked(_)),
        Block::Paragraph(paragraph) => inlines_hold_typed_identifier(paragraph.content()),
        Block::Verse(verse) => verse
            .lines()
            .iter()
            .any(|line| inlines_hold_typed_identifier(line)),
        Block::Unknown(_) => false,
    })
}

fn inlines_hold_typed_identifier(content: &[Inline]) -> bool {
    content.iter().any(|inline| match inline {
        Inline::Anchor(_) | Inline::Placeholder { .. } => true,
        Inline::Marked(_, children) | Inline::Span(_, children) => {
            inlines_hold_typed_identifier(children)
        }
        Inline::Text(_) | Inline::Unknown(_) => false,
    })
}

#[cfg(test)]
mod tests {
    use super::super::records::{DarlingKind, NoteRole};
    use super::*;
    use crate::document::model::{
        AnchorId, Body, DarlingId, LineEnding, Mark, NoteId, Paragraph, ParagraphStyle,
        PlaceholderId, SectionId, SectionMark, UnknownBlock, UnknownInline,
    };
    use crate::document::records::{DarlingOrigin, NoteTarget, SectionNote};

    fn paragraph(content: Vec<Inline>) -> Block {
        Block::Paragraph(Paragraph::new(ParagraphStyle::Body, content).unwrap())
    }

    fn body(blocks: Vec<Block>) -> Body {
        Body::new(SectionMark::Unmarked, blocks, LineEnding::None).unwrap()
    }

    fn text(value: &str) -> Inline {
        Inline::Text(value.to_owned())
    }

    fn chapter(blocks: Vec<Block>) -> ChapterDocument {
        ChapterDocument::new(Uuid::new_v4(), None, body(blocks))
    }

    fn plain() -> Vec<Block> {
        vec![paragraph(vec![text("plain")])]
    }

    fn with_anchor(id: AnchorId) -> Vec<Block> {
        vec![paragraph(vec![text("a"), Inline::Anchor(id)])]
    }

    fn with_placeholder(id: PlaceholderId) -> Vec<Block> {
        vec![paragraph(vec![Inline::Placeholder {
            id,
            reminder: Box::default(),
        }])]
    }

    fn marked_chapter(id: SectionId) -> ChapterDocument {
        chapter(vec![Block::SectionBreak(SectionMark::Marked(id))])
    }

    fn note(order: i64) -> Note {
        Note {
            role: NoteRole::Page,
            id: NoteId::new(),
            target: NoteTarget::Book,
            order,
            body: body(plain()),
        }
    }

    fn darling(order: i64) -> Darling {
        Darling {
            kind: DarlingKind::Passage,
            cut: None,
            id: DarlingId::new(),
            origin: None::<DarlingOrigin>,
            order,
            body: body(plain()),
        }
    }

    fn card(id: SectionId) -> SectionNote {
        SectionNote {
            id,
            card: body(plain()),
            dismissed: false,
        }
    }

    fn build(
        chapters: Vec<ChapterDocument>,
        notes: Vec<Note>,
        darlings: Vec<Darling>,
        sections: Vec<SectionNote>,
    ) -> Result<BookDocument> {
        BookDocument::new(chapters, notes, darlings, sections)
    }

    fn anchor_spelling(id: AnchorId) -> String {
        format!("[]{{#a-{}}}", id.uuid().hyphenated())
    }

    /// One body per way an item body can hold a typed identifier.
    fn typed_item_bodies() -> Vec<(&'static str, Body)> {
        let anchor = AnchorId::new();
        let nested = Inline::Marked(Mark::Emphasis, vec![Inline::Anchor(anchor)]);
        vec![
            ("anchor", body(with_anchor(anchor))),
            ("placeholder", body(with_placeholder(PlaceholderId::new()))),
            ("nested anchor", body(vec![paragraph(vec![nested])])),
            (
                "marked break",
                body(vec![Block::SectionBreak(SectionMark::Marked(
                    SectionId::new(),
                ))]),
            ),
            (
                "marked first section",
                Body::new(
                    SectionMark::Marked(SectionId::new()),
                    vec![],
                    LineEnding::None,
                )
                .unwrap(),
            ),
        ]
    }

    #[test]
    fn section_issues_lists_only_the_later_holder_of_a_duplicate() {
        let shared = SectionId::new();
        let first = ChapterDocument::new(
            Uuid::new_v4(),
            None,
            Body::new(SectionMark::Marked(shared), vec![], LineEnding::None).unwrap(),
        );
        let second = ChapterDocument::new(
            Uuid::new_v4(),
            None,
            Body::new(SectionMark::Marked(shared), vec![], LineEnding::None).unwrap(),
        );
        let later = second.id();
        let book = BookDocument::from_chapters_keeping_duplicates(vec![first, second]);
        assert_eq!(
            book.section_issues().duplicates,
            vec![DuplicateSection {
                id: shared,
                chapter: later,
                boundary: 0
            }]
        );
    }

    #[test]
    fn section_issues_reports_the_boundary_index_inside_a_chapter() {
        let shared = SectionId::new();
        let blocks = vec![
            Block::SectionBreak(SectionMark::Unmarked),
            Block::SectionBreak(SectionMark::Marked(shared)),
        ];
        let only = ChapterDocument::new(
            Uuid::new_v4(),
            None,
            Body::new(SectionMark::Marked(shared), blocks, LineEnding::None).unwrap(),
        );
        let id = only.id();
        let book = BookDocument::from_chapters_keeping_duplicates(vec![only]);
        assert_eq!(
            book.section_issues().duplicates,
            vec![DuplicateSection {
                id: shared,
                chapter: id,
                boundary: 2
            }]
        );
    }

    #[test]
    fn section_issues_is_empty_for_a_book_without_markers() {
        let book = build(
            vec![chapter(plain())],
            vec![note(0)],
            vec![darling(0)],
            vec![],
        )
        .unwrap();
        assert_eq!(book.section_issues(), SectionIssues::default());
    }

    #[test]
    fn section_issues_lists_a_section_note_without_a_marker_as_an_orphan() {
        let (opening, after_break, lost) = (SectionId::new(), SectionId::new(), SectionId::new());
        let first = ChapterDocument::new(
            Uuid::new_v4(),
            None,
            Body::new(SectionMark::Marked(opening), vec![], LineEnding::None).unwrap(),
        );
        let second = marked_chapter(after_break);
        let book = build(
            vec![first, second],
            vec![],
            vec![],
            vec![card(opening), card(lost), card(after_break)],
        )
        .unwrap();
        let issues = book.section_issues();
        assert_eq!(issues.orphans, vec![lost]);
        assert!(issues.duplicates.is_empty());
    }

    #[test]
    fn section_issues_ignores_what_item_bodies_repeat() {
        let spelling = format!("*** {{#s-{}}}", SectionId::new().uuid().hyphenated());
        let item = || {
            body(vec![
                Block::Unknown(UnknownBlock::new(spelling.clone())),
                paragraph(vec![Inline::Unknown(UnknownInline::new(anchor_spelling(
                    AnchorId::new(),
                )))]),
            ])
        };
        let mut first = note(0);
        first.body = item();
        let mut second = note(1);
        second.body = item();
        let cards = SectionNote {
            id: SectionId::new(),
            card: item(),
            dismissed: false,
        };
        let orphan = cards.id;
        let book = build(
            vec![chapter(plain())],
            vec![first, second],
            vec![],
            vec![cards],
        )
        .unwrap();
        let issues = book.section_issues();
        assert!(issues.duplicates.is_empty());
        assert_eq!(issues.orphans, vec![orphan]);
    }

    #[test]
    fn new_needs_a_chapter_and_distinct_chapter_ids() {
        assert!(matches!(
            build(vec![], vec![], vec![], vec![]),
            Err(Error::InvalidBook)
        ));
        let id = Uuid::new_v4();
        let twin = |id| ChapterDocument::new(id, None, body(plain()));
        let result = build(vec![twin(id), twin(id)], vec![], vec![], vec![]);
        assert!(matches!(result, Err(Error::InvalidBook)));
    }

    #[test]
    fn new_accepts_four_distinct_parts_and_exposes_them() {
        let (one, two) = (chapter(plain()), chapter(plain()));
        let ids = [one.id(), two.id()];
        let (note, darling, section) = (note(0), darling(0), card(SectionId::new()));
        let book = build(
            vec![one, two],
            vec![note.clone()],
            vec![darling.clone()],
            vec![section.clone()],
        )
        .unwrap();
        assert_eq!(
            book.chapters().map(ChapterDocument::id).collect::<Vec<_>>(),
            ids
        );
        assert_eq!(book.notes(), [note]);
        assert_eq!(book.darlings(), [darling]);
        assert_eq!(book.sections(), [section]);
    }

    #[test]
    fn new_refuses_an_in_text_identifier_repeated_across_chapters() {
        let (anchor, placeholder) = (AnchorId::new(), PlaceholderId::new());
        let cases = [
            (
                "anchor",
                vec![chapter(with_anchor(anchor)), chapter(with_anchor(anchor))],
            ),
            (
                "placeholder",
                vec![
                    chapter(with_placeholder(placeholder)),
                    chapter(with_placeholder(placeholder)),
                ],
            ),
        ];
        for (name, chapters) in cases {
            let result = build(chapters, vec![], vec![], vec![]);
            assert!(matches!(result, Err(Error::DuplicateIdentifier)), "{name}");
        }
    }

    #[test]
    fn only_the_save_check_accepts_a_repeated_section_identifier() {
        let section = SectionId::new();
        let anchor = AnchorId::new();
        let repeated = |blocks: fn(SectionId) -> Vec<Block>| {
            vec![chapter(blocks(section)), chapter(blocks(section))]
        };
        let breaks = |id| vec![Block::SectionBreak(SectionMark::Marked(id))];
        assert!(matches!(
            build(repeated(breaks), vec![], vec![], vec![]),
            Err(Error::DuplicateIdentifier)
        ));
        let kept = BookDocument::new_with_section_repeats(repeated(breaks), vec![], vec![], vec![]);
        assert!(kept.is_ok());
        let anchors = BookDocument::new_with_section_repeats(
            vec![chapter(with_anchor(anchor)), chapter(with_anchor(anchor))],
            vec![],
            vec![],
            vec![],
        );
        assert!(matches!(anchors, Err(Error::DuplicateIdentifier)));
    }

    #[test]
    fn new_refuses_an_item_body_that_holds_a_typed_identifier() {
        for (name, item) in typed_item_bodies() {
            let mut in_note = note(0);
            in_note.body = item.clone();
            let mut in_darling = darling(0);
            in_darling.body = item.clone();
            let in_section = SectionNote {
                id: SectionId::new(),
                card: item,
                dismissed: false,
            };
            let results = [
                build(vec![chapter(plain())], vec![in_note], vec![], vec![]),
                build(vec![chapter(plain())], vec![], vec![in_darling], vec![]),
                build(vec![chapter(plain())], vec![], vec![], vec![in_section]),
            ];
            for result in results {
                assert!(matches!(result, Err(Error::InvalidDocument)), "{name}");
            }
        }
    }

    #[test]
    fn new_refuses_repeated_record_identifiers() {
        let (note_id, darling_id, section_id) = (NoteId::new(), DarlingId::new(), SectionId::new());
        let (mut n1, mut n2) = (note(0), note(1));
        (n1.id, n2.id) = (note_id, note_id);
        let (mut d1, mut d2) = (darling(0), darling(1));
        (d1.id, d2.id) = (darling_id, darling_id);
        let results = [
            (
                "note",
                build(vec![chapter(plain())], vec![n1, n2], vec![], vec![]),
            ),
            (
                "darling",
                build(vec![chapter(plain())], vec![], vec![d1, d2], vec![]),
            ),
            (
                "section note",
                build(
                    vec![chapter(plain())],
                    vec![],
                    vec![],
                    vec![card(section_id), card(section_id)],
                ),
            ),
        ];
        for (name, result) in results {
            assert!(matches!(result, Err(Error::DuplicateIdentifier)), "{name}");
        }
    }

    #[test]
    fn one_uuid_may_serve_once_as_each_in_text_kind() {
        let shared = Uuid::new_v4();
        let blocks = vec![
            Block::SectionBreak(SectionMark::Marked(SectionId::from_uuid(shared))),
            paragraph(vec![
                Inline::Anchor(AnchorId::from_uuid(shared)),
                Inline::Placeholder {
                    id: PlaceholderId::from_uuid(shared),
                    reminder: Box::default(),
                },
            ]),
        ];
        assert!(build(vec![chapter(blocks)], vec![], vec![], vec![]).is_ok());
    }

    #[test]
    fn notes_and_darlings_are_listed_by_order_then_id_on_every_call() {
        let ids: Vec<Uuid> = (1..=4u128).map(Uuid::from_u128).collect();
        let note_with = |order: i64, uuid: Uuid| Note {
            role: NoteRole::Page,
            id: NoteId::from_uuid(uuid),
            ..note(order)
        };
        let darling_with = |order: i64, uuid: Uuid| Darling {
            kind: DarlingKind::Passage,
            cut: None,
            id: DarlingId::from_uuid(uuid),
            ..darling(order)
        };
        // Stored out of order, with a tie and a negative order.
        let notes = vec![
            note_with(5, ids[3]),
            note_with(5, ids[1]),
            note_with(-2, ids[2]),
            note_with(5, ids[0]),
        ];
        let darlings = vec![
            darling_with(1, ids[2]),
            darling_with(1, ids[0]),
            darling_with(0, ids[3]),
        ];
        let book = build(vec![chapter(plain())], notes, darlings, vec![]).unwrap();
        let listed: Vec<Uuid> = book.notes().iter().map(|n| n.id.uuid()).collect();
        assert_eq!(listed, [ids[2], ids[0], ids[1], ids[3]]);
        let listed: Vec<Uuid> = book.darlings().iter().map(|d| d.id.uuid()).collect();
        assert_eq!(listed, [ids[3], ids[0], ids[2]]);
        assert_eq!(book.notes(), book.clone().notes());
        assert_eq!(book.darlings(), book.clone().darlings());
    }

    #[test]
    fn set_methods_refuse_duplicates_and_leave_the_book_unchanged() {
        let mut book = build(
            vec![chapter(plain())],
            vec![note(0)],
            vec![darling(0)],
            vec![card(SectionId::new())],
        )
        .unwrap();
        let before = book.clone();
        let (repeated_note, repeated_darling) = (note(0), darling(0));
        let repeated_section = card(SectionId::new());
        let results = [
            book.set_notes(vec![repeated_note.clone(), repeated_note]),
            book.set_darlings(vec![repeated_darling.clone(), repeated_darling]),
            book.set_sections(vec![repeated_section.clone(), repeated_section]),
        ];
        for result in results {
            assert!(matches!(result, Err(Error::DuplicateIdentifier)));
        }
        assert_eq!(book, before);
    }

    #[test]
    fn set_methods_refuse_a_typed_identifier_in_an_item_body() {
        let mut book = build(vec![chapter(plain())], vec![], vec![], vec![]).unwrap();
        let before = book.clone();
        let (_, item) = typed_item_bodies().remove(0);
        let mut typed_note = note(0);
        typed_note.body = item.clone();
        let mut typed_darling = darling(0);
        typed_darling.body = item.clone();
        let typed_section = SectionNote {
            id: SectionId::new(),
            card: item,
            dismissed: false,
        };
        let results = [
            book.set_notes(vec![typed_note]),
            book.set_darlings(vec![typed_darling]),
            book.set_sections(vec![typed_section]),
        ];
        for result in results {
            assert!(matches!(result, Err(Error::InvalidDocument)));
        }
        assert_eq!(book, before);
    }

    #[test]
    fn set_methods_replace_the_records_when_valid() {
        let mut book = build(vec![chapter(plain())], vec![], vec![], vec![]).unwrap();
        let (notes, darlings, sections) = (
            vec![note(0)],
            vec![darling(0)],
            vec![card(SectionId::new())],
        );
        book.set_notes(notes.clone()).unwrap();
        book.set_darlings(darlings.clone()).unwrap();
        book.set_sections(sections.clone()).unwrap();
        assert_eq!(book.notes(), notes);
        assert_eq!(book.darlings(), darlings);
        assert_eq!(book.sections(), sections);
    }

    #[test]
    fn assemble_demotes_later_duplicates_across_chapters_only() {
        let (anchor, placeholder) = (AnchorId::new(), PlaceholderId::new());
        let first = chapter(vec![paragraph(vec![
            Inline::Anchor(anchor),
            text("x"),
            Inline::Marked(
                Mark::Emphasis,
                vec![Inline::Placeholder {
                    id: placeholder,
                    reminder: Box::default(),
                }],
            ),
        ])]);
        let second = chapter(vec![
            paragraph(vec![Inline::Marked(
                Mark::Strike,
                vec![Inline::Placeholder {
                    id: placeholder,
                    reminder: Box::default(),
                }],
            )]),
            paragraph(vec![Inline::Anchor(anchor), text("y")]),
        ]);
        let (note, darling) = (note(0), darling(0));
        let book = BookDocument::assemble(
            vec![first.clone(), second],
            vec![note.clone()],
            vec![darling.clone()],
            vec![],
        )
        .unwrap();

        let chapters: Vec<&ChapterDocument> = book.chapters().collect();
        assert_eq!(chapters[0], &first, "first occurrences stay typed");
        let placeholder_raw = format!("[]{{#p-{} .placeholder}}", placeholder.uuid().hyphenated());
        let second_blocks = chapters[1].body().blocks();
        let Block::Paragraph(marked) = &second_blocks[0] else {
            panic!("paragraph expected");
        };
        let Block::Paragraph(anchored) = &second_blocks[1] else {
            panic!("paragraph expected");
        };
        assert_eq!(
            marked.content(),
            [Inline::Marked(
                Mark::Strike,
                vec![Inline::Unknown(UnknownInline::new(placeholder_raw))]
            )]
        );
        let spelled = Inline::Unknown(UnknownInline::new(anchor_spelling(anchor)));
        assert_eq!(anchored.content(), [spelled, text("y")]);
        assert_eq!(book.notes(), [note]);
        assert_eq!(book.darlings(), [darling]);
        assert!(check_in_text_ids(&book.chapters, false).is_ok());
    }

    #[test]
    fn assemble_leaves_a_book_without_duplicates_unchanged() {
        let one = chapter(with_anchor(AnchorId::new()));
        let two = chapter(plain());
        let expected = [one.clone(), two.clone()];
        let book = BookDocument::assemble(vec![one, two], vec![], vec![], vec![]).unwrap();
        assert!(book.chapters().zip(expected.iter()).all(|(a, b)| a == b));
    }

    #[test]
    fn assemble_refuses_bad_chapters_and_duplicate_records() {
        let none = BookDocument::assemble(vec![], vec![], vec![], vec![]);
        assert!(matches!(none, Err(Error::InvalidBook)));
        let (n, d, s) = (note(0), darling(0), card(SectionId::new()));
        let results = [
            BookDocument::assemble(vec![chapter(plain())], vec![n.clone(), n], vec![], vec![]),
            BookDocument::assemble(vec![chapter(plain())], vec![], vec![d.clone(), d], vec![]),
            BookDocument::assemble(vec![chapter(plain())], vec![], vec![], vec![s.clone(), s]),
        ];
        for result in results {
            assert!(matches!(result, Err(Error::InvalidItem)));
        }
    }

    #[test]
    fn assemble_refuses_an_item_body_that_was_not_read_as_an_item() {
        let (_, item) = typed_item_bodies().remove(0);
        let mut typed = note(0);
        typed.body = item;
        let result = BookDocument::assemble(vec![chapter(plain())], vec![typed], vec![], vec![]);
        assert!(matches!(result, Err(Error::InvalidDocument)));
    }

    #[test]
    fn chapter_mut_copies_only_the_edited_chapter() {
        let (one, two, three) = (
            chapter(with_anchor(AnchorId::new())),
            chapter(with_anchor(AnchorId::new())),
            chapter(with_anchor(AnchorId::new())),
        );
        let target = two.id();
        let mut book = build(vec![one, two, three], vec![], vec![], vec![]).unwrap();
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
