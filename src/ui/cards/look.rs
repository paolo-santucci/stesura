//! The look of the cards (bible 6.5). Like the page, the cards are paper and do
//! not follow the chrome; their sizes are in em of the board, which is zoomed.

use stesura_core::fonts::SCRIPT_FAMILY;

use super::geometry::card_zoom;
use crate::ui::page_theme::{PageTheme, POINTS_PER_PX};

/// The stylesheet of the cards for `theme` at the zoom of the page.
///
/// The head is that of NEO: the number of a chapter and its words over a rule, or
/// the letter of a section alone.
pub(in crate::ui) fn rules(theme: &PageTheme, zoom: f64) -> String {
    let tokens = theme.card();
    let edge = tokens.edge;
    let mut css = format!(
        ".page-surface .page-cards {{\n  font-size: {size:.3}pt;\n}}\n\
         .page-surface .book-card {{\n  border-radius: 12px;\n  background-color: {surface};\n  \
         color: {ink};\n  box-shadow: {edge};\n}}\n\
         .page-surface .book-card:hover:not(.open) {{\n  background-image: linear-gradient(alpha({ink}, 0.06), alpha({ink}, 0.06));\n}}\n\
         .page-surface .book-card.chapter {{\n  background-color: {sheet};\n}}\n\
         .page-surface .card-head {{\n  margin: 6px 12px 0;\n}}\n\
         .page-surface .chapter .card-head {{\n  border-bottom: 1px solid {rule};\n}}\n\
         .page-surface .card-words, .page-surface .card-foot {{\n  font-size: 0.82em;\n  color: {secondary};\n}}\n\
         .page-surface .card-heading {{\n  margin: 6px 12px 0;\n}}\n\
         .page-surface .card-body {{\n  padding: 4px 12px 0;\n}}\n\
         .page-surface .card-foot {{\n  padding: 4px 12px 8px;\n}}\n\
         .page-surface .card-tools {{\n  padding: 0 12px 10px;\n}}\n\
         .page-surface .card-tool {{\n  font-size: 0.82em;\n  color: {ink};\n}}\n\
         .page-surface .card-number, .page-surface .card-title, .page-surface .book-card .outline-title, \
         .page-surface .book-card .sketch, .page-surface .book-card .sketch-prompt {{\n  \
         font-family: {fonts};\n}}\n\
         .page-surface .card-number {{\n  font-size: 1.6em;\n  font-weight: bold;\n  color: {number};\n}}\n\
         .page-surface .book-card .section-letter {{\n  font-size: 0.82em;\n  font-weight: 600;\n  color: {number};\n}}\n\
         .page-surface .book-card .outline-title, .page-surface .card-title {{\n  font-size: 1.05em;\n  font-weight: bold;\n}}\n\
         .page-surface .scene .card-head {{\n  margin: 0;\n  padding: 8px 12px;\n  background-color: {sheet};\n}}\n\
         .page-surface .scene .card-title, .page-surface .scene .outline-title {{\n  \
         font-family: \"{typed}\";\n  font-size: 0.78em;\n}}\n\
         .page-surface .card-cast {{\n  padding: 6px 12px 0;\n  font-size: 0.82em;\n  color: {secondary};\n}}\n\
         .page-surface .book-card .sketch, .page-surface .book-card .sketch text, .page-surface .book-card .sketch-prompt {{\n  \
         color: {secondary};\n}}\n\
         .page-surface .book-card:focus-within {{\n  box-shadow: 0 0 0 2px @accent_bg_color;\n}}\n\
         .page-surface .book-card.open {{\n  font-size: 1.15em;\n  \
         box-shadow: 0 0 0 2px @accent_bg_color, {lift};\n}}\n\
         .page-surface .page-cards:drop(active) {{\n  box-shadow: none;\n}}\n\
         .drop-line {{\n  border-radius: 999px;\n  background-color: @accent_bg_color;\n}}\n",
        size = theme.body_px * POINTS_PER_PX * card_zoom(zoom),
        fonts = theme.css_fonts(),
        typed = SCRIPT_FAMILY,
        surface = tokens.surface.css(),
        ink = theme.ink.css(),
        sheet = theme.sheet.css(),
        secondary = tokens.secondary.css(),
        number = tokens.number.css(),
        rule = tokens.rule.css(),
        lift = tokens.lift,
    );
    css.push_str(
        ".page-surface .book-card.drop-into {\n  box-shadow: 0 0 0 4px @accent_bg_color;\n}\n",
    );
    css.push_str(STATE_RULES);
    css.push_str(&loose_rules(theme));
    css
}

/// The rules of the cards beside the page. They go with those of the page, which are
/// there from the start: the others wait for the first view that is not the Manuscript.
pub(in crate::ui) fn side_rules(theme: &PageTheme) -> String {
    format!(
        "{SIDE_RULES}.side-card .side-number {{\n  font-family: {};\n  font-size: 1.25em;\n}}\n",
        theme.css_fonts()
    )
}

