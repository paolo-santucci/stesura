//! Performance and memory checks for the Markdown codec and the document model
//! on a synthetic 100-chapter, 150,000-word book (NFR-03, NFR-04).
//!
//! The wall-clock bound is asserted only in release builds, where it is
//! meaningful. A debug build still runs every test, prints the measured time and
//! asserts the round trip, so nothing is skipped. Measured numbers are printed
//! with `cargo test --release -p stesura-core performance -- --nocapture`.

use crate::document::model::{Block, ChapterDocument, Inline};
use crate::document::BookDocument;
use crate::markdown::{parse_chapter, serialise_chapter};
use crate::testing::XorShift64;
use std::collections::HashSet;
use std::mem::size_of;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use uuid::Uuid;

const CHAPTERS: usize = 100;
const WORDS_PER_CHAPTER: usize = 1_500;
const WORDS_PER_PARAGRAPH: usize = 100;
/// One word in this many opens an emphasised run, a realistic density for prose.
const EMPHASIS_EVERY: usize = 60;
const FIXTURE_SEED: u64 = 0x05EE_D015_0000;
/// NFR-03: parse plus serialise of the whole fixture, release builds only.
const TIME_BOUND: Duration = Duration::from_millis(500);
/// NFR-04: model memory against the pre-M4 plain-text representation.
const MEMORY_RATIO_BOUND: f64 = 1.5;
/// Timed repetitions in release builds; the fastest one is asserted so that a
/// scheduler hiccup on a shared machine does not fail a correct build.
const RELEASE_RUNS: usize = 3;

/// Words with accents, an astral character and Markdown-significant punctuation,
/// so that escaping and multi-byte scalars are exercised.
const VOCABULARY: &[&str] = &[
    "the", "river", "è", "l’alba", "silence", "walked", "città", "e", "light", "over", "roof",
    "più", "snow", "memory", "à", "night", "caffè", "stone", "again", "wind", "🌱", "quiet",
    "rain", "perché", "window", "slowly", "dream", "harbour", "fog", "street", "(late)", "1.",
];

