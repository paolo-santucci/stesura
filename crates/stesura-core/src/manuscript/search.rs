//! Finding text in a manuscript (FIND-01).
//!
//! A search compares *folded* text: canonically decomposed, so a letter typed
//! with a combining accent equals the precomposed one, without the soft hyphens
//! nobody sees, and in one case unless the writer asked to match it. Every folded
//! scalar remembers the scalar it comes from, so a [`Hit`] is always a range of
//! whole scalars of the text as it is stored.
//!
//! A hit never crosses a paragraph, a line of a stanza or a chapter: the scalar
//! between two of them is a line feed, which no query may hold. Titles are
//! searched too, but only to be found: nothing here replaces one.

use super::words::is_joining_mark;
use super::{Manuscript, Position};
use crate::document::model::ChapterDocument;
use std::ops::Range;
use unicode_normalization::char::{decompose_canonical, is_combining_mark};
use uuid::Uuid;

/// How a query is compared with the text.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SearchOptions {
    /// Capitals and small letters differ.
    pub match_case: bool,
    /// The hit may not be a part of a longer word.
    pub whole_words: bool,
}

/// What to look for, prepared once and compared with every chapter.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Query {
    needle: Vec<char>,
    options: SearchOptions,
}

/// Where in its chapter a hit is, in Unicode scalars.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HitPlace {
    /// A range of the chapter's title.
    Title(Range<usize>),
    /// A range of the chapter's visible text.
    Text(Range<usize>),
}

/// One occurrence of a query; never empty.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hit {
    pub chapter: Uuid,
    pub place: HitPlace,
}

impl Query {
    /// Prepares `text` as it was typed. A straight apostrophe or quotation mark
    /// also stands for the curved ones, and a space for the non-breaking ones; the
    /// typographic characters stand only for themselves.
    ///
    /// An empty text, and one holding a line feed or the U+FFFC of an atomic
    /// object, finds nothing.
    #[must_use]
    pub fn new(text: &str, options: SearchOptions) -> Self {
        let folded = Folded::new(text, options.match_case);
        let searchable = !text.contains(['\n', '\u{FFFC}']);
        Self {
            needle: if searchable {
                folded.scalars
            } else {
                Vec::new()
            },
            options,
        }
    }

    /// The occurrences in `text`, from the left and without overlaps.
    fn ranges(&self, text: &str) -> Vec<Range<usize>> {
        let mut ranges = Vec::new();
        let length = self.needle.len();
        if length == 0 {
            return ranges;
        }
        let folded = Folded::new(text, self.options.match_case);
        let mut start = 0;
        // Every place the needle fits is tried once; a hit moves the search
        // behind itself, so two hits never share a letter.
        while start + length <= folded.scalars.len() {
            let end = start + length;
            if self.fits(&folded.scalars[start..end]) && self.is_whole(&folded, start..end) {
                ranges.push(folded.sources[start]..folded.sources[end - 1] + 1);
                start = end;
            } else {
                start += 1;
            }
        }
        ranges
    }

    /// Whether the scalars read as the needle.
    fn fits(&self, scalars: &[char]) -> bool {
        let mut pairs = self.needle.iter().zip(scalars);
        pairs.all(|(&asked, &there)| asked == there || stands_for(asked, there))
    }

    /// Whether `range` cuts no letter in two and, when asked, no word.
    fn is_whole(&self, folded: &Folded, range: Range<usize>) -> bool {
        let before = range.start.checked_sub(1);
        let after = Some(range.end).filter(|&after| after < folded.scalars.len());
        let same_source = |one: usize, two: usize| folded.sources[one] == folded.sources[two];
        let cuts_letter = before.is_some_and(|before| same_source(before, range.start))
            || after.is_some_and(|after| {
                same_source(after, range.end - 1) || is_combining_mark(folded.scalars[after])
            });
        if cuts_letter || !self.options.whole_words {
            return !cuts_letter;
        }
        let joined = |one: usize, two: usize| {
            continues_word(folded.scalars[one]) && continues_word(folded.scalars[two])
        };
        !before.is_some_and(|before| joined(before, range.start))
            && !after.is_some_and(|after| joined(range.end - 1, after))
    }
}

impl Manuscript {
    /// Every hit of `query` in reading order: the title of a chapter, then its
    /// text, then the next chapter.
    #[must_use]
    pub fn find(&self, query: &Query) -> Vec<Hit> {
        let mut hits = Vec::new();
        for chapter in self.chapters() {
            hits.extend(chapter_hits(chapter, query));
        }
        hits
    }

    /// The number in `hits` of the first hit that starts at `from` or after it,
    /// or of the first of all when none does. `None` only without hits.
    #[must_use]
    pub fn next_hit(&self, hits: &[Hit], from: Position) -> Option<usize> {
        let from = self.reading_place(from.chapter, Some(from.offset));
        let next = hits.iter().position(|hit| self.place_of(hit) >= from);
        next.or((!hits.is_empty()).then_some(0))
    }

