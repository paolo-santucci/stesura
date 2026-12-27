//! How large the covers of the library are (LIB-06).

use crate::window_layout::Zoom;

/// The sizes the author can choose, in percent of the usual one.
const STEPS: [u16; 6] = [75, 100, 125, 150, 175, 200];

/// The size of the covers, always one of a few steps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShelfZoom(u16);

impl Default for ShelfZoom {
    fn default() -> Self {
        Self(100)
    }
}

impl ShelfZoom {
    /// The step nearest to `percent`, which a file may hold with any value.
    #[must_use]
    pub fn nearest(percent: u16) -> Self {
        let step = STEPS.into_iter().min_by_key(|step| step.abs_diff(percent));
        step.map_or_else(Self::default, Self)
    }

    /// The step nearest to a zoom that this computer keeps.
    #[must_use]
    pub fn of(zoom: Zoom) -> Self {
        // At most 200, so the cast keeps the value.
        Self::nearest((zoom.factor() * 100.0).round() as u16)
    }

    /// This step as this computer keeps it.
    #[must_use]
    pub fn zoom(self) -> Zoom {
        Zoom::new(f64::from(self.0) / 100.0)
    }

    #[must_use]
    pub fn percent(self) -> u16 {
        self.0
    }

    /// The next larger step; `None` at the largest.
    #[must_use]
    pub fn larger(self) -> Option<Self> {
        STEPS.into_iter().find(|step| *step > self.0).map(Self)
    }

    /// The next smaller step; `None` at the smallest.
    #[must_use]
    pub fn smaller(self) -> Option<Self> {
        STEPS.into_iter().rfind(|step| *step < self.0).map(Self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_steps_go_up_and_down_and_end() {
        let mut zoom = ShelfZoom::nearest(0);
        let mut seen = vec![zoom.percent()];
        while let Some(larger) = zoom.larger() {
            assert_eq!(larger.smaller(), Some(zoom));
            zoom = larger;
            assert_eq!(ShelfZoom::of(zoom.zoom()), zoom);
            seen.push(zoom.percent());
        }
        assert_eq!(seen, STEPS);
        assert_eq!(ShelfZoom::nearest(0).smaller(), None);
        assert_eq!(ShelfZoom::nearest(u16::MAX), zoom);
        assert_eq!(ShelfZoom::nearest(108), ShelfZoom::default());
    }
}
