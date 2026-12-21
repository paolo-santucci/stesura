//! Check `resize` (A-RESIZE, FR-03): the sheet edges follow the text when the
//! window is 1200, 800 and 500 px wide; the last is narrower than
//! `page.width + 2 x 24`, so `page.pad-x` must be 24 px there and the sheet
//! fills the window. No unclipped sheet edge may fall on a row holding ink.

use gtk::prelude::*;
use stesura_chapter_sheets_spike::sheet_geometry::NARROW_PAD_X;

use super::{
    alignment_record, finish, open_fixture, sample_frames, summarize, EvidenceRecord, Metric,
    DEADLINE_MS,
};
use crate::view::TOKENS;

/// Window widths of the scenario, in pixels.
pub const WIDTHS: [i32; 3] = [1200, 800, 500];
const HEIGHT: i32 = 800;
const PAD_TOLERANCE_PX: f64 = 0.5;

/// Resizes one window through `widths`, one record per width.
pub fn evaluate(widths: &[i32]) -> Vec<EvidenceRecord> {
    let Some(&first) = widths.first() else {
        return vec![EvidenceRecord::failed("A-RESIZE", "no width given")];
    };
    let (harness, book) = match open_fixture(first, HEIGHT, false) {
        Ok(opened) => opened,
        Err(error) => return vec![EvidenceRecord::failed("A-RESIZE", error)],
    };
    let mut records = Vec::new();
    for &width in widths {
        // Every frame of the resize is sampled, not only the settled one.
        harness.window.set_default_size(width, HEIGHT);
        let samples = sample_frames(&harness, DEADLINE_MS, |_, _| {});
        let summary = summarize(&samples);

        let sheet_x = harness.view.sheet_rect_of(0).map_or(0.0, |rect| rect.x);
        let pad_x = f64::from(harness.view.left_margin()) - sheet_x;
        let narrow = f64::from(width) < TOKENS.width + 2.0 * NARROW_PAD_X;
        let pad_ok = if narrow {
            (pad_x - NARROW_PAD_X).abs() <= PAD_TOLERANCE_PX
        } else {
            pad_x > NARROW_PAD_X
        };
        let width_ok = harness.scroller.width() == width;
        let own = vec![
            ("width_px", Metric::Int(width as u64)),
            ("pad_x_px", Metric::Float(pad_x)),
            ("narrow", Metric::Bool(narrow)),
        ];
        let mut record = alignment_record(
            "A-RESIZE",
            &harness,
            &book.chapters,
            &summary,
            own,
            pad_ok && width_ok,
        );
        if !width_ok {
            record.detail = format!(
                "window is {} px wide, wanted {width}",
                harness.scroller.width()
            );
        } else if !pad_ok {
            record.detail = format!("pad-x is {pad_x:.1} px at width {width}");
        }
        records.push(record);
    }
    harness.close();
    records
}

/// `--check resize` (all widths) or `--check resize --width <px>`.
pub fn run_width(width: Option<i32>) -> i32 {
    match width {
        Some(width) => finish(&evaluate(&[width])),
        None => finish(&evaluate(&WIDTHS)),
    }
}

/// `--check resize`.
pub fn run() -> i32 {
    run_width(None)
}