    /// The number in `hits` of the last hit that starts before `from`, or of the
    /// last of all when none does. `None` only without hits.
    #[must_use]
    pub fn previous_hit(&self, hits: &[Hit], from: Position) -> Option<usize> {
        let from = self.reading_place(from.chapter, Some(from.offset));
        let previous = hits.iter().rposition(|hit| self.place_of(hit) < from);
        previous.or(hits.len().checked_sub(1))
    }

    /// Where a hit starts, in an order that is the reading order.
    fn place_of(&self, hit: &Hit) -> (usize, Option<usize>) {
        match &hit.place {
            HitPlace::Title(_) => self.reading_place(hit.chapter, None),
            HitPlace::Text(range) => self.reading_place(hit.chapter, Some(range.start)),
        }
    }

    /// The number of a chapter with an offset in its text; its title, without
    /// one, comes first. A chapter the book does not hold comes last.
    fn reading_place(&self, chapter: Uuid, offset: Option<usize>) -> (usize, Option<usize>) {
        let chapters = self.chapters();
        let index = chapters.iter().position(|known| known.id() == chapter);
        (index.unwrap_or(chapters.len()), offset)
    }
}

/// Whether a scalar typed in a query also finds `there`.
fn stands_for(asked: char, there: char) -> bool {
    match asked {
        '\'' => matches!(there, '’' | '‘' | 'ʼ'),
        '"' => matches!(there, '“' | '”' | '„'),
        ' ' => matches!(there, '\u{A0}' | '\u{202F}'),
        _ => false,
    }
}

/// Whether a scalar is a part of a word, as [`super::count_words`] sees words.
fn continues_word(scalar: char) -> bool {
    scalar.is_alphanumeric() || is_joining_mark(scalar)
}

/// The hits of one chapter: its title first.
pub(crate) fn chapter_hits(chapter: &ChapterDocument, query: &Query) -> Vec<Hit> {
    let title = query.ranges(chapter.title().unwrap_or_default());
    let text = query.ranges(&chapter.body().visible_text());
    let places = title
        .into_iter()
        .map(HitPlace::Title)
        .chain(text.into_iter().map(HitPlace::Text));
    places
        .map(|place| Hit {
            chapter: chapter.id(),
            place,
        })
        .collect()
}

/// Text prepared for comparison.
struct Folded {
    scalars: Vec<char>,
    /// For each folded scalar, the scalar of the text it comes from.
    sources: Vec<usize>,
}

impl Folded {
    fn new(text: &str, match_case: bool) -> Self {
        let mut folded = Self {
            scalars: Vec::with_capacity(text.len()),
            sources: Vec::with_capacity(text.len()),
        };
        for (source, scalar) in text.chars().enumerate() {
            if scalar == SOFT_HYPHEN {
                continue;
            }
            decompose_canonical(scalar, |part| {
                if match_case {
                    folded.push(part, source);
                    return;
                }
                // Through the capital, so that ß meets SS and ς meets σ.
                for capital in part.to_uppercase() {
                    for small in capital.to_lowercase() {
                        folded.push(small, source);
                    }
                }
            });
        }
        folded
    }

    fn push(&mut self, scalar: char, source: usize) {
        self.scalars.push(scalar);
        self.sources.push(source);
    }
}

const SOFT_HYPHEN: char = '\u{AD}';

#[cfg(test)]
mod tests {
    use super::*;
    use crate::markdown::parse_chapter;

    const PLAIN: SearchOptions = SearchOptions {
        match_case: false,
        whole_words: false,
    };
    const CASE: SearchOptions = SearchOptions {
        match_case: true,
        whole_words: false,
    };
    const WORDS: SearchOptions = SearchOptions {
        match_case: false,
        whole_words: true,
    };

    /// The start and the end of each hit.
    fn found(text: &str, query: &str, options: SearchOptions) -> Vec<(usize, usize)> {
        let ranges = Query::new(query, options).ranges(text);
        ranges.iter().map(|hit| (hit.start, hit.end)).collect()
    }

    fn id(n: u128) -> Uuid {
        Uuid::from_u128(n)
    }

    fn book(chapters: &[(Option<&str>, &str)]) -> Manuscript {
        let chapters = (1..).zip(chapters).map(|(number, (title, text))| {
            parse_chapter(id(number), title.map(str::to_owned), text)
        });
        Manuscript::new(chapters.collect()).expect("synthetic book")
    }

    fn text(chapter: u128, range: Range<usize>) -> Hit {
        Hit {
            chapter: id(chapter),
            place: HitPlace::Text(range),
        }
    }

    fn title(chapter: u128, range: Range<usize>) -> Hit {
        Hit {
            chapter: id(chapter),
            place: HitPlace::Title(range),
        }
    }

    fn at(chapter: u128, offset: usize) -> Position {
        Position {
            chapter: id(chapter),
            offset,
        }
    }

    #[test]
    fn hits_are_scalar_ranges_from_the_left_without_overlaps() {
        assert_eq!(found("🌱 lume, lume", "lume", PLAIN), [(2, 6), (8, 12)]);
        assert_eq!(found("aaaaa", "aa", PLAIN), [(0, 2), (2, 4)]);
        assert_eq!(found("lume", "lumen", PLAIN), []);
    }