/// The loose cards are paper like those of the board, beside the desk instead of on
/// it, and keep their size at every zoom (mockup 15).
fn loose_rules(theme: &PageTheme) -> String {
    let tokens = theme.card();
    format!(
        ".loose-card {{\n  padding: 12px;\n  border-radius: 12px;\n  background-color: {surface};\n  \
         color: {ink};\n  box-shadow: {edge};\n}}\n\
         .loose-card:hover:not(.open) {{\n  background-image: linear-gradient(alpha({ink}, 0.06), alpha({ink}, 0.06));\n}}\n\
         .loose-card:focus-within {{\n  box-shadow: 0 0 0 2px @accent_bg_color;\n}}\n\
         .loose-card .sketch, .loose-card .sketch text {{\n  background-color: transparent;\n  color: {ink};\n}}\n\
         .loose-card .sketch, .loose-card .sketch-prompt {{\n  font-family: {fonts};\n  font-size: 1.05em;\n}}\n\
         .loose-card .sketch-prompt {{\n  color: {secondary};\n  font-style: italic;\n}}\n\
         .loose-card .loose-caption {{\n  font-family: {fonts};\n  font-size: 0.82em;\n  font-style: italic;\n  color: {secondary};\n}}\n",
        surface = tokens.surface.css(),
        ink = theme.ink.css(),
        edge = tokens.edge,
        fonts = theme.css_fonts(),
        secondary = tokens.secondary.css(),
    )
}

/// What a card shows of a selection and of a drag, on the board and beside it
/// (bible 6.5). A dragged card is lifted, selected or not.
const STATE_RULES: &str = "\
    .book-card.selected, .loose-card.selected {\n  outline: 2px solid @accent_bg_color;\n  outline-offset: -2px;\n}\n\
    .card-check {\n  color: @accent_bg_color;\n}\n\
    .page-surface .book-card.dragged, .loose-card.dragged {\n  opacity: 0.4;\n  outline: 2px dashed currentColor;\n  outline-offset: -2px;\n}\n\
    .page-surface .book-card.lifted, .loose-card.lifted {\n  outline: none;\n  box-shadow: none;\n}\n\
    .card-lasso {\n  border: 1px solid @accent_bg_color;\n  background-color: alpha(@accent_bg_color, 0.2);\n}\n";

/// The cards of the MARGIN pane are chrome, not paper: the colours of the system.
const SIDE_RULES: &str = "\
    .side-card {\n  padding: 12px;\n}\n\
    .side-card.current, .side-card:focus-within {\n  box-shadow: 0 0 0 2px @accent_bg_color;\n}\n\
    .side-card .sketch, .side-card .sketch text {\n  background-color: transparent;\n}\n\
    .side-card .sketch, .side-card .sketch-prompt {\n  font-size: 0.9em;\n}\n\
    .side-card .sketch {\n  min-height: 1.6em;\n  color: alpha(currentColor, 0.8);\n}\n\
    .side-card .sketch-prompt {\n  color: alpha(currentColor, 0.65);\n  font-style: italic;\n}\n";

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::page_theme::Contrast;
    use stesura_core::page_look::PageProfile as Profile;

    #[test]
    fn every_profile_has_its_card_and_high_contrast_has_the_ink() {
        let paper = rules(&PageTheme::paper(), 1.0);
        assert!(paper.contains("background-color: #f4f1e8"));
        let night = PageTheme::new(Profile::Night, Contrast::Standard, true);
        assert!(rules(&night, 1.0).contains("background-color: #2b2a28"));
        let high = PageTheme::new(Profile::Paper, Contrast::High, false);
        let high = rules(&high, 1.0);
        assert!(!high.contains("#6f6a5e") && high.contains("0 0 0 1px #000000"));
    }

    #[test]
    fn a_dragged_card_shows_a_line_and_the_board_no_frame() {
        let css = rules(&PageTheme::paper(), 1.0);
        assert!(css.contains(".drop-line {") && css.contains(".page-cards:drop(active)"));
        assert!(css.contains("border-bottom: 1px solid #e3b4ae"));
    }

    #[test]
    fn a_scene_has_its_heading_typed_on_a_band() {
        let css = rules(&PageTheme::paper(), 1.0);
        let general = css.find(".page-surface .card-title {").unwrap();
        let own = css.find(".page-surface .scene .card-title").unwrap();
        assert!(own > general && css[own..].contains("\"Courier Prime\""));
    }

    #[test]
    fn the_type_follows_the_zoom_as_far_as_the_cards_do() {
        let at = |zoom| rules(&PageTheme::paper(), zoom);
        assert!(at(1.0).contains("font-size: 12.750pt;"));
        assert_ne!(at(1.0), at(1.4));
        assert_eq!(at(1.5), at(2.0));
    }
}
