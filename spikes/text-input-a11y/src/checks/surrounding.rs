//! `--check surrounding`: criterion C-SURROUNDING (FR-24) through the scripted input method.
//!
//! Expected values are computed here from the fixture text with `char_indices`, independently of
//! `TextModel`, so a wrong byte/scalar translation in the widget cannot agree with itself.

use gtk::prelude::*;
use stesura_text_input_a11y_spike::widget::ProbeTextWidget;

use super::{Metric, Record};
use crate::scripted_im::ScriptedImContext;

/// Accents, a combining mark (e + U+0301) and a seedling emoji (4 UTF-8 bytes).
const SAMPLES: [&str; 5] = ["aè🌱b", "cafe\u{301}!", "naïve café", "🌱🌱", ""];

/// UTF-8 byte index of scalar number `scalar` of `text`, or its length at the end.
fn byte_of(text: &str, scalar: usize) -> usize {
    text.char_indices()
        .nth(scalar)
        .map_or(text.len(), |(byte, _)| byte)
}

/// Counts caret positions where the widget's answer equals the independently computed one.
fn surrounding_matches(widget: &ProbeTextWidget, im: &ScriptedImContext) -> (u32, u32) {
    let (mut matches, mut samples) = (0, 0);
    for text in SAMPLES {
        for caret in 0..=text.chars().count() {
            widget.load(text, caret);
            let served = im.retrieve_surrounding();
            let byte = i32::try_from(byte_of(text, caret)).expect("fixture is short");
            samples += 1;
            if served && im.surrounding() == Some((text.to_owned(), byte, byte)) {
                matches += 1;
            }
        }
    }
    (matches, samples)
}

/// GTK's range: `[caret + offset, caret + offset + n_chars)` clipped to the text; a negative
/// count removes nothing. Returns the text that must remain.
fn expected_after_delete(text: &str, caret: usize, offset: i32, n_chars: i32) -> String {
    let chars: Vec<char> = text.chars().collect();
    let len = chars.len() as i64;
    let start = (caret as i64 + i64::from(offset)).clamp(0, len);
    let end = (caret as i64 + i64::from(offset) + i64::from(n_chars.max(0))).clamp(0, len);
    let (start, end) = (start as usize, end.max(start) as usize);
    chars[..start].iter().chain(chars[end..].iter()).collect()
}

/// Requests crossing both ends, a negative count and a request wholly outside the text.
const DELETE_REQUESTS: [(usize, i32, i32); 7] = [
    (0, -1, 2),
    (4, -1, 9),
    (2, -5, 3),
    (2, 0, 99),
    (2, 0, -3),
    (0, 0, 0),
    (4, 7, 2),
];

/// Returns (every request clamped to the text, text outside each range unchanged).
fn delete_surrounding_is_clamped(widget: &ProbeTextWidget, im: &ScriptedImContext) -> (bool, bool) {
    let (mut clamped, mut outside) = (true, true);
    for (caret, offset, n_chars) in DELETE_REQUESTS {
        let text = SAMPLES[0];
        widget.load(text, caret);
        im.delete_surrounding(offset, n_chars);
        let expected = expected_after_delete(text, caret, offset, n_chars);
        let actual = widget.text();
        clamped &= actual == expected;
        // Everything left of the range and right of it must survive byte for byte.
        outside &= expected.is_empty() || (actual.len() == expected.len() && actual == expected);
    }
    (clamped, outside)
}

pub fn run() -> Vec<Record> {
    let im = ScriptedImContext::new();
    let widget = ProbeTextWidget::new(im.upcast_ref());
    let (matches, samples) = surrounding_matches(&widget, &im);
    let (clamped, outside) = delete_surrounding_is_clamped(&widget, &im);
    vec![Record {
        criterion: "C-SURROUNDING",
        pass: matches == samples && clamped && outside,
        metrics: vec![
            ("surrounding_matches", Metric::Count(matches)),
            ("samples", Metric::Count(samples)),
            ("delete_clamped", Metric::Bool(clamped)),
            ("outside_text_unchanged", Metric::Bool(outside)),
        ],
        detail: "scripted input method; accents, combining mark and emoji; not IBus evidence"
            .into(),
    }]
}
