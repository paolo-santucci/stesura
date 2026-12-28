//! The text of a book as the Vim keys read it: characters, lines, words, sentences.
//!
//! A line is what ends at a line feed: a paragraph, a line of verse or of a box, a
//! scene break. Prose wraps, so a line of Vim is a paragraph of the book.
//! Every place is a character of the whole book, as in the projection of a
//! [`Manuscript`](crate::manuscript::Manuscript).

use crate::sentence::sentence_at;
use std::ops::Range;
use unicode_normalization::char::is_combining_mark;

const JOINER: char = '\u{200D}';

/// The text the keys work on. Cheap to copy: it borrows everything.
#[derive(Clone, Copy, Debug)]
pub struct Text<'a> {
    characters: &'a [char],
    chapters: &'a [usize],
    language: &'a str,
}

/// What a character is for the motions by word.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Class {
    Blank,
    Word,
    Mark,
}

fn class(c: char) -> Class {
    if c.is_whitespace() {
        Class::Blank
    } else if c.is_alphanumeric() || c == '_' || is_extension(c) {
        Class::Word
    } else {
        Class::Mark
    }
}

/// Whether `c` belongs to the letter or the picture before it, so that a caret never
/// stands in front of it: accents, variation selectors, skin tones and joiners.
fn is_extension(c: char) -> bool {
    is_combining_mark(c)
        || matches!(c, JOINER | '\u{FE00}'..='\u{FE0F}' | '\u{1F3FB}'..='\u{1F3FF}')
}

impl<'a> Text<'a> {
    /// `characters` is the projected text of the book, `chapters` where each chapter
    /// starts in it, in order, and `language` the tag of the book's language.
    #[must_use]
    pub fn new(characters: &'a [char], chapters: &'a [usize], language: &'a str) -> Self {
        Self {
            characters,
            chapters,
            language,
        }
    }

    pub(super) fn len(self) -> usize {
        self.characters.len()
    }

    /// Whether a line ends at `at`.
    pub(super) fn ends_line(self, at: usize) -> bool {
        self.characters.get(at).is_none_or(|c| *c == '\n')
    }

    /// The line that holds `at`, without its line feed.
    pub(super) fn line(self, at: usize) -> Range<usize> {
        let at = at.min(self.len());
        let start = self.characters[..at].iter().rposition(|c| *c == '\n');
        let end = self.characters[at..].iter().position(|c| *c == '\n');
        start.map_or(0, |feed| feed + 1)..end.map_or(self.len(), |feed| at + feed)
    }

    /// The line `count` lines below the one of `at`, or the last one.
    pub(super) fn line_below(self, at: usize, count: usize) -> Range<usize> {
        let mut line = self.line(at);
        for _ in 0..count {
            if line.end == self.len() {
                break;
            }
            line = self.line(line.end + 1);
        }
        line
    }

    /// The line `count` lines above the one of `at`, or the first one.
    pub(super) fn line_above(self, at: usize, count: usize) -> Range<usize> {
        let mut line = self.line(at);
        for _ in 0..count {
            if line.start == 0 {
                break;
            }
            line = self.line(line.start - 1);
        }
        line
    }

    /// The first character of the line of `at` that is not a space, or its end.
    pub(super) fn first_letter(self, at: usize) -> usize {
        let line = self.line(at);
        let mut own = line.clone();
        own.find(|at| !self.characters[*at].is_whitespace())
            .unwrap_or(line.end)
    }

    /// The end of the character at `at`, with everything that belongs to it.
    pub(super) fn after(self, at: usize) -> usize {
        let mut end = (at + 1).min(self.len());
        // A joiner takes the picture after it too.
        while end < self.len()
            && (is_extension(self.characters[end])
                || self.characters[end - 1] == JOINER && self.characters[end] != '\n')
        {
            end += 1;
        }
        end
    }

    /// The start of the character before `at`.
    pub(super) fn before(self, at: usize) -> usize {
        let mut start = at.saturating_sub(1);
        while start > 0
            && self.characters[start - 1] != '\n'
            && (is_extension(self.characters[start]) || self.characters[start - 1] == JOINER)
        {
            start -= 1;
        }
        start
    }

    /// Where a caret that stands on a character can stand nearest to `at`: the end of
    /// a line is only for an empty one.
    pub(super) fn on_a_character(self, at: usize) -> usize {
        let at = at.min(self.len());
        if self.ends_line(at) && self.line(at).start < at {
            self.before(at)
        } else {
            at
        }
    }

    /// The start of the next word. An empty line counts as a word.
    pub(super) fn word_after(self, at: usize) -> usize {
        let Some(own) = self.characters.get(at).copied().map(class) else {
            return at;
        };
        let mut next = at;
        while own != Class::Blank && self.is_class(next, own) {
            next += 1;
        }
        while self.is_class(next, Class::Blank) && !(next > at && self.is_empty_line(next)) {
            next += 1;
        }
        next
    }

