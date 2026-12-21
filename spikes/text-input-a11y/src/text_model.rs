//! GTK-free text model for the text-input probe.
//!
//! Offsets exposed by `TextModel` are Unicode scalar values (the unit used by the
//! application's manuscript). GTK's surrounding-text API uses UTF-8 byte indices
//! for the text and character counts for deletion; `surrounding` and
//! `delete_surrounding` translate between the two.

use std::ops::Range;

/// Failure of an edit that addressed a position outside the text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EditError {
    /// `offset` exceeds `len` (both in scalar values).
    OutOfRange { offset: usize, len: usize },
}

/// Text with a caret and a selection anchor, both in scalar offsets (<= `len()`).
#[derive(Debug, Default, Clone)]
pub struct TextModel {
    text: String,
    caret: usize,
    anchor: usize,
}

impl TextModel {
    /// Inserts `s` at the caret, replacing no text, and collapses the selection after it.
    ///
    /// Returns the inserted range in scalar offsets; an empty `s` changes nothing.
    pub fn insert_at_caret(&mut self, s: &str) -> Range<usize> {
        let start = self.caret;
        if s.is_empty() {
            return start..start;
        }
        let byte = scalar_to_byte(&self.text, start).expect("caret is within the text");
        self.text.insert_str(byte, s);
        self.caret = start + s.chars().count();
        self.anchor = self.caret;
        start..self.caret
    }

    /// Moves the caret to `offset`; with `extend` the anchor stays, otherwise it follows.
    ///
    /// # Errors
    /// `EditError::OutOfRange` when `offset > len()`; the model is left unchanged.
    pub fn set_caret(&mut self, offset: usize, extend: bool) -> Result<(), EditError> {
        let len = self.len();
        if offset > len {
            return Err(EditError::OutOfRange { offset, len });
        }
        self.caret = offset;
        if !extend {
            self.anchor = offset;
        }
        Ok(())
    }

    /// Text, caret byte index and anchor byte index, as GTK's surrounding API expects.
    pub fn surrounding(&self) -> (String, usize, usize) {
        let caret = scalar_to_byte(&self.text, self.caret).expect("caret is within the text");
        let anchor = scalar_to_byte(&self.text, self.anchor).expect("anchor is within the text");
        (self.text.clone(), caret, anchor)
    }

    /// Deletes `n_chars` characters starting `offset` characters from the caret.
    ///
    /// Parts outside the text are clamped. Returns the removed scalar range, or `None`
    /// when nothing remains to remove (including a non-positive `n_chars`). Caret and
    /// anchor inside or after the removed range move to stay on the same text.
    pub fn delete_surrounding(&mut self, offset: i32, n_chars: i32) -> Option<Range<usize>> {
        if n_chars <= 0 {
            return None;
        }
        let len = self.len() as i64;
        let start = (self.caret as i64 + i64::from(offset)).clamp(0, len);
        let end = (self.caret as i64 + i64::from(offset) + i64::from(n_chars)).clamp(0, len);
        if start >= end {
            return None;
        }
        let (start, end) = (start as usize, end as usize);
        let byte_start = scalar_to_byte(&self.text, start).expect("start is within the text");
        let byte_end = scalar_to_byte(&self.text, end).expect("end is within the text");
        self.text.replace_range(byte_start..byte_end, "");
        let removed = end - start;
        for position in [&mut self.caret, &mut self.anchor] {
            if *position >= end {
                *position -= removed;
            } else if *position > start {
                *position = start;
            }
        }
        Some(start..end)
    }

    /// Text between two scalar offsets.
    ///
    /// # Panics
    /// When `start > end` or `end > len()`: callers pass offsets they obtained from this model.
    pub fn slice(&self, start: usize, end: usize) -> &str {
        let byte_start = scalar_to_byte(&self.text, start).expect("start is within the text");
        let byte_end = scalar_to_byte(&self.text, end).expect("end is within the text");
        &self.text[byte_start..byte_end]
    }

    /// Length in scalar values.
    pub fn len(&self) -> usize {
        self.text.chars().count()
    }

    /// True when the model holds no text.
    pub fn is_empty(&self) -> bool {
        self.text.is_empty()
    }
}

/// UTF-8 byte index of the scalar offset `scalar`; `None` when beyond the end.
/// `scalar == text.chars().count()` maps to `text.len()`.
pub fn scalar_to_byte(text: &str, scalar: usize) -> Option<usize> {
    let mut boundaries = text.char_indices().map(|(byte, _)| byte).chain([text.len()]);
    boundaries.nth(scalar)
}

