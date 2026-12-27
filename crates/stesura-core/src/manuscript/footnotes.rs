//! The footnotes of the whole book, numbered in reading order (NOT-03).

use super::{Manuscript, Position};
use crate::document::{FootnoteWords, PlacedFootnote};
use uuid::Uuid;

/// A footnote and the number the reader sees. The number is counted here each time
/// and is written nowhere.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Footnote {
    /// Its number in the book, from 1.
    pub number: usize,
    /// Where its one scalar stands. It has no other identity.
    pub at: Position,
    /// Its words.
    pub words: FootnoteWords,
}

impl Manuscript {
    /// Every footnote of the book, in reading order. The numbers go through the
    /// chapters: they do not start again in each one.
    #[must_use]
    pub fn footnotes(&self) -> Vec<Footnote> {
        let chapters = self.chapters().iter();
        let placed = chapters.flat_map(|chapter| {
            let id = chapter.id();
            let footnotes = chapter.footnotes().into_iter();
            footnotes.map(move |footnote| (id, footnote))
        });
        placed
            .enumerate()
            .map(
                |(index, (chapter, PlacedFootnote { offset, words }))| Footnote {
                    number: index + 1,
                    at: Position { chapter, offset },
                    words,
                },
            )
            .collect()
    }

    /// The footnotes of `chapter`, numbered as in the book.
    #[must_use]
    pub fn chapter_footnotes(&self, chapter: Uuid) -> Vec<Footnote> {
        let mut footnotes = self.footnotes();
        footnotes.retain(|footnote| footnote.at.chapter == chapter);
        footnotes
    }

    /// The footnote whose scalar stands at `at`.
    #[must_use]
    pub fn footnote_at(&self, at: Position) -> Option<Footnote> {
        let mut footnotes = self.footnotes().into_iter();
        footnotes.find(|footnote| footnote.at == at)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::markdown::parse_chapter;

    #[test]
    fn the_numbers_go_through_the_book_in_reading_order() {
        let ids = [Uuid::from_u128(9), Uuid::from_u128(1)];
        let book = Manuscript::new(vec![
            parse_chapter(ids[0], None, "a^[uno] b *c^[due]*\n\n| d^[tre]"),
            parse_chapter(ids[1], None, "^[quattro] e"),
        ])
        .unwrap();
        let seen: Vec<_> = book
            .footnotes()
            .into_iter()
            .map(|note| (note.number, note.at.offset, note.words.text()))
            .collect();
        let expected = [
            (1, 1, "uno"),
            (2, 6, "due"),
            (3, 9, "tre"),
            (4, 0, "quattro"),
        ];
        let expected = expected.map(|(number, at, words)| (number, at, words.to_owned()));
        assert_eq!(seen, expected);
        assert_eq!(book.chapter_footnotes(ids[1])[0].number, 4);
        let at = |offset| Position {
            chapter: ids[0],
            offset,
        };
        assert_eq!(book.footnote_at(at(6)).unwrap().number, 2);
        assert_eq!(book.footnote_at(at(5)), None);
    }
}
