//! The abstract picture of a cover, in one of seven graphic styles.
//!
//! Every style asks the random numbers in the order NEO does; another order would
//! change the covers of books that exist.

use std::f64::consts::PI;

use super::palette::{Color, Palette};
use super::random::Random;
use super::Seed;

/// Width of the space the shapes are in.
pub const PICTURE_WIDTH: f64 = 208.0;
/// Height of the space the shapes are in.
pub const PICTURE_HEIGHT: f64 = 312.0;
const W: f64 = PICTURE_WIDTH;
const H: f64 = PICTURE_HEIGHT;

/// The seven graphic styles (design bible 6.6).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Style {
    /// Soft spheres of colour on a ground.
    Orbs,
    /// A flat horizon with a glow, at times a small sun.
    Horizon,
    /// One big ring or disc off the centre, and a thin line across it.
    Ring,
    /// Bands of related colours.
    Bands,
    /// Overlapping see-through triangles.
    Shards,
    /// Stacked sine lines.
    Waves,
    /// One small form in a great deal of space.
    Solitary,
}

impl Style {
    /// Every style, in the order a seed chooses from.
    pub const ALL: [Self; 7] = [
        Self::Orbs,
        Self::Horizon,
        Self::Ring,
        Self::Bands,
        Self::Shards,
        Self::Waves,
        Self::Solitary,
    ];
}

/// Where a shape is.
#[derive(Clone, Debug, PartialEq)]
pub enum Outline {
    /// Left, top, width and height.
    Rectangle(f64, f64, f64, f64),
    /// The centre and the radius.
    Circle(f64, f64, f64),
    /// The points of a line, or of a closed shape when it is filled.
    Points(Vec<(f64, f64)>),
}

/// What fills an outline.
#[derive(Clone, Debug, PartialEq)]
pub enum Paint {
    /// One colour.
    Flat(Color),
    /// From one colour at the first point to another at the second.
    Between((f64, f64), Color, (f64, f64), Color),
    /// From nothing at the first point to a colour at the second.
    Rising((f64, f64), (f64, f64), Color),
    /// A colour at the centre that fades to nothing at the radius.
    Glow((f64, f64), f64, Color),
}

/// One thing to draw.
#[derive(Clone, Debug, PartialEq)]
pub struct Shape {
    /// Where it is.
    pub outline: Outline,
    /// How it is filled, or the paint of its line.
    pub paint: Paint,
    /// Width of the line; `None` fills the outline.
    pub line_width: Option<f64>,
    /// From 0, nothing, to 1, solid.
    pub opacity: f64,
}

/// The grain over the whole picture: one step for each pixel, row by row.
#[derive(Clone, Debug)]
pub struct Grain {
    random: Random,
    amount: f64,
}

impl Iterator for Grain {
    type Item = f64;

    /// What the next pixel adds to its red, green and blue, out of 255. Never ends.
    fn next(&mut self) -> Option<f64> {
        Some((self.random.next() - 0.5) * self.amount)
    }
}

/// An abstract picture.
#[derive(Clone, Debug)]
pub struct Picture {
    /// Its graphic style.
    pub style: Style,
    /// What to draw, from the ground up.
    pub shapes: Vec<Shape>,
    /// What to add to the pixels when the shapes are drawn.
    pub grain: Grain,
}

impl Picture {
    /// The picture that `seed` stands for.
    #[must_use]
    pub fn of(seed: &Seed) -> Self {
        let mut random = seed.picture();
        let palette = Palette::draw(&mut random);
        let style = random.pick(&Style::ALL);
        let mut sketch = Sketch {
            random,
            palette,
            shapes: Vec::new(),
        };
        sketch.ground();
        match style {
            Style::Orbs => sketch.orbs(),
            Style::Horizon => sketch.horizon(),
            Style::Ring => sketch.ring(),
            Style::Bands => sketch.bands(),
            Style::Shards => sketch.shards(),
            Style::Waves => sketch.waves(),
            Style::Solitary => sketch.solitary(),
        }
        let amount = sketch.random.between(6.0, 22.0);
        Self {
            style,
            shapes: sketch.shapes,
            grain: Grain {
                random: sketch.random,
                amount,
            },
        }
    }
}