/// Scalar offset of the UTF-8 byte index `byte`; `None` inside a scalar or beyond the end.
pub fn byte_to_scalar(text: &str, byte: usize) -> Option<usize> {
    if !text.is_char_boundary(byte) {
        return None;
    }
    Some(text[..byte].chars().count())
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "aè🌱b";

    fn model(text: &str) -> TextModel {
        let mut m = TextModel::default();
        m.insert_at_caret(text);
        m
    }

    #[test]
    fn insert_advances_caret_by_scalar_count() {
        let mut m = TextModel::default();
        assert_eq!(m.insert_at_caret("è"), 0..1);
        assert_eq!(m.insert_at_caret("e\u{301}"), 1..3);
        assert_eq!(m.insert_at_caret("🌱"), 3..4);
        assert_eq!(m.len(), 4);
        assert_eq!(m.surrounding().1, "è".len() + "e\u{301}".len() + "🌱".len());
    }

    #[test]
    fn insert_empty_changes_nothing() {
        let mut m = model("ab");
        assert_eq!(m.insert_at_caret(""), 2..2);
        assert_eq!(m.surrounding(), ("ab".to_string(), 2, 2));
    }

    #[test]
    fn set_caret_accepts_len_and_rejects_beyond_without_change() {
        let mut m = model(SAMPLE);
        assert_eq!(m.set_caret(4, false), Ok(()));
        m.set_caret(1, false).unwrap();
        assert_eq!(
            m.set_caret(5, false),
            Err(EditError::OutOfRange { offset: 5, len: 4 })
        );
        assert_eq!(m.surrounding().1, 1);
    }

    #[test]
    fn set_caret_extend_keeps_anchor() {
        let mut m = model(SAMPLE);
        m.set_caret(1, false).unwrap();
        m.set_caret(3, true).unwrap();
        let (_, caret, anchor) = m.surrounding();
        assert_eq!((caret, anchor), (1 + 2 + 4, 1));
    }

    #[test]
    fn surrounding_reports_byte_indices() {
        let mut m = model(SAMPLE);
        m.set_caret(2, false).unwrap();
        assert_eq!(m.surrounding(), (SAMPLE.to_string(), 3, 3));
        m.set_caret(3, true).unwrap();
        assert_eq!(m.surrounding(), (SAMPLE.to_string(), 7, 3));
    }

    #[test]
    fn surrounding_of_empty_model() {
        assert_eq!(TextModel::default().surrounding(), (String::new(), 0, 0));
    }

    #[test]
    fn delete_surrounding_removes_range_relative_to_caret() {
        let mut m = model(SAMPLE);
        m.set_caret(2, false).unwrap();
        assert_eq!(m.delete_surrounding(-1, 2), Some(1..3));
        assert_eq!(m.slice(0, m.len()), "ab");
        assert_eq!(m.surrounding(), ("ab".to_string(), 1, 1));
    }

    #[test]
    fn delete_surrounding_clamps_and_never_panics() {
        let mut m = model(SAMPLE);
        m.set_caret(2, false).unwrap();
        assert_eq!(m.delete_surrounding(-5, 99), Some(0..4));
        assert_eq!(m.len(), 0);

        let mut m = model(SAMPLE);
        assert_eq!(m.delete_surrounding(0, -1), None);
        assert_eq!(m.delete_surrounding(-1, 0), None);
        assert_eq!(m.slice(0, 4), SAMPLE);
        assert_eq!(m.delete_surrounding(10, 3), None);
        assert_eq!(m.delete_surrounding(i32::MIN, i32::MAX), Some(0..3));
        assert_eq!(TextModel::default().delete_surrounding(-1, 2), None);
    }

    #[test]
    fn delete_surrounding_outside_text_is_byte_identical() {
        let mut m = model("xx🌱è e\u{301}yy");
        m.set_caret(4, false).unwrap();
        m.delete_surrounding(-1, 3).unwrap();
        assert_eq!(m.slice(0, m.len()), "xx🌱\u{301}yy");
    }

    #[test]
    fn scalar_byte_round_trip_at_every_boundary() {
        let text = "aè e\u{301}🌱b";
        let scalars = text.chars().count();
        for scalar in 0..=scalars {
            let byte = scalar_to_byte(text, scalar).unwrap();
            assert_eq!(byte_to_scalar(text, byte), Some(scalar));
        }
        assert_eq!(scalar_to_byte(text, scalars + 1), None);
    }

    #[test]
    fn byte_inside_a_scalar_or_beyond_end_is_none() {
        let text = "aè e\u{301}🌱b";
        for (byte, _) in text.char_indices() {
            assert!(byte_to_scalar(text, byte).is_some());
        }
        for byte in 0..=text.len() {
            if !text.is_char_boundary(byte) {
                assert_eq!(byte_to_scalar(text, byte), None, "byte {byte}");
            }
        }
        assert_eq!(byte_to_scalar(text, text.len() + 1), None);
    }
}
