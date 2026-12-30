//! Page theme values and the single `.page-surface` stylesheet.
//!
//! This is the only source file with page colour literals and page token
//! values (bible 4.1 to 4.5, decision M6D-18). The sheet drawing and the text
//! tags read [`PageTheme`]; the CSS-styled text reads the stylesheet that
//! [`page_stylesheet`] produces from the same value, so both share one source
//! of truth. Chrome CSS (`style.rs`) holds no colour literal.
//!
//! What the author chose comes from [`look`]; until a profile is chosen the page
//! follows the system, Night with the dark style and Light with the light one. Zoom
//! is a layout scale on top of the system text scale and is regenerated as one rule
//! (`zoom_rule`) in the same provider.

use std::cell::RefCell;
use std::thread::LocalKey;

use gtk::gdk;
use stesura_core::page_look::{PageProfile as Profile, PageWidth};
use stesura_core::page_style::{BodyFont, DropCap};

use super::look::{self, Look};

/// Lowest zoom of the page layer (bible 4.4).
pub(super) const ZOOM_MIN: f64 = 0.5;
/// Highest zoom of the page layer (bible 4.4).
pub(super) const ZOOM_MAX: f64 = 2.0;
/// Zoom at start and after Ctrl+0.
pub(super) const ZOOM_DEFAULT: f64 = 1.0;
/// `type.body.line-height` of the page tokens (bible 4.3), in em.
pub(super) const BODY_LINE_HEIGHT: f64 = 1.75;
/// What stands in for a body font that cannot be loaded (bible 4.3).
const FALLBACK_FONTS: &str = "Georgia, serif";
/// The class of the paper of the views beside the manuscript.
pub(super) const PANE_PAGE: &str = "pane-page";
/// Size of the title of a page view, in em of the body: that of a chapter title.
const TITLE_SCALE: f64 = 1.6;
/// CSS points per CSS pixel, at 96 pixels and 72 points per inch.
pub(super) const POINTS_PER_PX: f64 = 72.0 / 96.0;
/// `gtk-xft-dpi` at a text scale of 100 %: 96 dpi, in 1024ths.
const PLAIN_DPI: f64 = 96.0 * 1024.0;

/// How much larger than its size in points and pixels the type is drawn: the text size
/// of the system times that of the interface. 1 while the display has not told yet.
pub(super) fn text_scale(settings: &gtk::Settings) -> f64 {
    let scale = f64::from(settings.gtk_xft_dpi()) / PLAIN_DPI;
    if scale > 0.0 {
        scale
    } else {
        1.0
    }
}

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

/// The contrast variant of bible 4.5.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Contrast {
    Standard,
    /// System high contrast: black on white (white on black for Night).
    High,
}

impl Contrast {
    /// The contrast of the system setting.
    pub(super) fn of_system() -> Self {
        if adw::StyleManager::default().is_high_contrast() {
            Self::High
        } else {
            Self::Standard
        }
    }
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

/// The mark of a placeholder (bible 4.2). It is a slip of paper stuck on the
/// page, so it is the same on every profile.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct PlaceholderLook {
    pub(super) background: Color,
    pub(super) text: Color,
    /// The 2 px bottom edge; with `bordered` a 1 px border on every side.
    pub(super) edge: Color,
    pub(super) bordered: bool,
}

const PLACEHOLDER: PlaceholderLook = PlaceholderLook {
    background: Color::rgb(0xf6, 0xe3, 0xb8),
    text: Color::rgb(0x1c, 0x1c, 0x1c),
    edge: Color::rgb(0xc0, 0x39, 0x2b),
    bordered: false,
};

/// Every page token for one profile, contrast variant and colour scheme.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct PageTheme {
    pub(super) desk: Desk,
    /// `page.desk-ink`: a message written on the desk, where there is no sheet.
    desk_ink: Color,
    pub(super) sheet: Color,
    pub(super) ink: Color,
    pub(super) ink_muted: Color,
    /// `page.ink-muted` in the Outline, the Notes and the Darlings views, which have
    /// a Brighter Interface of their own (UX-06).
    pub(super) pane_muted: Color,
    pub(super) ink_dim: Color,
    pub(super) ornament: Color,
    /// The line under a misspelled word (`mark.spelling`): the error colour of
    /// libadwaita on a light or a dark background, as the sheet is.
    pub(super) spelling: Color,
    /// How much of the ink the marks of non-breaking characters have (`mark.nb-space`,
    /// bible 4.2); `None` while the author does not ask for them.
    pub(super) break_marks: Option<f32>,
    pub(super) placeholder: PlaceholderLook,
    pub(super) sheet_edge: SheetEdge,
    pub(super) font: BodyFont,
    pub(super) drop_cap: DropCap,
    /// `type.body.size`, in pixels at zoom 1. One em of the page: the head space,
    /// the indents and the scene breaks are multiples of it.
    pub(super) body_px: f64,
    /// Sheet width in logical pixels at zoom 100 %.
    pub(super) page_width: i32,
    pub(super) pad_x: i32,
    pub(super) pad_top: i32,
    pub(super) pad_bottom: i32,
    /// Desk between the sheets of two chapters (`page.gap`).
    pub(super) page_gap: i32,
    /// Desk above the first sheet of the book, and above the sheet of a chapter
    /// the author jumps to (`page.desk-top`).
    pub(super) desk_top: i32,
}

