//! Deterministic long-book generator for the M6 performance measurements
//! (FR-74, NFR-01) and those of the first user test (NFR-02).
//!
//! Usage: `cargo run -p stesura-core --example long_book -- DIR [large]`
//!
//! Writes one book of 100 chapters and 150,000 words below the library root
//! `DIR`, through the public `Library` API only. `DIR` is create-only: it must
//! not exist and its parent must. On a usage problem the program prints a
//! usage line to stderr, writes nothing and exits with code 1.
//!
//! The text, the titles and the chapter order depend only on the seed
//! `0x5EED_0006`, so two runs write the same content. Book and chapter UUIDs
//! are assigned by `Library` (random v4) and differ between runs.
//!
//! With `large` the book has 200,000 words and each chapter is divided into five
//! sections, each with a sketch: 500 cards.
//!
//! Shape: chapter 0 is the only untitled chapter, chapters 50 (the middle one)
//! and 99 (the last) are empty, and every other chapter holds Unicode prose
//! that includes `È🌱` and `漢é`. This is an example, never part of the shipped
//! application binary.

use std::fs;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use stesura_core::editing_session::{EditSource, EditingSession, SketchOf, TextEdit};
use stesura_core::manuscript::{Position, SectionPlace};
use stesura_core::storage::Library;
use uuid::Uuid;

const SEED: u64 = 0x5EED_0006;
const CHAPTERS: usize = 100;
const MIDDLE_CHAPTER: usize = 50;
const TOTAL_WORDS: usize = 150_000;
const LARGE_WORDS: usize = 200_000;
const LARGE_SECTIONS: usize = 5;
const WORDS_PER_PARAGRAPH: usize = 100;
const USAGE: &str = "usage: long_book DIR [large]   (DIR must not exist; its parent must)";

/// Plain letters and two Unicode tokens; no Markdown-significant character.
const VOCABULARY: &[&str] = &[
    "alba",
    "bosco",
    "casa",
    "dono",
    "estate",
    "fiume",
    "gatto",
    "luna",
    "mare",
    "notte",
    "ombra",
    "pane",
    "quiete",
    "rosa",
    "sole",
    "terra",
    "vento",
    "zefiro",
    "the",
    "and",
    "river",
    "light",
    "garden",
    "winter",
    "silence",
    "È🌱",
    "漢é",
    "naïve",
    "façade",
    "Ångström",
];

/// Marsaglia xorshift64 (13/7/17), the same family the core test fixtures use.
struct XorShift64(u64);

impl XorShift64 {
    fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }

    fn below(&mut self, bound: usize) -> usize {
        (self.next_u64() % bound as u64) as usize
    }
}

fn is_empty_chapter(index: usize) -> bool {
    index == MIDDLE_CHAPTER || index == CHAPTERS - 1
}

/// Prose of `words` words: paragraphs of up to 100 words separated by `\n`.
/// The first two words are the Unicode tokens, so every non-empty chapter
/// carries both of them.
fn prose(rng: &mut XorShift64, words: usize) -> String {
    let mut text = String::new();
    for word_index in 0..words {
        if word_index > 0 {
            text.push(if word_index % WORDS_PER_PARAGRAPH == 0 {
                '\n'
            } else {
                ' '
            });
        }
        let word = match word_index {
            0 => "È🌱",
            1 => "漢é",
            _ => VOCABULARY[rng.below(VOCABULARY.len())],
        };
        text.push_str(word);
    }
    text
}