/// A picture in the making.
struct Sketch {
    random: Random,
    palette: Palette,
    shapes: Vec<Shape>,
}

impl Sketch {
    fn fill(&mut self, outline: Outline, paint: Paint, opacity: f64) {
        self.shapes.push(Shape {
            outline,
            paint,
            line_width: None,
            opacity,
        });
    }

    fn stroke(&mut self, outline: Outline, color: Color, width: f64, opacity: f64) {
        self.shapes.push(Shape {
            outline,
            paint: Paint::Flat(color),
            line_width: Some(width),
            opacity,
        });
    }

    fn ground(&mut self) {
        let (sin, cos) = self.random.between(0.0, PI * 2.0).sin_cos();
        self.fill(
            Outline::Rectangle(0.0, 0.0, W, H),
            Paint::Between(
                (W / 2.0 - cos * W, H / 2.0 - sin * H),
                self.palette.ground,
                (W / 2.0 + cos * W, H / 2.0 + sin * H),
                self.palette.second_ground,
            ),
            1.0,
        );
    }

    fn orbs(&mut self) {
        for index in 0..2 + self.random.below(3) {
            let x = self.random.between(-20.0, W + 20.0);
            let y = self.random.between(-20.0, H + 20.0);
            let radius = self.random.between(50.0, 150.0);
            let color = if index == 0 {
                self.palette.accent
            } else if self.random.next() < 0.5 {
                self.palette.middle
            } else {
                self.palette.pale
            };
            let opacity = self.random.between(0.45, 0.85);
            self.fill(
                Outline::Rectangle(0.0, 0.0, W, H),
                Paint::Glow((x, y), radius, color),
                opacity,
            );
        }
    }

    fn horizon(&mut self) {
        let accent = self.palette.accent;
        let y = self.random.between(H * 0.45, H * 0.75);
        self.fill(
            Outline::Rectangle(0.0, y - 60.0, W, 60.0),
            Paint::Rising((0.0, y - 60.0), (0.0, y), accent),
            0.55,
        );
        self.fill(
            Outline::Rectangle(0.0, y, W, H - y),
            Paint::Flat(self.palette.second_ground),
            1.0,
        );
        if self.random.next() < 0.6 {
            let x = self.random.between(40.0, W - 40.0);
            let height = self.random.between(10.0, 50.0);
            let radius = self.random.between(8.0, 22.0);
            self.fill(
                Outline::Circle(x, y - height, radius),
                Paint::Flat(accent),
                1.0,
            );
        }
        self.fill(
            Outline::Rectangle(0.0, y - 1.0, W, 1.5),
            Paint::Flat(self.palette.pale),
            0.5,
        );
    }

    fn ring(&mut self) {
        let accent = self.palette.accent;
        let x = self.random.between(W * 0.3, W * 0.7);
        let y = self.random.between(H * 0.25, H * 0.7);
        let circle = Outline::Circle(x, y, self.random.between(40.0, 85.0));
        if self.random.next() < 0.5 {
            let width = self.random.between(2.0, 9.0);
            self.stroke(circle, accent, width, 1.0);
        } else {
            self.fill(circle, Paint::Flat(accent), 0.9);
        }
        let slope = self.random.between(-0.5, 0.5).tan();
        let line = vec![
            (-10.0, y + slope * (x + 10.0)),
            (W + 10.0, y - slope * (W - x + 10.0)),
        ];
        self.stroke(Outline::Points(line), self.palette.pale, 1.0, 0.5);
    }

    fn bands(&mut self) {
        let vertical = self.random.next() < 0.5;
        let colors = [
            self.palette.middle,
            self.palette.accent,
            self.palette.second_ground,
            self.palette.pale,
        ];
        let limit = if vertical { W } else { H };
        let mut position = self.random.between(-20.0, 30.0);
        // Band after band, with a gap between them, until the far edge.
        while position < limit + 20.0 {
            let width = self.random.between(10.0, 70.0);
            let color = self.random.pick(&colors);
            let opacity = self.random.between(0.5, 1.0);
            let band = if vertical {
                Outline::Rectangle(position, 0.0, width, H)
            } else {
                Outline::Rectangle(0.0, position, W, width)
            };
            self.fill(band, Paint::Flat(color), opacity);
            position += width + self.random.between(0.0, 40.0);
        }
    }

