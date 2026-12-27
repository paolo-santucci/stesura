//! The picture of a dragged card.

use gtk::prelude::*;
use gtk::{gdk, graphene, gsk};

use crate::ui::page_theme::DRAG_SHADE;

/// Room round the picture, for its shadow and its corners.
const ROOM: f32 = 48.0;
/// The size of a dragged card for its own: it lies under the pointer, right over the
/// place to drop, and leaves the ends of the line there in sight.
const SCALE: f32 = 0.7;
/// How a dragged card leans, in degrees.
const ANGLE: f32 = -2.0;
/// The radius of the corners of a card (bible 6.5).
const RADIUS: f32 = 12.0;

/// The picture and the point of it that is under the pointer.
pub(super) struct Picture {
    pub(super) paintable: Option<gdk::Paintable>,
    pub(super) hot: (i32, i32),
}

/// The picture that follows the pointer, which took `card` at `x` and `y`: the card
/// as it is now, small beside its place, which is `width` wide.
pub(super) fn picture(card: &gtk::Widget, width: i32, x: f64, y: f64) -> Picture {
    let (own_width, own_height) = (card.width() as f32, card.height() as f32);
    let scale = SCALE * width as f32 / own_width.max(1.0);
    let (x, y) = (x as f32, y as f32);
    let (hot_x, hot_y) = (ROOM + x * scale, ROOM + y * scale);
    let snapshot = gtk::Snapshot::new();
    // It leans round the pointer, which so stays where it took the card.
    snapshot.translate(&graphene::Point::new(hot_x, hot_y));
    snapshot.rotate(ANGLE);
    snapshot.scale(scale, scale);
    snapshot.translate(&graphene::Point::new(-x, -y));
    let bounds = graphene::Rect::new(0.0, 0.0, own_width, own_height);
    let outline = gsk::RoundedRect::from_rect(bounds, RADIUS);
    snapshot.append_outset_shadow(&outline, &DRAG_SHADE, 0.0, 14.0, 0.0, 28.0);
    // Laid out and drawn here: the press leaves the card waiting for both, and
    // until then a paintable of the widget is empty.
    if let Some(board) = card.parent() {
        let place = card.compute_point(&board, &graphene::Point::zero());
        let place = place.unwrap_or_else(graphene::Point::zero);
        let (width, height) = (card.width(), card.height());
        card.measure(gtk::Orientation::Horizontal, -1);
        card.measure(gtk::Orientation::Vertical, width);
        let at = gtk::Allocation::new(place.x() as i32, place.y() as i32, width, height);
        card.size_allocate(&at, -1);
        snapshot.translate(&graphene::Point::new(-place.x(), -place.y()));
        board.snapshot_child(card, &snapshot);
    }
    let size = graphene::Size::new(
        own_width * scale + 2.0 * ROOM,
        own_height * scale + 2.0 * ROOM,
    );
    Picture {
        paintable: snapshot.to_paintable(Some(&size)),
        hot: (hot_x.round() as i32, hot_y.round() as i32),
    }
}
