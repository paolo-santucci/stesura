//! The picture of a cover as pixels: the abstract one, painted, or one from a file.

use gtk::prelude::*;
use gtk::{cairo, gdk, glib};
use stesura_core::cover::{
    Color, Ink, Outline, Paint, Picture, Region, Seed, Shape, PICTURE_HEIGHT, PICTURE_WIDTH,
};

/// The size in pixels: twice that on the shelf, for a screen of high density.
const WIDTH: usize = 280;
const HEIGHT: usize = 420;
const BYTES: usize = 4;
/// How many times larger than that a picture from a file is kept: it has detail, and the
/// covers of the shelf can be zoomed.
const FILE_SCALE: usize = 2;

/// A picture, 2:3: rows of blue, green, red and one unused byte.
pub(in crate::ui) struct Art {
    width: usize,
    height: usize,
    pixels: Vec<u8>,
}

impl Art {
    /// Paints the picture of `seed`. A picture that cairo cannot paint is black: the
    /// title is still read on it.
    pub(super) fn paint(seed: &Seed) -> Self {
        let picture = Picture::of(seed);
        let mut pixels = shapes(&picture.shapes).unwrap_or_else(|error| {
            glib::g_warning!("stesura", "a cover could not be painted: {error}");
            vec![0; WIDTH * HEIGHT * BYTES]
        });
        // The grain lies over every pixel alike, so it changes no hue.
        for (pixel, step) in pixels
            .as_chunks_mut::<BYTES>()
            .0
            .iter_mut()
            .zip(picture.grain)
        {
            for part in &mut pixel[..3] {
                *part = level(f64::from(*part) + step);
            }
        }
        Self {
            width: WIDTH,
            height: HEIGHT,
            pixels,
        }
    }

    /// The picture that the file `bytes` holds, with what goes past 2:3 cut at both
    /// sides, and on white where it is transparent. `None` when it cannot be read.
    ///
    /// Decodes the whole picture: call it off the main thread.
    pub(in crate::ui) fn of_picture(bytes: Vec<u8>) -> Option<Self> {
        Self::filling(bytes, (WIDTH * FILE_SCALE, HEIGHT * FILE_SCALE))
    }

    /// As [`Art::of_picture`], for other proportions: the picture fills `width` by
    /// `height` pixels.
    #[allow(clippy::cast_precision_loss)]
    pub(in crate::ui) fn filling(bytes: Vec<u8>, (width, height): (usize, usize)) -> Option<Self> {
        let texture = gdk::Texture::from_bytes(&glib::Bytes::from_owned(bytes)).ok()?;
        let pixels = painted(width, height, |context| {
            context.set_source_color(&gdk::RGBA::WHITE);
            context.paint()?;
            let (own_width, own_height) = (f64::from(texture.width()), f64::from(texture.height()));
            let scale = (width as f64 / own_width).max(height as f64 / own_height);
            context.translate(
                (width as f64 - own_width * scale) / 2.0,
                (height as f64 - own_height * scale) / 2.0,
            );
            context.scale(scale, scale);
            context.set_source_surface(&surface_of(&texture)?, 0.0, 0.0)?;
            // Without it the white ground shows through the outermost pixels.
            context.source().set_extend(cairo::Extend::Pad);
            context.paint()
        });
        Some(Self {
            width,
            height,
            pixels: pixels.ok()?,
        })
    }

    /// The ink that reads on a part of the picture, from the brightness there.
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss
    )]
    pub(super) fn ink_over(&self, region: Region) -> Ink {
        let index = |place: f64, size: usize| ((place * size as f64) as usize).min(size - 1);
        let (left, right) = (
            index(region.left, self.width),
            index(region.right, self.width),
        );
        let (top, bottom) = (
            index(region.top, self.height),
            index(region.bottom, self.height),
        );
        let (mut sum, mut squares, mut count) = (0.0, 0.0, 0.0);
        // Mean and spread of the brightness; every second pixel is plenty.
        for row in (top..=bottom).step_by(2) {
            for column in (left..=right).step_by(2) {
                let at = (row * self.width + column) * BYTES;
                let [blue, green, red] = [0, 1, 2].map(|part| f64::from(self.pixels[at + part]));
                let light = (0.2126 * red + 0.7152 * green + 0.0722 * blue) / 255.0;
                sum += light;
                squares += light * light;
                count += 1.0;
            }
        }
        let mean = sum / count;
        Ink::over(mean, (squares / count - mean * mean).max(0.0).sqrt())
    }

    #[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap)]
    pub(in crate::ui) fn into_texture(self) -> gdk::Texture {
        gdk::MemoryTexture::new(
            self.width as i32,
            self.height as i32,
            gdk::MemoryFormat::B8g8r8x8,
            &glib::Bytes::from_owned(self.pixels),
            self.width * BYTES,
        )
        .upcast()
    }
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn level(value: f64) -> u8 {
    value.round().clamp(0.0, 255.0) as u8
}

/// The pixels of `shapes`, without grain.
#[allow(clippy::cast_precision_loss)]
fn shapes(shapes: &[Shape]) -> Result<Vec<u8>, cairo::Error> {
    painted(WIDTH, HEIGHT, |context| {
        context.scale(WIDTH as f64 / PICTURE_WIDTH, HEIGHT as f64 / PICTURE_HEIGHT);
        shapes.iter().try_for_each(|shape| shape_on(context, shape))
    })
}

