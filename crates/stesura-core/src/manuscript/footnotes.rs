//! The footnotes of the whole book, numbered in reading order (NOT-03).

use super::ChapterDocument;
use super::{Manuscript, Position};
use crate::document::{FootnoteWords, PlacedFootnote};
use std::sync::Arc;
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

/// The footnotes of the book, kept between two readings: [`FootnoteIndex::follow`]
/// reads again only the chapters that changed, so it can run after every key.
#[derive(Clone, Debug, Default)]
pub struct FootnoteIndex {
    /// Each chapter as it was read, in book order, with its footnotes.
    chapters: Vec<(Arc<ChapterDocument>, Vec<PlacedFootnote>)>,
}

impl FootnoteIndex {
    /// Takes the footnotes of `book` as it is now.
    pub fn follow(&mut self, book: &Manuscript) {
        let mut known: Vec<Option<_>> = self.chapters.drain(..).map(Some).collect();
        // Chapters keep their order but for the ones that moved, so the search
        // almost always ends at the place it starts from.
        for (index, chapter) in book.chapters().iter().enumerate() {
            let same = |slot: &Option<(Arc<ChapterDocument>, _)>| {
                slot.as_ref()
                    .is_some_and(|(read, _)| Arc::ptr_eq(read, chapter))
            };
            let place = match known.get(index) {
                Some(slot) if same(slot) => Some(index),
                _ => known.iter().position(same),
            };
            let kept = place.and_then(|place| known[place].take());
            self.chapters
                .push(kept.unwrap_or_else(|| (Arc::clone(chapter), chapter.footnotes())));
        }
    }

    /// Every footnote, in reading order. The numbers go through the chapters: they
    /// do not start again in each one.
    #[must_use]
    pub fn footnotes(&self) -> Vec<Footnote> {
        let placed = self.chapters.iter().flat_map(|(chapter, footnotes)| {
            let id = chapter.id();
            footnotes.iter().map(move |footnote| (id, footnote))
        });
        placed
            .enumerate()
            .map(|(index, (chapter, footnote))| Footnote {
                number: index + 1,
                at: Position {
                    chapter,
                    offset: footnote.offset,
                },
                words: footnote.words.clone(),
            })
            .collect()
    }
}

impl Manuscript {
    /// Every footnote of the book, in reading order, numbered as in
    /// [`FootnoteIndex::footnotes`].
    #[must_use]
    pub fn footnotes(&self) -> Vec<Footnote> {
        let mut index = FootnoteIndex::default();
        index.follow(self);
        index.footnotes()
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

    #[test]
    fn the_index_follows_an_edit_and_a_new_order() {
        let ids = [Uuid::from_u128(9), Uuid::from_u128(1)];
        let first = parse_chapter(ids[0], None, "a^[uno]");
        let second = parse_chapter(ids[1], None, "b^[due]");
        let mut index = FootnoteIndex::default();
        for chapters in [
            vec![first.clone(), second.clone()],
            vec![second.clone(), first.clone()],
            vec![parse_chapter(ids[1], None, "b"), first],
            vec![second],
        ] {
            let book = Manuscript::new(chapters).unwrap();
            index.follow(&book);
            assert_eq!(index.footnotes(), book.footnotes());
        }
        assert_eq!(index.footnotes().len(), 1);
    }
}
