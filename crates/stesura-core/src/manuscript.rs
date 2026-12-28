//! Continuous logical projection of a book's visible text, independent of GTK
//! and persistence.
//!
//! A [`Manuscript`] shares its chapters with the book it was read from: each
//! chapter is an `Arc<ChapterDocument>`, so reading a book, cloning a manuscript
//! for the undo history and saving only the chapters an edit touched cost no
//! parsing and no serialisation of the untouched chapters. An edit copies a
//! chapter on write ([`Arc::make_mut`]), so an unchanged chapter stays
//! recognisable by pointer.
//!
//! The newline projected between chapters is virtual: it belongs to no chapter
//! and an edit may not remove it. A replacement across chapters keeps every
//! chapter and its title (see [`Manuscript::replace`]); structural merge and
//! split are separate operations.

use crate::page_kind::{page_roles, ChapterKind, PageRole};
use crate::storage::OpenedBook;
use crate::{Error, Result};
use std::ops::Range;
use std::sync::Arc;
use uuid::Uuid;

mod footnotes;
mod layout;
mod loose;
mod notes;
mod outline;
mod placeholders;
mod search;
mod words;

pub use crate::document::model::{ChapterDocument, DarlingId, NoteId, PlaceholderId, SectionId};
pub use crate::document::{
    CutDate, Darling, DarlingKind, DarlingOrigin, FootnoteRun, FootnoteWords, ItemLists, LooseCard,
    LooseKind, Note, NoteRole, NoteTarget, SectionNote,
};
pub use footnotes::{Footnote, FootnoteIndex};
pub use layout::{
    Alignment, BlockKind, BlockLayout, ChapterLayout, InlineAtom, Mark, MarkRun, MarkSet,
    ParagraphStyle, ProseSetting, ScriptElement, TitleField,
};
pub use loose::LooseOutline;
pub use outline::{OutlineChapter, OutlineSection, PageSketch, SceneHead, SectionPlace};
pub use placeholders::Placeholder;
pub(crate) use search::chapter_hits;
pub use search::{Hit, HitPlace, Query, SearchOptions};
pub use words::count_words;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Position {
    pub chapter: Uuid,
    /// Unicode scalar offset, matching GtkTextIter rather than UTF-8 bytes.
    pub offset: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Span {
    pub chapter: Uuid,
    /// Half-open range of prose characters in the projected buffer.
    pub characters: Range<usize>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Projection {
    pub text: String,
    pub spans: Vec<Span>,
}

/// One chapter's share of a replacement.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChapterChange {
    pub chapter: Uuid,
    /// Replaced range, in the chapter's scalar offsets before the edit.
    pub old: Range<usize>,
    /// Scalars that took the place of `old`.
    pub new_len: usize,
}

/// Result of [`Manuscript::replace`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReplaceOutcome {
    /// Logical caret after the replacement.
    pub caret: Position,
    /// Changed chapters in chapter order; empty when nothing changed.
    pub changes: Vec<ChapterChange>,
}

impl Projection {
    /// Each virtual newline occupies one scalar between adjacent spans.
    /// Even empty chapters have a unique, addressable position.
    ///
    /// # Errors
    /// [`Error::InvalidLocation`] if the offset is past the end.
    pub fn position(&self, offset: usize) -> Result<Position> {
        let span = self
            .spans
            .iter()
            .find(|span| span.characters.start <= offset && offset <= span.characters.end)
            .ok_or(Error::InvalidLocation)?;
        Ok(Position {
            chapter: span.chapter,
            offset: offset - span.characters.start,
        })
    }

    /// Projected offset of a logical position.
    ///
    /// # Errors
    /// [`Error::InvalidLocation`] for an unknown chapter or offset.
    pub fn offset(&self, position: Position) -> Result<usize> {
        let span = self
            .spans
            .iter()
            .find(|span| span.chapter == position.chapter)
            .ok_or(Error::InvalidLocation)?;
        if position.offset > span.characters.len() {
            return Err(Error::InvalidLocation);
        }
        Ok(span.characters.start + position.offset)
    }
}

