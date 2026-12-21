//! Application CSS and widget spacing.

use adw::prelude::*;
use gtk::gdk;

pub(super) fn install_style() {
    let css = gtk::CssProvider::new();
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
