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

/// The source text of one chapter of the rich fixture: the same words, with one
/// of every node kind spread through the chapter in its canonical spelling. The
/// chapter opens with a section marker; every fifth paragraph is followed by a
/// stanza and every seventh by a break with its marker. `serial` makes every
/// anchor, placeholder and marker identifier unique in the book.
fn rich_chapter_source(rng: &mut XorShift64, serial: &mut u128) -> String {
    let mut next_uuid = || {
        *serial += 1;
        Uuid::from_u128(*serial).hyphenated().to_string()
    };
    let mut source = format!("[]{{#s-{}}}\n\n", next_uuid());
    let mut paragraph = 0;
    for word_index in 0..WORDS_PER_CHAPTER {
        let at_paragraph_start = word_index % WORDS_PER_PARAGRAPH == 0;
        if at_paragraph_start && word_index != 0 {
            source.push_str("\n\n");
            paragraph += 1;
            if paragraph % 5 == 1 {
                source.push_str("| the river walked\n| over the roof\n\n");
            }
            if paragraph % 7 == 3 {
                source.push_str(&format!("***\n\n[]{{#s-{}}}\n\n", next_uuid()));
            }
        } else if word_index != 0 {
            source.push(' ');
        }
        // A digit-dot word would read as a list marker at the start of a block.
        let drawn = VOCABULARY[rng.below(VOCABULARY.len())];
        let word = if drawn == "1." { "one" } else { drawn };
        match word_index % 310 {
            _ if word_index % 60 == 59 => source.push_str(&format!("*{word}*")),
            _ if word_index % 90 == 44 => source.push_str(&format!("**{word}**")),
            _ if word_index % 130 == 64 => source.push_str(&format!("~~{word}~~")),
            _ if word_index % 170 == 84 => source.push_str(&format!("[{word}]{{.underline}}")),
            _ if word_index % 210 == 104 => source.push_str(&format!("[{word}]{{.dialogue}}")),
            _ if word_index % 250 == 124 => {
                source.push_str(&format!("{word} []{{#a-{}}}", next_uuid()))
            }
            154 => source.push_str(&format!("[{word}]{{#p-{} .placeholder}}", next_uuid())),
            _ => source.push_str(word),
        }
    }
    source.push('\n');
    source
}

/// The rich fixture as Markdown sources, in book order.
fn rich_fixture_sources() -> Vec<String> {
    let mut rng = XorShift64::new(FIXTURE_SEED);
    let mut serial = 0;
    (0..CHAPTERS)
        .map(|_| rich_chapter_source(&mut rng, &mut serial))
        .collect()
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
        Inline::Span(attributes, children) => {
            own + attributes.as_str().len() + children.iter().map(inline_size).sum::<usize>()
        }
        Inline::Unknown(unknown) => own + unknown.raw().len(),
        Inline::Placeholder { reminder, .. } => own + reminder.len(),
        Inline::Anchor(_) => own,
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
            Block::Verse(verse) => {
                size += verse
                    .lines()
                    .iter()
                    .flat_map(|line| line.iter().map(inline_size))
                    .sum::<usize>();
            }
            Block::Unknown(unknown) => size += unknown.raw().len(),
            Block::SectionBreak(_) => {}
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

/// Counts the nodes of every kind the fixture holds, unknown nodes included.
fn count_unknown_nodes(chapter: &ChapterDocument) -> usize {
    fn in_inlines(content: &[Inline]) -> usize {
        content
            .iter()
            .map(|inline| match inline {
                Inline::Unknown(_) => 1,
                Inline::Marked(_, children) | Inline::Span(_, children) => in_inlines(children),
                Inline::Text(_) | Inline::Placeholder { .. } | Inline::Anchor(_) => 0,
            })
            .sum()
    }
    chapter
        .body()
        .blocks()
        .iter()
        .map(|block| match block {
            Block::Unknown(_) => 1,
            Block::Paragraph(paragraph) => in_inlines(paragraph.content()),
            Block::Verse(verse) => verse.lines().iter().map(|line| in_inlines(line)).sum(),
            Block::SectionBreak(_) => 0,
        })
        .sum()
}

#[test]
fn rich_fixture_holds_every_node_kind_and_no_unknown_node() {
    let sources = rich_fixture_sources();
    let book = parse_book(&sources);
    let joined = sources.concat();
    for spelling in [
        "**",
        "~~",
        "{.underline}",
        "{.dialogue}",
        "{#a-",
        ".placeholder}",
        "\n| ",
        "\n***\n",
    ] {
        assert!(
            joined.contains(spelling),
            "the fixture never holds {spelling:?}"
        );
    }
    assert!(sources.iter().all(|source| source.starts_with("[]{#s-")));
    assert_eq!(book.chapters().map(count_unknown_nodes).sum::<usize>(), 0);
}

#[test]
fn rich_fixture_round_trips_byte_for_byte_within_500ms_in_release() {
    let sources = rich_fixture_sources();
    let runs = if cfg!(debug_assertions) {
        1
    } else {
        RELEASE_RUNS
    };
    let (best, output) = time_round_trip(&sources, runs);
    println!(
        "rich parse+serialise {} words: {best:?} (best of {runs}, debug_assertions={})",
        word_count(&sources),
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
