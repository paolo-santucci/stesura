//! The frame of a LitRPG box on the page (EDT-10; bible 4.2, `mark.box`).
//!
//! A box is a run of ordinary lines of the text, so its frame is only paint behind
//! them. Both layouts of the page paint the same frame; this module also finds the
//! boxes of the continuous page, from the tags of their lines.

use gtk::prelude::*;
use gtk::{graphene, gsk};

use super::format_tags::{TagMetrics, LITRPG, LITRPG_END, LITRPG_FIRST, LITRPG_LAST, LITRPG_TOP};
use super::page_theme::{box_look, PageTheme, BOX_EDGE, BOX_RADIUS};
use super::selection_rows::leading;

/// Paints the frame of a box over `area`, with its sizes at `scale`.
pub(super) fn paint(snapshot: &gtk::Snapshot, theme: &PageTheme, area: graphene::Rect, scale: f64) {
    let look = box_look(theme);
    let shape = gsk::RoundedRect::from_rect(area, (BOX_RADIUS * scale) as f32);
    snapshot.push_rounded_clip(&shape);
    snapshot.append_color(&look.fill, &area);
    snapshot.pop();
    let edge = (BOX_EDGE * scale).max(1.0) as f32;
    snapshot.append_border(&shape, &[edge; 4], &[look.edge; 4]);
}

/// Whether the line of `iter` has the tag `name`. The last line of the book has none
/// while it is empty: there is no character to carry one.
fn line_has(iter: &gtk::TextIter, name: &str) -> bool {
    let mut start = *iter;
    start.set_line_offset(0);
    let tag = iter.buffer().tag_table().lookup(name);
    tag.is_some_and(|tag| start.has_tag(&tag))
}

/// Whether the line of `iter` is one of a box. `ends_open` says that the last line of the
/// book is an empty line of a box.
pub(super) fn is_line_of_box(iter: &gtk::TextIter, ends_open: bool) -> bool {
    line_has(iter, LITRPG) || (ends_open && iter.is_end())
}

/// Whether the line of `iter` is the last of a box, with text after it in the chapter.
pub(super) fn is_last_line(iter: &gtk::TextIter) -> bool {
    line_has(iter, LITRPG_LAST)
}

/// Whether a box ends the chapter that ends at `iter`. `ends_open` is that
/// of [`is_line_of_box`].
pub(super) fn ends_chapter(iter: &gtk::TextIter, ends_open: bool) -> bool {
    line_has(iter, LITRPG_END) || (ends_open && iter.is_end())
}

/// The top and the bottom of the frames that can be on screen in `view`, in buffer
/// coordinates and from the top. `ends_open` is that of [`is_line_of_box`].
pub(super) fn frames(
    view: &gtk::TextView,
    metrics: TagMetrics,
    ends_open: bool,
) -> Vec<(f64, f64)> {
    let visible = view.visible_rect();
    let pad = metrics.box_pad_px();
    let bottom_of_window = f64::from(visible.y() + visible.height()) + pad;
    // From one line above the window: the frame of a box reaches out of its lines.
    let (mut line, _) = view.line_at_y(visible.y() - pad.ceil() as i32);
    let is_open_line = |line: &gtk::TextIter| ends_open && line.is_end();
    let in_box = |line: &gtk::TextIter| is_line_of_box(line, ends_open);
    let is_first =
        |line: &gtk::TextIter| line_has(line, LITRPG_FIRST) || line_has(line, LITRPG_TOP);
    // Back to the first line of the box at the top of the window.
    while in_box(&line) && !is_first(&line) {
        let mut before = line;
        if !before.backward_line() || !in_box(&before) {
            break;
        }
        line = before;
    }
    let mut frames = Vec::new();
    let mut top = None;
    // Line by line to the bottom of the window. A box that goes on under it is
    // measured to its end, so that its edge does not show in the window.
    loop {
        let place = view.iter_location(&line);
        let space = f64::from(leading(view, &line));
        let line_top = f64::from(place.y()) - space;
        if top.is_none() && line_top > bottom_of_window {
            break;
        }
        if in_box(&line) {
            let first = *top.get_or_insert(line_top - pad);
            let is_last = is_last_line(&line) || line_has(&line, LITRPG_END);
            if is_last || is_open_line(&line) {
                let mut end = line;
                if !end.ends_line() {
                    end.forward_to_line_end();
                }
                let end = view.iter_location(&end);
                let last = f64::from(end.y() + end.height()) + space;
                frames.push((first, last + pad));
                top = None;
            }
        }
        // The empty last line of the book is a line too: GTK goes to it and says that it
        // did not. It stands still only where it was before, at the end of the text.
        let before = line;
        let has_next = line.forward_line();
        let is_at_empty_end = line != before && line.starts_line();
        if !has_next && !(is_at_empty_end && top.is_some()) {
            break;
        }
    }
    frames
}
