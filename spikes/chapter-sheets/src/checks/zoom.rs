//! Check `zoom` (A-ZOOM, FR-04): at 50, 75, 100, 125, 150 and 200 % the sheet
//! edges match the text extents. A zoom step re-lays the text out (a rewrap
//! changes the number of display lines); the frame that applies the step may
//! still show the old edges, but the next frame and every later one must match.

use gtk::prelude::*;

use super::{
    alignment_record, finish, open_fixture, sample_frames, summarize, EvidenceRecord, Metric,
    DEADLINE_MS,
};
use crate::view::ChapterSheetView;

/// Zoom steps of the scenario, in percent (bible §4.4).
pub const STEPS_PCT: [u32; 6] = [50, 75, 100, 125, 150, 200];
/// 1000 px is narrower than the page at 150 % and 200 % (page width plus
/// 2 x 24), where the narrow-window rule changes the text column: the steps
/// that rewrap. The wide steps scale text and column together and do not.
const WINDOW: (i32, i32) = (1000, 800);

/// Display lines of chapter 1 at the current zoom: the line-extent count that
/// changes when the paragraphs rewrap.
fn display_lines_of_first_chapter(view: &ChapterSheetView, chapter_chars: i32) -> u32 {
    let mut iter = view.buffer().start_iter();
    let mut lines = 1;
    // Walk display line by display line until the iterator leaves chapter 1;
    // the count is the number of lines the layout produced for it.
    while view.forward_display_line(&mut iter) && iter.offset() < chapter_chars {
        lines += 1;
    }
    lines
}

/// Applies each step in turn on one window, one record per step.
pub fn evaluate(steps: &[u32]) -> Vec<EvidenceRecord> {
    let (harness, book) = match open_fixture(WINDOW.0, WINDOW.1, false) {
        Ok(opened) => opened,
        Err(error) => return vec![EvidenceRecord::failed("A-ZOOM", error)],
    };
    let chapter_chars = book.chapters[0].prose.chars().count() as i32;
    let mut previous_lines = display_lines_of_first_chapter(&harness.view, chapter_chars);
    let mut records = Vec::new();
    for &percent in steps {
        harness.view.set_zoom(f64::from(percent) / 100.0);
        let samples = sample_frames(&harness, DEADLINE_MS, |_, _| {});
        let applying_frame = summarize(&samples[..1]);
        let settled = if samples.len() > 1 {
            &samples[1..]
        } else {
            &samples[..]
        };
        let summary = summarize(settled);

        let lines = display_lines_of_first_chapter(&harness.view, chapter_chars);
        let own = vec![
            ("zoom_pct", Metric::Int(u64::from(percent))),
            ("display_lines_chapter_1", Metric::Int(u64::from(lines))),
            ("rewrapped", Metric::Bool(lines != previous_lines)),
            (
                "applying_frame_misalignment_px",
                Metric::Float(applying_frame.max_misalignment_px),
            ),
        ];
        previous_lines = lines;
        records.push(alignment_record(
            "A-ZOOM",
            &harness,
            &book.chapters,
            &summary,
            own,
            true,
        ));
    }
    harness.close();
    records
}

/// `--check zoom` (all steps) or `--check zoom --zoom <pct>`.
pub fn run_step(percent: Option<u32>) -> i32 {
    match percent {
        Some(percent) => finish(&evaluate(&[percent])),
        None => finish(&evaluate(&STEPS_PCT)),
    }
}

/// `--check zoom`.
pub fn run() -> i32 {
    run_step(None)
}
