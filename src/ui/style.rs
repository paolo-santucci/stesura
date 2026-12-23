//! Chrome CSS and widget spacing.
//!
//! The page stylesheet (sheet, ink, desk, zoom, body font) is not here: it is
//! produced by `page_theme` and loaded once, through its single provider, by
//! `ManuscriptView`.

use adw::prelude::*;
use gtk::gdk;

pub(super) fn install_style() {
    let css = gtk::CssProvider::new();
    // Transitional rule of the single-chapter editor in `editor_view.rs`
    // (class `manuscript`); it goes with that editor when TASK-39 removes it.
    css.load_from_string("textview.manuscript { font-family: serif; font-size: 18px; }");
    if let Some(display) = gdk::Display::default() {
        gtk::style_context_add_provider_for_display(
            &display,
            &css,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }
}

pub(super) fn margin(widget: &impl IsA<gtk::Widget>, value: i32) {
    widget.set_margin_start(value);
    widget.set_margin_end(value);
    widget.set_margin_top(value);
    widget.set_margin_bottom(value);
}
