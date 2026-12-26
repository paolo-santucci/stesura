//! The look of the cards (bible 6.5). Like the page, the cards are paper and do
//! not follow the chrome; their sizes are in em of the board, which is zoomed.

use super::geometry::card_zoom;
use crate::ui::page_theme::{PageTheme, BODY_SIZE_PX, POINTS_PER_PX};

/// The stylesheet of the cards for `theme` at the zoom of the page.
///
/// A place to drop is a bar of the accent on the side of the card, inside it, so
/// that it moves nothing.
pub(in crate::ui) fn rules(theme: &PageTheme, zoom: f64) -> String {
    let tokens = theme.card();
    let edge = tokens.edge;
    let bar = |class: &str, offset: &str| {
        format!(".page-surface .book-card.{class} {{\n  box-shadow: {offset} 0 0 @accent_bg_color;\n}}\n")
    };
    let mut css = format!(
        ".page-surface .page-cards {{\n  font-size: {size:.3}pt;\n}}\n\
         .page-surface .book-card {{\n  border-radius: 12px;\n  background-color: {surface};\n  \
         color: {ink};\n  box-shadow: {edge};\n}}\n\
         .page-surface .book-card:hover {{\n  background-image: linear-gradient(var(--card-shade-color), var(--card-shade-color));\n}}\n\
         .page-surface .card-head {{\n  padding: 8px 12px;\n  background-color: {sheet};\n}}\n\
         .page-surface .card-body {{\n  padding: 8px 12px 0;\n}}\n\
         .page-surface .card-foot {{\n  padding: 0 4px 4px 12px;\n  color: {secondary};\n}}\n\
         .page-surface .card-number, .page-surface .book-card .section-letter, .page-surface .card-title, .page-surface .book-card .outline-title, \
         .page-surface .book-card .sketch, .page-surface .book-card .sketch-prompt {{\n  \
         font-family: Gelasio, Georgia, serif;\n}}\n\
         .page-surface .card-number {{\n  font-size: 1.6em;\n  font-weight: bold;\n  color: {number};\n}}\n\
         .page-surface .book-card .section-letter {{\n  font-size: 1.05em;\n  font-weight: bold;\n  color: {number};\n}}\n\
         .page-surface .book-card .outline-title, .page-surface .card-title {{\n  font-size: 1.05em;\n  font-weight: bold;\n}}\n\
         .page-surface .book-card .sketch, .page-surface .book-card .sketch text, .page-surface .book-card .sketch-prompt {{\n  \
         color: {secondary};\n}}\n\
         .page-surface .book-card:focus-within {{\n  box-shadow: 0 0 0 2px @accent_bg_color;\n}}\n\
         .page-surface .book-card.dragged {{\n  opacity: 0.4;\n  outline: 2px dashed {secondary};\n  outline-offset: -2px;\n}}\n",
        size = BODY_SIZE_PX * POINTS_PER_PX * card_zoom(zoom),
        surface = tokens.surface.css(),
        ink = theme.ink.css(),
        sheet = theme.sheet.css(),
        secondary = tokens.secondary.css(),
        number = tokens.number.css(),
    );
    css.push_str(&bar("drop-before", "-4px 0"));
    css.push_str(&bar("drop-after", "4px 0"));
    css.push_str(&bar("drop-above", "0 -4px"));
    css.push_str(&bar("drop-below", "0 4px"));
    css.push_str(
        ".page-surface .book-card.drop-into {\n  box-shadow: 0 0 0 4px @accent_bg_color;\n}\n",
    );
    css.push_str(SIDE_RULES);
    css
}

/// The cards of the MARGIN pane are chrome, not paper: the colours of the system.
const SIDE_RULES: &str = "\
    .side-card {\n  padding: 6px 10px;\n}\n\
    .side-card.current, .side-card:focus-within {\n  box-shadow: 0 0 0 2px @accent_bg_color;\n}\n\
    .side-card .side-number {\n  font-family: Gelasio, Georgia, serif;\n  font-size: 1.25em;\n}\n\
    .side-card .sketch, .side-card .sketch text {\n  background-color: transparent;\n}\n\
    .side-card .sketch, .side-card .sketch-prompt {\n  font-size: 0.9em;\n}\n\
    .side-card .sketch {\n  min-height: 1.6em;\n  color: alpha(currentColor, 0.8);\n}\n\
    .side-card .sketch-prompt {\n  color: alpha(currentColor, 0.65);\n  font-style: italic;\n}\n";

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::page_theme::{Contrast, Profile};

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
    fn the_type_follows_the_zoom_as_far_as_the_cards_do() {
        let at = |zoom| rules(&PageTheme::paper(), zoom);
        assert!(at(1.0).contains("font-size: 12.750pt;"));
        assert_ne!(at(1.0), at(1.4));
        assert_eq!(at(1.5), at(2.0));
    }
}