/// The look of a card of the Corkboard (bible 6.5).
#[cfg(feature = "cards")]
pub(super) struct CardLook {
    pub(super) surface: Color,
    pub(super) secondary: Color,
    pub(super) number: Color,
    /// The line under the head of a chapter.
    pub(super) rule: Color,
    /// The CSS shadow, or line, that parts the card from the desk.
    pub(super) edge: String,
    /// The CSS shadow under the card that is written on.
    pub(super) lift: &'static str,
}

/// The shadow under a card that is dragged.
#[cfg(feature = "cards")]
pub(super) const DRAG_SHADE: gtk::gdk::RGBA = gtk::gdk::RGBA::new(0.0, 0.0, 0.0, 0.5);

const PAPER_SHEET: Color = Color::rgb(0xfb, 0xfa, 0xf7);
const PAPER_INK: Color = Color::rgb(0x1c, 0x1c, 0x1c);
const PAPER_INK_MUTED: Color = Color::rgb(0x6a, 0x66, 0x5e);
const PAPER_INK_DIM: Color = Color::rgb(0x8c, 0x8b, 0x8a);
const PAPER_ORNAMENT: Color = Color::rgb(0x7c, 0x5d, 0x26);
/// `page.ink-muted` under Brighter Interface (bible 4.5).
const PAPER_INK_BRIGHTER: Color = Color::rgb(0x5f, 0x5a, 0x4f);
const NIGHT_INK_BRIGHTER: Color = Color::rgb(0xa3, 0x9d, 0x8f);
const NIGHT_SHEET: Color = Color::rgb(0x23, 0x22, 0x21);
const NIGHT_INK: Color = Color::rgb(0xd6, 0xd2, 0xc6);
const NIGHT_INK_MUTED: Color = Color::rgb(0x91, 0x8b, 0x7d);
const NIGHT_INK_DIM: Color = Color::rgb(0x7c, 0x7a, 0x74);
const NIGHT_ORNAMENT: Color = Color::rgb(0xc9, 0xa8, 0x6a);
const LIGHT_ERROR: Color = Color::rgb(0xc3, 0x00, 0x00);
const DARK_ERROR: Color = Color::rgb(0xff, 0x93, 0x8c);
const WHITE: Color = Color::rgb(0xff, 0xff, 0xff);
const BLACK: Color = Color::rgb(0x00, 0x00, 0x00);

impl PageTheme {
    /// The page as the author and the system settings of the moment have it.
    pub(super) fn current() -> Self {
        let style = adw::StyleManager::default();
        Self::of(&look::current(), Contrast::of_system(), style.is_dark())
    }

    /// The page of `look`. Without a chosen profile it follows the system: Night with
    /// `dark_scheme`, Light without.
    pub(super) fn of(look: &Look, contrast: Contrast, dark_scheme: bool) -> Self {
        let followed = if dark_scheme {
            Profile::Night
        } else {
            Profile::Light
        };
        let profile = look.device.profile.unwrap_or(followed);
        let mut theme = Self::new(profile, contrast, dark_scheme);
        theme.font = look.library.body_font;
        theme.drop_cap = look.library.drop_cap;
        theme.body_px = f64::from(look.device.text_size.pixels());
        theme.break_marks = look.device.show_marks.then_some(match profile {
            Profile::Night => 0.22,
            Profile::Paper | Profile::Light => 0.15,
        });
        (theme.page_width, theme.pad_x) = match look.device.page_width {
            PageWidth::Regular => (720, 72),
            PageWidth::Wide => (900, 56),
            PageWidth::Wider => (1080, 40),
        };
        // High contrast has the ink itself, which nothing makes brighter.
        if contrast == Contrast::Standard {
            let brighter = match profile {
                Profile::Night => NIGHT_INK_BRIGHTER,
                Profile::Paper | Profile::Light => PAPER_INK_BRIGHTER,
            };
            if look.device.brighter_writing {
                theme.ink_muted = brighter;
            }
            if look.device.brighter_panes {
                theme.pane_muted = brighter;
            }
        }
        theme
    }

    /// Whether this is the high contrast variant (bible 4.5).
    pub(super) fn is_high_contrast(&self) -> bool {
        self.placeholder.bordered
    }

    /// The colour of a chapter head: `page.ink-dim` while Focus Mode dims the page.
    pub(super) fn head_ink(&self, is_dimmed: bool) -> Color {
        if is_dimmed {
            self.ink_dim
        } else {
            self.ink_muted
        }
    }

    /// The colour of the marks of non-breaking characters, when they show.
    pub(super) fn break_mark_colour(&self) -> Option<gdk::RGBA> {
        self.break_marks
            .map(|alpha| self.ink.rgba().with_alpha(alpha))
    }

    /// The families of the body font and of what stands in for it, for Pango.
    pub(super) fn font_families(&self) -> String {
        format!("{}, {FALLBACK_FONTS}", self.font.family())
    }

    /// The same, for a stylesheet.
    pub(super) fn css_fonts(&self) -> String {
        format!("\"{}\", {FALLBACK_FONTS}", self.font.family())
    }

