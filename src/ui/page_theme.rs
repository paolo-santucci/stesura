//! Page theme values and the single `.page-surface` stylesheet.
//!
//! This is the only source file with page colour literals and page token
//! values (bible 4.1 to 4.5, decision M6D-18). The sheet drawing and the text
//! tags read [`PageTheme`]; the CSS-styled text reads the stylesheet that
//! [`page_stylesheet`] produces from the same value, so both share one source
//! of truth. Chrome CSS (`style.rs`) holds no colour literal.
//!
//! Paper is the only profile the author can select (OQ-M6-10); Night, Light
//! and the Brighter Interface variant are declared so later work only has to
//! expose them. Zoom is a layout scale on top of the system text scale and is
//! regenerated as one rule (`zoom_rule`) in the same provider.

#![allow(dead_code)] // Wired by later M6 tasks (the window loads it, the view reads it).

use std::cell::RefCell;

use gtk::gdk;

/// Lowest zoom of the page layer (bible 4.4).
pub(super) const ZOOM_MIN: f64 = 0.5;
/// Highest zoom of the page layer (bible 4.4).
pub(super) const ZOOM_MAX: f64 = 2.0;
/// Zoom at start and after Ctrl+0.
pub(super) const ZOOM_DEFAULT: f64 = 1.0;

/// An opaque sRGB colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Color {
    pub(super) r: u8,
    pub(super) g: u8,
    pub(super) b: u8,
}

impl Color {
    pub(super) const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    /// The colour as a CSS `#rrggbb` literal.
    pub(super) fn css(self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
    }

    /// The colour for GSK drawing.
    pub(super) fn rgba(self) -> gdk::RGBA {
        gdk::RGBA::new(
            f32::from(self.r) / 255.0,
            f32::from(self.g) / 255.0,
            f32::from(self.b) / 255.0,
            1.0,
        )
    }
}

/// The page profile (UX-05). Independent of the chrome's colour scheme.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Profile {
    Paper,
    Night,
    Light,
}

/// The contrast variant of bible 4.5.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Contrast {
    Standard,
    /// Brighter Interface (UX-06): stronger muted ink.
    Brighter,
    /// System high contrast: black on white (white on black for Night).
    High,
}

/// The sheet width setting of bible 4.4.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum PageWidth {
    Regular,
    Wide,
    Wider,
}

/// What lies around the sheet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Desk {
    Fixed(Color),
    /// The libadwaita view background (`page.desk` of Paper in the dark scheme).
    ViewBackground,
}

/// `page.sheet-edge`: a drop shadow, a 1 px border, or both.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct SheetEdge {
    /// Alpha of the black `0 4px 30px` shadow, or none.
    pub(super) shadow_alpha: Option<f32>,
    /// A 1 px border colour, or none.
    pub(super) border: Option<Color>,
}

/// Every page token for one profile, contrast variant and colour scheme.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct PageTheme {
    pub(super) desk: Desk,
    pub(super) sheet: Color,
    pub(super) ink: Color,
    pub(super) ink_muted: Color,
    pub(super) ink_dim: Color,
    pub(super) ornament: Color,
    pub(super) sheet_edge: SheetEdge,
    /// Sheet width in logical pixels at zoom 100 %.
    pub(super) page_width: i32,
    pub(super) pad_x: i32,
    pub(super) pad_top: i32,
    pub(super) pad_bottom: i32,
}

