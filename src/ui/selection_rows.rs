//! Where the selection shows on the Manuscript page (EDT-01).
//!
//! GTK paints the selection of a line over the whole height it gives that line,
//! and the first and last lines of a chapter hold the paddings, the chapter head,
//! the desk between the sheets and the blank paper of a short one. A word
//! selected there would draw a bar across all of it. So the page stylesheet makes
//! GTK's own selection transparent and the view paints these rows instead: one
//! per display line, as tall as the line and no taller.

use gtk::prelude::*;

/// One row of a range of the text, in buffer coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct TextRow {
    pub(super) x: f64,
    pub(super) y: f64,
    pub(super) width: f64,
    pub(super) height: f64,
}

/// The left edge and width of a row whose first selected place is at `from` and
/// whose last is at `to`; text that runs right to left has them swapped. A row
/// the selection leaves at its end reaches the edge of the `column`.
fn row_span(from: f64, to: f64, column: (f64, f64), runs_on: bool) -> (f64, f64) {
    let (left, right) = (from.min(to), from.max(to));
    if !runs_on {
        return (left, right - left);
    }
    if to < from {
        return (column.0, right - column.0);
    }
    (left, (column.1 - left).max(0.0))
}

/// Space the line height adds above every line of the paragraph at `iter`; the
/// same space is below it.
fn leading(view: &gtk::TextView, iter: &gtk::TextIter) -> i32 {
    let mut start = *iter;
    start.set_line_offset(0);
    let above = start
        .tags()
        .into_iter()
        .rev()
        .find(|tag| tag.is_pixels_above_lines_set())
        .map_or(0, |tag| tag.pixels_above_lines());
    (view.iter_location(&start).y() - view.line_yrange(&start).0 - above).max(0)
}

/// The rows of the selection of `view` that can be on screen, top to bottom.
pub(super) fn selection_rows(view: &gtk::TextView) -> Vec<TextRow> {
    let Some((from, to)) = view.buffer().selection_bounds() else {
        return Vec::new();
    };
    text_rows(view, from, to)
}

/// The rows from `range_start` to `range_end` that can be on screen, top to bottom.
/// An empty range has one row, of no width.
pub(super) fn text_rows(
    view: &gtk::TextView,
    range_start: gtk::TextIter,
    range_end: gtk::TextIter,
) -> Vec<TextRow> {
    let visible = view.visible_rect();
    let column = (
        f64::from(view.left_margin()),
        f64::from(view.width() - view.right_margin()),
    );
    // The paragraph at the top of the window may start above it.
    let (first_visible, _) = view.line_at_y(visible.y());
    let mut at = range_start.max(first_visible);
    let mut rows = Vec::new();
    // One turn per display line, until the range or the window ends.
    while at < range_end || (rows.is_empty() && at == range_end) {
        let mut line_end = at;
        if !line_end.ends_line() {
            view.forward_display_line_end(&mut line_end);
        }
        let runs_on = range_end > line_end;
        let to = line_end.min(range_end);
        let from_box = view.iter_location(&at);
        if from_box.y() > visible.y() + visible.height() {
            break;
        }
        let to_box = view.iter_location(&to);
        let space = leading(view, &at);
        let (x, width) = row_span(
            f64::from(from_box.x()),
            f64::from(to_box.x()),
            column,
            runs_on,
        );
        rows.push(TextRow {
            x,
            y: f64::from(from_box.y() - space),
            width,
            height: f64::from(from_box.height() + 2 * space),
        });
        // The next display line starts after the line break or the wrap.
        at = line_end;
        if !(view.forward_display_line(&mut at) || at.forward_line()) {
            break;
        }
        if !view.starts_display_line(&at) {
            view.backward_display_line_start(&mut at);
        }
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    const COLUMN: (f64, f64) = (100.0, 600.0);

    #[test]
    fn a_selection_inside_a_line_covers_its_own_letters() {
        assert_eq!(row_span(120.0, 200.0, COLUMN, false), (120.0, 80.0));
    }

    #[test]
    fn a_selection_that_runs_on_reaches_the_edge_of_the_column() {
        assert_eq!(row_span(120.0, 200.0, COLUMN, true), (120.0, 480.0));
        // An empty paragraph inside the selection.
        assert_eq!(row_span(100.0, 100.0, COLUMN, true), (100.0, 500.0));
    }

    #[test]
    fn right_to_left_text_is_covered_from_the_other_side() {
        assert_eq!(row_span(500.0, 300.0, COLUMN, false), (300.0, 200.0));
        assert_eq!(row_span(500.0, 300.0, COLUMN, true), (100.0, 400.0));
    }
}
