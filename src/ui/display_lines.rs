//! Steps by the lines that a `GtkTextView` shows, which are not those of its text: a
//! paragraph is one line of the text and as many on screen as it needs.
//!
//! GTK has the same steps behind its arrow keys, but only for the caret itself. Here
//! they start anywhere and move nothing.

use gtk::prelude::*;

use super::selection_rows::leading;

/// The offset `by` lines under `from`, or over it for a negative number, as near as can
/// be to `column`, and the column that was kept: that of `from` for `None`.
pub(super) fn step(view: &gtk::TextView, from: i32, by: i32, column: Option<f64>) -> (i32, f64) {
    let mut at = view.buffer().iter_at_offset(from);
    let column = column.unwrap_or_else(|| f64::from(view.iter_location(&at).x()));
    // One line at a time, up to the first or the last one of the book.
    for _ in 0..by.unsigned_abs() {
        let mut next = at;
        if by < 0 {
            view.backward_display_line(&mut next);
        } else {
            view.forward_display_line(&mut next);
        }
        // What GTK answers is not enough: it says no on the way to an empty last line.
        if view.iter_location(&next).y() == view.iter_location(&at).y() {
            break;
        }
        at = next;
    }
    (near(view, at, column).offset(), column)
}

/// The place nearest to `column` on the line of `at`.
fn near(view: &gtk::TextView, at: gtk::TextIter, column: f64) -> gtk::TextIter {
    let (mut start, mut end) = (at, at);
    if !view.starts_display_line(&start) {
        view.backward_display_line_start(&mut start);
    }
    if !end.ends_line() {
        view.forward_display_line_end(&mut end);
    }
    let place = view.iter_location(&at);
    let middle = place.y() + place.height() / 2;
    if let Some(on_text) = view.iter_at_location(column.round() as i32, middle) {
        return on_text;
    }
    // Beside the text: the nearer end, on the left or on the right as it is written.
    let away = |iter: &gtk::TextIter| (f64::from(view.iter_location(iter).x()) - column).abs();
    if away(&start) <= away(&end) {
        start
    } else {
        end
    }
}

/// How many lines like that of the caret the window holds, and at least one.
pub(super) fn in_window(view: &gtk::TextView) -> i32 {
    let buffer = view.buffer();
    let caret = buffer.iter_at_mark(&buffer.get_insert());
    let line = view.iter_location(&caret).height() + 2 * leading(view, &caret);
    (view.visible_rect().height() / line.max(1)).max(1)
}