/// The pixels, `width` by `height`, that `paint` leaves on a black ground.
#[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap)]
fn painted(
    width: usize,
    height: usize,
    paint: impl FnOnce(&cairo::Context) -> Result<(), cairo::Error>,
) -> Result<Vec<u8>, cairo::Error> {
    let mut surface = cairo::ImageSurface::create_for_data(
        vec![0; width * height * BYTES],
        cairo::Format::Rgb24,
        width as i32,
        height as i32,
        (width * BYTES) as i32,
    )?;
    let context = cairo::Context::new(&surface)?;
    paint(&context)?;
    drop(context);
    surface.flush();
    let pixels = surface.data().map_err(|_| cairo::Error::SurfaceFinished)?;
    Ok(pixels.to_vec())
}

/// `texture` as cairo reads it.
#[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap)]
fn surface_of(texture: &gdk::Texture) -> Result<cairo::ImageSurface, cairo::Error> {
    let mut download = gdk::TextureDownloader::new(texture);
    // The bytes of `Format::ARgb32` on every machine Stesura is built for.
    download.set_format(gdk::MemoryFormat::B8g8r8a8Premultiplied);
    let (pixels, stride) = download.download_bytes();
    cairo::ImageSurface::create_for_data(
        pixels.to_vec(),
        cairo::Format::ARgb32,
        texture.width(),
        texture.height(),
        stride as i32,
    )
}

fn shape_on(context: &cairo::Context, shape: &Shape) -> Result<(), cairo::Error> {
    context.new_path();
    match &shape.outline {
        Outline::Rectangle(left, top, width, height) => {
            context.rectangle(*left, *top, *width, *height);
        }
        Outline::Circle(x, y, radius) => {
            context.arc(*x, *y, *radius, 0.0, std::f64::consts::TAU);
        }
        Outline::Points(points) => {
            for (x, y) in points {
                context.line_to(*x, *y);
            }
        }
    }
    source(context, &shape.paint, shape.opacity)?;
    if let Some(width) = shape.line_width {
        context.set_line_width(width);
        return context.stroke();
    }
    context.fill()
}

/// Sets what the next fill or stroke paints with, at `opacity`.
fn source(context: &cairo::Context, paint: &Paint, opacity: f64) -> Result<(), cairo::Error> {
    let stop = |gradient: &cairo::Gradient, at: f64, color: Color| {
        gradient.add_color_stop_rgba(at, color.red, color.green, color.blue, opacity);
    };
    match paint {
        Paint::Flat(color) => {
            context.set_source_rgba(color.red, color.green, color.blue, opacity);
            Ok(())
        }
        Paint::Between((x0, y0), first, (x1, y1), last) => {
            let gradient = cairo::LinearGradient::new(*x0, *y0, *x1, *y1);
            stop(&gradient, 0.0, *first);
            stop(&gradient, 1.0, *last);
            context.set_source(&gradient)
        }
        // Towards black as it fades, as a canvas mixes it.
        Paint::Rising((x0, y0), (x1, y1), color) => {
            let gradient = cairo::LinearGradient::new(*x0, *y0, *x1, *y1);
            gradient.add_color_stop_rgba(0.0, 0.0, 0.0, 0.0, 0.0);
            stop(&gradient, 1.0, *color);
            context.set_source(&gradient)
        }
        Paint::Glow((x, y), radius, color) => {
            let gradient = cairo::RadialGradient::new(*x, *y, 0.0, *x, *y, *radius);
            stop(&gradient, 0.0, *color);
            gradient.add_color_stop_rgba(1.0, 0.0, 0.0, 0.0, 0.0);
            context.set_source(&gradient)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WHOLE: Region = Region {
        left: 0.0,
        top: 0.0,
        right: 1.0,
        bottom: 1.0,
    };

    /// A PNG, `width` by `height`, blue at the left half and red at the right one.
    fn two_halves(width: i32, height: i32) -> Vec<u8> {
        let row = (0..width).flat_map(|x| {
            if x * 2 < width {
                [0, 0, 255]
            } else {
                [255, 0, 0]
            }
        });
        let row: Vec<u8> = row.collect();
        let pixels = row.repeat(usize::try_from(height).unwrap());
        let format = gdk::MemoryFormat::R8g8b8;
        let pixels = glib::Bytes::from_owned(pixels);
        let texture = gdk::MemoryTexture::new(width, height, format, &pixels, row.len());
        texture.save_to_png_bytes().to_vec()
    }

    #[test]
    fn a_picture_from_a_file_fills_two_by_three_from_its_middle() {
        for (width, height) in [(900, 600), (200, 600), (30, 45)] {
            let art = Art::of_picture(two_halves(width, height)).unwrap();
            assert_eq!(art.width * 3, art.height * 2);
            let pixel = |x: usize, y: usize| {
                let at = (y * art.width + x) * BYTES;
                [art.pixels[at], art.pixels[at + 2]]
            };
            for y in [0, art.height - 1] {
                assert_eq!(pixel(2, y), [255, 0], "{width}x{height}");
                assert_eq!(pixel(art.width - 3, y), [0, 255], "{width}x{height}");
            }
        }
        assert!(Art::of_picture(b"no picture".to_vec()).is_none());
    }

    #[test]
    fn a_picture_is_painted_and_repeats() {
        let seed = Seed::from_text("Salt Roads83");
        let art = Art::paint(&seed);
        assert_eq!(art.pixels.len(), WIDTH * HEIGHT * BYTES);
        assert_eq!(art.pixels, Art::paint(&seed).pixels);
        // This ground is pale, so the letters on it are dark (mockup 18).
        assert!(!art.ink_over(WHOLE).white);
        assert!(
            Art::paint(&Seed::from_text("Winter Orchard204"))
                .ink_over(WHOLE)
                .white
        );
    }
}
