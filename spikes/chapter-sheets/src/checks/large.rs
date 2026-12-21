//! Check `large` (A-LARGE, FR-07): the 150,000-word, 100-chapter fixture loads,
//! the scripted scroll of the `scroll` check holds on it, and the buffer equals
//! the manuscript projection. The record carries the build profile; evidence
//! for the acceptance criterion must come from a release build (NFR-01).
//!
//! The boundary-edit part of FR-07 belongs to the `boundary` check and is not
//! repeated here.

use std::time::Instant;

use super::scroll::{scripted, Fault};
use super::{alignment_record, finish, open_fixture, summarize, EvidenceRecord, Metric};
use stesura_chapter_sheets_spike::fixture::{CHAPTER_COUNT, WORD_COUNT};

const WINDOW: (i32, i32) = (1000, 800);

/// Runs the scenario once and returns its record.
pub fn evaluate() -> EvidenceRecord {
    let started = Instant::now();
    let (harness, book) = match open_fixture(WINDOW.0, WINDOW.1, false) {
        Ok(opened) => opened,
        Err(error) => return EvidenceRecord::failed("A-LARGE", error),
    };
    let load_ms = started.elapsed().as_millis() as u64;
    let words: usize = book
        .chapters
        .iter()
        .map(|c| c.prose.split_whitespace().count())
        .sum();
    let summary = summarize(&scripted(&harness, &book.chapters, Fault::None));
    let size_ok = words == WORD_COUNT && book.chapters.len() == CHAPTER_COUNT;
    let own = vec![
        ("words", Metric::Int(words as u64)),
        ("chapters", Metric::Int(book.chapters.len() as u64)),
        ("load_ms", Metric::Int(load_ms)),
    ];
    let record = alignment_record("A-LARGE", &harness, &book.chapters, &summary, own, size_ok);
    harness.close();
    record
}

/// `--check large`.
pub fn run() -> i32 {
    finish(&[evaluate()])
}
