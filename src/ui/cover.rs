//! The generated cover of a book as a picture GTK can show at any size (COV-01).
//!
//! [`stesura_core::cover`] says what is on it. Here the abstract picture is painted
//! once into a texture ([`art`]) and the lettering is drawn over it as text each
//! time, so it is sharp at every size. Nothing is painted before the cover is first
//! on screen.
//!
//! A picture of the author, or one painted from the text, takes the place of the
//! abstract one (COV-02, COV-03). It is read away from the main thread; when it cannot
//! be read, the generated cover stands in for it. The author's own picture has no
//! lettering: it is a cover already.

mod art;
mod script;

use std::cell::{OnceCell, RefCell};
use std::rc::Rc;

use gtk::prelude::*;
use gtk::subclass::prelude::*;
use gtk::{gdk, gio, glib, graphene, gsk, pango};
use stesura_core::cover::{
    Anchor, Face, Ink, Lettering, Line, Seed, TypeLayout, PADDING, TILE_HEIGHT, TILE_WIDTH,
};
use stesura_core::storage::{BookCovers, BookFormat, CoverChoice, CoverFile, Library, Manifest};

pub(super) use art::Art;
use uuid::Uuid;

/// Width of a cover on the shelf (design bible 6.6).
pub(super) const WIDTH: i32 = 140;
/// Its height: 2:3.
pub(super) const HEIGHT: i32 = 210;
/// The size a cover asks for by itself: under the smallest of the shelf, which gives
/// each cover its size, and that of a cover while it is dragged.
const OWN_SIZE: (i32, i32) = (100, 150);

/// What the cover shows.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(super) struct CoverText {
    pub(super) seed: Seed,
    pub(super) title: String,
    pub(super) author: String,
    /// The picture in place of the abstract one.
    pub(super) picture: Option<(CoverChoice, CoverFile)>,
    /// It is the typed cover of a screenplay.
    pub(super) is_script: bool,
}

impl CoverText {
    /// What is on the cover of the book of `manifest`, which has `covers`.
    pub(super) fn of_book(manifest: &Manifest, covers: &BookCovers) -> Self {
        let book = &manifest.book;
        Self {
            seed: Seed::of_book(book.id, book.cover_seed),
            title: book.title.clone(),
            author: book.author.clone().unwrap_or_default(),
            picture: covers.shown().map(|(choice, file)| (choice, file.clone())),
            is_script: book.format == BookFormat::Screenplay,
        }
    }
}

/// What a cover is drawn from, once it was needed.
#[derive(Debug)]
struct Painted {
    art: gdk::Texture,
    /// `None` on the author's own picture.
    lettering: Option<Lettering>,
    context: pango::Context,
}

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct Cover {
        pub(super) text: OnceCell<CoverText>,
        /// `None` until the cover is first on screen, and while a picture is read.
        pub(super) painted: RefCell<Option<Rc<Painted>>>,
        /// The words of the cover of a screenplay, which has no picture.
        pub(super) typed: OnceCell<script::Lettering>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for Cover {
        const NAME: &'static str = "StesuraCover";
        type Type = super::Cover;
        type Interfaces = (gdk::Paintable,);
    }

    impl ObjectImpl for Cover {}

    impl PaintableImpl for Cover {
        fn intrinsic_width(&self) -> i32 {
            OWN_SIZE.0
        }

        fn intrinsic_height(&self) -> i32 {
            OWN_SIZE.1
        }

        fn flags(&self) -> gdk::PaintableFlags {
            let text = self.text.get();
            if text.is_some_and(|text| text.picture.is_none()) {
                gdk::PaintableFlags::STATIC_SIZE | gdk::PaintableFlags::STATIC_CONTENTS
            } else {
                gdk::PaintableFlags::STATIC_SIZE
            }
        }

        fn snapshot(&self, snapshot: &gdk::Snapshot, width: f64, height: f64) {
            let Some(snapshot) = snapshot.downcast_ref::<gtk::Snapshot>() else {
                return;
            };
            let text = self.text.get().expect("new() sets the text");
            if text.is_script {
                let typed = self.typed.get_or_init(|| script::Lettering::set(text));
                script::draw(snapshot, typed, width, height);
                return;
            }
            if text.picture.is_none() && self.painted.borrow().is_none() {
                self.painted.replace(Some(Rc::new(generated(text))));
            }
            let painted = self.painted.borrow().clone();
            if let Some(painted) = painted {
                draw(snapshot, &painted, width, height);
            }
        }
    }
}

