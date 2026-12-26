//! The sizes a printed page can have.
//!
//! One choice for the pages on the screen, the preview and the PDF, so that the
//! author writes on a page of the shape that comes out of the printer.

/// The size of a page of a book.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PageFormat {
    /// 13.5 × 21.5 cm, the size of many Italian novels.
    #[default]
    Cm135x215,
    /// 6 × 9 in, the size of many American novels.
    In6x9,
}

impl PageFormat {
    /// Every format, in the order the author sees them.
    pub const ALL: [Self; 2] = [Self::Cm135x215, Self::In6x9];

    /// The name of the format in a settings file. It never changes.
    #[must_use]
    pub fn id(self) -> &'static str {
        match self {
            Self::Cm135x215 => "13.5x21.5cm",
            Self::In6x9 => "6x9in",
        }
    }

    /// The format with this [`PageFormat::id`]; `None` for one this build does not
    /// have.
    #[must_use]
    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|format| format.id() == id)
    }

    /// Width and height in millimetres.
    #[must_use]
    pub fn size_mm(self) -> (f64, f64) {
        match self {
            Self::Cm135x215 => (135.0, 215.0),
            Self::In6x9 => (152.4, 228.6),
        }
    }

    /// The height of a page for a width of 1.
    #[must_use]
    pub fn height_ratio(self) -> f64 {
        let (width, height) = self.size_mm();
        height / width
    }
}

#[cfg(test)]
mod tests {
    use super::PageFormat;

    #[test]
    fn every_format_is_found_by_its_id() {
        for format in PageFormat::ALL {
            assert_eq!(PageFormat::from_id(format.id()), Some(format));
        }
        assert_eq!(PageFormat::from_id("a4"), None);
    }

    #[test]
    fn a_page_has_the_shape_of_a_novel() {
        assert_eq!(PageFormat::default(), PageFormat::Cm135x215);
        assert!((PageFormat::Cm135x215.height_ratio() - 1.5926).abs() < 1e-4);
        assert!((PageFormat::In6x9.height_ratio() - 1.5).abs() < 1e-9);
    }
}
