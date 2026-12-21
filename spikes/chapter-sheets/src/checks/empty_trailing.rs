//! Check `empty-trailing` (A-EMPTY-TRAILING, FR-06): chapter 37 (empty, between
//! two non-empty chapters) and the trailing empty chapter each get one letter.
//! Before and after typing, the sheets stay aligned with the text; after it the
//! sheet covers the new line, its neighbours do not overlap it, and below the
//! last sheet the desk keeps the `page.desk` colour.
//!
//! <!-- CANON GAP: bible §6.4 has no state for an empty chapter. The sheet drawn
//!      here is the spike's reading (see view.rs). -->

use gtk::prelude::*;
use stesura_core::manuscript::Manuscript;

use stesura_chapter_sheets_spike::fixture::{
    self, FixtureBook, EMPTY_MIDDLE_CHAPTER, EMPTY_TRAILING_CHAPTER,
};

use super::scroll::reach_chapter;
use super::{
    alignment_record, finish, open_book, pixel_at, pump, same_colour, sample_frames, summarize,
    EvidenceRecord, FrameSample, Harness, Metric, DEADLINE_MS, DESK_RGB, FIXTURE_SEED,
};

const WINDOW: (i32, i32) = (1000, 800);
/// Neighbouring sheets may touch, but not overlap, beyond rounding.
const OVERLAP_TOLERANCE_PX: f64 = 0.5;
/// Column used to look at the desk: left of every sheet and of its shadow.
const DESK_COLUMN: usize = 8;
/// Rows below the last sheet's bottom edge where the desk is read.
const DESK_PROBE_PX: usize = 3;

/// What was seen around one typed letter.
struct Typed {
    frames: Vec<FrameSample>,
    covers_line: bool,
    neighbours_clear: bool,
    /// None when the sheet reaches the bottom of the viewport.
    desk_below: Option<bool>,
}

/// Puts the caret at the start of chapter `number`, types one letter and looks.
/// `start_char` is the chapter's first character in the buffer as it is now.
fn type_in_chapter(harness: &Harness, start_char: i32, number: usize, last: bool) -> Typed {
    let view = &harness.view;
    let buffer = view.buffer();
    let at = buffer.iter_at_offset(start_char);
    buffer.place_cursor(&at);
    let mut typed = Typed {
        frames: Vec::new(),
        covers_line: false,
        neighbours_clear: false,
        desk_below: None,
    };
    if let Err(error) = reach_chapter(harness, start_char as usize) {
        // The letter is still typed, so that the buffer can be compared, but
        // nothing about the sheets can be said from where the view stands.
        buffer.insert_at_cursor("a");
        typed
            .frames
            .push(FrameSample::failed(format!("chapter {number}: {error}")));
        return typed;
    }
    // Bring the chapter start to a third of the viewport, so that its sheet
    // edges and its neighbours' are on screen. The pending scroll holds the
    // mark until it is done.
    let mark = buffer.create_mark(None, &at, false);
    view.scroll_to_mark(&mark, 0.0, true, 0.0, if last { 1.0 } else { 0.35 });
    pump(500);
    buffer.delete_mark(&mark);
    typed.frames = sample_frames(harness, DEADLINE_MS, |_, _| {});

    buffer.insert_at_cursor("a");
    typed
        .frames
        .extend(sample_frames(harness, DEADLINE_MS, |_, _| {}));

    let index = number - 1;
    let scroll = f64::from(view.visible_rect().y());
    typed.covers_line = match (view.sheet_rect_of(index), view.chapter_extents(index)) {
        (Some(rect), Some((first, last_line))) => {
            let (top, bottom) = (first.top - scroll, last_line.bottom - scroll);
            bottom > top && rect.top < top && rect.bottom > bottom
        }
        _ => false,
    };
    let rect_of = |chapter: Option<usize>| chapter.and_then(|i| view.sheet_rect_of(i));
    let before = rect_of(index.checked_sub(1));
    let current = rect_of(Some(index));
    let after = rect_of((index + 1 < view.chapter_count()).then_some(index + 1));
    typed.neighbours_clear = match current {
        Some(current) => {
            before.is_none_or(|b| b.bottom <= current.top + OVERLAP_TOLERANCE_PX)
                && after.is_none_or(|a| current.bottom <= a.top + OVERLAP_TOLERANCE_PX)
        }
        None => false,
    };
    let height = harness.scroller.height().max(0) as usize;
    typed.desk_below = current.and_then(|rect| {
        let row = rect.bottom.ceil() as usize + DESK_PROBE_PX;
        (last && row < height)
            .then(|| pixel_at(harness, DESK_COLUMN, row).is_some_and(|p| same_colour(p, DESK_RGB)))
    });
    typed
}

/// Runs the scenario once on the 100-chapter fixture and returns its record.
pub fn evaluate() -> EvidenceRecord {
    evaluate_book(fixture::book(FIXTURE_SEED))
}

/// As [`evaluate`] on any book of the fixture's shape (chapter 37 and the last
/// chapter empty).
pub fn evaluate_book(book: FixtureBook) -> EvidenceRecord {
    let (harness, book) = match open_book(book, WINDOW.0, WINDOW.1, false) {
        Ok(opened) => opened,
        Err(error) => return EvidenceRecord::failed("A-EMPTY-TRAILING", error),
    };
    let projection = Manuscript::new(book.chapters.clone())
        .expect("fixture is a valid manuscript")
        .project();
    let mut frames = Vec::new();
    let mut letters = 0;
    let mut covers_line = true;
    let mut neighbours_clear = true;
    let mut desk_ok = true;
    let mut desk_checked = false;
    for number in [EMPTY_MIDDLE_CHAPTER, EMPTY_TRAILING_CHAPTER] {
        // Every letter typed so far moved the later chapters by one character.
        let start = projection.spans[number - 1].characters.start as i32 + letters as i32;
        let typed = type_in_chapter(&harness, start, number, number == EMPTY_TRAILING_CHAPTER);
        letters += 1;
        frames.extend(typed.frames);
        covers_line &= typed.covers_line;
        neighbours_clear &= typed.neighbours_clear;
        if let Some(ok) = typed.desk_below {
            desk_checked = true;
            desk_ok &= ok;
        }
    }
    // After typing, the book is the fixture plus the two letters; the buffer
    // invariant is checked against the same edit applied to the chapters.
    let mut edited = book.chapters.clone();
    for number in [EMPTY_MIDDLE_CHAPTER, EMPTY_TRAILING_CHAPTER] {
        edited[number - 1].prose.push('a');
    }
    let summary = summarize(&frames);
    let own = vec![
        ("letters_typed", Metric::Int(letters)),
        ("sheet_covers_new_line", Metric::Bool(covers_line)),
        ("neighbours_clear", Metric::Bool(neighbours_clear)),
        ("desk_below_last_sheet_checked", Metric::Bool(desk_checked)),
        ("desk_below_last_sheet_is_desk", Metric::Bool(desk_ok)),
    ];
    let own_pass = covers_line && neighbours_clear && desk_ok;
    let record = alignment_record(
        "A-EMPTY-TRAILING",
        &harness,
        &edited,
        &summary,
        own,
        own_pass,
    );
    harness.close();
    record
}

/// `--check empty-trailing`.
pub fn run() -> i32 {
    finish(&[evaluate()])
}