glib::wrapper! {
    pub struct Cover(ObjectSubclass<imp::Cover>) @implements gdk::Paintable;
}

impl Cover {
    /// The cover with `text`, of a book of `library`, whose picture is read at once.
    pub(super) fn new(text: CoverText, library: &Library, book: Uuid) -> Self {
        let cover = Self::generated(text);
        if let Some((_, file)) = cover.imp().text.get().and_then(|text| text.picture.clone()) {
            let (library, weak) = (library.clone(), cover.downgrade());
            glib::spawn_future_local(async move {
                let read = gio::spawn_blocking(move || {
                    let bytes = library.read_book_cover(book, &file).ok()?;
                    Art::of_picture(bytes)
                });
                let art = read.await.ok().flatten();
                if let Some(cover) = weak.upgrade() {
                    cover.show_picture(art);
                }
            });
        }
        cover
    }

    /// The cover with `text`, which has no picture to read.
    pub(super) fn generated(text: CoverText) -> Self {
        let cover: Self = glib::Object::new();
        let set = cover.imp().text.set(text);
        set.expect("a new cover has no text");
        cover
    }

    /// Shows `art`, or the generated cover when the picture could not be read.
    fn show_picture(&self, art: Option<Art>) {
        let text = self.imp().text.get().expect("new() sets the text");
        let is_own = matches!(text.picture, Some((CoverChoice::Picture, _)));
        let painted = match art {
            Some(art) => paint(art, (!is_own).then_some(text)),
            None => generated(text),
        };
        self.imp().painted.replace(Some(Rc::new(painted)));
        self.invalidate_contents();
    }

    /// Which of the covers of its book this is.
    pub(super) fn choice(&self) -> CoverChoice {
        let picture = self.imp().text.get().and_then(|text| text.picture.as_ref());
        picture.map_or(CoverChoice::Generated, |picture| picture.0)
    }

    /// The cover as pixels, `width` by `height`, for a file. `renderer` is the one of
    /// a window on screen. `None` when there is nothing to draw.
    ///
    /// The pixels are in memory, so they can be packed on another thread.
    pub(super) fn picture(
        &self,
        renderer: &gsk::Renderer,
        width: i32,
        height: i32,
    ) -> Option<gdk::MemoryTexture> {
        let snapshot = gtk::Snapshot::new();
        gdk::prelude::PaintableExt::snapshot(self, &snapshot, width.into(), height.into());
        let node = snapshot.to_node()?;
        #[allow(clippy::cast_precision_loss)]
        let bounds = graphene::Rect::new(0.0, 0.0, width as f32, height as f32);
        let drawn = renderer.render_texture(node, Some(&bounds));
        let mut download = gdk::TextureDownloader::new(&drawn);
        download.set_format(gdk::MemoryFormat::R8g8b8a8Premultiplied);
        let (pixels, stride) = download.download_bytes();
        Some(gdk::MemoryTexture::new(
            width,
            height,
            gdk::MemoryFormat::R8g8b8a8Premultiplied,
            &pixels,
            stride,
        ))
    }
}

fn generated(text: &CoverText) -> Painted {
    paint(Art::paint(&text.seed), Some(text))
}

/// `art` with the title and the author of `text` on it, or as it is without.
fn paint(art: Art, text: Option<&CoverText>) -> Painted {
    let context = pango_context();
    let lettering = text.map(|text| {
        Lettering::set(
            &text.seed,
            &text.title,
            &text.author,
            &|text, face| {
                let layout = layout(&context, text, face, 100.0, 0.0);
                f64::from(layout.size().0) / f64::from(pango::SCALE)
            },
            &|region| art.ink_over(region),
        )
    });
    Painted {
        art: art.into_texture(),
        lettering,
        context,
    }
}

/// A text context that sets letters where they fall, not on whole pixels: the
/// lettering is drawn at many sizes and must keep its proportions.
fn pango_context() -> pango::Context {
    let context = gtk::Label::new(None).create_pango_context();
    context.set_round_glyph_positions(false);
    context
}

