//! The abstract picture of a cover, painted into pixels.

use gtk::prelude::*;
use gtk::{cairo, gdk, glib};
use stesura_core::cover::{
    Color, Ink, Outline, Paint, Picture, Region, Seed, Shape, PICTURE_HEIGHT, PICTURE_WIDTH,
};

/// The size in pixels: twice that on the shelf, for a screen of high density.
const WIDTH: usize = 280;
const HEIGHT: usize = 420;
const BYTES: usize = 4;

/// A painted picture: rows of blue, green, red and one unused byte.
pub(super) struct Art {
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
        Self { pixels }
    }

    /// The ink that reads on a part of the picture, from the brightness there.
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss
    )]
    pub(super) fn ink_over(&self, region: Region) -> Ink {
        let index = |place: f64, size: usize| ((place * size as f64) as usize).min(size - 1);
        let (left, right) = (index(region.left, WIDTH), index(region.right, WIDTH));
        let (top, bottom) = (index(region.top, HEIGHT), index(region.bottom, HEIGHT));
        let (mut sum, mut squares, mut count) = (0.0, 0.0, 0.0);
        // Mean and spread of the brightness; every second pixel is plenty.
        for row in (top..=bottom).step_by(2) {
            for column in (left..=right).step_by(2) {
                let at = (row * WIDTH + column) * BYTES;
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
    pub(super) fn into_texture(self) -> gdk::Texture {
        gdk::MemoryTexture::new(
            WIDTH as i32,
            HEIGHT as i32,
            gdk::MemoryFormat::B8g8r8x8,
            &glib::Bytes::from_owned(self.pixels),
            WIDTH * BYTES,
        )
        .upcast()
    }
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn level(value: f64) -> u8 {
    value.round().clamp(0.0, 255.0) as u8
}

/// The pixels of `shapes`, without grain.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_precision_loss
)]
fn shapes(shapes: &[Shape]) -> Result<Vec<u8>, cairo::Error> {
    let stride = (WIDTH * BYTES) as i32;
    let mut surface = cairo::ImageSurface::create_for_data(
        vec![0; WIDTH * HEIGHT * BYTES],
        cairo::Format::Rgb24,
        WIDTH as i32,
        HEIGHT as i32,
        stride,
    )?;
    let context = cairo::Context::new(&surface)?;
    context.scale(WIDTH as f64 / PICTURE_WIDTH, HEIGHT as f64 / PICTURE_HEIGHT);
    for shape in shapes {
        shape_on(&context, shape)?;
    }
    drop(context);
    surface.flush();
    let pixels = surface.data().map_err(|_| cairo::Error::SurfaceFinished)?;
    Ok(pixels.to_vec())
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
