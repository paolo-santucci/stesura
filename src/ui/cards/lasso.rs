//! Selecting cards by drawing a rectangle on the empty board (OUT-06).

use std::rc::Rc;

use gtk::prelude::*;
use gtk::{gdk, graphene};

use super::geometry::Rect;

/// How far the pointer goes before a press becomes a rectangle, in pixels.
const THRESHOLD: f64 = 8.0;

/// What the board does for the rectangle.
pub(super) trait Lassoed {
    /// Whether a card is at this point of the board.
    fn is_on_card(&self, x: f64, y: f64) -> bool;

    /// The author began to draw; with `adds` the cards already selected stay so.
    fn begin(&self, adds: bool);

    /// Shows the rectangle and selects the cards it touches.
    fn draw(&self, rect: Rect);

    fn end(&self);
}

/// The cards of `rects` that `lasso` touches.
pub(super) fn touched(rects: &[Rect], lasso: Rect) -> Vec<usize> {
    let touches = |rect: &Rect| {
        rect.x < lasso.x + lasso.width
            && lasso.x < rect.x + rect.width
            && rect.y < lasso.bottom()
            && lasso.y < rect.bottom()
    };
    let cards = rects.iter().enumerate();
    let found = cards.filter(|(_, rect)| touches(rect));
    found.map(|(index, _)| index).collect()
}

/// The rectangle between two corners, a pixel wide at least.
fn between(one: (f64, f64), other: (f64, f64)) -> Rect {
    let edge = |a: f64, b: f64| (a.min(b).round() as i32, (a - b).abs().round() as i32);
    let ((x, width), (y, height)) = (edge(one.0, other.0), edge(one.1, other.1));
    Rect {
        x,
        y,
        width: width.max(1),
        height: height.max(1),
    }
}

/// Draws on `view`, the scrolled window of `board`, whose own places the rectangle
/// is in: it so stays on the cards while the view scrolls.
pub(super) fn connect(
    view: &gtk::ScrolledWindow,
    board: &gtk::Widget,
    lassoed: &Rc<impl Lassoed + 'static>,
) {
    let drag = gtk::GestureDrag::new();
    let start = Rc::new(std::cell::Cell::new(None::<(f64, f64)>));
    let drawing = Rc::new(std::cell::Cell::new(false));
    let on_board = {
        let (view, board) = (view.downgrade(), board.downgrade());
        move |x: f64, y: f64| {
            let point = graphene::Point::new(x as f32, y as f32);
            let point = view.upgrade()?.compute_point(&board.upgrade()?, &point)?;
            Some((f64::from(point.x()), f64::from(point.y())))
        }
    };
    drag.connect_drag_begin({
        let (start, drawing, on_board) = (start.clone(), drawing.clone(), on_board.clone());
        let weak = Rc::downgrade(lassoed);
        move |drag, x, y| {
            drawing.set(false);
            // A finger on the empty board scrolls it.
            let device = drag.current_event_device();
            let is_touch =
                device.is_some_and(|device| device.source() == gdk::InputSource::Touchscreen);
            let from = on_board(x, y).filter(|_| !is_touch);
            let free = |(x, y): &(f64, f64)| {
                weak.upgrade()
                    .is_some_and(|board| !board.is_on_card(*x, *y))
            };
            start.set(from.filter(free));
            // A press that is not for the lasso is left alone, not denied: the release
            // of a dragged card never comes here, and a denied press without one keeps
            // the next press away as well.
        }
    });
    drag.connect_drag_update({
        let (start, drawing) = (start.clone(), drawing.clone());
        let weak = Rc::downgrade(lassoed);
        move |drag, x, y| {
            let (Some(board), Some(from), Some((left, top))) =
                (weak.upgrade(), start.get(), drag.start_point())
            else {
                return;
            };
            if !drawing.get() {
                if x.hypot(y) < THRESHOLD {
                    return;
                }
                drag.set_state(gtk::EventSequenceState::Claimed);
                drawing.set(true);
                let adds = gdk::ModifierType::CONTROL_MASK | gdk::ModifierType::SHIFT_MASK;
                board.begin(drag.current_event_state().intersects(adds));
            }
            if let Some(to) = on_board(left + x, top + y) {
                board.draw(between(from, to));
            }
        }
    });
    let weak = Rc::downgrade(lassoed);
    drag.connect_end(move |_, _| {
        if let Some(board) = weak.upgrade().filter(|_| drawing.replace(false)) {
            board.end();
        }
    });
    view.add_controller(drag);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rectangle_takes_the_cards_it_touches_from_any_corner() {
        let card = |x, y| Rect {
            x,
            y,
            width: 100,
            height: 50,
        };
        let cards = [card(0, 0), card(110, 0), card(0, 60)];
        let lasso = between((130.0, 40.0), (105.0, 10.0));
        assert_eq!(touched(&cards, lasso), [1]);
        assert_eq!(
            touched(&cards, between((90.0, 40.0), (120.0, 70.0))),
            [0, 1, 2]
        );
        // The space between the cards.
        assert!(touched(&cards, between((101.0, 0.0), (109.0, 50.0))).is_empty());
    }
}
