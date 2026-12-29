//! The generated cover of a book: an abstract picture and its lettering (COV-01).
//!
//! A port of `covers.js` of NEO (`paolo-santucci/neo` at `f559fd1`), under the MIT
//! licence; its notice is `data/licenses/neo.txt`. As there, a seed decides the
//! picture and the type layout, so the same seed gives the same cover on every
//! device, offline, and a new title sets only the text again. The two differences
//! are those of the design bible 6.6: the picture is 2:3, and the framed layout
//! keeps its title clear of the frame.
//!
//! The module says what to draw and never draws. [`Picture`] is a list of shapes in
//! a space of [`PICTURE_WIDTH`] by [`PICTURE_HEIGHT`]; [`Lettering`] is a list of
//! lines in a space of [`TILE_WIDTH`] by [`TILE_HEIGHT`]. Only the caller has fonts,
//! so the lettering asks it for the width of a text.

mod lettering;
mod palette;
mod picture;
mod picture_kind;
mod random;

pub use lettering::{
    Anchor, Face, Ink, Lettering, Line, Region, SmallWords, TypeLayout, PADDING, TILE_HEIGHT,
    TILE_WIDTH,
};
pub use palette::Color;
pub use picture::{Grain, Outline, Paint, Picture, Shape, Style, PICTURE_HEIGHT, PICTURE_WIDTH};
pub use picture_kind::PictureKind;

use uuid::Uuid;

/// What a cover grows from: the number the author asked for with a new cover, or
/// the identity of the book until then.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Seed(String);

impl Seed {
    /// The seed of a book, from its manifest.
    #[must_use]
    pub fn of_book(id: Uuid, cover_seed: Option<u32>) -> Self {
        Self(cover_seed.map_or_else(|| id.to_string(), |seed| seed.to_string()))
    }

    /// A seed from any text.
    #[must_use]
    pub fn from_text(text: &str) -> Self {
        Self(text.to_owned())
    }

    fn picture(&self) -> random::Random {
        random::Random::from_text(&self.0)
    }

    fn lettering(&self) -> random::Random {
        random::Random::from_text(&format!("type:{}", self.0))
    }
}