const PAPER_SHEET: Color = Color::rgb(0xfb, 0xfa, 0xf7);
const PAPER_INK: Color = Color::rgb(0x1c, 0x1c, 0x1c);
const PAPER_INK_MUTED: Color = Color::rgb(0x6a, 0x66, 0x5e);
const PAPER_INK_DIM: Color = Color::rgb(0x8c, 0x8b, 0x8a);
const PAPER_ORNAMENT: Color = Color::rgb(0x7c, 0x5d, 0x26);
const NIGHT_SHEET: Color = Color::rgb(0x23, 0x22, 0x21);
const NIGHT_INK: Color = Color::rgb(0xd6, 0xd2, 0xc6);
const NIGHT_INK_MUTED: Color = Color::rgb(0x91, 0x8b, 0x7d);
const NIGHT_INK_DIM: Color = Color::rgb(0x7c, 0x7a, 0x74);
const NIGHT_ORNAMENT: Color = Color::rgb(0xc9, 0xa8, 0x6a);
const BRIGHTER_MUTED_LIGHT: Color = Color::rgb(0x5f, 0x5a, 0x4f);
const BRIGHTER_MUTED_NIGHT: Color = Color::rgb(0xa3, 0x9d, 0x8f);
const WHITE: Color = Color::rgb(0xff, 0xff, 0xff);
const BLACK: Color = Color::rgb(0x00, 0x00, 0x00);

impl PageTheme {
    /// Paper on the light scheme, standard contrast, regular width.
    pub(super) fn paper() -> Self {
        Self::new(Profile::Paper, Contrast::Standard, false)
    }

    /// The tokens of bible 4.1 and 4.5 for `profile`; `dark_scheme` is the
    /// chrome's scheme and only changes the Paper desk.
    pub(super) fn new(profile: Profile, contrast: Contrast, dark_scheme: bool) -> Self {
        let (desk, sheet, ink, mut ink_muted, ink_dim, ornament, mut sheet_edge) = match profile {
            Profile::Paper => (
                if dark_scheme {
                    Desk::ViewBackground
                } else {
                    Desk::Fixed(Color::rgb(0x2a, 0x29, 0x28))
                },
                PAPER_SHEET,
                PAPER_INK,
                PAPER_INK_MUTED,
                PAPER_INK_DIM,
                PAPER_ORNAMENT,
                SheetEdge {
                    shadow_alpha: Some(0.45),
                    border: None,
                },
            ),
            Profile::Night => (
                Desk::Fixed(Color::rgb(0x19, 0x19, 0x19)),
                NIGHT_SHEET,
                NIGHT_INK,
                NIGHT_INK_MUTED,
                NIGHT_INK_DIM,
                NIGHT_ORNAMENT,
                SheetEdge {
                    shadow_alpha: Some(0.7),
                    border: Some(Color::rgb(0x2e, 0x2d, 0x2b)),
                },
            ),
            Profile::Light => (
                Desk::Fixed(Color::rgb(0xef, 0xed, 0xe8)),
                PAPER_SHEET,
                PAPER_INK,
                PAPER_INK_MUTED,
                PAPER_INK_DIM,
                PAPER_ORNAMENT,
                SheetEdge {
                    shadow_alpha: None,
                    border: Some(Color::rgb(0xe2, 0xdf, 0xd8)),
                },
            ),
        };
        let mut theme = Self {
            desk,
            sheet,
            ink,
            ink_muted,
            ink_dim,
            ornament,
            sheet_edge,
            page_width: 720,
            pad_x: 72,
            pad_top: 70,
            pad_bottom: 90,
        };
        match contrast {
            Contrast::Standard => {}
            Contrast::Brighter => {
                ink_muted = if profile == Profile::Night {
                    BRIGHTER_MUTED_NIGHT
                } else {
                    BRIGHTER_MUTED_LIGHT
                };
                theme.ink_muted = ink_muted;
            }
            Contrast::High => {
                let (high_sheet, high_ink) = if profile == Profile::Night {
                    (BLACK, WHITE)
                } else {
                    (WHITE, BLACK)
                };
                sheet_edge = SheetEdge {
                    shadow_alpha: None,
                    border: Some(high_ink),
                };
                theme.sheet = high_sheet;
                theme.ink = high_ink;
                theme.ink_muted = high_ink;
                // Focus-mode dimming is replaced by a margin bar in this mode.
                theme.ink_dim = high_ink;
                theme.ornament = high_ink;
                theme.sheet_edge = sheet_edge;
            }
        }
        theme
    }