fn generate(root: &Path, total_words: usize) -> stesura_core::Result<usize> {
    let library = Library::open(root)?;
    let mut opened = library.create("Long book", "en")?;
    let mut rng = XorShift64(SEED);

    // The words are spread over the non-empty chapters; the remainder goes one
    // word each to the first chapters, so the total is exact.
    let filled = (0..CHAPTERS)
        .filter(|index| !is_empty_chapter(*index))
        .count();
    let base = total_words / filled;
    let extra = total_words % filled;
    let mut written = 0;
    let mut filled_so_far = 0;
    for index in 0..CHAPTERS {
        let words = if is_empty_chapter(index) {
            0
        } else {
            filled_so_far += 1;
            base + usize::from(filled_so_far <= extra)
        };
        let text = prose(&mut rng, words);
        written += words;
        if index == 0 {
            // `create` made the first chapter: it stays untitled.
            let first = opened.manifest.chapters[0].id;
            library.save_chapter(&mut opened, first, &text)?;
            continue;
        }
        let title = format!("Chapter {}", index + 1);
        library.append_chapter(&mut opened, Some(&title), &text)?;
    }
    Ok(written)
}

/// The edit that puts `text` in place of `range` of `chapter`.
fn pasted(chapter: Uuid, range: Range<usize>, text: &str) -> TextEdit<'_> {
    TextEdit {
        start: Position {
            chapter,
            offset: range.start,
        },
        end: Position {
            chapter,
            offset: range.end,
        },
        text,
        source: EditSource::Paste,
    }
}

/// Divides each chapter of the only book into sections and gives each a sketch.
fn divide(root: &Path) -> stesura_core::Result<usize> {
    let library = Library::open(root)?;
    let book = library.list()?.books[0].manifest.book.id;
    let mut session = EditingSession::open(library, book)?;
    let chapters: Vec<_> = session.manuscript().chapters().to_vec();
    let mut cards = 0;
    for chapter in chapters {
        let text = chapter.body().visible_text();
        let paragraphs: Vec<&str> = text.split('\n').collect();
        let part = |index: usize| {
            let at = |index: usize| paragraphs.len() * index / LARGE_SECTIONS;
            paragraphs[at(index)..at(index + 1)].join("\n")
        };
        let _ = session.replace(pasted(chapter.id(), 0..text.chars().count(), &part(0)))?;
        // The first section of a chapter with text is there already.
        for index in usize::from(!text.is_empty())..LARGE_SECTIONS {
            let _ = session.insert_section(SectionPlace {
                chapter: chapter.id(),
                index,
            })?;
        }
        let outline = session.manuscript().outline_of(chapter.id());
        let sections = outline.as_ref().map_or(0, |chapter| chapter.parts);
        let listed = outline.map_or_else(Vec::new, |chapter| chapter.sections);
        // From the last, so that the places before stay valid. The first part of the
        // text is there already.
        for section in listed.iter().rev().filter(|s| s.place.index > 0) {
            let text = part(section.place.index);
            let start = section.start;
            let _ = session.replace(pasted(chapter.id(), start..start, &text))?;
        }
        for index in 0..sections {
            let place = SectionPlace {
                chapter: chapter.id(),
                index,
            };
            let sketch = format!("What happens in part {} of this chapter.", index + 1);
            session.write_sketch(SketchOf::Section(place), &sketch)?;
        }
        cards += sections;
    }
    session
        .flush_and_wait()
        .map_err(|failure| std::io::Error::other(format!("{failure:?}")))?;
    Ok(cards)
}

fn main() -> ExitCode {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let (dir, large) = match args.as_slice() {
        [dir] => (dir, false),
        [dir, size] if size == "large" => (dir, true),
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::from(1);
        }
    };
    let root = PathBuf::from(dir);
    // `create_dir` fails when `DIR` exists or its parent does not, before
    // anything is written.
    if fs::create_dir(&root).is_err() {
        eprintln!("{USAGE}");
        return ExitCode::from(1);
    }
    let total_words = if large { LARGE_WORDS } else { TOTAL_WORDS };
    let written = generate(&root, total_words)
        .and_then(|words| Ok((words, if large { divide(&root)? } else { 0 })));
    match written {
        Ok((words, cards)) => {
            println!(
                "wrote {CHAPTERS} chapters, {words} words, {cards} cards to {}",
                root.display()
            );
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("long_book: {error}");
            ExitCode::from(2)
        }
    }
}
