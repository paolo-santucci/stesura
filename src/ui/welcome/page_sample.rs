//! A piece of a page with a real paragraph in the chosen font and drop cap, for the
//! first start (LIB-01, EDT-04, EDT-06, bible 4.3).

use gettextrs::gettext;
use gtk::subclass::prelude::*;
use gtk::{gdk, glib, graphene, pango, prelude::*};
use stesura_core::page_style::{BodyFont, DropCap};

use crate::ui::page_theme::PageTheme;

const HEIGHT: i32 = 200;
/// The margin of the paragraph inside the sample.
const MARGIN: f32 = 44.0;
const TOP: f32 = 26.0;
const TEXT_PX: f64 = 16.0;
const LINE: f32 = 26.0;
/// Between the initial and the text beside it.
const GAP: f32 = 8.0;
/// Capitals are about this part of the size in the body fonts.
const CAPITAL: f64 = 0.68;

mod imp {
    use super::*;
    use std::cell::Cell;

    #[derive(Default)]
    pub struct PageSample {
        pub(super) font: Cell<BodyFont>,
        pub(super) drop_cap: Cell<DropCap>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for PageSample {
        const NAME: &'static str = "StesuraPageSample";
        type Type = super::PageSample;
        type ParentType = gtk::Widget;

        fn class_init(class: &mut Self::Class) {
            class.set_accessible_role(gtk::AccessibleRole::Img);
        }
    }

    impl ObjectImpl for PageSample {}

    impl WidgetImpl for PageSample {
        fn measure(&self, orientation: gtk::Orientation, _for_size: i32) -> (i32, i32, i32, i32) {
            match orientation {
                gtk::Orientation::Vertical => (HEIGHT, HEIGHT, -1, -1),
                _ => (280, 520, -1, -1),
            }
        }

        fn snapshot(&self, snapshot: &gtk::Snapshot) {
            self.obj().draw(snapshot);
        }
    }
}

glib::wrapper! {
    pub struct PageSample(ObjectSubclass<imp::PageSample>)
        @extends gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl PageSample {
    pub(super) fn new() -> Self {
        let sample: Self = glib::Object::builder()
            .property("overflow", gtk::Overflow::Hidden)
            .build();
        sample.add_css_class("card");
        let label = gettext("A paragraph with this font and drop cap");
        sample.update_property(&[gtk::accessible::Property::Label(&label)]);
        sample
    }

    pub(super) fn set_font(&self, font: BodyFont) {
        self.imp().font.set(font);
        self.queue_draw();
    }

    pub(super) fn set_drop_cap(&self, style: DropCap) {
        self.imp().drop_cap.set(style);
        self.queue_draw();
    }

    #[allow(clippy::cast_precision_loss)]
    fn draw(&self, snapshot: &gtk::Snapshot) {
        let mut theme = PageTheme::current();
        theme.font = self.imp().font.get();
        let (width, height) = (self.width() as f32, self.height() as f32);
        let sheet = graphene::Rect::new(0.0, 0.0, width, height);
        snapshot.append_color(&theme.sheet.rgba(), &sheet);

        let paragraph = gettext("The ferry left at nine, though nobody on the quay believed it would. Elio stood under the harbour lamp with his collar up and counted the crates of paraffin a second time, because counting was easier than deciding whether he wanted to be on board.");
        let room = width - 2.0 * MARGIN;
        let ink = theme.ink.rgba();
        let family = theme.font_families();
        let style = self.imp().drop_cap.get();
        let initial = paragraph.chars().next().zip(style.family());
        let Some((letter, initial_family)) = initial else {
            let text = self.paragraph(&family, &paragraph, room);
            self.place(snapshot, &text, MARGIN, TOP, &ink);
            return;
        };
        let rest = &paragraph[letter.len_utf8()..];

        // The initial stands on the baseline of its last line and reaches the top of
        // the capitals of the first one.
        let lines_above = u16::try_from(DropCap::LINES - 1).unwrap_or(0);
        let tall = f64::from(LINE) * f64::from(lines_above) + TEXT_PX * CAPITAL;
        let letter = letter.to_string();
        let probe = self.layout(initial_family, 100.0, &letter);
        let (ink_box, _) = probe.extents();
        let px = 100.0 * tall / (f64::from(ink_box.height()) / f64::from(pango::SCALE)).max(1.0);
        let capital = self.layout(initial_family, px, &letter);
        #[allow(clippy::cast_possible_truncation)]
        let beside = capital.pixel_size().0 as f32 + (px * style.overhang(&letter)) as f32 + GAP;

        // The lines beside it are narrower: where the third ends, the full width
        // begins again.
        let narrow = self.paragraph(&family, rest, room - beside);
        let last = i32::try_from(DropCap::LINES).unwrap_or(3) - 1;
        let end = narrow.line_readonly(last).map_or(rest.len(), |line| {
            usize::try_from(line.start_index() + line.length()).unwrap_or(rest.len())
        });
        let first = self.paragraph(&family, rest[..end].trim_end(), room - beside);
        first.set_justify_last_line(true);
        let below = self.paragraph(&family, rest[end..].trim_start(), room);

        self.place(snapshot, &first, MARGIN + beside, TOP, &ink);
        #[allow(clippy::cast_possible_truncation)]
        let baseline = TOP + self.baseline(&first) + LINE * f32::from(lines_above);
        self.place(
            snapshot,
            &capital,
            MARGIN,
            baseline - self.baseline(&capital),
            &ink,
        );
        self.place(
            snapshot,
            &below,
            MARGIN,
            TOP + LINE * (f32::from(lines_above) + 1.0),
            &ink,
        );
    }

    fn layout(&self, family: &str, px: f64, text: &str) -> pango::Layout {
        let layout = self.create_pango_layout(Some(text));
        let mut font = pango::FontDescription::new();
        font.set_family(family);
        font.set_absolute_size(px * f64::from(pango::SCALE));
        layout.set_font_description(Some(&font));
        layout
    }

    /// A justified paragraph `room` wide, with a line every [`LINE`] pixels.
    #[allow(clippy::cast_possible_truncation)]
    fn paragraph(&self, family: &str, text: &str, room: f32) -> pango::Layout {
        let layout = self.layout(family, TEXT_PX, text);
        let attributes = pango::AttrList::new();
        let line = f64::from(LINE) * f64::from(pango::SCALE);
        attributes.insert(pango::AttrInt::new_line_height_absolute(line as i32));
        layout.set_attributes(Some(&attributes));
        layout.set_width((f64::from(room) * f64::from(pango::SCALE)) as i32);
        layout.set_wrap(pango::WrapMode::Word);
        layout.set_justify(true);
        layout
    }

    /// The first baseline of `layout`, from its top.
    #[allow(clippy::cast_possible_truncation)]
    fn baseline(&self, layout: &pango::Layout) -> f32 {
        (f64::from(layout.baseline()) / f64::from(pango::SCALE)) as f32
    }

    fn place(
        &self,
        snapshot: &gtk::Snapshot,
        layout: &pango::Layout,
        x: f32,
        y: f32,
        ink: &gdk::RGBA,
    ) {
        snapshot.save();
        snapshot.translate(&graphene::Point::new(x, y));
        snapshot.append_layout(layout, ink);
        snapshot.restore();
    }
}
