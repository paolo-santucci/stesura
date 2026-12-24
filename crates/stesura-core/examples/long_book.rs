//! Deterministic long-book generator for the M6 performance measurements
//! (FR-74, NFR-01).
//!
//! Usage: `cargo run -p stesura-core --example long_book -- DIR`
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
//! Shape: chapter 0 is the only untitled chapter, chapters 50 (the middle one)
//! and 99 (the last) are empty, and every other chapter holds Unicode prose
//! that includes `È🌱` and `漢é`. This is an example, never part of the shipped
//! application binary.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use stesura_core::storage::Library;

const SEED: u64 = 0x5EED_0006;
const CHAPTERS: usize = 100;
const MIDDLE_CHAPTER: usize = 50;
const TOTAL_WORDS: usize = 150_000;
const WORDS_PER_PARAGRAPH: usize = 100;
const USAGE: &str = "usage: long_book DIR   (DIR must not exist; its parent must)";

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

fn generate(root: &Path) -> stesura_core::Result<usize> {
    let library = Library::open(root)?;
    let mut opened = library.create("Long book", "en")?;
    let mut rng = XorShift64(SEED);

    // The words are spread over the non-empty chapters; the remainder goes one
    // word each to the first chapters, so the total is exact.
    let filled = (0..CHAPTERS)
        .filter(|index| !is_empty_chapter(*index))
        .count();
    let base = TOTAL_WORDS / filled;
    let extra = TOTAL_WORDS % filled;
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

fn main() -> ExitCode {
    let mut args = std::env::args_os().skip(1);
    let (Some(dir), None) = (args.next(), args.next()) else {
        eprintln!("{USAGE}");
        return ExitCode::from(1);
    };
    let root = PathBuf::from(dir);
    // `create_dir` fails when `DIR` exists or its parent does not, before
    // anything is written.
    if fs::create_dir(&root).is_err() {
        eprintln!("{USAGE}");
        return ExitCode::from(1);
    }
    match generate(&root) {
        Ok(words) => {
            println!(
                "wrote {CHAPTERS} chapters, {words} words to {}",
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