#[allow(clippy::cast_possible_truncation)]
fn layout(
    context: &pango::Context,
    text: &str,
    face: Face,
    size: f64,
    spacing: f64,
) -> pango::Layout {
    let units = f64::from(pango::SCALE);
    let mut font = pango::FontDescription::from_string(face.family());
    font.set_weight(match face.weight() {
        900 => pango::Weight::Heavy,
        700 => pango::Weight::Bold,
        600 => pango::Weight::Semibold,
        _ => pango::Weight::Normal,
    });
    if face.is_italic() {
        font.set_style(pango::Style::Italic);
    }
    font.set_absolute_size(size * units);
    let attributes = pango::AttrList::new();
    attributes.insert(pango::AttrInt::new_letter_spacing((spacing * units) as i32));
    let layout = pango::Layout::new(context);
    layout.set_font_description(Some(&font));
    layout.set_attributes(Some(&attributes));
    layout.set_text(text);
    layout
}

/// Draws the cover over `width` by `height`. The measures of the lettering are
/// those of its own space, drawn under a scale.
#[allow(clippy::cast_possible_truncation)]
fn draw(snapshot: &gtk::Snapshot, painted: &Painted, width: f64, height: f64) {
    let bounds = graphene::Rect::new(0.0, 0.0, width as f32, height as f32);
    snapshot.push_clip(&bounds);
    snapshot.append_scaled_texture(&painted.art, gsk::ScalingFilter::Trilinear, &bounds);
    if let Some(lettering) = &painted.lettering {
        snapshot.save();
        snapshot.scale((width / TILE_WIDTH) as f32, (height / TILE_HEIGHT) as f32);
        draw_ground(snapshot, lettering);
        draw_text(snapshot, &painted.context, lettering);
        snapshot.restore();
    }
    snapshot.pop();
}

#[allow(clippy::cast_possible_truncation)]
fn rectangle(left: f64, top: f64, width: f64, height: f64) -> graphene::Rect {
    graphene::Rect::new(left as f32, top as f32, width as f32, height as f32)
}

/// White or near-black, as a share of solid.
fn letters(ink: Ink, opacity: f32) -> gdk::RGBA {
    let level = if ink.white { 1.0 } else { 20.0 / 255.0 };
    gdk::RGBA::new(level, level, level, opacity)
}

/// What stands behind letters of `ink`: the other end of the scale.
fn veil(ink: Ink, opacity: f32) -> gdk::RGBA {
    let level = if ink.white { 0.0 } else { 1.0 };
    gdk::RGBA::new(level, level, level, opacity)
}

/// The band or the veil behind the title, the frame and the rule.
fn draw_ground(snapshot: &gtk::Snapshot, lettering: &Lettering) {
    let ink = lettering.ink;
    if let Some((top, height)) = lettering.band {
        let color = if ink.white {
            gdk::RGBA::new(10.0 / 255.0, 10.0 / 255.0, 10.0 / 255.0, 0.78)
        } else {
            veil(ink, 0.86)
        };
        snapshot.append_color(&color, &rectangle(0.0, top, TILE_WIDTH, height));
    } else if ink.needs_veil && !lettering.title.is_empty() {
        draw_veil(snapshot, lettering.layout.anchor(), ink);
    }
    match lettering.layout {
        TypeLayout::FramedCapitals => {
            let frame = rectangle(4.25, 4.25, TILE_WIDTH - 8.5, TILE_HEIGHT - 8.5);
            let color = letters(ink, 0.6);
            snapshot.append_border(
                &gsk::RoundedRect::from_rect(frame, 0.0),
                &[1.5; 4],
                &[color; 4],
            );
        }
        TypeLayout::RuleAndTitle => {
            snapshot.append_color(&letters(ink, 1.0), &rectangle(PADDING, 10.0, 26.0, 4.0));
        }
        _ => {}
    }
}

