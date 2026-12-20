//! Continuous logical prose projection, independent of GTK and persistence.
//! A projected newline between chapters is virtual; it is not manuscript text.
//! The interim replacement policy preserves chapter identity and metadata.
//! Structural merge/split and recovery are separate, still-required operations.

use crate::storage::OpenedBook;
use crate::{Error, Result};
use std::ops::Range;
use uuid::Uuid;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChapterText {
    pub id: Uuid,
    pub prose: String,
}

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

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Manuscript {
    chapters: Vec<ChapterText>,
}

impl Manuscript {
    /// Read every chapter of an opened book, in manifest order.
    ///
    /// # Errors
    /// Those of [`Manuscript::new`] and of reading a chapter's prose.
    pub fn from_book(book: &OpenedBook) -> Result<Self> {
        let chapters = book
            .manifest
            .chapters
            .iter()
            .map(|chapter| {
                Ok(ChapterText {
                    id: chapter.id,
                    prose: book.chapter_prose(chapter.id)?,
                })
            })
            .collect::<Result<Vec<_>>>()?;
        Self::new(chapters)
    }

    /// Build a manuscript from ordered chapters.
    ///
    /// # Errors
    /// [`Error::InvalidBook`] for an empty list or repeated IDs,
    /// [`Error::UnsupportedText`] for prose the codec cannot keep.
    pub fn new(chapters: Vec<ChapterText>) -> Result<Self> {
        let mut ids = std::collections::HashSet::new();
        if chapters.is_empty() || chapters.iter().any(|chapter| !ids.insert(chapter.id)) {
            return Err(Error::InvalidBook);
        }
        for chapter in &chapters {
            crate::markdown::encode(&chapter.prose)?;
        }
        Ok(Self { chapters })
    }

    pub fn chapters(&self) -> &[ChapterText] {
        &self.chapters
    }

    pub fn project(&self) -> Projection {
        let mut text = String::new();
        let mut spans = Vec::with_capacity(self.chapters.len());
        let mut offset = 0;
        for (index, chapter) in self.chapters.iter().enumerate() {
            if index != 0 {
                text.push('\n');
                offset += 1;
            }
            let end = offset + chapter.prose.chars().count();
            spans.push(Span {
                chapter: chapter.id,
                characters: offset..end,
            });
            text.push_str(&chapter.prose);
            offset = end;
        }
        Projection { text, spans }
    }

    /// Replace prose across a logical selection. Preserve every chapter ID,
    /// including chapters emptied by the edit. Insert into the first selected
    /// chapter. Virtual separators are not deleted or saved as prose.
    ///
    /// This is a safe interim policy, not final structural merge behavior.
    /// Return the logical caret, which remains valid after reprojection.
    ///
    /// # Errors
    /// [`Error::InvalidLocation`] for an unknown or reversed selection,
    /// [`Error::UnsupportedText`] for the replacement. Nothing changes.
    pub fn replace(
        &mut self,
        start: Position,
        end: Position,
        replacement: &str,
    ) -> Result<Position> {
        crate::markdown::encode(replacement)?;
        let (first, a) = self.resolve(start)?;
        let (last, b) = self.resolve(end)?;
        if (first, a) > (last, b) {
            return Err(Error::InvalidLocation);
        }

        if first == last {
            self.chapters[first].prose.replace_range(a..b, replacement);
        } else {
            self.chapters[first].prose.truncate(a);
            self.chapters[first].prose.push_str(replacement);
            for chapter in &mut self.chapters[first + 1..last] {
                chapter.prose.clear();
            }
            self.chapters[last].prose.drain(..b);
        }
        Ok(Position {
            chapter: start.chapter,
            offset: start.offset + replacement.chars().count(),
        })
    }

    /// Diff only content; refuse to treat structural changes as text edits.
    ///
    /// # Errors
    /// [`Error::InvalidStructuralEdit`] if chapter IDs or order differ.
    pub fn changed_chapters<'a>(&'a self, baseline: &Self) -> Result<Vec<&'a ChapterText>> {
        if self.chapters.len() != baseline.chapters.len()
            || self
                .chapters
                .iter()
                .zip(&baseline.chapters)
                .any(|(a, b)| a.id != b.id)
        {
            return Err(Error::InvalidStructuralEdit);
        }
        Ok(self
            .chapters
            .iter()
            .zip(&baseline.chapters)
            .filter_map(|(a, b)| (a.prose != b.prose).then_some(a))
            .collect())
    }

    fn resolve(&self, position: Position) -> Result<(usize, usize)> {
        let index = self
            .chapters
            .iter()
            .position(|chapter| chapter.id == position.chapter)
            .ok_or(Error::InvalidLocation)?;
        let text = &self.chapters[index].prose;
        let byte = text
            .char_indices()
            .map(|(byte, _)| byte)
            .chain(std::iter::once(text.len()))
            .nth(position.offset)
            .ok_or(Error::InvalidLocation)?;
        Ok((index, byte))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::Library;

    fn fixture(texts: &[&str]) -> Manuscript {
        Manuscript::new(
            texts
                .iter()
                .enumerate()
                .map(|(index, text)| ChapterText {
                    id: Uuid::from_u128(index as u128 + 1),
                    prose: (*text).into(),
                })
                .collect(),
        )
        .unwrap()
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
        let first = manuscript.chapters()[0].id;
        let third = manuscript.chapters()[2].id;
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
            manuscript
                .changed_chapters(&baseline)
                .unwrap()
                .iter()
                .map(|chapter| chapter.id)
                .collect::<Vec<_>>(),
            baseline.chapters()[..3]
                .iter()
                .map(|chapter| chapter.id)
                .collect::<Vec<_>>()
        );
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
    }

    #[test]
    fn insertion_at_end_of_chapter_does_not_move_next_chapter() {
        let mut manuscript = fixture(&["🌱", "second"]);
        let point = manuscript.project().position(1).unwrap();
        manuscript.replace(point, point, "È").unwrap();
        assert_eq!(manuscript.project().text, "🌱È\nsecond");
        assert_eq!(manuscript.chapters()[1].prose, "second");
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
        let changes = edited.changed_chapters(&baseline).unwrap();
        assert_eq!(changes.len(), 1);
        library
            .save_chapter(&mut book, changes[0].id, &changes[0].prose)
            .unwrap();
        let reopened = library.load(book.manifest.book.id).unwrap();
        assert_eq!(reopened.chapter_prose(first).unwrap(), "È");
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
        let mut duplicated = manuscript.chapters().to_vec();
        duplicated.push(duplicated[0].clone());
        assert!(matches!(
            Manuscript::new(duplicated),
            Err(Error::InvalidBook)
        ));
        assert!(matches!(
            manuscript.changed_chapters(&fixture(&["🌱"])),
            Err(Error::InvalidStructuralEdit)
        ));
    }
}
