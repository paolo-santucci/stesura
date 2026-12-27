//! The picture of a dragged card, or of several dragged together (mockup 42).

use gtk::prelude::*;
use gtk::{gdk, graphene, gsk, pango};

use crate::ui::page_theme::{DRAG_SHADE, ON_ACCENT, UNDER_SHADE};

/// Room round the picture, for its shadow and its corners.
const ROOM: f32 = 48.0;
/// The size of a dragged card for its own: it lies under the pointer, right over the
/// place to drop, and leaves the ends of the line there in sight.
const SCALE: f32 = 0.7;
/// How a dragged card leans, in degrees.
const ANGLE: f32 = -2.0;
/// The radius of the corners of a card (bible 6.5).
const RADIUS: f32 = 12.0;
/// How far the card under the dragged one shows, to the right and below.
const UNDER: f32 = 7.0;
/// The least height and width of the pill with the number of cards.
const PILL: f32 = 24.0;
/// The room beside the number in its pill, on both sides together.
const PILL_PADDING: f32 = 12.0;

/// The picture and the point of it that is under the pointer.
pub(in crate::ui) struct Picture {
    pub(in crate::ui) paintable: Option<gdk::Paintable>,
    pub(in crate::ui) hot: (i32, i32),
}

/// The picture that follows the pointer, which took `card` at a point of it: the card
/// as it is now, small beside its place, which is `width` wide. When `count` cards move
/// together, a second one shows under it and a pill at its corner says how many they are.
pub(in crate::ui) fn picture(
    card: &gtk::Widget,
    width: i32,
    (x, y): (f64, f64),
    count: usize,
) -> Picture {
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
    // Laid out here: the press leaves the card waiting for it, and until then a
    // paintable of the widget is empty.
    let face = face_of(card);
    if count > 1 {
        snapshot.save();
        snapshot.translate(&graphene::Point::new(UNDER / scale, UNDER / scale));
        snapshot.append_outset_shadow(&outline, &DRAG_SHADE, 0.0, 14.0, 0.0, 28.0);
        if let Some(face) = &face {
            snapshot.append_node(face);
        }
        snapshot.push_rounded_clip(&outline);
        snapshot.append_color(&UNDER_SHADE, &bounds);
        snapshot.pop();
        snapshot.restore();
    }
    snapshot.append_outset_shadow(&outline, &DRAG_SHADE, 0.0, 14.0, 0.0, 28.0);
    if let Some(face) = &face {
        snapshot.append_node(face);
    }
    if count > 1 {
        snapshot.translate(&graphene::Point::new(own_width, 0.0));
        snapshot.scale(1.0 / scale, 1.0 / scale);
        snapshot.rotate(-ANGLE);
        draw_count(&snapshot, card, count);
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

/// `card` laid out in its place and drawn with its corner at zero; `None` for a card
/// that is on no board or draws nothing.
fn face_of(card: &gtk::Widget) -> Option<gsk::RenderNode> {
    let board = card.parent()?;
    let place = card.compute_point(&board, &graphene::Point::zero());
    let place = place.unwrap_or_else(graphene::Point::zero);
    let (width, height) = (card.width(), card.height());
    // Only for this picture: no outline of a selection and no ring of the focus.
    card.add_css_class("lifted");
    card.measure(gtk::Orientation::Horizontal, -1);
    card.measure(gtk::Orientation::Vertical, width);
    let at = gtk::Allocation::new(place.x() as i32, place.y() as i32, width, height);
    card.size_allocate(&at, -1);
    let snapshot = gtk::Snapshot::new();
    snapshot.translate(&graphene::Point::new(-place.x(), -place.y()));
    board.snapshot_child(card, &snapshot);
    card.remove_css_class("lifted");
    snapshot.to_node()
}

/// Draws the number of cards in a pill of the system accent whose middle is at zero.
/// The type is that of the window, not of the page, and follows the text size.
fn draw_count(snapshot: &gtk::Snapshot, card: &gtk::Widget, count: usize) {
    let window = card.root().and_upcast::<gtk::Widget>();
    let label = window
        .as_ref()
        .unwrap_or(card)
        .create_pango_layout(Some(&count.to_string()));
    let look = pango::AttrList::new();
    look.insert(pango::AttrInt::new_weight(pango::Weight::Bold));
    look.insert(pango::AttrFloat::new_scale(pango::SCALE_SMALL));
    label.set_attributes(Some(&look));
    let (text_width, text_height) = label.pixel_size();
    let (text_width, text_height) = (text_width as f32, text_height as f32);
    let height = PILL.max(text_height);
    let width = height.max(text_width + PILL_PADDING);
    let pill = graphene::Rect::new(-width / 2.0, -height / 2.0, width, height);
    snapshot.push_rounded_clip(&gsk::RoundedRect::from_rect(pill, height / 2.0));
    snapshot.append_color(&adw::StyleManager::default().accent_color_rgba(), &pill);
    snapshot.pop();
    snapshot.translate(&graphene::Point::new(-text_width / 2.0, -text_height / 2.0));
    snapshot.append_layout(&label, &ON_ACCENT.rgba());
}