#[allow(clippy::cast_possible_truncation)]
fn draw_veil(snapshot: &gtk::Snapshot, anchor: Anchor, ink: Ink) {
    let stops = |first: f32, last: f32, end: f32| {
        [
            gsk::ColorStop::new(0.0, veil(ink, first)),
            gsk::ColorStop::new(end, veil(ink, last)),
        ]
    };
    let across = |top: f64, bottom: f64, from: f64, to: f64, opacity: f32| {
        snapshot.append_linear_gradient(
            &rectangle(0.0, top, TILE_WIDTH, bottom - top),
            &graphene::Point::new(0.0, from as f32),
            &graphene::Point::new(0.0, to as f32),
            &stops(0.0, opacity, 1.0),
        );
    };
    match anchor {
        Anchor::Top => across(0.0, TILE_HEIGHT * 0.7, TILE_HEIGHT * 0.7, 0.0, 0.6),
        Anchor::Foot => across(
            TILE_HEIGHT * 0.3,
            TILE_HEIGHT,
            TILE_HEIGHT * 0.3,
            TILE_HEIGHT,
            0.65,
        ),
        Anchor::Middle => snapshot.append_radial_gradient(
            &rectangle(0.0, 0.0, TILE_WIDTH, TILE_HEIGHT),
            &graphene::Point::new((TILE_WIDTH / 2.0) as f32, (TILE_HEIGHT / 2.0) as f32),
            (TILE_HEIGHT * 0.5) as f32,
            (TILE_HEIGHT * 0.5) as f32,
            0.0,
            1.0,
            &stops(0.5, 0.0, 0.72),
        ),
    }
}

fn draw_text(snapshot: &gtk::Snapshot, context: &pango::Context, lettering: &Lettering) {
    let ink = lettering.ink;
    let banded = lettering.band.is_some();
    // On the band the letters need no shadow to stand out.
    if !banded {
        let shadow = if ink.white { 0.45 } else { 0.3 };
        snapshot.push_shadow(&[gsk::Shadow::new(veil(ink, shadow), 0.0, 1.0, 6.0)]);
    }
    for line in &lettering.title {
        draw_line(snapshot, (context, lettering), line, &letters(ink, 1.0));
    }
    if !banded {
        snapshot.pop();
    }
    if let Some(top) = lettering.dash {
        let dash = rectangle(TILE_WIDTH / 2.0 - 8.0, top, 16.0, 1.5);
        snapshot.append_color(&letters(ink, 0.7), &dash);
    }
    let Some(author) = &lettering.author else {
        return;
    };
    let ink = lettering.author_ink;
    if ink.needs_veil && !banded {
        let layout = line_layout(context, author);
        let (left, width) = across(lettering, &layout);
        let plate = rectangle(
            left - 6.0,
            author.top - 3.0,
            width + 12.0,
            author.size + 6.0,
        );
        snapshot.append_color(&veil(ink, if ink.white { 0.5 } else { 0.6 }), &plate);
    }
    draw_line(snapshot, (context, lettering), author, &letters(ink, 0.9));
}

fn line_layout(context: &pango::Context, line: &Line) -> pango::Layout {
    layout(context, &line.text, line.face, line.size, line.spacing)
}

/// The left edge and the width of a line: at the left when the title starts at the
/// top, else in the middle.
fn across(lettering: &Lettering, layout: &pango::Layout) -> (f64, f64) {
    let width = f64::from(layout.size().0) / f64::from(pango::SCALE);
    let left = match lettering.layout.anchor() {
        Anchor::Top => PADDING,
        Anchor::Middle | Anchor::Foot => (TILE_WIDTH - width) / 2.0,
    };
    (left, width)
}

/// Draws a line with the top of its letters, the ascent as a share of the size, at
/// `line.top`: a font says how much space it wants above, which is not always in it.
#[allow(clippy::cast_possible_truncation)]
fn draw_line(
    snapshot: &gtk::Snapshot,
    (context, lettering): (&pango::Context, &Lettering),
    line: &Line,
    color: &gdk::RGBA,
) {
    let layout = line_layout(context, line);
    let baseline = f64::from(layout.baseline()) / f64::from(pango::SCALE);
    let height = f64::from(layout.size().1) / f64::from(pango::SCALE);
    let top = line.top + baseline / height.max(1.0) * line.size - baseline;
    let (left, _) = across(lettering, &layout);
    snapshot.save();
    snapshot.translate(&graphene::Point::new(left as f32, top as f32));
    snapshot.append_layout(&layout, color);
    snapshot.restore();
}