/// The chapters of a book, in order, as shared immutable documents, with its
/// notes and Darlings.
///
/// Cloning is cheap: it clones the `Arc` of each part, not its content.
/// Equality compares the parts by value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Manuscript {
    chapters: Vec<Arc<ChapterDocument>>,
    /// The notes and Darlings, part of the state every undo step holds.
    items: ItemLists,
    /// The book numbers its chapters from 1 in each Part; mirrored from the
    /// manifest.
    restart_by_part: bool,
    /// Where the prose of the book stands; mirrored from the manifest.
    alignment: Alignment,
}

impl Manuscript {
    /// Share every chapter of an opened book, in manifest order.
    ///
    /// Nothing is parsed or serialised: the manuscript holds the same
    /// allocations as `book.document()`, which is what lets
    /// [`Manuscript::changed_chapters`] tell edited chapters from untouched ones.
    ///
    /// # Errors
    /// [`Error::InvalidBook`] when the chapters of the book's document are not
    /// the chapters of its manifest, in the same order.
    pub fn from_book(book: &OpenedBook) -> Result<Self> {
        let chapters = book.document().chapter_arcs().to_vec();
        let listed = book.manifest.chapters.iter().map(|chapter| chapter.id);
        if !chapters.iter().map(|chapter| chapter.id()).eq(listed) {
            return Err(Error::InvalidBook);
        }
        Ok(Self {
            chapters,
            items: book.document().items().clone(),
            restart_by_part: book.manifest.book.restart_numbering_by_part,
            alignment: book.manifest.book.alignment.unwrap_or_default(),
        })
    }

    /// Build a manuscript from ordered chapters, taking ownership of them.
    ///
    /// # Errors
    /// [`Error::InvalidBook`] for an empty list or repeated IDs.
    pub fn new(chapters: Vec<ChapterDocument>) -> Result<Self> {
        let mut ids = std::collections::HashSet::new();
        if chapters.is_empty() || chapters.iter().any(|chapter| !ids.insert(chapter.id())) {
            return Err(Error::InvalidBook);
        }
        Ok(Self {
            chapters: chapters.into_iter().map(Arc::new).collect(),
            items: ItemLists::default(),
            restart_by_part: false,
            alignment: Alignment::default(),
        })
    }

    /// This manuscript with its prose set as `alignment`: for some pages of a book on
    /// their own, which [`Manuscript::new`] knows nothing about.
    #[must_use]
    pub fn aligned(self, alignment: Alignment) -> Self {
        Self { alignment, ..self }
    }

    /// Where the prose of the book stands, but for a paragraph with a choice of its own
    /// (EDT-05).
    #[must_use]
    pub fn alignment(&self) -> Alignment {
        self.alignment
    }

    /// The role of every page, in the order of the book.
    #[must_use]
    pub fn page_roles(&self) -> Vec<PageRole> {
        page_roles(
            self.chapters.iter().map(|page| page.kind()),
            self.restart_by_part,
        )
    }

    /// The role of one page, or `None` when the book does not hold it.
    #[must_use]
    pub fn role_of(&self, page: Uuid) -> Option<PageRole> {
        let index = self.chapters.iter().position(|own| own.id() == page)?;
        self.page_roles().get(index).copied()
    }

    /// Whether every part of the two manuscripts is the same allocation, so no
    /// edit lies between them.
    pub(crate) fn shares(&self, other: &Self) -> bool {
        self.chapters.len() == other.chapters.len()
            && self.items.shares(&other.items)
            && self
                .chapters
                .iter()
                .zip(&other.chapters)
                .all(|(one, two)| Arc::ptr_eq(one, two))
    }

    /// Whether the book is a screenplay: one page that holds all of it (SCR-01).
    #[must_use]
    pub fn is_screenplay(&self) -> bool {
        let first = self.chapters.first();
        first.is_some_and(|page| page.kind() == ChapterKind::Screenplay)
    }

    /// The notes and Darlings of the book.
    #[must_use]
    pub fn items(&self) -> &ItemLists {
        &self.items
    }

    /// Replaces the notes and Darlings; the chapters keep their allocations.
    pub(crate) fn set_items(&mut self, items: ItemLists) {
        self.items = items;
    }

