//! Seeded book fixtures of the sizes used by the performance budgets.
//!
//! [`generate`] builds synthetic prose chapters from a [`FixtureSpec`]. The
//! same spec always gives the same text, and the generator refuses to return a
//! book whose chapter or word count differs from the spec, so a budget is never
//! measured against a silently smaller fixture. Synthetic data only.

use super::XorShift64;

/// Words per paragraph; paragraphs are separated by one blank line.
pub(crate) const WORDS_PER_PARAGRAPH: usize = 100;
/// One word in this many opens an emphasised run, a realistic density for prose.
const EMPHASIS_EVERY: usize = 60;
/// Seed shared by the named sizes, so the NFR-01 text is the one the Markdown
/// performance checks have always measured.
const NAMED_SIZE_SEED: u64 = 0x05EE_D015_0000;

/// Words with accents, an astral character and Markdown-significant punctuation,
/// so that escaping and multi-byte scalars are exercised.
pub(crate) const VOCABULARY: &[&str] = &[
    "the", "river", "è", "l’alba", "silence", "walked", "città", "e", "light", "over", "roof",
    "più", "snow", "memory", "à", "night", "caffè", "stone", "again", "wind", "🌱", "quiet",
    "rain", "perché", "window", "slowly", "dream", "harbour", "fog", "street", "(late)", "1.",
];

/// Shape of a generated book.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct FixtureSpec {
    /// Number of chapters; at least one.
    pub(crate) chapters: usize,
    /// Whitespace-separated words in every chapter; at least one.
    pub(crate) words_per_chapter: usize,
    /// Seed of the pseudo-random word choice.
    pub(crate) seed: u64,
}

/// NFR-01: 100 chapters, 150,000 words.
pub(crate) const NFR_01: FixtureSpec = FixtureSpec {
    chapters: 100,
    words_per_chapter: 1_500,
    seed: NAMED_SIZE_SEED,
};

/// NFR-02 and NFR-03: 100 chapters, 200,000 words. The 500-card part of the
/// parent NFR-02 does not exist in the core (OQ-M5-10).
pub(crate) const NFR_02: FixtureSpec = FixtureSpec {
    chapters: 100,
    words_per_chapter: 2_000,
    seed: NAMED_SIZE_SEED,
};

/// The generated book does not have the size its spec asked for.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum FixtureMismatch {
    /// The spec asks for no chapter or for chapters without words.
    Empty,
    /// The generated chapter count differs from the spec.
    Chapters { expected: usize, actual: usize },
    /// The generated word count differs from the spec.
    Words { expected: usize, actual: usize },
}

/// The Markdown source of one generated chapter.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct ChapterText(String);

impl ChapterText {
    /// The chapter source: paragraphs separated by a blank line, with a final
    /// newline.
    pub(crate) fn source(&self) -> &str {
        &self.0
    }

    /// Consumes the chapter and returns its source.
    pub(crate) fn into_source(self) -> String {
        self.0
    }
}

/// Generates the chapters described by `spec`, in book order.
///
/// # Errors
///
/// [`FixtureMismatch::Empty`] when the spec has no chapter or no word, and
/// [`FixtureMismatch::Chapters`] or [`FixtureMismatch::Words`] when the
/// generated counts differ from the spec.
pub(crate) fn generate(spec: FixtureSpec) -> Result<Vec<ChapterText>, FixtureMismatch> {
    if spec.chapters == 0 || spec.words_per_chapter == 0 {
        return Err(FixtureMismatch::Empty);
    }
    let mut rng = XorShift64::new(spec.seed);
    let chapters: Vec<ChapterText> = (0..spec.chapters)
        .map(|_| ChapterText(chapter_source(&mut rng, spec.words_per_chapter)))
        .collect();
    if chapters.len() != spec.chapters {
        return Err(FixtureMismatch::Chapters {
            expected: spec.chapters,
            actual: chapters.len(),
        });
    }
    let expected = spec.chapters * spec.words_per_chapter;
    // Emphasis markers touch their word, so splitting on whitespace counts each
    // generated word exactly once.
    let actual: usize = chapters
        .iter()
        .map(|chapter| chapter.0.split_whitespace().count())
        .sum();
    if actual != expected {
        return Err(FixtureMismatch::Words { expected, actual });
    }
    Ok(chapters)
}

/// The source text of one chapter: paragraphs separated by a blank line, a
/// final newline, and a deterministic sprinkling of emphasised runs.
fn chapter_source(rng: &mut XorShift64, words: usize) -> String {
    let mut source = String::new();
    for word_index in 0..words {
        let at_paragraph_start = word_index % WORDS_PER_PARAGRAPH == 0;
        if at_paragraph_start && word_index != 0 {
            source.push_str("\n\n");
        } else if word_index != 0 {
            source.push(' ');
        }
        let word = VOCABULARY[rng.below(VOCABULARY.len())];
        let emphasised = word_index % EMPHASIS_EVERY == EMPHASIS_EVERY - 1;
        // A digit-dot word at a paragraph start would read as a list marker.
        let word = if at_paragraph_start && word == "1." {
            "one"
        } else {
            word
        };
        if emphasised {
            source.push('*');
            source.push_str(word);
            source.push('*');
        } else {
            source.push_str(word);
        }
    }
    source.push('\n');
    source
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(chapters: &[ChapterText]) -> usize {
        chapters
            .iter()
            .map(|chapter| chapter.source().split_whitespace().count())
            .sum()
    }

    #[test]
    fn same_spec_generates_identical_chapters() {
        let spec = FixtureSpec {
            chapters: 100,
            words_per_chapter: 1_500,
            seed: 7,
        };
        assert_eq!(generate(spec).unwrap(), generate(spec).unwrap());
    }

    #[test]
    fn different_seeds_generate_different_chapters() {
        let spec = FixtureSpec {
            chapters: 3,
            words_per_chapter: 200,
            seed: 7,
        };
        let other = FixtureSpec { seed: 8, ..spec };
        assert_ne!(generate(spec).unwrap(), generate(other).unwrap());
    }

    #[test]
    fn nfr_01_size_has_100_chapters_and_150k_words() {
        let chapters = generate(NFR_01).unwrap();
        assert_eq!((chapters.len(), words(&chapters)), (100, 150_000));
    }

    #[test]
    fn nfr_02_size_has_100_chapters_and_200k_words() {
        let chapters = generate(NFR_02).unwrap();
        assert_eq!((chapters.len(), words(&chapters)), (100, 200_000));
    }

    #[test]
    fn spec_without_words_is_a_mismatch() {
        let spec = FixtureSpec {
            chapters: 3,
            words_per_chapter: 0,
            seed: 7,
        };
        assert_eq!(generate(spec), Err(FixtureMismatch::Empty));
    }

    #[test]
    fn spec_without_chapters_is_a_mismatch() {
        let spec = FixtureSpec {
            chapters: 0,
            words_per_chapter: 10,
            seed: 7,
        };
        assert_eq!(generate(spec), Err(FixtureMismatch::Empty));
    }
}
