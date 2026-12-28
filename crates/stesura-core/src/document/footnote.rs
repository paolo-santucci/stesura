//! Footnotes in the text of a chapter: listing, inserting and rewording.
//!
//! A footnote is one atomic inline that holds its words (NOT-03), so it moves with
//! the text around it and removing it is an edit over its one scalar. It has no
//! identity of its own: it is named by where it stands.

use super::atomic::text_items;
use super::edit::{
    build_inlines, flatten, kind_block, locate_block, split_items, Atom, Enclosing, Item, Wrapper,
};
use super::format::renested;
use super::model::{ChapterDocument, Inline, Mark};
use crate::{Error, Result};

/// A run of the words of a footnote that carry the same marks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FootnoteRun {
    /// The words; never empty in what the book returns.
    pub text: String,
    /// Their marks, each once.
    pub marks: Vec<Mark>,
}

/// The words of a footnote, as runs. Empty for a footnote without words.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FootnoteWords(pub Vec<FootnoteRun>);

impl FootnoteWords {
    /// Words without marks.
    #[must_use]
    pub fn plain(text: &str) -> Self {
        Self(vec![FootnoteRun {
            text: text.to_owned(),
            marks: Vec::new(),
        }])
    }

    /// Whether there is nothing to read in the footnote.
    #[must_use]
    pub fn is_blank(&self) -> bool {
        self.0.iter().all(|run| run.text.trim().is_empty())
    }

    /// The words without their marks.
    #[must_use]
    pub fn text(&self) -> String {
        self.0.iter().map(|run| run.text.as_str()).collect()
    }

    fn of(content: &[Inline]) -> Self {
        let mut items = Vec::new();
        flatten(content, &mut Vec::new(), &mut items);
        let mut runs: Vec<FootnoteRun> = Vec::new();
        for item in items {
            let Atom::Char(letter) = item.atom else {
                continue;
            };
            let mut marks: Vec<Mark> = Vec::new();
            for mark in [Mark::Strong, Mark::Emphasis, Mark::Underline, Mark::Strike] {
                let carries = |enclosing: &Enclosing| enclosing.wrapper == Wrapper::Mark(mark);
                if item.marks.iter().any(carries) {
                    marks.push(mark);
                }
            }
            match runs.last_mut() {
                Some(last) if last.marks == marks => last.text.push(letter),
                _ => runs.push(FootnoteRun {
                    text: letter.into(),
                    marks,
                }),
            }
        }
        Self(runs)
    }

    /// The words as the content of a footnote: one line, without white space at its
    /// ends. Any white space or control character is a space, and U+FFFC is left out,
    /// because the words are typed or pasted by the author.
    pub(super) fn content(&self) -> Vec<Inline> {
        let mut items: Vec<Item> = Vec::new();
        for run in &self.0 {
            let enclosing = |mark: &Mark| Enclosing {
                wrapper: Wrapper::Mark(*mark),
                node: 0,
            };
            let marks: Vec<Enclosing> = run.marks.iter().map(enclosing).collect();
            let letters = run.text.chars().filter(|letter| *letter != '\u{FFFC}');
            items.extend(letters.map(|letter| Item {
                marks: marks.clone(),
                atom: Atom::Char(if letter.is_control() { ' ' } else { letter }),
            }));
        }
        let is_space =
            |item: &Item| matches!(item.atom, Atom::Char(letter) if letter.is_whitespace());
        while items.last().is_some_and(is_space) {
            items.pop();
        }
        let start = items.iter().take_while(|item| is_space(item)).count();
        items.drain(..start);
        build_inlines(renested(items), 0)
    }
}

/// One footnote as it stands in the text of a chapter.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PlacedFootnote {
    /// Offset of its scalar in the visible text of the chapter.
    pub(crate) offset: usize,
    pub(crate) words: FootnoteWords,
}

impl ChapterDocument {
    /// This chapter with a footnote inserted at `offset`.
    ///
    /// # Errors
    ///
    /// As `with_atom_at`: [`Error::InvalidLocation`] past the end of the text,
    /// [`Error::ProtectedContent`] where no text can stand.
    pub(crate) fn with_footnote_at(&self, offset: usize, words: &FootnoteWords) -> Result<Self> {
        self.with_atom_at(offset, Atom::Footnote(words.content()))
    }

    /// This chapter with the words of the footnote at `offset` set to `words`.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidLocation`]: no footnote stands at `offset`.
    pub(crate) fn with_footnote_words(&self, offset: usize, words: &FootnoteWords) -> Result<Self> {
        let blocks = self.body().blocks();
        let (index, rel) = locate_block(blocks, offset)?;
        let (kind, items) = text_items(&blocks[index]).map_err(|_| Error::InvalidLocation)?;
        let (mut items, mut tail) = split_items(items, rel).map_err(|_| Error::InvalidLocation)?;
        let Some(Item {
            atom: Atom::Footnote(content),
            ..
        }) = tail.first_mut()
        else {
            return Err(Error::InvalidLocation);
        };
        *content = words.content();
        items.extend(tail);
        let mut next = blocks.to_vec();
        next[index] = kind_block(kind, items)?;
        self.with_blocks(next)
    }