    #[test]
    fn case_counts_only_when_asked() {
        assert_eq!(found("Lume È LUME", "lume", PLAIN), [(0, 4), (7, 11)]);
        assert_eq!(found("Lume È LUME", "è", PLAIN), [(5, 6)]);
        assert_eq!(found("Lume lume", "lume", CASE), [(5, 9)]);
        assert_eq!(found("STRASSE Straße", "straße", PLAIN), [(0, 7), (8, 14)]);
        assert_eq!(found("ΟΔΟΣ", "οδος", PLAIN), [(0, 4)]);
    }

    #[test]
    fn composed_and_decomposed_letters_are_the_same_and_accents_count() {
        assert_eq!(found("perche\u{301} no", "perché", PLAIN), [(0, 7)]);
        assert_eq!(found("perché no", "perche\u{301}", CASE), [(0, 6)]);
        // A plain letter is not the accented one, in either spelling.
        assert_eq!(found("perché", "perche", PLAIN), []);
        assert_eq!(found("perche\u{301}", "perche", PLAIN), []);
        // Half of a letter is no hit either.
        assert_eq!(found("ß", "s", PLAIN), []);
    }

    #[test]
    fn a_soft_hyphen_is_not_seen_and_stays_in_the_range() {
        assert_eq!(found("un ami\u{AD}co qui", "amico", PLAIN), [(3, 9)]);
        assert_eq!(found("amico", "ami\u{AD}co", PLAIN), [(0, 5)]);
    }

    #[test]
    fn a_straight_quote_finds_the_curved_ones_and_not_the_reverse() {
        assert_eq!(
            found("l’amico l'amico", "l'amico", PLAIN),
            [(0, 7), (8, 15)]
        );
        assert_eq!(found("l’amico l'amico", "l’amico", PLAIN), [(0, 7)]);
        assert_eq!(found("“Sì”, disse", "\"sì\"", PLAIN), [(0, 4)]);
        assert_eq!(
            found("30\u{A0}km e 30\u{202F}km", "30 km", PLAIN),
            [(0, 5), (8, 13)]
        );
    }

    #[test]
    fn a_whole_word_is_no_part_of_a_longer_one() {
        assert_eq!(
            found("lume allume lumen lume.", "lume", WORDS),
            [(0, 4), (18, 22)]
        );
        assert_eq!(found("l'amico", "amico", WORDS), [(2, 7)]);
        assert_eq!(found("dopo l'amico", "l'", WORDS), [(5, 7)]);
        assert_eq!(found("3 lumi, 33 lumi", "3 lumi", WORDS), [(0, 6)]);
        // After a part of a word was refused the search goes on inside it.
        assert_eq!(found("aba ba", "ba", WORDS), [(4, 6)]);
        // Punctuation has no word to be a part of.
        assert_eq!(found("no, no...sì", "...", WORDS), [(6, 9)]);
    }

    #[test]
    fn a_query_without_text_or_with_a_line_feed_or_an_object_finds_nothing() {
        for query in ["", "\u{AD}", "a\nb", "\u{FFFC}"] {
            assert_eq!(found("a\nb\u{FFFC}", query, PLAIN), [], "{query:?}");
        }
    }

    #[test]
    fn a_book_is_searched_in_reading_order_titles_first_and_never_across() {
        let book = book(&[
            (Some("Il lume"), "Un lume\n\n*lu***me** e lume"),
            (None, "lu"),
            (Some("Lume"), "me"),
        ]);
        assert_eq!(
            book.find(&Query::new("lume", PLAIN)),
            [
                title(1, 3..7),
                text(1, 3..7),
                text(1, 8..12),
                text(1, 15..19),
                title(3, 0..4),
            ]
        );
    }

    #[test]
    fn the_next_hit_starts_at_the_place_or_after_and_wraps() {
        let book = book(&[(None, "lume lume"), (Some("Lume"), "lume")]);
        let hits = book.find(&Query::new("lume", PLAIN));
        assert_eq!(hits.len(), 4);
        assert_eq!(book.next_hit(&hits, at(1, 0)), Some(0));
        assert_eq!(book.next_hit(&hits, at(1, 1)), Some(1));
        assert_eq!(book.next_hit(&hits, at(1, 6)), Some(2));
        // The title stands above the first letter of its chapter.
        assert_eq!(book.next_hit(&hits, at(2, 0)), Some(3));
        assert_eq!(book.next_hit(&hits, at(2, 1)), Some(0));
        assert_eq!(book.next_hit(&[], at(1, 0)), None);
    }

    #[test]
    fn the_previous_hit_starts_before_the_place_and_wraps() {
        let book = book(&[(None, "lume lume"), (Some("Lume"), "lume")]);
        let hits = book.find(&Query::new("lume", PLAIN));
        assert_eq!(book.previous_hit(&hits, at(1, 5)), Some(0));
        assert_eq!(book.previous_hit(&hits, at(1, 0)), Some(3));
        assert_eq!(book.previous_hit(&hits, at(2, 0)), Some(2));
        assert_eq!(book.previous_hit(&[], at(1, 0)), None);
    }
}