    fn shards(&mut self) {
        let colors = [
            self.palette.middle,
            self.palette.accent,
            self.palette.pale,
            self.palette.second_ground,
        ];
        for _ in 0..3 + self.random.below(3) {
            let color = self.random.pick(&colors);
            let opacity = self.random.between(0.35, 0.8);
            let corners = (0..3)
                .map(|_| {
                    let x = self.random.between(-30.0, W + 30.0);
                    (x, self.random.between(-30.0, H + 30.0))
                })
                .collect();
            self.fill(Outline::Points(corners), Paint::Flat(color), opacity);
        }
    }

    fn waves(&mut self) {
        let rows = 6 + self.random.below(10);
        let height = self.random.between(6.0, 26.0);
        let frequency = self.random.between(0.02, 0.06);
        let phase = self.random.between(0.0, 6.0);
        let width = self.random.between(1.0, 2.5);
        for row in 0..rows {
            let place = f64::from(row);
            let middle = H / f64::from(rows + 1) * (place + 1.0);
            let color = if row % 3 == 0 {
                self.palette.accent
            } else {
                self.palette.pale
            };
            let opacity = self.random.between(0.35, 0.9);
            // The first line is flat, and the lines swell towards the middle.
            let swell = height * (place / f64::from(rows) * PI).sin();
            let line = (0..=70)
                .map(|step| -2.0 + f64::from(step) * 3.0)
                .map(|x| {
                    (
                        x,
                        middle + (x * frequency + phase + place * 0.6).sin() * swell,
                    )
                })
                .collect();
            self.stroke(Outline::Points(line), color, width, opacity);
        }
    }

    fn solitary(&mut self) {
        let x = self.random.between(W * 0.25, W * 0.75);
        let y = self.random.between(H * 0.3, H * 0.65);
        let size = self.random.between(10.0, 26.0);
        let half = size / 2.0;
        let form = match self.random.below(4) {
            0 => Outline::Rectangle(x - half, y - half, size, size),
            1 => Outline::Circle(x, y, half),
            2 => Outline::Points(vec![
                (x, y - half),
                (x + half, y + half),
                (x - half, y + half),
            ]),
            _ => Outline::Rectangle(x - size * 1.5, y - 2.0, size * 3.0, 4.0),
        };
        self.fill(form, Paint::Flat(self.palette.accent), 1.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture(seed: &str) -> Picture {
        Picture::of(&Seed::from_text(seed))
    }

    /// The styles the seeds of mockup 29 have in `covers.js`.
    #[test]
    fn a_seed_has_the_style_it_has_in_neo() {
        let expected = [
            ("Winter Orchard204", Style::Orbs),
            ("The Lighthouse Keeper262", Style::Horizon),
            ("Notes on Tides366", Style::Ring),
            ("Short Stories 2025279", Style::Bands),
            ("A Map of Small Hours430", Style::Shards),
            ("Salt Roads305", Style::Waves),
            ("The Glass Cartographer62", Style::Solitary),
        ];
        for (seed, style) in expected {
            assert_eq!(picture(seed).style, style, "{seed}");
        }
    }

    #[test]
    fn the_same_seed_gives_the_same_picture_and_another_seed_another() {
        let first = picture("7");
        let again = picture("7");
        assert_eq!(first.shapes, again.shapes);
        assert!(first.grain.take(100).eq(again.grain.take(100)));
        assert_ne!(first.shapes, picture("8").shapes);
    }

    #[test]
    fn every_picture_covers_its_ground_and_has_a_form_on_it() {
        for seed in 0..500 {
            let picture = picture(&seed.to_string());
            assert_eq!(
                picture.shapes[0].outline,
                Outline::Rectangle(0.0, 0.0, W, H)
            );
            assert!(picture.shapes.len() > 1, "{seed}");
            let sound = |shape: &Shape| (0.0..=1.0).contains(&shape.opacity);
            assert!(picture.shapes.iter().all(sound), "{seed}");
        }
    }
}