    /// The footnotes of the chapter in reading order.
    pub(crate) fn footnotes(&self) -> Vec<PlacedFootnote> {
        let atoms = self.body().atomic_inlines().into_iter();
        atoms
            .filter_map(|(offset, inline)| match inline {
                Inline::Footnote(content) => Some(PlacedFootnote {
                    offset,
                    words: FootnoteWords::of(content),
                }),
                _ => None,
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::markdown::{parse_chapter, serialise_chapter};
    use uuid::Uuid;

    fn chapter(source: &str) -> ChapterDocument {
        parse_chapter(Uuid::from_u128(1), None, source)
    }

    fn run(text: &str, marks: &[Mark]) -> FootnoteRun {
        FootnoteRun {
            text: text.to_owned(),
            marks: marks.to_vec(),
        }
    }

    #[test]
    fn insert_list_reword_and_remove_give_the_text_back() {
        for (source, offset) in [
            ("uno due", 3),
            ("uno due", 0),
            ("uno due", 7),
            ("", 0),
            ("un *corsivo lungo* qui", 6),
            ("a\n\n***\n\nb", 4),
            ("| verso uno\n| verso due", 14),
            ("a (b) c", 2),
            ("[tutta]{.flush}", 0),
        ] {
            let before = chapter(source);
            let with = before
                .with_footnote_at(offset, &FootnoteWords::default())
                .unwrap();
            let words = FootnoteWords(vec![
                run("Vedi [1], ", &[]),
                run("ivi", &[Mark::Emphasis]),
                run(".", &[]),
            ]);
            let reworded = with.with_footnote_words(offset, &words).unwrap();
            let found = reworded.footnotes();
            assert_eq!(found, [PlacedFootnote { offset, words }], "{source}");
            // What is stored reads back as the same document.
            let stored = serialise_chapter(&reworded);
            assert!(stored.contains("^[Vedi \\[1\\], *ivi*.]"), "{stored}");
            assert_eq!(chapter(&stored).body(), reworded.body());
            let mut without = reworded;
            without.replace(offset..offset + 1, "").unwrap();
            assert_eq!(serialise_chapter(&without), source);
        }
    }

    #[test]
    fn the_words_are_one_line_with_every_mark() {
        let words = FootnoteWords(vec![
            run(" \nuna\n", &[Mark::Strong]),
            run("due\u{FFFC}", &[Mark::Emphasis, Mark::Strong]),
            run(" \t", &[]),
        ]);
        let with = chapter("a").with_footnote_at(1, &words).unwrap();
        assert_eq!(serialise_chapter(&with), "a^[**una *due***]");
        assert!(!with.footnotes()[0].words.is_blank());
        assert!(FootnoteWords::plain(" ").is_blank());
    }

    #[test]
    fn a_footnote_needs_text_around_it() {
        let doc = chapter("a\n\n***\n\nb `x` c");
        let none = FootnoteWords::default();
        for offset in [2, 3, 7] {
            let refused = doc.with_footnote_at(offset, &none);
            assert!(matches!(refused, Err(Error::ProtectedContent)), "{offset}");
        }
        for offset in [0, 2, 99] {
            let refused = doc.with_footnote_words(offset, &none);
            assert!(matches!(refused, Err(Error::InvalidLocation)), "{offset}");
        }
    }

    /// The source of a footnote ends in `]`, which would join what follows it.
    #[test]
    fn what_follows_a_footnote_never_joins_it() {
        let words = FootnoteWords::plain("n");
        for (source, offset, expected) in [
            ("a(b)", 1, "a^[n]\\(b)"),
            ("a{b}", 1, "a^[n]\\{b}"),
            ("a[b]{.underline}", 1, "a[^[n]b]{.underline}"),
            ("a[b]{.x}", 1, "a[^[n]b]{.x}"),
            ("a[[b]{.underline}]{.x}", 1, "a[[^[n]b]{.underline}]{.x}"),
        ] {
            let with = chapter(source).with_footnote_at(offset, &words).unwrap();
            assert_eq!(serialise_chapter(&with), expected);
            assert_eq!(chapter(expected).body(), with.body());
        }
        // Deleting the space between the two takes the footnote in.
        let mut apart = chapter("a^[n]^[m] [b]{.underline}");
        apart.replace(3..4, "").unwrap();
        assert_eq!(serialise_chapter(&apart), "a[^[n]^[m]b]{.underline}");
    }
}
