//! Pure sheet-rectangle maths for experiment (a).
//!
//! Inputs are line extents measured from the realised text view (window
//! coordinates, logical pixels) and the page tokens. Zoom is a layout scale:
//! width, pads and head space scale with it; the measured extents do not,
//! because the text has already been laid out at that zoom.
//!
//! Reading of the head space: the sheet reaches `head_above_em` plus
//! `pad_top` above the chapter's first line and `pad_bottom` plus
//! `head_below_em` below its last line (spec acceptance for `sheet_rect`).

/// Smallest and largest zoom factor (bible §4.4: 50 % to 200 %).
pub const ZOOM_RANGE: (f64, f64) = (0.5, 2.0);
/// Horizontal padding, in logical pixels, of a window narrower than the page.
pub const NARROW_PAD_X: f64 = 24.0;

/// Page tokens at zoom 1.0. Lengths are logical pixels except the `_em` ones.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tokens {
    pub width: f64,
    pub pad_x: f64,
    pub pad_top: f64,
    pub pad_bottom: f64,
    pub head_above_em: f64,
    pub head_below_em: f64,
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

/// True when the viewport cannot hold the zoomed page plus 24 px on each side.
fn is_narrow(tokens: &Tokens, zoom: f64, viewport_width: f64) -> bool {
    viewport_width < tokens.width * zoom + 2.0 * NARROW_PAD_X
}

/// Effective horizontal padding: 24 px in a narrow viewport, else `pad_x` scaled by zoom.
pub fn pad_x(tokens: &Tokens, zoom: f64, viewport_width: f64) -> f64 {
    let zoom = clamp_zoom(zoom);
    if is_narrow(tokens, zoom, viewport_width) {
        return NARROW_PAD_X;
    }
    tokens.pad_x * zoom
}

/// Sheet rectangle of one chapter from the extents of its first and last line.
///
/// `zoom` is clamped to [0.5, 2.0]. A viewport narrower than the zoomed page
/// plus 2 x 24 px gives a sheet as wide as the viewport at x = 0; otherwise
/// the sheet is centred. `em_px` is the body em at zoom 1.0.
pub fn sheet_rect(
    first: LineExtent,
    last: LineExtent,
    tokens: &Tokens,
    em_px: f64,
    zoom: f64,
    viewport_width: f64,
) -> SheetRect {
    let zoom = clamp_zoom(zoom);
    let above = (tokens.head_above_em * em_px + tokens.pad_top) * zoom;
    let below = (tokens.pad_bottom + tokens.head_below_em * em_px) * zoom;
    let (x, width) = if is_narrow(tokens, zoom, viewport_width) {
        (0.0, viewport_width)
    } else {
        let width = tokens.width * zoom;
        ((viewport_width - width) / 2.0, width)
    };
    SheetRect {
        x,
        top: first.top - above,
        width,
        bottom: last.bottom + below,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EM: f64 = 16.0;
    const TOKENS: Tokens = Tokens {
        width: 680.0,
        pad_x: 48.0,
        pad_top: 40.0,
        pad_bottom: 40.0,
        head_above_em: 4.0,
        head_below_em: 2.0,
    };

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    fn extent(top: f64, bottom: f64) -> LineExtent {
        LineExtent { top, bottom }
    }

    #[test]
    fn wide_viewport_at_zoom_one_matches_hand_computed_rectangle() {
        let rect = sheet_rect(
            extent(500.0, 900.0),
            extent(500.0, 900.0),
            &TOKENS,
            EM,
            1.0,
            1000.0,
        );
        // top = 500 - 4*16 - 40 = 396; bottom = 900 + 40 + 2*16 = 972
        assert!(close(rect.top, 396.0), "{rect:?}");
        assert!(close(rect.bottom, 972.0), "{rect:?}");
        assert!(close(rect.width, 680.0), "{rect:?}");
        assert!(close(rect.x, 160.0), "{rect:?}");
    }

    #[test]
    fn each_zoom_step_scales_width_pads_and_head_space() {
        for zoom in [0.5, 0.75, 1.0, 1.25, 1.5, 2.0] {
            let rect = sheet_rect(
                extent(500.0, 520.0),
                extent(800.0, 820.0),
                &TOKENS,
                EM,
                zoom,
                4000.0,
            );
            assert!(
                close(rect.top, 500.0 - zoom * (64.0 + 40.0)),
                "zoom {zoom}: {rect:?}"
            );
            assert!(
                close(rect.bottom, 820.0 + zoom * (40.0 + 32.0)),
                "zoom {zoom}: {rect:?}"
            );
            assert!(close(rect.width, 680.0 * zoom), "zoom {zoom}: {rect:?}");
            assert!(
                close(pad_x(&TOKENS, zoom, 4000.0), 48.0 * zoom),
                "zoom {zoom}"
            );
        }
    }

    #[test]
    fn zoom_outside_the_range_is_clamped() {
        let at = |zoom| {
            sheet_rect(
                extent(500.0, 520.0),
                extent(800.0, 820.0),
                &TOKENS,
                EM,
                zoom,
                4000.0,
            )
        };
        assert_eq!(at(0.4), at(0.5));
        assert_eq!(at(2.1), at(2.0));
    }

    #[test]
    fn narrow_viewport_fills_the_window_and_pins_pad_x_to_24() {
        let rect = sheet_rect(
            extent(500.0, 520.0),
            extent(800.0, 820.0),
            &TOKENS,
            EM,
            1.0,
            500.0,
        );
        assert!(close(rect.x, 0.0) && close(rect.width, 500.0), "{rect:?}");
        assert!(close(pad_x(&TOKENS, 1.0, 500.0), 24.0));
        assert!(close(pad_x(&TOKENS, 1.0, 727.0), 24.0));
    }

    #[test]
    fn viewport_exactly_page_width_plus_48_keeps_the_wide_layout() {
        let rect = sheet_rect(
            extent(500.0, 520.0),
            extent(800.0, 820.0),
            &TOKENS,
            EM,
            1.0,
            728.0,
        );
        assert!(close(rect.x, 24.0) && close(rect.width, 680.0), "{rect:?}");
        assert!(close(pad_x(&TOKENS, 1.0, 728.0), 48.0));
    }

    #[test]
    fn empty_chapter_has_positive_height_and_does_not_overlap_neighbours() {
        let line = 20.0;
        let gap = 64.0 + 40.0 + 40.0 + 32.0; // bottom reach of one sheet + top reach of the next
        let before = extent(100.0, 100.0 + line);
        let empty = extent(before.bottom + gap, before.bottom + gap + line);
        let after = extent(empty.bottom + gap, empty.bottom + gap + line);
        let r0 = sheet_rect(before, before, &TOKENS, EM, 1.0, 1000.0);
        let r1 = sheet_rect(empty, empty, &TOKENS, EM, 1.0, 1000.0);
        let r2 = sheet_rect(after, after, &TOKENS, EM, 1.0, 1000.0);
        assert!(
            close(r1.bottom - r1.top, 64.0 + 40.0 + line + 40.0 + 32.0),
            "{r1:?}"
        );
        assert!(
            r0.bottom <= r1.top && r1.bottom <= r2.top,
            "{r0:?} {r1:?} {r2:?}"
        );
    }
}