    /// This book with other chapters and the same items. The caller keeps the list
    /// one that a book can have: never empty, and each chapter once.
    pub(crate) fn with_chapters(&self, chapters: Vec<Arc<ChapterDocument>>) -> Self {
        Self {
            chapters,
            ..self.clone()
        }
    }

    /// Adds the sketches a save copied for sections it gave a new identifier.
    /// Sections that have a record here keep it.
    pub(crate) fn add_sketch_copies(&mut self, copies: &[SectionNote]) {
        // Lists that passed the checks of a save cannot fail them here.
        if let Ok(items) = self.items.with_saved_copies(copies) {
            self.items = items;
        }
    }

    /// The chapters in book order; never empty.
    #[must_use]
    pub fn chapters(&self) -> &[Arc<ChapterDocument>] {
        &self.chapters
    }

    /// The continuous visible text and the span each chapter occupies in it.
    ///
    /// Spans are measured in Unicode scalar values; one virtual newline sits
    /// between adjacent spans.
    #[must_use]
    pub fn project(&self) -> Projection {
        let mut text = String::new();
        let mut spans = Vec::with_capacity(self.chapters.len());
        let mut offset = 0;
        for (index, chapter) in self.chapters.iter().enumerate() {
            if index != 0 {
                text.push('\n');
                offset += 1;
            }
            let visible = chapter.body().visible_text();
            let end = offset + visible.chars().count();
            spans.push(Span {
                chapter: chapter.id(),
                characters: offset..end,
            });
            text.push_str(&visible);
            offset = end;
        }
        Projection { text, spans }
    }

    /// Replace visible text across a logical selection and report what
    /// changed.
    ///
    /// Policy for a selection across chapters (OQ-02, FR-13): the replacement
    /// goes into the first selected chapter after its kept head, the tail of
    /// that chapter and the head of the last chapter are removed, every chapter
    /// between them is emptied, and every chapter keeps its ID and title. No
    /// merge happens here; merging is a separate structural operation.
    ///
    /// The newline projected between chapters is virtual and no replacement
    /// removes it (FR-14): a selection that is exactly the separator replaces
    /// nothing, and a non-empty replacement for it is appended to the end of
    /// the first chapter.
    ///
    /// Each chapter edit is the chapter's own [`ChapterDocument::replace`], so
    /// unknown inlines and blocks are never split or removed. Only the chapters
    /// that end up different are copied; every other chapter, including one
    /// whose range and text were equal, keeps its allocation.
    ///
    /// The returned [`ReplaceOutcome`] holds the logical caret, which remains
    /// valid after reprojection, and one [`ChapterChange`] per chapter whose
    /// content changed, in chapter order. Each `old` range is in the
    /// chapter's coordinates before the edit and `new_len` is the number of
    /// scalars that replaced it: the replacement for the first chapter, zero
    /// for the others. An empty `changes` means nothing changed.
    ///
    /// # Errors
    /// Nothing changes on error.
    ///
    /// - [`Error::InvalidLocation`]: an unknown chapter, an offset past the end
    ///   of its text, or a reversed selection.
    /// - [`Error::UnsupportedText`]: the replacement holds `\r`, NUL or U+FFFC.
    /// - [`Error::ProtectedContent`]: the selection starts or ends inside an
    ///   unknown inline, or covers an unknown block or inline whole, in any of
    ///   the chapters it reaches, including a middle chapter.
    pub fn replace(
        &mut self,
        start: Position,
        end: Position,
        replacement: &str,
    ) -> Result<ReplaceOutcome> {
        let (first, a, first_len) = self.resolve(start)?;
        let (last, b, _) = self.resolve(end)?;
        if (first, a) > (last, b) {
            return Err(Error::InvalidLocation);
        }

        // The edits to apply, as (chapter index, visible range, replacement).
        // A selection inside one chapter is one edit. A selection across
        // chapters keeps the head of the first chapter plus the replacement,
        // empties every chapter in between and drops the head of the last.
        let mut edits: Vec<(usize, Range<usize>, &str)> = Vec::new();
        if first == last {
            edits.push((first, a..b, replacement));
        } else {
            edits.push((first, a..first_len, replacement));
            for (index, middle) in self.chapters.iter().enumerate().take(last).skip(first + 1) {
                edits.push((index, 0..middle.body().offsets().len(), ""));
            }
            edits.push((last, 0..b, ""));
        }

        // Work on a copy of the handle list, so a refused edit leaves `self`
        // untouched. `Arc::make_mut` copies a chapter only when it is shared.
        // A chapter that comes out equal to the original gets its original
        // allocation back and reports no change.
        let mut next = self.chapters.clone();
        let mut changes = Vec::new();
        for (index, range, text) in edits {
            if range.is_empty() && text.is_empty() {
                continue;
            }
            let old = range.clone();
            Arc::make_mut(&mut next[index]).replace(range, text)?;
            if *next[index] == *self.chapters[index] {
                next[index] = Arc::clone(&self.chapters[index]);
                continue;
            }
            changes.push(ChapterChange {
                chapter: next[index].id(),
                old,
                new_len: text.chars().count(),
            });
        }
        self.chapters = next;
        Ok(ReplaceOutcome {
            caret: Position {
                chapter: start.chapter,
                offset: start.offset + replacement.chars().count(),
            },
            changes,
        })
    }

