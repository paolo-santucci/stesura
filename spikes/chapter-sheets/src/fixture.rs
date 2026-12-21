//! Deterministic synthetic book for experiment (a).
//!
//! The book has 100 chapters and exactly 150,000 whitespace-separated words.
//! Chapter 37 and the last chapter (numbers are 1-based) are empty. Titles are
//! kept beside the chapters and never appear in the prose, because the sheet
//! view draws them as overlays outside the text buffer. The generator is a
//! seeded xorshift64, so the crate needs no `rand` dependency.

use stesura_core::manuscript::Manuscript;
use stesura_core::markdown::parse_chapter;
use uuid::Uuid;

/// One chapter's identity and prose, as the fixture generates it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChapterText {
    pub id: Uuid,
    pub prose: String,
}

/// Builds the core `Manuscript` from fixture chapters through the public
/// Markdown parser, so every experiment still reads the real projection.
///
/// # Errors
/// [`stesura_core::Error::InvalidBook`] for an empty list or repeated IDs.
pub fn manuscript(chapters: &[ChapterText]) -> stesura_core::Result<Manuscript> {
    Manuscript::new(
        chapters
            .iter()
            .map(|chapter| parse_chapter(chapter.id, None, &chapter.prose))
            .collect(),
    )
}

/// Number of chapters in the fixture.
pub const CHAPTER_COUNT: usize = 100;
/// Exact word count over all chapters (words split on whitespace).
pub const WORD_COUNT: usize = 150_000;
/// 1-based number of the empty chapter between two non-empty ones.
pub const EMPTY_MIDDLE_CHAPTER: usize = 37;
/// 1-based number of the empty trailing chapter.
pub const EMPTY_TRAILING_CHAPTER: usize = CHAPTER_COUNT;

const WORDS_PER_PARAGRAPH: usize = 120;

const VOCABULARY: [&str; 40] = [
    "la",
    "città",
    "dorme",
    "sotto",
    "una",
    "luna",
    "più",
    "pallida",
    "perché",
    "l’età",
    "non",
    "cambia",
    "il",
    "silenzio",
    "dell’alba",
    "così",
    "lontano",
    "«davvero»",
    "nell’ombra",
    "di",
    "un",
    "giardino",
    "e",
    "già",
    "è",
    "tardi",
    "ma",
    "forse",
    "ancora",
    "c’è",
    "tempo",
    "per",
    "ricominciare",
    "quel",
    "viaggio",
    "perciò",
    "andò",
    "via",
    "senza",
    "voltarsi",
];

const TITLE_NOUNS: [&str; 8] = [
    "Fiore", "Città", "Perché", "Virtù", "Caffè", "Realtà", "Libertà", "Metà",
];

/// A book whose chapters feed `Manuscript::new` and whose titles stay outside it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FixtureBook {
    pub chapters: Vec<ChapterText>,
    pub titles: Vec<String>,
}

struct XorShift64(u64);

impl XorShift64 {
    /// A zero state would stay zero forever, so the seed is mixed with a constant.
    fn new(seed: u64) -> Self {
        let state = seed ^ 0x9E37_79B9_7F4A_7C15;
        Self(if state == 0 {
            0x9E37_79B9_7F4A_7C15
        } else {
            state
        })
    }

    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
}

/// Builds the fixture book for a seed.
///
/// Deterministic: the same seed yields byte-identical chapters, titles and
/// chapter IDs. The 150,000 words are spread over the 98 non-empty chapters
/// (the first 60 of them carry one extra word).
pub fn book(seed: u64) -> FixtureBook {
    let mut rng = XorShift64::new(seed);
    let non_empty = CHAPTER_COUNT - 2;
    let base_words = WORD_COUNT / non_empty;
    let extra_words = WORD_COUNT % non_empty;

    let mut chapters = Vec::with_capacity(CHAPTER_COUNT);
    let mut titles = Vec::with_capacity(CHAPTER_COUNT);
    let mut non_empty_seen = 0;
    for index in 0..CHAPTER_COUNT {
        let number = index + 1;
        let id = Uuid::from_u128((u128::from(rng.next()) << 64) | u128::from(rng.next()));
        let is_empty = number == EMPTY_MIDDLE_CHAPTER || number == EMPTY_TRAILING_CHAPTER;
        let prose = if is_empty {
            String::new()
        } else {
            let count = base_words + usize::from(non_empty_seen < extra_words);
            non_empty_seen += 1;
            prose_of(&mut rng, count)
        };
        let noun = TITLE_NOUNS[(rng.next() % TITLE_NOUNS.len() as u64) as usize];
        titles.push(format!("Capitolo {number}: «{noun} è l’età» 🌱"));
        chapters.push(ChapterText { id, prose });
    }
    FixtureBook { chapters, titles }
}

/// `count` words in paragraphs of at most 120 words, separated by one blank line.
fn prose_of(rng: &mut XorShift64, count: usize) -> String {
    let mut prose = String::new();
    for written in 0..count {
        if written > 0 {
            prose.push_str(if written % WORDS_PER_PARAGRAPH == 0 {
                "\n\n"
            } else {
                " "
            });
        }
        prose.push_str(VOCABULARY[(rng.next() % VOCABULARY.len() as u64) as usize]);
    }
    prose
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(prose: &str) -> usize {
        prose.split_whitespace().count()
    }

    #[test]
    fn seed_one_has_100_chapters_and_exactly_150_000_words() {
        let book = book(1);
        assert_eq!(book.chapters.len(), 100);
        assert_eq!(book.titles.len(), 100);
        let total: usize = book.chapters.iter().map(|c| words(&c.prose)).sum();
        assert_eq!(total, 150_000);
    }

    #[test]
    fn chapter_37_and_the_last_chapter_are_empty_and_the_rest_are_not() {
        let book = book(1);
        for (index, chapter) in book.chapters.iter().enumerate() {
            let number = index + 1;
            let expected_empty = number == 37 || number == 100;
            assert_eq!(chapter.prose.is_empty(), expected_empty, "chapter {number}");
        }
    }

    #[test]
    fn manuscript_accepts_the_fixture_chapters() {
        let book = book(1);
        assert!(manuscript(&book.chapters).is_ok());
    }

    #[test]
    fn every_title_has_accents_guillemets_and_seedling_and_stays_out_of_the_prose() {
        let book = book(1);
        for title in &book.titles {
            assert!(title.contains('à') || title.contains('è'), "{title}");
            assert!(title.contains('«') && title.contains('»'), "{title}");
            assert!(title.contains('🌱'), "{title}");
            for chapter in &book.chapters {
                assert!(!chapter.prose.contains(title.as_str()));
                assert!(!chapter.prose.contains("Capitolo"));
                assert!(!chapter.prose.contains('🌱'));
            }
        }
    }

    #[test]
    fn same_seed_is_identical_and_different_seeds_differ() {
        assert_eq!(book(7), book(7));
        assert_ne!(book(1).chapters, book(2).chapters);
    }

    #[test]
    fn seed_zero_still_produces_a_full_book() {
        let total: usize = book(0).chapters.iter().map(|c| words(&c.prose)).sum();
        assert_eq!(total, 150_000);
    }
}
