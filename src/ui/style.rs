//! Widget spacing of the chrome.
//!
//! The page stylesheet (sheet, ink, desk, zoom, body font) is not here: it is
//! produced by `page_theme` and loaded once, through its single provider, by
//! `ManuscriptView`. The chrome uses the named Adwaita style classes and holds
//! no stylesheet of its own.

use adw::prelude::*;

pub(super) fn margin(widget: &impl IsA<gtk::Widget>, value: i32) {
    widget.set_margin_start(value);
    widget.set_margin_end(value);
    widget.set_margin_top(value);
    widget.set_margin_bottom(value);
}