    /// The pair `(previous, next)` when `start` is the end of a chapter and
    /// `end` is the start of the chapter that follows it, that is, when the
    /// selection is exactly the virtual separator. Unknown chapters give
    /// `None`.
    pub(crate) fn separator_only(&self, start: Position, end: Position) -> Option<(Uuid, Uuid)> {
        let index = self
            .chapters
            .iter()
            .position(|chapter| chapter.id() == start.chapter)?;
        let previous = &self.chapters[index];
        let next = self.chapters.get(index + 1)?;
        let at_end = start.offset == previous.body().offsets().len();
        (at_end && end.chapter == next.id() && end.offset == 0).then(|| (previous.id(), next.id()))
    }

    /// Replace the chapter that is the same allocation as `from` by `to`.
    /// A `from` that is not one of the chapters leaves the manuscript
    /// unchanged. The other chapters keep their allocation.
    pub(crate) fn replace_shared(
        &mut self,
        from: &Arc<ChapterDocument>,
        to: &Arc<ChapterDocument>,
    ) {
        for chapter in &mut self.chapters {
            if Arc::ptr_eq(chapter, from) {
                *chapter = Arc::clone(to);
                return;
            }
        }
    }

    /// Takes over what a save of `sent` added to it, as `saved` holds it: each
    /// chapter that is still the allocation sent becomes the saved one, with the
    /// identifiers of its sections, and the sketches copied for sections that got
    /// a new identifier are added. Without them the next save would read their
    /// absence as a removal.
    ///
    /// A chapter edited since is another allocation and stays as it is.
    pub(crate) fn adopt_saved(&mut self, sent: &Self, saved: &Self) {
        for (from, to) in sent.chapters.iter().zip(&saved.chapters) {
            if !Arc::ptr_eq(from, to) {
                self.replace_shared(from, to);
            }
        }
        let sections = saved.items.sections().iter();
        let copies: Vec<SectionNote> = sections
            .filter(|section| sent.items.section(section.id).is_none())
            .cloned()
            .collect();
        if !copies.is_empty() {
            self.add_sketch_copies(&copies);
        }
    }

