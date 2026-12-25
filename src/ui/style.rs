//! Widget spacing of the chrome.
//!
//! The page stylesheet (sheet, ink, desk, zoom, body font) is not here: it is
//! produced by `page_theme` and loaded once, through its single provider, by
//! `ManuscriptView`. The chrome uses the named Adwaita style classes and holds
//! no stylesheet of its own.

use adw::prelude::*;
use gtk::pango;

pub(super) fn margin(widget: &impl IsA<gtk::Widget>, value: i32) {
    widget.set_margin_start(value);
    widget.set_margin_end(value);
    widget.set_margin_top(value);
    widget.set_margin_bottom(value);
}

/// The heading at the top of a side pane (`type.pane-heading` of the design
/// bible): caption-heading, 12 px at the start, 18 px at the top.
///
/// The capitals are a Pango attribute, so assistive technology and the
/// translators meet the plain word.
pub(super) fn pane_heading(text: &str) -> gtk::Label {
    let capitals = pango::AttrList::new();
    capitals.insert(pango::AttrInt::new_text_transform(
        pango::TextTransform::Uppercase,
    ));
    let heading = gtk::Label::builder()
        .label(text)
        .attributes(&capitals)
        .xalign(0.0)
        .margin_start(12)
        .margin_top(18)
        .margin_bottom(6)
        .build();
    heading.add_css_class("caption-heading");
    heading
}
