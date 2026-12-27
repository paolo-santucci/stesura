//! Where typewriter scrolling holds the line of the caret (EDT-08; bible 4.4).

/// The middle of the line, as a part of the height of the window.
const LINE_PLACE: f64 = 0.45;

/// The scroll value that has a line whose middle is at `middle` at its place in a
/// window of `height`. Negative near the top of the book, where a line stands higher.
pub(super) fn top_holding(middle: f64, height: f64) -> f64 {
    middle - LINE_PLACE * height
}

/// The space the last line of the book needs under it to reach that place.
pub(super) fn room_below(height: f64) -> f64 {
    (1.0 - LINE_PLACE) * height
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_is_held_at_45_per_cent_of_the_window() {
        assert_eq!(top_holding(1000.0, 800.0), 640.0);
        assert_eq!(top_holding(100.0, 800.0), -260.0);
    }

    #[test]
    fn the_last_line_can_reach_that_place() {
        // The text ends under the last line, and the window at the end of the scroll.
        let (last_line, height) = (5000.0, 800.0);
        let end = last_line + room_below(height);
        assert_eq!(end - height, top_holding(last_line, height));
    }
}