    /// The same theme with the geometry of `width` (bible 4.4).
    pub(super) fn with_width(mut self, width: PageWidth) -> Self {
        let (page_width, pad_x) = match width {
            PageWidth::Regular => (720, 72),
            PageWidth::Wide => (900, 56),
            PageWidth::Wider => (1080, 40),
        };
        self.page_width = page_width;
        self.pad_x = pad_x;
        self
    }
}

/// Clamps `zoom` to 50 %..200 %; a NaN gives 100 %.
pub(super) fn clamp_zoom(zoom: f64) -> f64 {
    if zoom.is_nan() {
        return ZOOM_DEFAULT;
    }
    zoom.clamp(ZOOM_MIN, ZOOM_MAX)
}

/// The static `.page-surface` rules for `theme`. Every selector is scoped
/// under `.page-surface`, and each colour token appears once.
pub(super) fn stylesheet(theme: &PageTheme) -> String {
    let desk = match theme.desk {
        Desk::Fixed(color) => color.css(),
        Desk::ViewBackground => "@view_bg_color".to_owned(),
    };
    let mut edge = String::new();
    if let Some(alpha) = theme.sheet_edge.shadow_alpha {
        edge.push_str(&format!(
            "  box-shadow: 0 4px 30px rgba(0, 0, 0, {alpha});\n"
        ));
    }
    if let Some(border) = theme.sheet_edge.border {
        edge.push_str(&format!("  border: 1px solid {};\n", border.css()));
    }
    format!(
        ".page-surface {{\n  background-color: {desk};\n}}\n\
         .page-surface text {{\n  font-family: Gelasio, Georgia, serif;\n  color: {ink};\n}}\n\
         .page-surface .page-sheet {{\n  background-color: {sheet};\n  padding: {top}px {x}px {bottom}px;\n{edge}}}\n\
         .page-surface .page-muted {{\n  color: {muted};\n}}\n\
         .page-surface .page-dim {{\n  color: {dim};\n}}\n\
         .page-surface .page-ornament {{\n  color: {ornament};\n}}\n",
        ink = theme.ink.css(),
        sheet = theme.sheet.css(),
        top = theme.pad_top,
        x = theme.pad_x,
        bottom = theme.pad_bottom,
        muted = theme.ink_muted.css(),
        dim = theme.ink_dim.css(),
        ornament = theme.ornament.css(),
    )
}

/// The one zoom rule: text scaled by `zoom` (clamped to 50 %..200 %).
pub(super) fn zoom_rule(zoom: f64) -> String {
    format!(
        ".page-surface text {{\n  font-size: {:.0}%;\n}}\n",
        clamp_zoom(zoom) * 100.0
    )
}

/// The whole text of the page provider: theme rules, then the zoom rule.
pub(super) fn page_stylesheet(theme: &PageTheme, zoom: f64) -> String {
    let mut css = stylesheet(theme);
    css.push_str(&zoom_rule(zoom));
    css
}

thread_local! {
    /// The one display-level provider of the page stylesheet (GTK objects
    /// stay on the main thread).
    static PAGE_PROVIDER: RefCell<Option<gtk::CssProvider>> = const { RefCell::new(None) };
}