    /// The start of the word before `at`, or of the one that holds it.
    pub(super) fn word_before(self, at: usize) -> usize {
        let mut start = at.min(self.len());
        while start > 0 && class(self.characters[start - 1]) == Class::Blank {
            start -= 1;
            if self.is_empty_line(start) {
                return start;
            }
        }
        let own = start.checked_sub(1).map(|at| class(self.characters[at]));
        while start > 0 && Some(class(self.characters[start - 1])) == own {
            start -= 1;
        }
        start
    }

    /// The last character of the word after `at`, or of the one that holds it and
    /// goes on.
    pub(super) fn word_end(self, at: usize) -> usize {
        let mut end = self.after(at);
        while self.is_class(end, Class::Blank) {
            end += 1;
        }
        let Some(own) = self.characters.get(end).copied().map(class) else {
            return self.on_a_character(self.len());
        };
        while self.is_class(end + 1, own) {
            end += 1;
        }
        // The last character starts where its accents do not.
        self.before(end + 1)
    }

    /// The start of the sentence after the one of `at`.
    pub(super) fn sentence_after(self, at: usize) -> usize {
        let line = self.line(at);
        let own = self.sentence(at);
        if own.end < line.end {
            return own.end;
        }
        self.filled_line_after(line.end)
            .map_or(self.len(), |line| line.start)
    }

    /// The start of the sentence of `at`, or of the one before when `at` is there.
    pub(super) fn sentence_before(self, at: usize) -> usize {
        let own = self.sentence(at);
        if own.start < at {
            return own.start;
        }
        if self.line(at).start < at {
            return self.sentence(at - 1).start;
        }
        self.filled_line_before(at)
            .map_or(0, |line| self.sentence(line.end - 1).start)
    }

    /// The start of the next paragraph that holds text.
    pub(super) fn paragraph_after(self, at: usize) -> usize {
        self.filled_line_after(self.line(at).end)
            .map_or(self.len(), |line| line.start)
    }

    /// The start of the paragraph of `at`, or of the one before when `at` is there.
    pub(super) fn paragraph_before(self, at: usize) -> usize {
        let own = self.line(at);
        if own.start < at {
            return own.start;
        }
        self.filled_line_before(at).map_or(0, |line| line.start)
    }

    /// The start of the chapter after the one of `at`, or the end of the book.
    pub(super) fn chapter_after(self, at: usize) -> usize {
        let next = self.chapters.partition_point(|start| *start <= at);
        self.chapters.get(next).copied().unwrap_or(self.len())
    }

    /// The start of the chapter of `at`, or of the one before when `at` is there.
    pub(super) fn chapter_before(self, at: usize) -> usize {
        let next = self.chapters.partition_point(|start| *start < at);
        next.checked_sub(1).map_or(0, |own| self.chapters[own])
    }

    /// Whether a chapter starts at `at`.
    pub(super) fn starts_chapter(self, at: usize) -> bool {
        at == 0 || self.chapters.binary_search(&at).is_ok()
    }

    /// Whether the chapter of the line that ends at `end` ends there too.
    pub(super) fn ends_chapter(self, end: usize) -> bool {
        end == self.len() || self.starts_chapter(end + 1)
    }

    /// The characters in `range`, for the counts of the state machine.
    pub(super) fn slice(self, range: Range<usize>) -> &'a [char] {
        &self.characters[range]
    }

    fn is_class(self, at: usize, wanted: Class) -> bool {
        self.characters.get(at).is_some_and(|c| class(*c) == wanted)
    }

    fn is_empty_line(self, at: usize) -> bool {
        self.ends_line(at) && (at == 0 || self.characters[at - 1] == '\n')
    }

    fn sentence(self, at: usize) -> Range<usize> {
        let line = self.line(at);
        let words: String = self.characters[line.clone()].iter().collect();
        let own = sentence_at(&words, at - line.start, self.language);
        line.start + own.start..line.start + own.end
    }

    /// The first line that is not empty after the one that ends at `end`.
    fn filled_line_after(self, end: usize) -> Option<Range<usize>> {
        let next = self.characters.get(end..)?.iter();
        let start = end + next.take_while(|c| **c == '\n').count();
        (start < self.len()).then(|| self.line(start))
    }

    /// The last line that is not empty before the one that starts at `start`.
    fn filled_line_before(self, start: usize) -> Option<Range<usize>> {
        let last = self.characters[..start].iter().rposition(|c| *c != '\n')?;
        Some(self.line(last))
    }
}
