//! The colours of a cover: one hue, a neighbour or its opposite, and one accent.

use super::random::Random;

/// A colour of a picture, each part from 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Color {
    /// Red.
    pub red: f64,
    /// Green.
    pub green: f64,
    /// Blue.
    pub blue: f64,
}

/// The colours one picture is made of.
#[derive(Clone, Copy, Debug)]
pub(super) struct Palette {
    pub(super) ground: Color,
    pub(super) second_ground: Color,
    pub(super) middle: Color,
    pub(super) accent: Color,
    pub(super) pale: Color,
}

/// How the second and third hue stand to the first, in degrees.
const SCHEMES: [[f64; 2]; 4] = [[30.0, -25.0], [150.0, 210.0], [8.0, -8.0], [180.0, 180.0]];

impl Palette {
    /// Draws the palette. The order of the draws is that of NEO and must not change:
    /// it decides the colours of every cover.
    pub(super) fn draw(random: &mut Random) -> Self {
        let base = (random.next() * 360.0).floor();
        let [second, third] = random.pick(&SCHEMES).map(|step| base + step);
        let saturation = random.between(28.0, 62.0);
        // Most covers have a deep ground; some are bright.
        let dark = random.next() < 0.7;
        let mut lightness = |deep: (f64, f64), bright: (f64, f64)| {
            let (low, high) = if dark { deep } else { bright };
            random.between(low, high)
        };
        Self {
            ground: color(
                base,
                saturation * 0.8,
                lightness((10.0, 22.0), (78.0, 92.0)),
            ),
            second_ground: color(
                second,
                saturation * 0.7,
                lightness((6.0, 18.0), (70.0, 86.0)),
            ),
            middle: color(second, saturation, lightness((30.0, 48.0), (45.0, 62.0))),
            accent: color(
                third,
                (saturation + 30.0).min(90.0),
                lightness((52.0, 68.0), (38.0, 55.0)),
            ),
            pale: color(
                base,
                saturation * 0.5,
                lightness((60.0, 80.0), (20.0, 34.0)),
            ),
        }
    }
}

/// The colour of a hue in degrees, with saturation and lightness in whole percent,
/// as a style sheet has it.
fn color(hue: f64, saturation: f64, lightness: f64) -> Color {
    let saturation = saturation.round() / 100.0;
    let lightness = lightness.round() / 100.0;
    let reach = saturation * lightness.min(1.0 - lightness);
    let channel = |offset: f64| {
        let k = (offset + hue.rem_euclid(360.0) / 30.0) % 12.0;
        lightness - reach * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0)
    };
    Color {
        red: channel(0.0),
        green: channel(8.0),
        blue: channel(4.0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bytes(color: Color) -> [f64; 3] {
        [color.red, color.green, color.blue].map(|part| (part * 255.0).round())
    }

    #[test]
    fn colours_are_those_of_a_style_sheet() {
        assert_eq!(bytes(color(0.0, 100.0, 50.0)), [255.0, 0.0, 0.0]);
        assert_eq!(bytes(color(480.0, 100.0, 25.0)), [0.0, 128.0, 0.0]);
        assert_eq!(bytes(color(-120.0, 50.0, 50.0)), [64.0, 64.0, 191.0]);
        assert_eq!(bytes(color(77.0, 0.0, 100.0)), [255.0; 3]);
    }
}
