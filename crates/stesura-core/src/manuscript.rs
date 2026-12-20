//! Continuous logical prose projection, independent of GTK and persistence.
//! A projected newline between chapters is virtual; it is not manuscript text.
//! The interim replacement policy preserves chapter identity and metadata.
//! Structural merge/split and recovery are separate, still-required operations.

use crate::storage::OpenedBook;
use std::io;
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
    pub fn position(&self, offset: usize) -> io::Result<Position> {
        let span = self
            .spans
            .iter()
            .find(|span| span.characters.start <= offset && offset <= span.characters.end)
            .ok_or_else(|| invalid("Offset outside manuscript"))?;
        Ok(Position {
            chapter: span.chapter,
            offset: offset - span.characters.start,
        })
    }

    pub fn offset(&self, position: Position) -> io::Result<usize> {
        let span = self
            .spans
            .iter()
            .find(|span| span.chapter == position.chapter)
            .ok_or_else(|| invalid("Unknown chapter"))?;
        if position.offset > span.characters.len() {
            return Err(invalid("Offset outside chapter"));
        }
        Ok(span.characters.start + position.offset)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Manuscript {
    chapters: Vec<ChapterText>,
}

impl Manuscript {
    pub fn from_book(book: &OpenedBook) -> io::Result<Self> {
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
            .collect::<io::Result<Vec<_>>>()?;
        Self::new(chapters)
    }

    pub fn new(chapters: Vec<ChapterText>) -> io::Result<Self> {
        let mut ids = std::collections::HashSet::new();
        if chapters.is_empty() || chapters.iter().any(|chapter| !ids.insert(chapter.id)) {
            return Err(invalid("A manuscript needs unique, ordered chapter IDs"));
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
    pub fn replace(
        &mut self,
        start: Position,
        end: Position,
        replacement: &str,
    ) -> io::Result<Position> {
        crate::markdown::encode(replacement)?;
        let (first, a) = self.resolve(start)?;
        let (last, b) = self.resolve(end)?;
        if (first, a) > (last, b) {
            return Err(invalid("Reversed manuscript selection"));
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
    pub fn changed_chapters<'a>(&'a self, baseline: &Self) -> io::Result<Vec<&'a ChapterText>> {
        if self.chapters.len() != baseline.chapters.len()
            || self
                .chapters
                .iter()
                .zip(&baseline.chapters)
                .any(|(a, b)| a.id != b.id)
        {
            return Err(invalid("Structural changes require a separate transaction"));
        }
        Ok(self
            .chapters
            .iter()
            .zip(&baseline.chapters)
            .filter_map(|(a, b)| (a.prose != b.prose).then_some(a))
            .collect())
    }

    fn resolve(&self, position: Position) -> io::Result<(usize, usize)> {
        let index = self
            .chapters
            .iter()
            .position(|chapter| chapter.id == position.chapter)
            .ok_or_else(|| invalid("Unknown chapter"))?;
        let text = &self.chapters[index].prose;
        let byte = text
            .char_indices()
            .map(|(byte, _)| byte)
            .chain(std::iter::once(text.len()))
            .nth(position.offset)
            .ok_or_else(|| invalid("Offset outside chapter"))?;
        Ok((index, byte))
    }
}

/// A bounded text-edit history. Checkpoints retain all chapter identities and
/// prose, allowing cross-chapter Undo/Redo without flattening virtual separators.
/// Structural edits deliberately remain outside this history.
#[derive(Clone, Debug)]
pub struct TextHistory {
    current: Manuscript,
    undo: Vec<Manuscript>,
    redo: Vec<Manuscript>,
}

impl TextHistory {
    pub fn new(manuscript: Manuscript) -> Self {
        Self {
            current: manuscript,
            undo: Vec::new(),
            redo: Vec::new(),
        }
    }

    pub fn manuscript(&self) -> &Manuscript {
        &self.current
    }

    /// Failed edits and edits producing no change never enter the history.
    pub fn replace(
        &mut self,
        start: Position,
        end: Position,
        replacement: &str,
    ) -> io::Result<Position> {
        let mut candidate = self.current.clone();
        let caret = candidate.replace(start, end, replacement)?;
        if candidate != self.current {
            self.undo
                .push(std::mem::replace(&mut self.current, candidate));
            self.redo.clear();
        }
        Ok(caret)
    }

    pub fn undo(&mut self) -> bool {
        if let Some(previous) = self.undo.pop() {
            self.redo
                .push(std::mem::replace(&mut self.current, previous));
            true
        } else {
            false
        }
    }

    pub fn redo(&mut self) -> bool {
        if let Some(next) = self.redo.pop() {
            self.undo.push(std::mem::replace(&mut self.current, next));
            true
        } else {
            false
        }
    }
}

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message)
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
        assert!(projection
            .position(projection.text.chars().count() + 1)
            .is_err());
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
        assert!(manuscript.replace(last, first, "x").is_err());
        assert!(manuscript.replace(first, last, "\0").is_err());
        assert!(manuscript
            .replace(
                Position {
                    chapter: first.chapter,
                    offset: 8
                },
                last,
                ""
            )
            .is_err());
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
    fn text_history_undo_redo_cross_chapter_preserves_ids_and_unicode() {
        let initial = fixture(&["È 🌱", "secondo", "terzo"]);
        let first = initial.chapters()[0].id;
        let second = initial.chapters()[1].id;
        let mut history = TextHistory::new(initial.clone());
        history
            .replace(
                Position {
                    chapter: first,
                    offset: 2,
                },
                Position {
                    chapter: second,
                    offset: 3,
                },
                "nuovo",
            )
            .unwrap();
        let edited = history.manuscript().clone();
        assert_ne!(edited, initial);
        assert!(history.undo());
        assert_eq!(history.manuscript(), &initial);
        assert!(history.redo());
        assert_eq!(history.manuscript(), &edited);
        assert_eq!(history.manuscript().chapters()[1].id, second);
    }

    #[test]
    fn text_history_invalid_noop_and_new_edit_after_undo() {
        let initial = fixture(&["uno", "due"]);
        let id = initial.chapters()[0].id;
        let at = Position {
            chapter: id,
            offset: 1,
        };
        let mut history = TextHistory::new(initial.clone());
        assert!(history.replace(at, at, "\0").is_err());
        assert!(!history.undo());
        history.replace(at, at, "").unwrap();
        assert!(!history.undo());
        history.replace(at, at, "A").unwrap();
        assert!(history.undo());
        assert_eq!(history.manuscript(), &initial);
        history.replace(at, at, "B").unwrap();
        assert!(!history.redo());
        assert!(history.undo());
        assert!(!history.undo());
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
}
