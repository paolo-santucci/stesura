//! The cover of a screenplay: a typed title on card stock, held by two brass brads
//! (SCR-01, mockup 83).

use gettextrs::pgettext;
use gtk::prelude::*;
use gtk::{gdk, graphene, gsk, pango};

use super::{pango_context, rectangle, CoverText, HEIGHT, WIDTH};

/// The colours of the things drawn, which are the same in the light and the dark style:
/// a cover is a picture.
const CARD: [u8; 3] = [0xd9, 0xc9, 0xa3];
const BRASS: [u8; 3] = [0xb9, 0x8a, 0x2f];
const BRASS_EDGE: [u8; 3] = [0x93, 0x71, 0x2f];
const INK: [u8; 3] = [0x2a, 0x24, 0x1a];

/// The centres of the brads and their radius.
const BRADS: [(f64, f64); 2] = [(11.0, 34.0), (11.0, 176.0)];
const BRAD: f64 = 5.0;

const FAMILY: &str = "Courier Prime, monospace";
/// Sizes of the letters, and the free space at each side of a long title.
const TITLE: f64 = 12.0;
const NAME: f64 = 8.0;
const SIDE: f64 = 20.0;
/// The middle of the title, and from its last line to the two lines under it.
const MIDDLE: f64 = 81.0;
const AFTER_TITLE: f64 = 11.0;
const LEADING: f64 = 14.0;

/// A line of letters, and where it goes.
struct Typed {
    layout: pango::Layout,
    top: f64,
}

/// The words of a cover, set once.
pub(super) struct Lettering(Vec<Typed>);

impl std::fmt::Debug for Lettering {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "Lettering({} blocks)", self.0.len())
    }
}

impl Lettering {
    pub(super) fn set(text: &CoverText) -> Self {
        let context = pango_context();
        let title = layout(&context, &text.title.to_uppercase(), TITLE);
        let underline = pango::AttrList::new();
        underline.insert(pango::AttrInt::new_underline(pango::Underline::Single));
        title.set_attributes(Some(&underline));
        let height = f64::from(title.size().1) / f64::from(pango::SCALE);
        let top = MIDDLE - height / 2.0;
        let mut lines = vec![Typed { layout: title, top }];
        if !text.author.is_empty() {
            let first = top + height + AFTER_TITLE;
            let credit = pgettext("title page of a screenplay", "Written by");
            for (index, words) in [credit, text.author.clone()].iter().enumerate() {
                #[allow(clippy::cast_precision_loss)]
                let top = first + LEADING * index as f64;
                lines.push(Typed {
                    layout: layout(&context, words, NAME),
                    top,
                });
            }
        }
        Self(lines)
    }
}

#[allow(clippy::cast_possible_truncation)]
fn layout(context: &pango::Context, text: &str, size: f64) -> pango::Layout {
    let units = f64::from(pango::SCALE);
    let mut font = pango::FontDescription::from_string(FAMILY);
    font.set_absolute_size(size * units);
    let layout = pango::Layout::new(context);
    layout.set_font_description(Some(&font));
    layout.set_width(((f64::from(WIDTH) - 2.0 * SIDE) * units) as i32);
    layout.set_alignment(pango::Alignment::Center);
    layout.set_wrap(pango::WrapMode::WordChar);
    // A long title has four lines, and then dots.
    layout.set_height(-4);
    layout.set_ellipsize(pango::EllipsizeMode::End);
    layout.set_text(text);
    layout
}

fn color([red, green, blue]: [u8; 3]) -> gdk::RGBA {
    let part = |own: u8| f32::from(own) / 255.0;
    gdk::RGBA::new(part(red), part(green), part(blue), 1.0)
}

/// Draws the cover over `width` by `height`. The measures are those of a cover on the
/// shelf, drawn under a scale.
#[allow(clippy::cast_possible_truncation)]
pub(super) fn draw(snapshot: &gtk::Snapshot, lettering: &Lettering, width: f64, height: f64) {
    let (own_width, own_height) = (f64::from(WIDTH), f64::from(HEIGHT));
    snapshot.save();
    snapshot.scale((width / own_width) as f32, (height / own_height) as f32);
    snapshot.append_color(&color(CARD), &rectangle(0.0, 0.0, own_width, own_height));
    for (x, y) in BRADS {
        let place = rectangle(x - BRAD, y - BRAD, 2.0 * BRAD, 2.0 * BRAD);
        let disc = gsk::RoundedRect::from_rect(place, BRAD as f32);
        snapshot.push_rounded_clip(&disc);
        snapshot.append_color(&color(BRASS), &place);
        snapshot.pop();
        snapshot.append_border(&disc, &[1.0; 4], &[color(BRASS_EDGE); 4]);
    }
    for line in &lettering.0 {
        snapshot.save();
        snapshot.translate(&graphene::Point::new(SIDE as f32, line.top as f32));
        snapshot.append_layout(&line.layout, &color(INK));
        snapshot.restore();
    }
    snapshot.restore();
}
