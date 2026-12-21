//! Check `titles` (A-TITLES, FR-08): no title character is in the buffer, the
//! buffer equals the manuscript projection, every chapter has exactly one
//! heading label with its title, and the visible titles sit inside their sheet
//! above the first line. The sheets are also sampled at the top and in the
//! middle of the fixture.

use gtk::prelude::*;

use super::{
    alignment_record, finish, open_fixture, sample_frames, summarize, EvidenceRecord, Metric,
    DEADLINE_MS,
};

const WINDOW: (i32, i32) = (1000, 800);
const INSIDE_TOLERANCE_PX: f64 = 0.5;

/// Runs the scenario once and returns its record.
pub fn evaluate() -> EvidenceRecord {
    let (harness, book) = match open_fixture(WINDOW.0, WINDOW.1, true) {
        Ok(opened) => opened,
        Err(error) => return EvidenceRecord::failed("A-TITLES", error),
    };
    let adjustment = harness.scroller.vadjustment();
    let mut frames = sample_frames(&harness, DEADLINE_MS, |_, _| {});
    adjustment.set_value((adjustment.upper() - adjustment.page_size()).max(0.0) * 0.5);
    frames.extend(sample_frames(&harness, DEADLINE_MS, |_, _| {}));
    let summary = summarize(&frames);

    let labels = harness.titles.labels();
    let headings = labels
        .iter()
        .filter(|label| label.accessible_role() == gtk::AccessibleRole::Heading)
        .count();
    let texts_match = labels.len() == book.titles.len()
        && labels
            .iter()
            .zip(&book.titles)
            .all(|(label, title)| label.text() == title.as_str());

    // Each visible title lies in its sheet, between the sheet top and the first line.
    let scroll = f64::from(harness.view.visible_rect().y());
    let mut visible = 0;
    let mut inside = true;
    for index in harness.view.visible_chapters() {
        let (Some(label), Some(rect), Some((first, _))) = (
            labels.get(index),
            harness.view.sheet_rect_of(index),
            harness.view.chapter_extents(index),
        ) else {
            continue;
        };
        let Some(bounds) = label.compute_bounds(&harness.view) else {
            inside = false;
            continue;
        };
        visible += 1;
        let (x, right) = (
            f64::from(bounds.x()),
            f64::from(bounds.x() + bounds.width()),
        );
        let (top, bottom) = (
            f64::from(bounds.y()),
            f64::from(bounds.y() + bounds.height()),
        );
        inside &= x >= rect.x - INSIDE_TOLERANCE_PX
            && right <= rect.x + rect.width + INSIDE_TOLERANCE_PX
            && top >= rect.top - INSIDE_TOLERANCE_PX
            && bottom <= first.top - scroll + INSIDE_TOLERANCE_PX;
    }
    let own = vec![
        ("headings", Metric::Int(headings as u64)),
        ("titles_match", Metric::Bool(texts_match)),
        ("visible_titles", Metric::Int(visible)),
        ("visible_titles_inside_sheet", Metric::Bool(inside)),
    ];
    let own_pass = headings == book.titles.len() && texts_match && visible > 0 && inside;
    let record = alignment_record(
        "A-TITLES",
        &harness,
        &book.chapters,
        &summary,
        own,
        own_pass,
    );
    harness.close();
    record
}

/// `--check titles`.
pub fn run() -> i32 {
    finish(&[evaluate()])
}
