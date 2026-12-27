//! How the window of a book was left on this computer: the panes, the layout of the
//! page and the zoom of each layout (OPT-04).
//!
//! Which layouts exist is the interface's business: they are kept by id, and one that
//! a build does not have changes nothing there.

use std::collections::BTreeMap;

/// A zoom in thousandths, between 50 and 200 %, so that layouts can be compared.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Zoom(u16);

impl Zoom {
    const MIN: f64 = 0.5;
    const MAX: f64 = 2.0;

    /// The zoom nearest to `factor` in the range; what is no number is 100 %.
    #[must_use]
    pub fn new(factor: f64) -> Self {
        let factor = if factor.is_nan() { 1.0 } else { factor };
        // At most 2000, so the cast keeps the value.
        Self((factor.clamp(Self::MIN, Self::MAX) * 1000.0).round() as u16)
    }

    #[must_use]
    pub fn factor(self) -> f64 {
        f64::from(self.0) / 1000.0
    }
}

/// What the next book opens with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WindowLayout {
    pub book_pane: bool,
    pub margin_pane: bool,
    /// The id of the page layout; `None` is the continuous page.
    pub page_layout: Option<String>,
    /// The zoom of each layout by id. One that is missing is at 100 %.
    pub zooms: BTreeMap<String, Zoom>,
}

impl Default for WindowLayout {
    fn default() -> Self {
        Self {
            book_pane: true,
            margin_pane: false,
            page_layout: None,
            zooms: BTreeMap::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Zoom;

    #[test]
    fn a_zoom_stays_in_its_range_and_keeps_the_steps_of_the_keyboard() {
        assert!((Zoom::new(9.0).factor() - 2.0).abs() < f64::EPSILON);
        assert!((Zoom::new(0.1).factor() - 0.5).abs() < f64::EPSILON);
        assert!((Zoom::new(f64::NAN).factor() - 1.0).abs() < f64::EPSILON);
        for step in 4..=16 {
            let factor = f64::from(step) * 0.125;
            assert!((Zoom::new(factor).factor() - factor).abs() < f64::EPSILON);
        }
    }
}
