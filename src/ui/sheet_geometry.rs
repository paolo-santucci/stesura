//! Pure sheet rectangle maths (FR-17, FR-18, FR-21, FR-22).
//!
//! Lifted from the chapter-sheets spike (copied, not a path dependency). Inputs
//! are the vertical extents of the first and last line of a chapter, measured
//! from the realised text view in window coordinates (logical pixels), and the
//! page geometry in [`SheetMetrics`], which `PageTheme` fills from the bible
//! 4.4 tokens. Zoom is a layout scale: width, pads and head space scale with
//! it; the measured extents do not, because the text is already laid out at
//! that zoom.
//!
//! The space between two sheets is not a parameter. It is the text layout
//! itself: the bottom reach of one sheet (pad-bottom plus head space below)
//! hangs on the last paragraph of the previous chapter, and the top reach of
//! the next sheet (pad-top plus head space above) sits before its first line,
//! with the desk between the two (`page.gap`) in the middle.
//! An empty chapter is one empty line high and gets a full sheet like any other.
//!
//! This module holds no GTK type and does no drawing.

/// Smallest and largest zoom factor (bible 4.4: 50 % to 200 %).
pub const ZOOM_RANGE: (f64, f64) = (0.5, 2.0);

/// Page geometry at zoom 1.0, in logical pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SheetMetrics {
    /// `page.width`.
    pub width: f64,
    /// `page.pad-x`.
    pub pad_x: f64,
    /// `page.pad-top`.
    pub pad_top: f64,
    /// `page.pad-bottom`.
    pub pad_bottom: f64,
    /// Head space above the first line (4 em of the chapter head), 0 when untitled.
    pub head_above: f64,
    /// Head space below the head, before the first paragraph (2 em), 0 when untitled.
    pub head_below: f64,
    /// Narrow-window rule: below `width + narrow_extra` of window width the sheet
    /// fills the window, with half of `narrow_extra` (24 px) as its padding.
    pub narrow_extra: f64,
}

/// Vertical extent of a line in window coordinates, logical pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LineExtent {
    pub top: f64,
    pub bottom: f64,
}

/// Sheet rectangle in window coordinates, logical pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SheetRect {
    pub x: f64,
    pub top: f64,
    pub width: f64,
    pub bottom: f64,
}

fn clamp_zoom(zoom: f64) -> f64 {
    zoom.clamp(ZOOM_RANGE.0, ZOOM_RANGE.1)
}

/// True when the window cannot hold the zoomed page plus the narrow-rule margin.
fn is_narrow(metrics: &SheetMetrics, zoom: f64, viewport_width: f64) -> bool {
    viewport_width < metrics.width * zoom + metrics.narrow_extra
}

/// Effective horizontal padding: half of `narrow_extra` (24 px) in a narrow
/// window, else `pad_x` scaled by zoom.
pub fn pad_x(metrics: &SheetMetrics, zoom: f64, viewport_width: f64) -> f64 {
    let zoom = clamp_zoom(zoom);
    if is_narrow(metrics, zoom, viewport_width) {
        return metrics.narrow_extra / 2.0;
    }
    metrics.pad_x * zoom
}