    /// The chapters of `self` that are not the same allocation as the chapter
    /// at the same place in `baseline`.
    ///
    /// Comparison is by pointer, not by value: it costs nothing per chapter and
    /// never misses an edit. A chapter rebuilt with equal content is reported
    /// too; saving it writes nothing because the bytes do not differ.
    ///
    /// # Errors
    /// [`Error::InvalidStructuralEdit`] if chapter IDs or order differ.
    pub fn changed_chapters<'a>(
        &'a self,
        baseline: &Self,
    ) -> Result<Vec<&'a Arc<ChapterDocument>>> {
        if !self
            .chapters
            .iter()
            .map(|chapter| chapter.id())
            .eq(baseline.chapters.iter().map(|chapter| chapter.id()))
        {
            return Err(Error::InvalidStructuralEdit);
        }
        Ok(self
            .chapters
            .iter()
            .zip(&baseline.chapters)
            .filter_map(|(now, before)| (!Arc::ptr_eq(now, before)).then_some(now))
            .collect())
    }

    /// Chapter index, offset and visible length for a logical position.
    fn resolve(&self, position: Position) -> Result<(usize, usize, usize)> {
        let index = self
            .chapters
            .iter()
            .position(|chapter| chapter.id() == position.chapter)
            .ok_or(Error::InvalidLocation)?;
        let len = self.chapters[index].body().offsets().len();
        if position.offset > len {
            return Err(Error::InvalidLocation);
        }
        Ok((index, position.offset, len))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::markdown::parse_chapter;
    use crate::storage::Library;

    /// A plain-prose chapter whose visible text is `text`.
    fn chapter(number: u128, text: &str) -> ChapterDocument {
        let mut chapter = parse_chapter(Uuid::from_u128(number), None, "");
        chapter.replace(0..0, text).unwrap();
        chapter
    }

    fn fixture(texts: &[&str]) -> Manuscript {
        Manuscript::new(
            texts
                .iter()
                .enumerate()
                .map(|(index, text)| chapter(index as u128 + 1, text))
                .collect(),
        )
        .unwrap()
    }

    fn ids(chapters: &[&Arc<ChapterDocument>]) -> Vec<Uuid> {
        chapters.iter().map(|chapter| chapter.id()).collect()
    }

    fn shared(left: &Manuscript, right: &Manuscript) -> Vec<bool> {
        left.chapters()
            .iter()
            .zip(right.chapters())
            .map(|(a, b)| Arc::ptr_eq(a, b))
            .collect()
    }

    #[test]
    fn projection_maps_all_unicode_offsets_including_empty_chapters() {
        let manuscript = fixture(&["È 🌱", "", "e\u{301}\n", ""]);
        let projection = manuscript.project();
        assert_eq!(projection.text, "È 🌱\n\ne\u{301}\n\n");
        for offset in 0..=projection.text.chars().count() {
            let position = projection.position(offset).unwrap();
            assert_eq!(projection.offset(position).unwrap(), offset);
        }
        let past_end = projection.text.chars().count() + 1;
        assert!(matches!(
            projection.position(past_end),
            Err(Error::InvalidLocation)
        ));
    }

    #[test]
    fn cross_chapter_edit_preserves_identity_and_reports_only_changed_files() {
        let mut manuscript = fixture(&["È uno", "due", "tre 🌱", "quattro"]);
        let baseline = manuscript.clone();
        let first = manuscript.chapters()[0].id();
        let third = manuscript.chapters()[2].id();
        let caret = manuscript
            .replace(
                Position {
                    chapter: first,
                    offset: 2,
                },
                Position {
                    chapter: third,
                    offset: 3,
                },
                "nuovo",
            )
            .unwrap()
            .caret;
        assert_eq!(
            caret,
            Position {
                chapter: first,
                offset: 7
            }
        );
        assert_eq!(manuscript.project().text, "È nuovo\n\n 🌱\nquattro");
        assert_eq!(manuscript.chapters().len(), 4);
        assert_eq!(
            ids(&manuscript.changed_chapters(&baseline).unwrap()),
            baseline.chapters()[..3]
                .iter()
                .map(|chapter| chapter.id())
                .collect::<Vec<_>>()
        );
        assert_eq!(shared(&manuscript, &baseline), [false, false, false, true]);
    }

    #[test]
    fn invalid_edits_do_not_mutate_any_chapter() {
        let mut manuscript = fixture(&["🌱", "second"]);
        let baseline = manuscript.clone();
        let first = manuscript.project().position(0).unwrap();
        let last = manuscript.project().position(3).unwrap();
        assert!(matches!(
            manuscript.replace(last, first, "x"),
            Err(Error::InvalidLocation)
        ));
        assert!(matches!(
            manuscript.replace(first, last, "\0"),
            Err(Error::UnsupportedText)
        ));
        let outside = Position {
            chapter: first.chapter,
            offset: 8,
        };
        assert!(matches!(
            manuscript.replace(outside, last, ""),
            Err(Error::InvalidLocation)
        ));
        assert!(matches!(
            manuscript.replace(first, last, "\r"),
            Err(Error::UnsupportedText)
        ));
        assert_eq!(manuscript, baseline);
        assert_eq!(shared(&manuscript, &baseline), [true, true]);
    }

    #[test]
    fn insertion_at_end_of_chapter_does_not_move_next_chapter() {
        let mut manuscript = fixture(&["🌱", "second"]);
        let baseline = manuscript.clone();
        let point = manuscript.project().position(1).unwrap();
        manuscript.replace(point, point, "È").unwrap();
        assert_eq!(manuscript.project().text, "🌱È\nsecond");
        assert_eq!(manuscript.chapters()[1].body().visible_text(), "second");
        assert_eq!(shared(&manuscript, &baseline), [false, true]);
    }

    #[test]
    fn storage_projection_round_trip_keeps_titles_and_source_separate() {
        let root = tempfile::tempdir().unwrap();
        let library = Library::open(root.path()).unwrap();
        let mut book = library.create("Book", "it-IT").unwrap();
        let first = book.manifest.chapters[0].id;
        library.save_chapter(&mut book, first, "È").unwrap();
        let second = library
            .append_chapter(&mut book, Some("Titolo"), "🌱")
            .unwrap();
        let baseline = Manuscript::from_book(&book).unwrap();
        assert_eq!(baseline.project().text, "È\n🌱");
        let mut edited = baseline.clone();
        let point = Position {
            chapter: second,
            offset: 1,
        };
        edited.replace(point, point, " fine").unwrap();
        assert_eq!(ids(&edited.changed_chapters(&baseline).unwrap()), [second]);
        library.save_manuscript(&mut book, &edited).unwrap();
        let reopened = library.load(book.manifest.book.id).unwrap();
        assert_eq!(reopened.chapter_prose(first).unwrap(), "È");
        assert_eq!(reopened.chapter_prose(second).unwrap(), "🌱 fine");
        assert_eq!(
            reopened.manifest.chapters[1].title.as_deref(),
            Some("Titolo")
        );
        assert_eq!(Manuscript::from_book(&reopened).unwrap(), edited);
    }

    #[test]
    fn unknown_chapters_bad_id_lists_and_structural_diffs_are_typed() {
        let manuscript = fixture(&["🌱", "second"]);
        let unknown = Position {
            chapter: Uuid::from_u128(99),
            offset: 0,
        };
        assert!(matches!(
            manuscript.project().offset(unknown),
            Err(Error::InvalidLocation)
        ));
        assert!(matches!(
            Manuscript::new(Vec::new()),
            Err(Error::InvalidBook)
        ));
        let mut duplicated: Vec<ChapterDocument> = manuscript
            .chapters()
            .iter()
            .map(|chapter| ChapterDocument::clone(chapter))
            .collect();
        duplicated.push(duplicated[0].clone());
        assert!(matches!(
            Manuscript::new(duplicated),
            Err(Error::InvalidBook)
        ));
        assert!(matches!(
            manuscript.changed_chapters(&fixture(&["🌱"])),
            Err(Error::InvalidStructuralEdit)
        ));
        let reordered = Manuscript::new(vec![chapter(2, "second"), chapter(1, "🌱")]).unwrap();
        assert!(matches!(
            manuscript.changed_chapters(&reordered),
            Err(Error::InvalidStructuralEdit)
        ));
    }

    #[test]
    fn from_book_shares_the_chapters_of_the_book_without_parsing_them() {
        let root = tempfile::tempdir().unwrap();
        let library = Library::open(root.path()).unwrap();
        let mut book = library.create("Book", "it-IT").unwrap();
        library.append_chapter(&mut book, None, "due").unwrap();
        library.append_chapter(&mut book, None, "tre").unwrap();
        let manuscript = Manuscript::from_book(&book).unwrap();
        // A parse or a deserialisation would allocate a new chapter, so one
        // allocation per chapter proves neither ran.
        let handles = book.document().chapter_arcs();
        assert_eq!(manuscript.chapters().len(), 3);
        for (mine, theirs) in manuscript.chapters().iter().zip(handles) {
            assert!(Arc::ptr_eq(mine, theirs));
        }
        let again = Manuscript::from_book(&book).unwrap();
        assert_eq!(shared(&manuscript, &again), [true, true, true]);
    }

    #[test]
    fn replace_across_a_middle_chapter_with_an_unknown_block_is_protected() {
        let protected = parse_chapter(Uuid::from_u128(2), None, "> quoted");
        let mut manuscript =
            Manuscript::new(vec![chapter(1, "first"), protected, chapter(3, "third")]).unwrap();
        let baseline = manuscript.clone();
        let start = Position {
            chapter: Uuid::from_u128(1),
            offset: 2,
        };
        let end = Position {
            chapter: Uuid::from_u128(3),
            offset: 2,
        };
        assert!(matches!(
            manuscript.replace(start, end, "x"),
            Err(Error::ProtectedContent)
        ));
        assert_eq!(manuscript, baseline);
        assert_eq!(shared(&manuscript, &baseline), [true, true, true]);
        // The same edit that stays out of the protected chapter is accepted.
        let inside = Position {
            chapter: Uuid::from_u128(1),
            offset: 4,
        };
        manuscript.replace(start, inside, "").unwrap();
        assert_eq!(manuscript.project().text, "fit\n\u{FFFC}\nthird");
    }

    #[test]
    fn an_edit_across_the_virtual_newline_cannot_remove_it() {
        let mut manuscript = fixture(&["ab", "cd"]);
        let baseline = manuscript.clone();
        let projection = manuscript.project();
        let end_of_first = projection.position(2).unwrap();
        let start_of_second = projection.position(3).unwrap();
        manuscript
            .replace(end_of_first, start_of_second, "")
            .unwrap();
        assert_eq!(manuscript.project().text, "ab\ncd");
        assert_eq!(manuscript.chapters().len(), 2);
        assert_eq!(manuscript, baseline);
        assert_eq!(shared(&manuscript, &baseline), [true, true]);
    }

    #[test]
    fn changed_chapters_are_exactly_the_chapters_that_are_not_shared() {
        let baseline = fixture(&["one", "two", "three"]);
        assert!(baseline
            .changed_chapters(&baseline.clone())
            .unwrap()
            .is_empty());
        let mut edited = baseline.clone();
        let point = Position {
            chapter: Uuid::from_u128(2),
            offset: 3,
        };
        edited.replace(point, point, "!").unwrap();
        assert_eq!(
            ids(&edited.changed_chapters(&baseline).unwrap()),
            [Uuid::from_u128(2)]
        );
        // Equal content in a new allocation is reported: pointers decide.
        let rebuilt = fixture(&["one", "two", "three"]);
        assert_eq!(rebuilt, baseline);
        assert_eq!(rebuilt.changed_chapters(&baseline).unwrap().len(), 3);
    }

    #[test]
    fn make_mut_copies_only_the_edited_chapters_and_leaves_the_baseline_intact() {
        let baseline = fixture(&["one", "two", "three", "four"]);
        let mut edited = baseline.clone();
        let start = Position {
            chapter: Uuid::from_u128(2),
            offset: 1,
        };
        let end = Position {
            chapter: Uuid::from_u128(3),
            offset: 1,
        };
        edited.replace(start, end, "X").unwrap();
        assert_eq!(shared(&edited, &baseline), [true, false, false, true]);
        assert_eq!(baseline.project().text, "one\ntwo\nthree\nfour");
        assert_eq!(edited.project().text, "one\ntX\nhree\nfour");
    }

    fn at(chapter: Uuid, offset: usize) -> Position {
        Position { chapter, offset }
    }

    fn texts(manuscript: &Manuscript) -> Vec<String> {
        manuscript
            .chapters()
            .iter()
            .map(|chapter| {
                let one = Manuscript::new(vec![(**chapter).clone()]).unwrap();
                one.project().text.clone()
            })
            .collect()
    }

    fn three() -> (Manuscript, [Uuid; 3]) {
        let manuscript = fixture(&["ab", "cd", "ef"]);
        let ids = [
            manuscript.chapters()[0].id(),
            manuscript.chapters()[1].id(),
            manuscript.chapters()[2].id(),
        ];
        (manuscript, ids)
    }

    #[test]
    fn cross_chapter_replace_reports_each_chapter_and_keeps_all() {
        let (mut manuscript, [c1, c2, c3]) = three();
        let titles: Vec<_> = manuscript
            .chapters()
            .iter()
            .map(|c| c.title().map(str::to_owned))
            .collect();
        let outcome = manuscript.replace(at(c1, 1), at(c3, 1), "X").unwrap();
        assert_eq!(outcome.caret, at(c1, 2));
        assert_eq!(
            outcome.changes,
            [
                ChapterChange {
                    chapter: c1,
                    old: 1..2,
                    new_len: 1
                },
                ChapterChange {
                    chapter: c2,
                    old: 0..2,
                    new_len: 0
                },
                ChapterChange {
                    chapter: c3,
                    old: 0..1,
                    new_len: 0
                },
            ]
        );
        assert_eq!(texts(&manuscript), ["aX", "", "f"]);
        let kept: Vec<_> = manuscript.chapters().iter().map(|c| c.id()).collect();
        assert_eq!(kept, [c1, c2, c3]);
        let after: Vec<_> = manuscript
            .chapters()
            .iter()
            .map(|c| c.title().map(str::to_owned))
            .collect();
        assert_eq!(after, titles);
    }

    #[test]
    fn equal_range_and_text_reports_no_change_and_keeps_allocations() {
        let (mut manuscript, [c1, ..]) = three();
        let baseline = manuscript.clone();
        let outcome = manuscript.replace(at(c1, 0), at(c1, 2), "ab").unwrap();
        assert!(outcome.changes.is_empty());
        assert_eq!(shared(&manuscript, &baseline), [true, true, true]);
    }

    #[test]
    fn replacing_exactly_the_separator_changes_nothing() {
        let (mut manuscript, [c1, c2, _]) = three();
        let baseline = manuscript.clone();
        let outcome = manuscript.replace(at(c1, 2), at(c2, 0), "").unwrap();
        assert!(outcome.changes.is_empty());
        assert_eq!(manuscript, baseline);
    }

    #[test]
    fn replacing_the_separator_with_text_appends_to_the_first_chapter() {
        let (mut manuscript, [c1, c2, _]) = three();
        let outcome = manuscript.replace(at(c1, 2), at(c2, 0), "Q").unwrap();
        assert_eq!(
            outcome.changes,
            [ChapterChange {
                chapter: c1,
                old: 2..2,
                new_len: 1
            }]
        );
        assert_eq!(texts(&manuscript), ["abQ", "cd", "ef"]);
    }

    #[test]
    fn separator_only_recognises_end_of_chapter_to_start_of_next() {
        let (manuscript, [c1, c2, c3]) = three();
        assert_eq!(
            manuscript.separator_only(at(c1, 2), at(c2, 0)),
            Some((c1, c2))
        );
        assert_eq!(manuscript.separator_only(at(c1, 1), at(c2, 0)), None);
        assert_eq!(manuscript.separator_only(at(c1, 2), at(c3, 0)), None);
        assert_eq!(manuscript.separator_only(at(c1, 2), at(c1, 2)), None);
    }

    #[test]
    fn replace_shared_swaps_only_the_chapter_with_the_same_allocation() {
        let (mut manuscript, [_, c2, _]) = three();
        let baseline = manuscript.clone();
        let from = manuscript.chapters()[1].clone();
        let mut edited = (*from).clone();
        edited.replace(0..0, "Z").unwrap();
        let to = Arc::new(edited);
        manuscript.replace_shared(&from, &to);
        assert!(Arc::ptr_eq(&manuscript.chapters()[1], &to));
        assert!(Arc::ptr_eq(
            &manuscript.chapters()[0],
            &baseline.chapters()[0]
        ));
        assert!(Arc::ptr_eq(
            &manuscript.chapters()[2],
            &baseline.chapters()[2]
        ));
        assert_eq!(manuscript.chapters()[1].id(), c2);

        let unrelated = Arc::new((*from).clone());
        let before = manuscript.clone();
        manuscript.replace_shared(&unrelated, &to);
        assert_eq!(shared(&manuscript, &before), [true, true, true]);
    }
}
