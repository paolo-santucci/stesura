//! Check `scroll` (A-SCROLL, FR-02): the sheets stay glued to the text while
//! the view scrolls top, middle, bottom, top over the 100-chapter fixture, and
//! while a scrollbar drag jumps to the end before the lazy line validation of
//! GtkTextView has caught up (EC-06).
//!
//! The oracle is `pixel_oracle` on the rendered window (cairo renderer, recorded
//! in the record); the expected rows come from the text extents. A frame whose
//! edge differs from its text by more than 1 px fails the run; nothing waits
//! the error out.

use gtk::prelude::*;

use std::time::{Duration, Instant};

use stesura_chapter_sheets_spike::fixture::ChapterText;
use stesura_chapter_sheets_spike::fixture::{self, FixtureBook};

use super::{
    alignment_record, finish, memory_exceeded, open_book, pump, sample_frames, summarize,
    EvidenceRecord, FrameSample, Harness, DEADLINE_MS, FIXTURE_SEED,
};

const WINDOW: (i32, i32) = (1000, 800);
/// Longest wait for GtkTextView to lay out all the lines above a far chapter.
const ARRIVAL_BUDGET: Duration = Duration::from_secs(300);
/// Time the main loop gets after each jump to the end.
const JUMP_PUMP_MS: u64 = 30;

/// A fault injected to prove that the check can fail. The fault variants are
/// built by the unit tests only.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(not(test), allow(dead_code))]
pub enum Fault {
    None,
    /// The sheets are drawn `px` lower than the text for the whole run.
    DrawOffset(f64),
    /// After the drag to the end the sheets are drawn `px` lower for `frames`
    /// frames, as if they used the geometry of before the jump, then catch up.
    ///
    /// The view has no stale-geometry hook of its own and view.rs is out of
    /// this task's scope; the draw-offset hook stands in for it.
    StaleAfterJump {
        px: f64,
        frames: usize,
    },
}

fn scrollable_end(adjustment: &gtk::Adjustment) -> f64 {
    (adjustment.upper() - adjustment.page_size()).max(0.0)
}

/// Drags the scrollbar to the end of its current range again and again until
/// the first line of the chapter starting at `start_char` is inside the
/// viewport. GtkTextView lays out the page it is shown when it paints, and its
/// idle validation does not get a turn while the frame clock repaints without
/// pause (no-vsync under Xvfb), so each jump gets one page further. The wait
/// is not sampled; the fresh drag of the script is.
///
/// # Errors
/// A message when the view lays out more sheets than fit the viewport (the run
/// returns to the top at once, because the window would paint them all) or
/// when the chapter is not reached within `ARRIVAL_BUDGET`.
pub(super) fn reach_chapter(harness: &Harness, start_char: usize) -> Result<(), String> {
    let adjustment = harness.scroller.vadjustment();
    let at = harness.view.buffer().iter_at_offset(start_char as i32);
    let started = Instant::now();
    while started.elapsed() < ARRIVAL_BUDGET {
        if let Some(error) = memory_exceeded() {
            adjustment.set_value(0.0);
            return Err(error);
        }
        let line_y = harness.view.iter_location(&at).y();
        let visible = harness.view.visible_rect();
        if line_y >= visible.y() && line_y < visible.y() + visible.height() {
            return Ok(());
        }
        adjustment.set_value(scrollable_end(&adjustment));
        pump(JUMP_PUMP_MS);
    }
    Err(format!(
        "chapter not reached within {} s",
        ARRIVAL_BUDGET.as_secs()
    ))
}

/// Runs the script, sampling every frame of the drag:
/// 1. the scrollbar drag to the end of a fresh view, before the lines below
///    are validated (EC-06), where an injected fault applies;
/// 2. only without a fault: top, the middle chapter, the last chapter, top.
pub fn scripted(harness: &Harness, chapters: &[ChapterText], fault: Fault) -> Vec<FrameSample> {
    let adjustment = harness.scroller.vadjustment();
    let mut samples = sample_frames(harness, DEADLINE_MS, |_, _| {});
    match fault {
        Fault::DrawOffset(px) | Fault::StaleAfterJump { px, .. } => {
            harness.view.set_draw_offset(px)
        }
        Fault::None => {}
    }

    adjustment.set_value(scrollable_end(&adjustment));
    let mut edge_frames = 0;
    samples.extend(sample_frames(harness, DEADLINE_MS, |_, frame| {
        // The stale geometry is held for `frames` frames that show an edge
        // (the first frames after the jump may show none), then released.
        if let Fault::StaleAfterJump { frames, .. } = fault {
            edge_frames += usize::from(!frame.edges.is_empty());
            if edge_frames >= frames {
                harness.view.set_draw_offset(0.0);
            }
        }
    }));
    adjustment.set_value(0.0);
    samples.extend(sample_frames(harness, DEADLINE_MS, |_, _| {}));
    if fault != Fault::None {
        harness.view.set_draw_offset(0.0);
        return samples;
    }

    let starts = stesura_chapter_sheets_spike::fixture::manuscript(chapters)
        .expect("the view accepted these chapters")
        .project()
        .spans;
    for chapter in [chapters.len() / 2, chapters.len() - 1] {
        if let Err(error) = reach_chapter(harness, starts[chapter].characters.start) {
            samples.push(FrameSample::failed(format!(
                "chapter {}: {error}",
                chapter + 1
            )));
            break;
        }
        samples.extend(sample_frames(harness, DEADLINE_MS, |_, _| {}));
    }
    adjustment.set_value(0.0);
    samples.extend(sample_frames(harness, DEADLINE_MS, |_, _| {}));
    samples
}

/// Runs the scenario once on the 100-chapter fixture and returns its record.
pub fn evaluate(fault: Fault) -> EvidenceRecord {
    evaluate_book(fault, fixture::book(FIXTURE_SEED))
}

/// As [`evaluate`] on any book of the fixture's shape.
pub fn evaluate_book(fault: Fault, book: FixtureBook) -> EvidenceRecord {
    let (harness, book) = match open_book(book, WINDOW.0, WINDOW.1, false) {
        Ok(opened) => opened,
        Err(error) => return EvidenceRecord::failed("A-SCROLL", error),
    };
    let summary = summarize(&scripted(&harness, &book.chapters, fault));
    let record = alignment_record(
        "A-SCROLL",
        &harness,
        &book.chapters,
        &summary,
        Vec::new(),
        true,
    );
    harness.close();
    record
}

/// `--check scroll`: prints the record; exit 0 on pass, 1 on fail.
pub fn run() -> i32 {
    finish(&[evaluate(Fault::None)])
}