    /// The colours of a card. High contrast has the ink on the sheet, with the
    /// edge as the only shape.
    #[cfg(feature = "cards")]
    pub(super) fn card(&self) -> CardLook {
        let (surface, secondary, number, rule) = if self.placeholder.bordered {
            (self.sheet, self.ink, self.ink, self.ink)
        } else if self.sheet == PAPER_SHEET {
            let paper = Color::rgb(0xf4, 0xf1, 0xe8);
            let secondary = Color::rgb(0x6f, 0x6a, 0x5e);
            let rule = Color::rgb(0xe3, 0xb4, 0xae);
            (paper, secondary, Color::rgb(0x7a, 0x65, 0x38), rule)
        } else {
            let night = Color::rgb(0x2b, 0x2a, 0x28);
            let rule = Color::rgb(0x6b, 0x4a, 0x45);
            (night, Color::rgb(0xa3, 0x9d, 0x8f), self.ornament, rule)
        };
        let edge = match self.sheet_edge.border {
            Some(border) => format!("0 0 0 1px {}", border.css()),
            None => "0 1px 3px rgba(0, 0, 0, 0.35)".to_owned(),
        };
        CardLook {
            surface,
            secondary,
            number,
            rule,
            edge,
            lift: "0 24px 48px rgba(0, 0, 0, 0.55)",
        }
    }

    /// Paper on the light scheme, standard contrast.
    pub(super) fn paper() -> Self {
        Self::new(Profile::Paper, Contrast::Standard, false)
    }

