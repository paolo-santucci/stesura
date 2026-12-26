//! Marks over the characters that decide where a line breaks and look like ordinary
//! ones, or like nothing (requirement EDT-07; design bible 4.2, `mark.nb-space`).
//!
//! They are paint only: the text, the file and every export keep the character and
//! nothing else.

use gtk::prelude::*;
use gtk::{gdk, graphene};

/// Width of the tick that stands for a soft hyphen, which has no width of its own.
pub(super) const TICK: f64 = 1.5;

/// Whether `c` has a mark: the spaces and the hyphen that keep a line together, and
/// the soft hyphen, where a word can break.
pub(super) fn is_marked(c: char) -> bool {
    matches!(
        c,
        '\u{A0}' | '\u{202F}' | '\u{2007}' | '\u{2011}' | '\u{AD}'
    )
}

/// Paints the marks of the text on screen in `view`, in buffer coordinates.
pub(super) fn paint(view: &gtk::TextView, snapshot: &gtk::Snapshot, colour: &gdk::RGBA) {
    let visible = view.visible_rect();
    let at = |y: i32| view.line_at_y(y).0;
    let mut iter = at(visible.y());
    let mut end = at(visible.y() + visible.height());
    end.forward_to_line_end();
    // Every character from the first paragraph on screen to the last.
    while iter < end {
        if is_marked(iter.char()) {
            let place = view.iter_location(&iter);
            let area = graphene::Rect::new(
                place.x() as f32,
                place.y() as f32,
                (place.width() as f32).max(TICK as f32),
                place.height() as f32,
            );
            snapshot.append_color(colour, &area);
        }
        iter.forward_char();
    }
}

#[cfg(test)]
mod tests {
    use super::is_marked;

    #[test]
    fn only_the_characters_that_hold_or_break_a_line_are_marked() {
        for c in ['\u{A0}', '\u{202F}', '\u{2007}', '\u{2011}', '\u{AD}'] {
            assert!(is_marked(c), "U+{:04X}", u32::from(c));
        }
        for c in [' ', '-', '\n', 'a', '\u{2009}', '\u{FFFC}'] {
            assert!(!is_marked(c), "U+{:04X}", u32::from(c));
        }
    }
}