/// Sheet rectangle of one chapter from the extents of its first and last line.
///
/// `zoom` is clamped to [0.5, 2.0]. A window narrower than the zoomed page
/// plus `narrow_extra` is filled by the sheet from side to side; otherwise the
/// sheet is centred at its zoomed width. The sheet reaches `pad_top` plus `head_above` above the
/// first line and `pad_bottom` plus `head_below` below the last one. For an
/// empty chapter both extents are its single empty line. A sheet is never lower
/// than `min_height` pixels, whatever its text; the blank is below the text.
pub fn sheet_rect(
    first: LineExtent,
    last: LineExtent,
    metrics: &SheetMetrics,
    zoom: f64,
    viewport_width: f64,
    min_height: f64,
) -> SheetRect {
    let zoom = clamp_zoom(zoom);
    let above = (metrics.head_above + metrics.pad_top) * zoom;
    let below = (metrics.pad_bottom + metrics.head_below) * zoom;
    let (x, width) = if is_narrow(metrics, zoom, viewport_width) {
        (0.0, viewport_width)
    } else {
        let width = metrics.width * zoom;
        ((viewport_width - width) / 2.0, width)
    };
    let top = first.top - above;
    SheetRect {
        x,
        top,
        width,
        bottom: (last.bottom + below).max(top + min_height),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const METRICS: SheetMetrics = SheetMetrics {
        width: 720.0,
        pad_x: 72.0,
        pad_top: 70.0,
        pad_bottom: 90.0,
        head_above: 64.0,
        head_below: 32.0,
        narrow_extra: 48.0,
    };
    /// Metrics of an untitled chapter: no chapter head.
    const UNTITLED: SheetMetrics = SheetMetrics {
        head_above: 0.0,
        head_below: 0.0,
        ..METRICS
    };

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    fn extent(top: f64, bottom: f64) -> LineExtent {
        LineExtent { top, bottom }
    }

    fn rect_at(
        metrics: &SheetMetrics,
        first: LineExtent,
        last: LineExtent,
        zoom: f64,
        viewport: f64,
    ) -> SheetRect {
        sheet_rect(first, last, metrics, zoom, viewport, 0.0)
    }

    #[test]
    fn a_short_chapter_gets_a_sheet_of_the_least_height() {
        let line = extent(500.0, 520.0);
        let rect = sheet_rect(line, line, &METRICS, 1.0, 1000.0, 700.0);
        assert!(close(rect.top, 366.0));
        assert!(close(rect.bottom, 1066.0));
        // A longer text decides for itself.
        let long = sheet_rect(line, extent(1500.0, 1520.0), &METRICS, 1.0, 1000.0, 700.0);
        assert!(close(long.bottom, 1642.0));
    }

    #[test]
    fn wide_window_centres_a_720_sheet() {
        let line = extent(0.0, 20.0);
        let rect = rect_at(&UNTITLED, line, line, 1.0, 1000.0);
        assert!(close(rect.x, 140.0) && close(rect.width, 720.0), "{rect:?}");
    }

    #[test]
    fn window_below_width_plus_48_is_filled_by_the_sheet() {
        let line = extent(0.0, 20.0);
        let rect = rect_at(&UNTITLED, line, line, 1.0, 700.0);
        assert!(close(rect.width, 700.0), "{rect:?}");
        assert!(close(rect.x, 0.0), "{rect:?}");
        assert!(close(pad_x(&METRICS, 1.0, 700.0), 24.0));
    }

    #[test]
    fn window_exactly_width_plus_48_keeps_the_wide_layout() {
        let line = extent(0.0, 20.0);
        let rect = rect_at(&UNTITLED, line, line, 1.0, 768.0);
        assert!(close(rect.x, 24.0) && close(rect.width, 720.0), "{rect:?}");
        assert!(close(pad_x(&METRICS, 1.0, 768.0), 72.0));
        let rect = rect_at(&UNTITLED, line, line, 1.0, 767.0);
        assert!(close(rect.width, 767.0), "{rect:?}");
    }

    #[test]
    fn first_sheet_starts_pad_top_plus_four_em_head_space_above_its_first_line() {
        // Chapter head 4 em (64 px at 16 px) above the first line, then pad-top.
        let first = extent(500.0, 520.0);
        let rect = rect_at(&METRICS, first, first, 1.0, 1000.0);
        assert!(close(rect.top, 500.0 - 64.0 - 70.0), "{rect:?}");
        assert!(close(rect.bottom, 520.0 + 90.0 + 32.0), "{rect:?}");
    }

    #[test]
    fn each_zoom_step_scales_width_pads_and_head_space() {
        for zoom in [0.5, 0.75, 1.0, 1.25, 1.5, 2.0] {
            let rect = rect_at(
                &METRICS,
                extent(500.0, 520.0),
                extent(800.0, 820.0),
                zoom,
                4000.0,
            );
            assert!(
                close(rect.top, 500.0 - zoom * (64.0 + 70.0)),
                "zoom {zoom}: {rect:?}"
            );
            assert!(
                close(rect.bottom, 820.0 + zoom * (90.0 + 32.0)),
                "zoom {zoom}: {rect:?}"
            );
            assert!(close(rect.width, 720.0 * zoom), "zoom {zoom}: {rect:?}");
            assert!(
                close(pad_x(&METRICS, zoom, 4000.0), 72.0 * zoom),
                "zoom {zoom}"
            );
        }
    }

    #[test]
    fn zoom_outside_the_range_is_clamped() {
        let at = |zoom| {
            rect_at(
                &METRICS,
                extent(500.0, 520.0),
                extent(800.0, 820.0),
                zoom,
                4000.0,
            )
        };
        assert_eq!(at(0.4), at(0.5));
        assert_eq!(at(2.1), at(2.0));
    }

    #[test]
    fn empty_chapter_between_two_others_is_disjoint_ordered_and_one_line_high() {
        let line = 20.0;
        // The inter-sheet space hangs on the previous last paragraph: one sheet's
        // bottom reach plus the next sheet's top reach.
        let gap = 70.0 + 90.0;
        let a = extent(100.0, 100.0 + line);
        let empty = extent(a.bottom + gap, a.bottom + gap + line);
        let c = extent(empty.bottom + gap, empty.bottom + gap + 3.0 * line);
        let r0 = rect_at(&UNTITLED, a, a, 1.0, 1000.0);
        let r1 = rect_at(&UNTITLED, empty, empty, 1.0, 1000.0);
        let r2 = rect_at(&UNTITLED, c, c, 1.0, 1000.0);
        assert!(close(r1.bottom - r1.top, 70.0 + line + 90.0), "{r1:?}");
        assert!(
            r0.bottom <= r1.top && r1.bottom <= r2.top,
            "{r0:?} {r1:?} {r2:?}"
        );
    }

    #[test]
    fn trailing_empty_chapter_still_gets_a_full_sheet() {
        let line = 20.0;
        let prev = extent(100.0, 400.0);
        let empty = extent(prev.bottom + 160.0, prev.bottom + 160.0 + line);
        let r_prev = rect_at(&UNTITLED, prev, prev, 1.0, 1000.0);
        let r_last = rect_at(&UNTITLED, empty, empty, 1.0, 1000.0);
        assert!(
            close(r_last.bottom - r_last.top, 70.0 + line + 90.0),
            "{r_last:?}"
        );
        assert!(r_prev.bottom <= r_last.top, "{r_prev:?} {r_last:?}");
    }

    /// Small deterministic generator (SplitMix64) so the property test needs no dependency.
    struct Seeded(u64);

    impl Seeded {
        fn next(&mut self) -> u64 {
            self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = self.0;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            z ^ (z >> 31)
        }

        fn below(&mut self, bound: u64) -> u64 {
            self.next() % bound
        }
    }

    #[test]
    fn seeded_layouts_have_disjoint_ordered_sheets_that_contain_their_text() {
        for seed in 0..100u64 {
            let mut rng = Seeded(seed);
            let metrics = if rng.below(2) == 0 { METRICS } else { UNTITLED };
            let zoom = 0.5 + rng.below(7) as f64 * 0.25;
            let viewport = 300.0 + rng.below(1500) as f64;
            let line = 18.0 + rng.below(8) as f64;
            let chapters = 1 + rng.below(12);
            // The text layout leaves exactly the two sheet reaches between chapters.
            let reach_below = (metrics.pad_bottom + metrics.head_below) * zoom;
            let reach_above = (metrics.pad_top + metrics.head_above) * zoom;
            let mut cursor = 50.0 + reach_above;
            let mut previous: Option<SheetRect> = None;
            for _ in 0..chapters {
                let lines = rng.below(5); // 0 lines: the empty chapter is one empty line high
                let first = extent(cursor, cursor + line);
                let last = extent(
                    cursor + lines as f64 * line,
                    cursor + (lines as f64 + 1.0) * line,
                );
                let rect = rect_at(&metrics, first, last, zoom, viewport);
                assert!(
                    rect.top <= first.top && rect.bottom >= last.bottom,
                    "seed {seed}: {rect:?}"
                );
                assert!(rect.bottom - rect.top >= line, "seed {seed}: {rect:?}");
                if let Some(before) = previous {
                    assert!(
                        before.bottom <= rect.top + 1e-9,
                        "seed {seed}: {before:?} {rect:?}"
                    );
                }
                previous = Some(rect);
                cursor = last.bottom + reach_below + reach_above;
            }
        }
    }
}