/// Loads the page stylesheet into the one display-level provider. The first
/// call creates the provider and adds it to the default display; later calls
/// (theme or zoom change) reload the same provider, so there is never more
/// than one. Does nothing without a display.
pub(super) fn install(theme: &PageTheme, zoom: f64) {
    let css = page_stylesheet(theme, zoom);
    PAGE_PROVIDER.with(|slot| {
        let mut slot = slot.borrow_mut();
        if let Some(provider) = slot.as_ref() {
            provider.load_from_string(&css);
            return;
        }
        let Some(display) = gdk::Display::default() else {
            return;
        };
        let provider = gtk::CssProvider::new();
        provider.load_from_string(&css);
        gtk::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
        *slot = Some(provider);
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::Path;

    fn channel(value: u8) -> f64 {
        let c = f64::from(value) / 255.0;
        if c <= 0.03928 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    }

    fn luminance(color: Color) -> f64 {
        0.2126 * channel(color.r) + 0.7152 * channel(color.g) + 0.0722 * channel(color.b)
    }

    /// WCAG 2.x contrast ratio of two colours.
    fn contrast(a: Color, b: Color) -> f64 {
        let (la, lb) = (luminance(a), luminance(b));
        (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
    }

    #[test]
    fn paper_geometry_matches_bible_4_4() {
        let theme = PageTheme::paper();
        assert_eq!(theme.page_width, 720);
        assert_eq!(theme.pad_x, 72);
        assert_eq!(theme.pad_top, 70);
        assert_eq!(theme.pad_bottom, 90);
    }

    #[test]
    fn wider_widths_keep_vertical_padding() {
        let wide = PageTheme::paper().with_width(PageWidth::Wide);
        let wider = PageTheme::paper().with_width(PageWidth::Wider);
        assert_eq!((wide.page_width, wide.pad_x), (900, 56));
        assert_eq!((wider.page_width, wider.pad_x), (1080, 40));
        assert_eq!((wider.pad_top, wider.pad_bottom), (70, 90));
    }

    #[test]
    fn paper_colours_match_bible_4_1() {
        let theme = PageTheme::paper();
        assert_eq!(theme.sheet.css(), "#fbfaf7");
        assert_eq!(theme.ink.css(), "#1c1c1c");
        assert_eq!(theme.ink_muted.css(), "#6a665e");
        assert_eq!(theme.ink_dim.css(), "#8c8b8a");
        assert_eq!(theme.ornament.css(), "#7c5d26");
        assert_eq!(theme.desk, Desk::Fixed(Color::rgb(0x2a, 0x29, 0x28)));
    }

    #[test]
    fn paper_contrast_meets_the_bible_ratios() {
        let theme = PageTheme::paper();
        assert!(contrast(theme.ink, theme.sheet) >= 16.3);
        // The bible rounds #6a665e on #fbfaf7 to 5.5:1; the exact WCAG ratio is 5.47.
        assert!(contrast(theme.ink_muted, theme.sheet) >= 5.4);
        assert!(contrast(theme.ornament, theme.sheet) >= 5.8);
        assert!(contrast(theme.ink_dim, theme.sheet) >= 3.0);
    }

    #[test]
    fn every_profile_keeps_text_readable() {
        for profile in [Profile::Paper, Profile::Night, Profile::Light] {
            for contrast_mode in [Contrast::Standard, Contrast::Brighter] {
                let theme = PageTheme::new(profile, contrast_mode, false);
                assert!(contrast(theme.ink, theme.sheet) >= 10.0, "{profile:?} ink");
                assert!(
                    contrast(theme.ink_muted, theme.sheet) >= 4.5,
                    "{profile:?} muted"
                );
                assert!(
                    contrast(theme.ink_dim, theme.sheet) >= 3.0,
                    "{profile:?} dim"
                );
            }
        }
    }

    #[test]
    fn brighter_interface_raises_muted_ink() {
        let paper = PageTheme::new(Profile::Paper, Contrast::Brighter, false);
        let night = PageTheme::new(Profile::Night, Contrast::Brighter, false);
        assert_eq!(paper.ink_muted.css(), "#5f5a4f");
        assert_eq!(night.ink_muted.css(), "#a39d8f");
        assert!(contrast(paper.ink_muted, paper.sheet) >= 6.5);
        assert!(contrast(night.ink_muted, night.sheet) >= 5.8);
    }

    #[test]
    fn dark_scheme_paper_desk_follows_the_view_background() {
        assert_eq!(
            PageTheme::new(Profile::Paper, Contrast::Standard, true).desk,
            Desk::ViewBackground
        );
        assert_eq!(
            PageTheme::new(Profile::Light, Contrast::Standard, true).desk,
            Desk::Fixed(Color::rgb(0xef, 0xed, 0xe8))
        );
    }

    #[test]
    fn sheet_edge_follows_the_profile() {
        let paper = PageTheme::paper().sheet_edge;
        let night = PageTheme::new(Profile::Night, Contrast::Standard, false).sheet_edge;
        let light = PageTheme::new(Profile::Light, Contrast::Standard, false).sheet_edge;
        assert_eq!((paper.shadow_alpha, paper.border), (Some(0.45), None));
        assert_eq!(night.shadow_alpha, Some(0.7));
        assert_eq!(night.border, Some(Color::rgb(0x2e, 0x2d, 0x2b)));
        assert_eq!(light.shadow_alpha, None);
        assert_eq!(light.border, Some(Color::rgb(0xe2, 0xdf, 0xd8)));
    }

    #[test]
    fn high_contrast_uses_black_on_white_and_one_pixel_ink_edge() {
        for profile in [Profile::Paper, Profile::Light] {
            let theme = PageTheme::new(profile, Contrast::High, false);
            assert_eq!(theme.sheet.css(), "#ffffff");
            assert_eq!(theme.ink.css(), "#000000");
            assert_eq!(theme.ink_muted, theme.ink);
            assert_eq!(theme.sheet_edge.shadow_alpha, None);
            assert_eq!(theme.sheet_edge.border, Some(theme.ink));
            assert!(contrast(theme.ink_muted, theme.sheet) >= 7.0);
        }
        let night = PageTheme::new(Profile::Night, Contrast::High, false);
        assert_eq!(
            (night.sheet.css(), night.ink.css()),
            ("#000000".into(), "#ffffff".into())
        );
        assert_eq!(night.ink_muted, night.ink);
    }

    #[test]
    fn stylesheet_scopes_every_rule_under_page_surface() {
        let css = stylesheet(&PageTheme::paper());
        assert!(css.contains(".page-surface"));
        let selectors: Vec<&str> = css.lines().filter(|line| line.ends_with('{')).collect();
        assert!(!selectors.is_empty());
        for selector in selectors {
            assert!(
                selector
                    .trim_end_matches('{')
                    .split(',')
                    .all(|part| part.trim().starts_with(".page-surface")),
                "unscoped selector: {selector}"
            );
        }
    }

    #[test]
    fn stylesheet_contains_each_paper_token_once() {
        let css = stylesheet(&PageTheme::paper());
        for token in [
            "#2a2928", "#fbfaf7", "#1c1c1c", "#6a665e", "#8c8b8a", "#7c5d26",
        ] {
            assert_eq!(css.matches(token).count(), 1, "{token}");
        }
    }

    #[test]
    fn stylesheet_of_a_dark_scheme_paper_desk_uses_the_view_background() {
        let css = stylesheet(&PageTheme::new(Profile::Paper, Contrast::Standard, true));
        assert!(css.contains("@view_bg_color"));
        assert!(!css.contains("#2a2928"));
    }

    #[test]
    fn stylesheet_of_high_contrast_has_the_black_on_white_values() {
        let css = stylesheet(&PageTheme::new(Profile::Paper, Contrast::High, false));
        assert!(css.contains("#ffffff"));
        assert!(css.contains("#000000"));
        assert!(css.contains("1px solid #000000"));
        assert!(!css.contains("box-shadow"));
    }

    #[test]
    fn mutating_one_colour_changes_the_stylesheet() {
        let mut theme = PageTheme::paper();
        theme.ornament = Color::rgb(1, 2, 3);
        assert!(stylesheet(&theme).contains("#010203"));
    }

    #[test]
    fn zoom_rule_differs_by_zoom_and_scopes_to_page_surface() {
        assert_ne!(zoom_rule(1.5), zoom_rule(1.0));
        assert!(zoom_rule(1.0).trim_start().starts_with(".page-surface"));
        assert!(zoom_rule(0.5).contains("50%"));
        assert!(zoom_rule(2.0).contains("200%"));
    }

    #[test]
    fn zoom_clamps_to_fifty_through_two_hundred_percent() {
        assert_eq!(zoom_rule(0.49), zoom_rule(0.5));
        assert_eq!(zoom_rule(2.01), zoom_rule(2.0));
        assert_eq!(zoom_rule(f64::NAN), zoom_rule(1.0));
        assert_eq!(clamp_zoom(0.0), 0.5);
        assert_eq!(clamp_zoom(9.0), 2.0);
    }

    #[test]
    fn page_stylesheet_is_the_theme_followed_by_the_zoom_rule() {
        let theme = PageTheme::paper();
        let both = page_stylesheet(&theme, 1.5);
        assert!(both.starts_with(&stylesheet(&theme)));
        assert!(both.ends_with(&zoom_rule(1.5)));
    }

    /// Positions of colour literals (`#rgb` to `#rrggbbaa`, `rgb(`, `rgba(`, `hsl(`) in `text`.
    fn colour_literals(text: &str) -> Vec<String> {
        let bytes = text.as_bytes();
        let mut found = Vec::new();
        for (at, byte) in bytes.iter().enumerate() {
            if *byte == b'#' {
                let digits = bytes[at + 1..]
                    .iter()
                    .take_while(|b| b.is_ascii_hexdigit())
                    .count();
                if (3..=8).contains(&digits) {
                    found.push(text[at..at + 1 + digits].to_owned());
                }
            }
        }
        for needle in ["rgb(", "rgba(", "hsl("] {
            if text.contains(needle) {
                found.push(needle.to_owned());
            }
        }
        found
    }

    #[test]
    fn colour_scan_rejects_a_fixture_literal() {
        assert_eq!(colour_literals("color: #1c1c1c;"), vec!["#1c1c1c"]);
        assert_eq!(colour_literals("a { c: rgba(0,0,0,.5) }"), vec!["rgba("]);
        assert_eq!(colour_literals("hsl(10 20% 30%)"), vec!["hsl("]);
        assert!(colour_literals("#[derive(Debug)] r#\"x\"# # Errors").is_empty());
    }

    fn rust_files(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
        for entry in fs::read_dir(dir).expect("source directory is readable") {
            let path = entry.expect("directory entry is readable").path();
            if path.is_dir() {
                rust_files(&path, out);
            } else if path.extension().is_some_and(|ext| ext == "rs") {
                out.push(path);
            }
        }
    }

    #[test]
    fn colour_literals_live_only_in_page_theme() {
        let mut files = Vec::new();
        rust_files(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
            &mut files,
        );
        assert!(
            files.iter().any(|path| path.ends_with("ui/style.rs")),
            "the scan must see style.rs"
        );
        let mut offenders = Vec::new();
        for path in files {
            if path.ends_with("ui/page_theme.rs") {
                continue;
            }
            let text = fs::read_to_string(&path).expect("source file is readable");
            // Production code only: test modules legitimately spell the needles out, and the
            // GTK/PageTheme accessors `.rgba()` and `foreground_rgba()` are not colour literals.
            let production = text.split("#[cfg(test)]").next().unwrap_or("");
            let without_accessors = production.replace(".rgba(", "").replace("_rgba(", "");
            let found = colour_literals(&without_accessors);
            if !found.is_empty() {
                offenders.push(format!("{}: {found:?}", path.display()));
            }
        }
        assert!(
            offenders.is_empty(),
            "colour literals outside page_theme.rs: {offenders:#?}"
        );
    }
}