    /// The tokens of bible 4.1 and 4.5 for `profile`; `dark_scheme` is the
    /// chrome's scheme and only changes the Paper desk.
    pub(super) fn new(profile: Profile, contrast: Contrast, dark_scheme: bool) -> Self {
        let (desk, sheet, ink, ink_muted, ink_dim, ornament, sheet_edge) = match profile {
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
            Profile::Light => (
                Desk::Fixed(Color::rgb(0xef, 0xed, 0xe8)),
                PAPER_SHEET,
                PAPER_INK,
                PAPER_INK_MUTED,
                PAPER_INK_DIM,
                PAPER_ORNAMENT,
                // On a light desk a little black shows: the 0.45 of Paper would be a smear.
                SheetEdge {
                    shadow_alpha: Some(0.12),
                    border: Some(Color::rgb(0xe2, 0xdf, 0xd8)),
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
        };
        let mut theme = Self {
            desk,
            desk_ink: ink,
            sheet,
            ink,
            ink_muted,
            pane_muted: ink_muted,
            ink_dim,
            ornament,
            spelling: match profile {
                Profile::Paper | Profile::Light => LIGHT_ERROR,
                Profile::Night => DARK_ERROR,
            },
            break_marks: None,
            placeholder: PLACEHOLDER,
            sheet_edge,
            font: BodyFont::default(),
            drop_cap: DropCap::default(),
            body_px: 17.0,
            page_width: 720,
            pad_x: 72,
            pad_top: 70,
            pad_bottom: 90,
            page_gap: 44,
            desk_top: 28,
        };
        match contrast {
            Contrast::Standard => {}
            Contrast::High => {
                let (high_sheet, high_ink) = if profile == Profile::Night {
                    (BLACK, WHITE)
                } else {
                    (WHITE, BLACK)
                };
                theme.sheet = high_sheet;
                theme.ink = high_ink;
                theme.ink_muted = high_ink;
                theme.pane_muted = high_ink;
                // Focus-mode dimming is replaced by a margin bar in this mode.
                theme.ink_dim = high_ink;
                theme.ornament = high_ink;
                theme.placeholder = PlaceholderLook {
                    background: high_sheet,
                    text: high_ink,
                    edge: high_ink,
                    bordered: true,
                };
                theme.sheet_edge = SheetEdge {
                    shadow_alpha: None,
                    border: Some(high_ink),
                };
            }
        }
        // The desk of Paper is dark behind a light sheet, so its ink would be lost
        // on it; the desks of Night and Light are like their sheets.
        theme.desk_ink = match profile {
            Profile::Paper => theme.sheet,
            Profile::Night | Profile::Light => theme.ink,
        };
        theme
    }
}

/// The rules of the Outline (bible 6.5.1): lines written on the paper, with their
/// sizes in em of the list, which [`zoom_rule`] zooms. The line that has the
/// focus has the accent behind it, half as strong as a selection in it. The large
/// number is drawn up, so that it stands on the first line of its chapter. A sketch
/// has the height of a line from the start: a text view of no height never lays
/// its text out, and so never asks for more.
fn outline_rules(theme: &PageTheme) -> String {
    format!(
        ".page-surface .outline-line {{\n  margin: 0 -10px;\n  padding: 4px 10px;\n  border-radius: 6px;\n}}\n\
         .page-surface .outline-line:focus-within {{\n  background-color: alpha(@accent_bg_color, 0.15);\n}}\n\
         .page-surface .outline-title, .page-surface .outline-number, .page-surface .outline-mark .section-letter, .page-surface .sketch, .page-surface .sketch-prompt {{\n  \
         font-family: {fonts};\n}}\n\
         .page-surface .outline-title, .page-surface .sketch, .page-surface .sketch text {{\n  \
         color: {ink};\n  background-color: transparent;\n}}\n\
         .page-surface .outline-title {{\n  font-size: 1.05em;\n}}\n\
         .page-surface .outline-title placeholder, .page-surface .sketch-prompt {{\n  color: {muted};\n}}\n\
         .page-surface .sketch, .page-surface .sketch-prompt {{\n  font-size: 0.88em;\n  font-style: italic;\n}}\n\
         .page-surface .sketch {{\n  min-height: 1.6em;\n}}\n\
         .page-surface .outline-mark {{\n  min-width: 24px;\n  min-height: 24px;\n  padding: 0;\n  \
         font-weight: normal;\n}}\n\
         .page-surface .chapter-mark {{\n  margin-top: -0.55em;\n}}\n\
         .page-surface .outline-number {{\n  font-size: 1.6em;\n}}\n\
         .page-surface .outline-mark .section-letter {{\n  font-size: 0.88em;\n}}\n",
        fonts = theme.css_fonts(),
        ink = theme.ink.css(),
        muted = theme.pane_muted.css(),
    )
}

/// The muted ink of the Outline, the Notes and the Darlings views.
fn pane_muted_rule(theme: &PageTheme) -> String {
    format!(
        ".page-surface .{PANE_PAGE} .page-muted, .page-surface .page-title {{\n  color: {};\n}}\n",
        theme.pane_muted.css()
    )
}

/// The style class of the name of the mode of the keys in the corner.
pub(super) const MODE_MARK_CLASS: &str = "mode-mark";

/// `mark.mode`: an outline around the name, in the colour of the text beside it and at
/// full strength (bible 6.10).
fn mode_rule(theme: &PageTheme) -> String {
    format!(
        ".{MODE_MARK_CLASS} {{\n  border: 1px solid currentColor;\n  border-radius: 6px;\n  \
         padding: 1px 8px;\n  font-weight: bold;\n}}\n\
         .page-surface .{MODE_MARK_CLASS} {{\n  color: {};\n}}\n",
        theme.desk_ink.css()
    )
}

/// The messages that stand on the desk in place of a page, such as the wait for
/// the preview. The colours of the chrome follow its scheme and the desk does
/// not, so a message in them can be dark on dark.
fn desk_message_rule(theme: &PageTheme) -> String {
    format!(
        ".page-surface .desk-message {{\n  color: {};\n}}\n",
        theme.desk_ink.css()
    )
}

/// `type.footnote`: the words of a footnote under the text, in em of the body.
pub(super) const NOTE_EM: f64 = 0.8;
/// `mark.footnote`: the number in the text and how far it is raised, in em of the
/// body.
pub(super) const NUMERAL_EM: f64 = 0.68;
pub(super) const NUMERAL_RISE_EM: f64 = 0.4;
/// The space a number on the continuous page has under its own baseline, in em of the
/// number: its button stands on the line with it.
const NUMERAL_DESCENT_EM: f64 = 0.25;
/// How strong the rule over the footnotes is, of the colour of the ornament.
pub(super) const NOTE_RULE_ALPHA: f64 = 0.6;
/// Width of that rule, of that of the text.
pub(super) const NOTE_RULE_WIDTH: f64 = 0.3;
/// Space between the text and that rule, and from the rule to the first footnote, in
/// em of the body.
pub(super) const NOTE_GAP_EM: f64 = 1.5;
pub(super) const NOTE_RULE_GAP_EM: f64 = 0.7;
/// Space under each footnote, and the column of the numbers with the space beside
/// it, in em of the body.
pub(super) const NOTE_BELOW_EM: f64 = 0.35;
pub(super) const NOTE_NUMBER_EM: f64 = 1.6;
pub(super) const NOTE_INDENT_EM: f64 = 2.2;
/// Height of a line of a footnote, in em of the body.
pub(super) const NOTE_LINE_EM: f64 = 1.2;

/// `type.box`: size of the letters of a LitRPG box, in em of the body.
pub(super) const BOX_EM: f64 = 0.82;
/// Height of a line of a box, in em of the box.
const BOX_LINE_HEIGHT: f64 = 1.6;
/// Height of a line of a box, in em of the body.
pub(super) const BOX_LINE_EM: f64 = BOX_LINE_HEIGHT * BOX_EM;
/// Space between a box and the text around it, in em of the body.
pub(super) const BOX_MARGIN_EM: f64 = 1.1 * BOX_EM;
/// Space between the frame of a box and its text, in page units.
pub(super) const BOX_PAD_X: f64 = 16.0;
pub(super) const BOX_PAD_Y: f64 = 12.0;
/// Thickness and corner radius of the frame, in page units.
pub(super) const BOX_EDGE: f64 = 1.0;
pub(super) const BOX_RADIUS: f64 = 2.0;

/// The colours of a LitRPG box (`mark.box`, bible 4.2).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct BoxLook {
    pub(super) fill: gdk::RGBA,
    pub(super) edge: gdk::RGBA,
}

/// The look of a box on the paper of `theme`. High contrast has the whole ink around
/// it and nothing behind the letters.
pub(super) fn box_look(theme: &PageTheme) -> BoxLook {
    let (fill, edge) = if theme.placeholder.bordered {
        (0.0, 1.0)
    } else {
        (0.04, 0.6)
    };
    BoxLook {
        fill: theme.ink.rgba().with_alpha(fill),
        edge: theme.ink_muted.rgba().with_alpha(edge),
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
///
/// The ink and the body font are set on the text view itself: GTK draws the
/// text with the style of the view's own CSS node, and ignores the colour and
/// the font of its `text` child node.
///
/// The line height is in em, not a bare factor, so that it is
/// [`BODY_LINE_HEIGHT`] times the body size whatever the font's own line gap.
/// It is inherited as a length: the labels on the page (the chapter heads) set
/// their own type sizes and take it back to `normal`.
///
/// The text and the title of the Notes and Darlings views (`page-text`,
/// `page-title`) share the ink and the font of the manuscript.
///
/// GTK's own selection is transparent: the view paints it (`selection_rows`),
/// in the colour of [`selection_colour`].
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
    let mark = theme.placeholder;
    let mark_edge = if mark.bordered {
        format!("border: 1px solid {}", mark.edge.css())
    } else {
        format!("border-bottom: 2px solid {}", mark.edge.css())
    };
    format!(
        ".page-surface {{\n  background-color: {desk};\n}}\n\
         .page-surface.preview-pages:focus-visible {{\n  outline: 2px solid alpha(@accent_color, 0.5);\n  outline-offset: -2px;\n}}\n\
         textview.page-surface, .page-surface .page-text, .page-surface .page-title {{\n  font-family: {fonts};\n}}\n\
         textview.page-surface, .page-surface .page-sheet, .page-surface .page-text, .page-surface .page-footnote-row {{\n  color: {ink};\n}}\n\
         textview.page-surface, .page-surface .page-text {{\n  line-height: {line_height}em;\n}}\n\
         .page-surface textview.page-text {{\n  background-color: transparent;\n}}\n\
         textview.page-surface text selection {{\n  background-color: transparent;\n}}\n\
         textview.page-surface label {{\n  line-height: normal;\n}}\n\
         textview.page-surface popover {{\n  line-height: normal;\n}}\n\
         .page-surface .page-sheet {{\n  background-color: {sheet};\n{edge}}}\n\
         .page-surface .page-muted {{\n  color: {muted};\n}}\n\
         .page-surface .page-note {{\n  font-style: italic;\n  line-height: {line_height}em;\n}}\n\
         .page-surface .page-note.page-contents {{\n  font-style: normal;\n}}\n\
         .page-surface .page-dismiss {{\n  font-size: 0.8em;\n  font-weight: normal;\n  min-height: 0;\n  margin-top: 0.4em;\n  padding: 2px 8px;\n}}\n\
         .page-surface .page-dim, .page-surface.page-focused .page-ornament, \
         .page-surface.page-focused .page-footnote, .page-surface.page-focused .page-footnote-row, \
         .page-surface.page-focused .page-footnote-row .page-ornament, .page-surface.page-focused .page-footnote-rule {{\n  color: {dim};\n}}\n\
         .page-surface .page-ornament, .page-surface .page-footnote, .page-surface .page-footnote-row .page-ornament, .page-surface .page-footnote-rule {{\n  color: {ornament};\n}}\n\
         .page-surface .page-placeholder {{\n  font-weight: normal;\n  min-height: 0;\n  min-width: 0;\n  \
         padding: 0 3px;\n  margin-bottom: -0.3em;\n  border-radius: 2px;\n  background-color: {mark_background};\n  \
         color: {mark_text};\n  {mark_edge};\n}}\n\
         .page-surface .page-footnote {{\n  font-size: {numeral}em;\n  font-weight: normal;\n  min-height: 0;\n  min-width: 0;\n  \
         padding: 0 1px;\n  margin-bottom: {rise}em;\n  border-radius: 2px;\n  background: none;\n}}\n\
         .page-surface .page-footnote-row {{\n  font-size: {note}em;\n  font-weight: normal;\n  min-height: 0;\n  \
         padding: 0;\n  border-radius: 2px;\n  background: none;\n}}\n\
         .page-surface .page-footnote-row label {{\n  line-height: {note_line}em;\n}}\n\
         .page-surface .page-footnote:disabled, .page-surface .page-footnote-row:disabled {{\n  filter: none;\n  opacity: 1;\n}}\n\
         .page-surface .page-footnote-rule {{\n  min-height: 1px;\n  background-color: currentColor;\n  opacity: {rule};\n}}\n",
        numeral = NUMERAL_EM,
        rise = NUMERAL_RISE_EM / NUMERAL_EM - NUMERAL_DESCENT_EM,
        note = NOTE_EM,
        note_line = NOTE_LINE_EM / NOTE_EM,
        rule = NOTE_RULE_ALPHA,
        mark_background = mark.background.css(),
        mark_text = mark.text.css(),
        ink = theme.ink.css(),
        fonts = theme.css_fonts(),
        line_height = BODY_LINE_HEIGHT,
        sheet = theme.sheet.css(),
        muted = theme.ink_muted.css(),
        dim = theme.ink_dim.css(),
        ornament = theme.ornament.css(),
    )
}

/// The shade of the card that shows under a dragged one when several move together.
#[cfg(feature = "cards")]
pub(super) const UNDER_SHADE: gtk::gdk::RGBA = gtk::gdk::RGBA::new(0.0, 0.0, 0.0, 0.1);

/// The letters on the system accent, as libadwaita has them for every accent.
pub(super) const ON_ACCENT: Color = Color::rgb(0xff, 0xff, 0xff);

/// Colour of the selected text's background, as libadwaita has it: the system
/// accent at 30 % while the page has the focus, the ink at 10 % otherwise.
pub(super) fn selection_colour(theme: &PageTheme, focused: bool) -> gdk::RGBA {
    if focused {
        return adw::StyleManager::default()
            .accent_color_rgba()
            .with_alpha(0.3);
    }
    theme.ink.rgba().with_alpha(0.1)
}

/// How a hit of a search is drawn (`mark.search-hit`, bible 4.2).
pub(super) struct SearchHitLook {
    pub(super) background: gdk::RGBA,
    /// The colour of its letters; `None` keeps that of the text.
    pub(super) ink: Option<gdk::RGBA>,
}

/// The look of the hit the author is at, or of the others: the accent, whole
/// behind white letters or at 40 % behind the ink. In high contrast the current
/// hit has the ink and the paper changed over.
pub(super) fn search_hit_look(theme: &PageTheme, current: bool) -> SearchHitLook {
    let accent = adw::StyleManager::default().accent_color_rgba();
    if !current {
        return SearchHitLook {
            background: accent.with_alpha(0.4),
            ink: None,
        };
    }
    let (background, ink) = if theme.placeholder.bordered {
        (theme.ink.rgba(), theme.sheet.rgba())
    } else {
        (accent, ON_ACCENT.rgba())
    };
    SearchHitLook {
        background,
        ink: Some(ink),
    }
}

/// The colour of an action written on the paper, such as Restore: the accent as
/// text on a light background, whatever the scheme of the chrome, because the
/// paper does not follow it. High contrast has the ink.
fn action_rule(theme: &PageTheme) -> String {
    let colour = if theme.placeholder.bordered {
        theme.ink.css()
    } else {
        let accent = adw::StyleManager::default().accent_color();
        accent.to_standalone_rgba(false).to_string()
    };
    format!(".page-surface .page-action {{\n  color: {colour};\n}}\n")
}

/// The zoom rule of the Manuscript: the body size times `zoom` (clamped to
/// 50 %..200 %).
///
/// The size is in points, which GTK scales with the system text scale; at
/// scale 1 it is the size of `theme` in pixels. Only the text matches, not the desk around
/// it, so the zoom is applied once and every widget on the page inherits the
/// zoomed size.
pub(super) fn zoom_rule(theme: &PageTheme, zoom: f64) -> String {
    let size = theme.body_px * POINTS_PER_PX * clamp_zoom(zoom);
    format!("textview.page-surface {{\n  font-size: {size:.3}pt;\n}}\n")
}

/// The sizes of the views that are not the Manuscript, for the zoom of the one on
/// screen: those of [`zoom_rule`], and the title [`TITLE_SCALE`] times as large.
pub(super) fn view_stylesheet(theme: &PageTheme, zoom: f64) -> String {
    let size = theme.body_px * POINTS_PER_PX * clamp_zoom(zoom);
    let title = TITLE_SCALE * size;
    let mut css = String::new();
    #[cfg(feature = "cards")]
    css.push_str(&super::cards::rules(theme, zoom));
    css.push_str(&format!(
        ".page-surface .page-text, .page-surface .page-list {{\n  font-size: {size:.3}pt;\n}}\n\
         .page-surface .page-title {{\n  font-size: {title:.3}pt;\n}}\n"
    ));
    css
}

/// The whole text of the page provider: theme rules, then the zoom rule.
pub(super) fn page_stylesheet(theme: &PageTheme, zoom: f64) -> String {
    let mut css = stylesheet(theme);
    css.push_str(&outline_rules(theme));
    css.push_str(&desk_message_rule(theme));
    css.push_str(&mode_rule(theme));
    css.push_str(&pane_muted_rule(theme));
    #[cfg(feature = "cards")]
    css.push_str(&super::cards::side_rules(theme));
    css.push_str(&zoom_rule(theme, zoom));
    css
}

thread_local! {
    /// The one display-level provider of the page stylesheet (GTK objects
    /// stay on the main thread).
    static PAGE_PROVIDER: RefCell<Option<Loaded>> = const { RefCell::new(None) };
    /// That of the sizes of the other views, apart so that their zoom does not lay
    /// out the text of the book again.
    static VIEW_PROVIDER: RefCell<Option<Loaded>> = const { RefCell::new(None) };
}

/// Loads the page stylesheet into the one display-level provider. The first
/// call creates the provider and adds it to the default display; later calls
/// (theme or zoom change) reload the same provider, so there is never more
/// than one. Does nothing without a display.
pub(super) fn install(theme: &PageTheme, zoom: f64) {
    let mut css = page_stylesheet(theme, zoom);
    css.push_str(&action_rule(theme));
    load(&PAGE_PROVIDER, &css);
}

/// Loads [`view_stylesheet`] into a provider of its own, in the same way.
pub(super) fn install_view(theme: &PageTheme, zoom: f64) {
    load(&VIEW_PROVIDER, &view_stylesheet(theme, zoom));
}

/// A provider of the application and the rules it holds.
struct Loaded {
    provider: gtk::CssProvider,
    css: String,
}

/// Loads `css` into the provider of `slot`, which the first call creates and adds to the
/// default display. Does nothing without a display.
///
/// Every text on the page asks for the same rules when the look changes, and each load
/// styles all the widgets of the application again: rules that are already in use are
/// left alone.
fn load(slot: &'static LocalKey<RefCell<Option<Loaded>>>, css: &str) {
    slot.with_borrow_mut(|slot| {
        if let Some(loaded) = slot.as_mut() {
            if loaded.css != css {
                loaded.provider.load_from_string(css);
                css.clone_into(&mut loaded.css);
            }
            return;
        }
        let Some(display) = gdk::Display::default() else {
            return;
        };
        let provider = gtk::CssProvider::new();
        provider.load_from_string(css);
        gtk::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
        *slot = Some(Loaded {
            provider,
            css: css.to_owned(),
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::Path;
    use stesura_core::page_look::TextSize;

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
        assert_eq!(theme.page_gap, 44);
        assert_eq!(theme.desk_top, 28);
    }

    #[test]
    fn the_page_follows_the_system_until_the_author_chooses_a_profile() {
        let mut look = Look::default();
        let of = |look: &Look, dark| PageTheme::of(look, Contrast::Standard, dark).sheet_edge;
        let own = |profile, dark| PageTheme::new(profile, Contrast::Standard, dark).sheet_edge;
        assert_eq!(of(&look, true), own(Profile::Night, true));
        assert_eq!(of(&look, false), own(Profile::Light, false));
        look.device.profile = Some(Profile::Paper);
        for dark in [false, true] {
            assert_eq!(of(&look, dark), own(Profile::Paper, dark));
        }
    }

    #[test]
    fn the_look_gives_the_size_the_width_and_the_font() {
        let mut look = Look::default();
        let theme = PageTheme::of(&look, Contrast::Standard, false);
        // Bible 4.3 `type.body.size` and 4.4.
        assert_eq!(
            (theme.body_px, theme.page_width, theme.pad_x),
            (17.0, 720, 72)
        );
        look.device.text_size = TextSize::new(20);
        look.device.page_width = PageWidth::Wider;
        look.library.body_font = BodyFont::Jost;
        let theme = PageTheme::of(&look, Contrast::Standard, false);
        assert_eq!(
            (theme.body_px, theme.page_width, theme.pad_x),
            (20.0, 1080, 40)
        );
        let css = page_stylesheet(&theme, 1.0);
        assert!(css.contains("font-family: \"Jost*\", Georgia, serif;"));
        assert!(!css.contains("Gelasio"));
        assert!(css.contains("font-size: 15.000pt;"));
    }

    #[test]
    fn brighter_interface_has_one_setting_for_the_text_and_one_for_the_panes() {
        let mut look = Look::default();
        look.device.brighter_panes = false;
        for (profile, plain, bright) in [
            (Profile::Paper, "#6a665e", "#5f5a4f"),
            (Profile::Light, "#6a665e", "#5f5a4f"),
            (Profile::Night, "#918b7d", "#a39d8f"),
        ] {
            look.device.profile = Some(profile);
            for (writing, panes) in [(false, true), (true, false)] {
                look.device.brighter_writing = writing;
                look.device.brighter_panes = panes;
                let theme = PageTheme::of(&look, Contrast::Standard, false);
                let ink = |is_bright: bool| if is_bright { bright } else { plain };
                assert_eq!(theme.ink_muted.css(), ink(writing));
                assert_eq!(theme.pane_muted.css(), ink(panes));
                assert!(contrast(theme.ink_muted, theme.sheet) >= 4.5);
            }
            let high = PageTheme::of(&look, Contrast::High, false);
            assert_eq!(high.ink_muted, high.ink);
        }
    }

    #[test]
    fn light_is_the_paper_sheet_on_a_light_desk() {
        let light = PageTheme::new(Profile::Light, Contrast::Standard, true);
        assert_eq!(light.desk, Desk::Fixed(Color::rgb(0xef, 0xed, 0xe8)));
        assert_eq!((light.sheet, light.ink), (PAPER_SHEET, PAPER_INK));
        assert_eq!(light.sheet_edge.shadow_alpha, Some(0.12));
        assert_eq!(light.sheet_edge.border, Some(Color::rgb(0xe2, 0xdf, 0xd8)));
    }

    #[test]
    fn every_profile_lifts_its_sheet_except_in_high_contrast() {
        for profile in Profile::ALL {
            let shadow = |contrast| stylesheet(&PageTheme::new(profile, contrast, false));
            assert!(
                shadow(Contrast::Standard).contains("box-shadow: 0 4px 30px"),
                "{profile:?}"
            );
            assert!(
                !shadow(Contrast::High).contains("box-shadow"),
                "{profile:?}"
            );
        }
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
        for profile in Profile::ALL {
            let theme = PageTheme::new(profile, Contrast::Standard, false);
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

    #[test]
    fn dark_scheme_paper_desk_follows_the_view_background() {
        assert_eq!(
            PageTheme::new(Profile::Paper, Contrast::Standard, true).desk,
            Desk::ViewBackground
        );
        assert_eq!(
            PageTheme::new(Profile::Night, Contrast::Standard, true).desk,
            Desk::Fixed(Color::rgb(0x19, 0x19, 0x19))
        );
    }

    #[test]
    fn sheet_edge_follows_the_profile() {
        let paper = PageTheme::paper().sheet_edge;
        let night = PageTheme::new(Profile::Night, Contrast::Standard, false).sheet_edge;
        assert_eq!((paper.shadow_alpha, paper.border), (Some(0.45), None));
        assert_eq!(night.shadow_alpha, Some(0.7));
        assert_eq!(night.border, Some(Color::rgb(0x2e, 0x2d, 0x2b)));
    }

    #[test]
    fn high_contrast_uses_black_on_white_and_one_pixel_ink_edge() {
        let theme = PageTheme::new(Profile::Paper, Contrast::High, false);
        assert_eq!(theme.sheet.css(), "#ffffff");
        assert_eq!(theme.ink.css(), "#000000");
        assert_eq!(theme.ink_muted, theme.ink);
        assert_eq!(theme.sheet_edge.shadow_alpha, None);
        assert_eq!(theme.sheet_edge.border, Some(theme.ink));
        assert!(contrast(theme.ink_muted, theme.sheet) >= 7.0);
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
                selector.trim_end_matches('{').split(',').all(|part| {
                    let part = part.trim();
                    part.starts_with(".page-surface") || part.starts_with("textview.page-surface")
                }),
                "unscoped selector: {selector}"
            );
        }
    }

    #[test]
    fn the_line_height_is_an_em_multiple_that_labels_do_not_inherit() {
        let css = stylesheet(&PageTheme::paper());
        assert!(css.contains("line-height: 1.75em;"));
        assert!(css.contains("textview.page-surface label {\n  line-height: normal;"));
    }

    #[test]
    fn stylesheet_contains_each_paper_token_once() {
        let css = stylesheet(&PageTheme::paper());
        for token in [
            "#2a2928", "#fbfaf7", "#6a665e", "#8c8b8a", "#7c5d26", "#f6e3b8", "#c0392b",
        ] {
            assert_eq!(css.matches(token).count(), 1, "{token}");
        }
        // The ink, and the text of a placeholder, which has the same value.
        assert_eq!(css.matches("#1c1c1c").count(), 2);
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
    fn a_placeholder_is_readable_and_gets_a_full_border_in_high_contrast() {
        let paper = PageTheme::paper().placeholder;
        assert!(contrast(paper.text, paper.background) >= 13.0);
        assert!(stylesheet(&PageTheme::paper()).contains("border-bottom: 2px solid #c0392b"));
        let high = PageTheme::new(Profile::Paper, Contrast::High, false);
        assert_eq!(high.placeholder.background, high.sheet);
        assert_eq!(high.placeholder.edge, high.ink);
        assert!(!stylesheet(&high).contains("border-bottom"));
    }

    #[test]
    fn mutating_one_colour_changes_the_stylesheet() {
        let mut theme = PageTheme::paper();
        theme.ornament = Color::rgb(1, 2, 3);
        assert!(stylesheet(&theme).contains("#010203"));
    }

    #[test]
    fn zoom_rule_differs_by_zoom_and_scopes_to_page_surface() {
        assert_ne!(
            zoom_rule(&PageTheme::paper(), 1.5),
            zoom_rule(&PageTheme::paper(), 1.0)
        );
        assert!(zoom_rule(&PageTheme::paper(), 1.0).starts_with("textview.page-surface {"));
        // The title of a page view: 1.6 times the body.
        assert!(view_stylesheet(&PageTheme::paper(), 1.0).contains("font-size: 20.400pt;"));
        assert!(view_stylesheet(&PageTheme::paper(), 2.0).contains("font-size: 25.500pt;"));
        // 17 px are 12.75 pt.
        assert!(zoom_rule(&PageTheme::paper(), 1.0).contains("font-size: 12.750pt;"));
        assert!(zoom_rule(&PageTheme::paper(), 0.5).contains("font-size: 6.375pt;"));
        assert!(zoom_rule(&PageTheme::paper(), 2.0).contains("font-size: 25.500pt;"));
    }

    #[test]
    fn zoom_clamps_to_fifty_through_two_hundred_percent() {
        assert_eq!(
            zoom_rule(&PageTheme::paper(), 0.49),
            zoom_rule(&PageTheme::paper(), 0.5)
        );
        assert_eq!(
            zoom_rule(&PageTheme::paper(), 2.01),
            zoom_rule(&PageTheme::paper(), 2.0)
        );
        assert_eq!(
            zoom_rule(&PageTheme::paper(), f64::NAN),
            zoom_rule(&PageTheme::paper(), 1.0)
        );
        assert_eq!(clamp_zoom(0.0), 0.5);
        assert_eq!(clamp_zoom(9.0), 2.0);
    }

    #[test]
    fn page_stylesheet_is_the_theme_followed_by_the_zoom_rule() {
        let theme = PageTheme::paper();
        let both = page_stylesheet(&theme, 1.5);
        assert!(both.starts_with(&stylesheet(&theme)));
        assert!(both.ends_with(&zoom_rule(&PageTheme::paper(), 1.5)));
    }

    #[test]
    fn a_message_on_the_desk_is_readable_on_every_desk() {
        // `@view_bg_color` of the dark scheme, the only one that Paper takes it in.
        let dark_view = Color::rgb(0x1d, 0x1d, 0x20);
        for profile in Profile::ALL {
            for level in [Contrast::Standard, Contrast::High] {
                for dark_scheme in [false, true] {
                    let theme = PageTheme::new(profile, level, dark_scheme);
                    let desk = match theme.desk {
                        Desk::Fixed(colour) => colour,
                        Desk::ViewBackground => dark_view,
                    };
                    let css = page_stylesheet(&theme, 1.0);
                    let rule = ".page-surface .desk-message {\n  color: ";
                    let (_, rest) = css.split_once(rule).expect("the rule");
                    assert!(rest.starts_with(&theme.desk_ink.css()));
                    let ratio = contrast(theme.desk_ink, desk);
                    assert!(ratio >= 7.0, "{profile:?} {level:?}: {ratio}");
                }
            }
        }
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
