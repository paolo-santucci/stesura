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
//! and an edit may not remove it. The cross-chapter replacement policy is
//! interim: chapter identity and metadata are preserved, and structural merge
//! and split are separate operations.

use crate::document::model::ChapterDocument;
use crate::storage::OpenedBook;
use crate::{Error, Result};
use std::ops::Range;
use std::sync::Arc;
use uuid::Uuid;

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

/// The chapters of a book, in order, as shared immutable documents.
///
/// Cloning is cheap: it clones the `Arc` of each chapter, not its content.
/// Equality compares the chapters by value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Manuscript {
    chapters: Vec<Arc<ChapterDocument>>,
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
        Ok(Self { chapters })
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
        })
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

    /// Replace visible text across a logical selection. Preserve every chapter
    /// ID, including chapters emptied by the edit. Insert into the first
    /// selected chapter. Virtual separators are not deleted or saved as text.
    ///
    /// Each chapter edit is the chapter's own [`ChapterDocument::replace`], so
    /// unknown inlines and blocks are never split or removed. Only the chapters
    /// the selection reaches are copied; the others keep their allocation.
    ///
    /// This is a safe interim policy, not final structural merge behavior.
    /// Return the logical caret, which remains valid after reprojection.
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
    ) -> Result<Position> {
        let (first, a, first_len) = self.resolve(start)?;
        let (last, b, _) = self.resolve(end)?;
        if (first, a) > (last, b) {
            return Err(Error::InvalidLocation);
        }

        // The edits to apply, as (chapter index, visible range, replacement).
        // A selection inside one chapter is one edit. A selection across
        // chapters keeps the tail of the first chapter plus the replacement,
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
        let mut next = self.chapters.clone();
        for (index, range, text) in edits {
            if range.is_empty() && text.is_empty() {
                continue;
            }
            Arc::make_mut(&mut next[index]).replace(range, text)?;
        }
        self.chapters = next;
        Ok(Position {
            chapter: start.chapter,
            offset: start.offset + replacement.chars().count(),
        })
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
            .unwrap();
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
}