/// The source text of one chapter: paragraphs separated by a blank line, a
/// final newline, and a deterministic sprinkling of emphasised runs.
fn chapter_source(rng: &mut XorShift64) -> String {
    let mut source = String::new();
    for word_index in 0..WORDS_PER_CHAPTER {
        if word_index % WORDS_PER_PARAGRAPH == 0 && word_index != 0 {
            source.push_str("\n\n");
        } else if word_index != 0 {
            source.push(' ');
        }
        let word = VOCABULARY[rng.below(VOCABULARY.len())];
        let emphasised = word_index % EMPHASIS_EVERY == EMPHASIS_EVERY - 1;
        let at_paragraph_start = word_index % WORDS_PER_PARAGRAPH == 0;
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

/// The fixture as Markdown sources, in book order.
fn fixture_sources() -> Vec<String> {
    let mut rng = XorShift64::new(FIXTURE_SEED);
    (0..CHAPTERS).map(|_| chapter_source(&mut rng)).collect()
}

fn parse_book(sources: &[String]) -> BookDocument {
    let chapters = sources
        .iter()
        .map(|source| parse_chapter(Uuid::new_v4(), Some("Chapter".to_owned()), source))
        .collect();
    BookDocument::new(chapters, Vec::new(), Vec::new(), Vec::new())
        .expect("synthetic chapters have distinct ids and no identifiers")
}

/// Serialises every chapter, counting each call in `counter`.
fn serialise_counted(chapter: &ChapterDocument, counter: &AtomicUsize) -> String {
    counter.fetch_add(1, Ordering::Relaxed);
    serialise_chapter(chapter)
}

/// Fastest of `runs` parse-plus-serialise passes, with the last book and output.
fn time_round_trip(sources: &[String], runs: usize) -> (Duration, Vec<String>) {
    let mut best = Duration::MAX;
    let mut output = Vec::new();
    for _ in 0..runs {
        let started = Instant::now();
        let book = parse_book(sources);
        output = book.chapters().map(serialise_chapter).collect();
        best = best.min(started.elapsed());
    }
    (best, output)
}

/// Lower-bound heap-plus-inline size of one inline node and its children.
/// Capacity is not observable through the public API, so string lengths stand in.
fn inline_size(inline: &Inline) -> usize {
    let own = size_of::<Inline>();
    match inline {
        Inline::Text(text) => own + text.len(),
        Inline::Marked(_, children) => own + children.iter().map(inline_size).sum::<usize>(),
        Inline::Unknown(unknown) => own + unknown.raw().len(),
        Inline::Placeholder(_) | Inline::Anchor(_) => own,
    }
}

/// Lower-bound retained size of one chapter allocation (the `Arc` payload).
fn chapter_size(chapter: &ChapterDocument) -> usize {
    let mut size = size_of::<ChapterDocument>() + chapter.title().map_or(0, str::len);
    for block in chapter.body().blocks() {
        size += size_of::<Block>();
        match block {
            Block::Paragraph(paragraph) => {
                size += paragraph.content().iter().map(inline_size).sum::<usize>();
            }
            Block::Unknown(unknown) => size += unknown.raw().len(),
            Block::SceneBreak(_) => {}
        }
    }
    size
}

/// Retained size of a set of books: each shared chapter allocation counts once,
/// and every book pays for its own chapter-pointer vector.
fn retained_size(books: &[&BookDocument]) -> usize {
    let mut counted: HashSet<usize> = HashSet::new();
    let mut size = 0;
    for book in books {
        size +=
            size_of::<BookDocument>() + book.chapters().count() * size_of::<Arc<ChapterDocument>>();
        for chapter in book.chapters() {
            let address = std::ptr::from_ref(chapter) as usize;
            if counted.insert(address) {
                // `Arc` keeps a strong and a weak counter in front of the payload.
                size += 2 * size_of::<usize>() + chapter_size(chapter);
            }
        }
    }
    size
}

/// Size of the pre-M4 representation: one decoded `String` per chapter.
fn string_baseline(book: &BookDocument) -> usize {
    book.chapters()
        .map(|chapter| size_of::<String>() + chapter.body().visible_text().len())
        .sum()
}

fn word_count(sources: &[String]) -> usize {
    sources
        .iter()
        .map(|source| source.split_whitespace().count())
        .sum()
}

#[test]
fn fixture_has_100_chapters_and_150k_words() {
    let sources = fixture_sources();
    assert_eq!(sources.len(), 100);
    assert_eq!(word_count(&sources), 150_000);
}

#[test]
fn parse_serialise_150k_words_under_500ms() {
    let sources = fixture_sources();
    let runs = if cfg!(debug_assertions) {
        1
    } else {
        RELEASE_RUNS
    };
    let (best, output) = time_round_trip(&sources, runs);
    println!(
        "parse+serialise 150k words: {best:?} (best of {runs}, debug_assertions={})",
        cfg!(debug_assertions)
    );
    assert_eq!(output, sources);
    if !cfg!(debug_assertions) {
        assert!(best < TIME_BOUND, "{best:?} exceeds {TIME_BOUND:?}");
    }
}

#[test]
fn clone_memory_at_most_1_5x_string_baseline() {
    let book = parse_book(&fixture_sources());
    let clone = book.clone();
    let baseline = string_baseline(&book);
    let alone = retained_size(&[&book]);
    let with_clone = retained_size(&[&book, &clone]);
    println!(
        "string baseline {baseline} B; model {alone} B ({:.3}x); model plus clone {with_clone} B ({:.3}x)",
        alone as f64 / baseline as f64,
        with_clone as f64 / baseline as f64
    );
    assert!((with_clone as f64) <= MEMORY_RATIO_BOUND * baseline as f64);
}

#[test]
fn edit_one_chapter_shares_99_of_100_arcs() {
    let book = parse_book(&fixture_sources());
    let mut edited = book.clone();
    let id = book.chapters().nth(40).expect("chapter 40 exists").id();
    edited
        .chapter_mut(id)
        .expect("the chapter id is in the book")
        .replace(0..0, "Edit. ")
        .expect("inserting plain text at the start is valid");
    let shared = book
        .chapters()
        .zip(edited.chapters())
        .filter(|(before, after)| std::ptr::eq(*before, *after))
        .count();
    println!("shared chapter allocations after one edit: {shared} of {CHAPTERS}");
    assert_eq!(shared, 99);
}

#[test]
fn unchanged_chapters_cause_zero_reencodes() {
    let book = parse_book(&fixture_sources());
    let counter = AtomicUsize::new(0);
    let cached: Vec<String> = book
        .chapters()
        .map(|chapter| serialise_counted(chapter, &counter))
        .collect();
    assert_eq!(counter.load(Ordering::Relaxed), CHAPTERS);

    let mut edited = book.clone();
    let id = book.chapters().nth(7).expect("chapter 7 exists").id();
    edited
        .chapter_mut(id)
        .expect("the chapter id is in the book")
        .replace(0..0, "Edit. ")
        .expect("inserting plain text at the start is valid");

    counter.store(0, Ordering::Relaxed);
    let saved: Vec<String> = book
        .chapters()
        .zip(edited.chapters())
        .zip(&cached)
        .map(|((before, after), previous)| {
            if std::ptr::eq(before, after) {
                previous.clone()
            } else {
                serialise_counted(after, &counter)
            }
        })
        .collect();
    assert_eq!(counter.load(Ordering::Relaxed), 1);
    let full: Vec<String> = edited.chapters().map(serialise_chapter).collect();
    assert_eq!(saved, full);
}
