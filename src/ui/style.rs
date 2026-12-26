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
        // A long translation must not make the pane wider.
        .wrap(true)
        .margin_start(12)
        .margin_top(18)
        .margin_bottom(6)
        .build();
    heading.add_css_class("caption-heading");
    heading
}

/// Height of an add row, that of a pane row (bible 6.3).
const ADD_ROW_HEIGHT: i32 = 34;

/// Width of the chapter number column, in characters: two digits, so the
/// titles of a list line up up to chapter 99.
const NUMBER_COLUMN_CHARS: i32 = 2;

/// The label of the number column in a list of chapters.
pub(super) fn chapter_number() -> gtk::Label {
    let number = gtk::Label::builder()
        .xalign(0.0)
        .width_chars(NUMBER_COLUMN_CHARS)
        .build();
    number.add_css_class("numeric");
    number.add_css_class("dim-label");
    number
}

/// The same space on every side of the text of `view`.
pub(super) fn text_padding(view: &gtk::TextView, value: i32) {
    view.set_left_margin(value);
    view.set_right_margin(value);
    view.set_top_margin(value);
    view.set_bottom_margin(value);
}

/// The whole text of `buffer`; an embedded widget is U+FFFC in it.
pub(super) fn buffer_text(buffer: &gtk::TextBuffer) -> String {
    buffer
        .slice(&buffer.start_iter(), &buffer.end_iter(), true)
        .into()
}

/// The boxed list a section of the MARGIN pane shows its items in.
pub(super) fn section_list() -> gtk::ListBox {
    let list = gtk::ListBox::builder()
        .selection_mode(gtk::SelectionMode::None)
        .build();
    list.add_css_class("boxed-list");
    list
}

/// The lines of an item in a section list, with the space around them.
pub(super) fn section_item() -> gtk::Box {
    let item = gtk::Box::new(gtk::Orientation::Vertical, 6);
    margin(&item, 12);
    item
}

/// What an add row shows: the sign and the name of what it adds.
fn add_content(label: &str) -> adw::ButtonContent {
    adw::ButtonContent::builder()
        .icon_name("list-add-symbolic")
        .label(label)
        .halign(gtk::Align::Start)
        .can_shrink(true)
        .build()
}

/// An add row with a second button at its end, for a menu of the less frequent
/// things to add, which opens upwards (bible 6.3, mockup 06).
pub(super) fn add_split_row(label: &str, more: &str) -> adw::SplitButton {
    let row = adw::SplitButton::builder()
        .child(&add_content(label))
        .dropdown_tooltip(more)
        .direction(gtk::ArrowType::Up)
        .height_request(ADD_ROW_HEIGHT)
        .build();
    row.add_css_class("flat");
    // The arrow alone is too narrow to hit: it is as wide as the row is high.
    if let Some(arrow) = row.last_child() {
        arrow.set_width_request(ADD_ROW_HEIGHT);
    }
    row
}

/// A flat row at the bottom of a pane that adds something (bible 6.3).
pub(super) fn add_row(label: &str) -> gtk::Button {
    let content = add_content(label);
    let row = gtk::Button::builder()
        .child(&content)
        .height_request(ADD_ROW_HEIGHT)
        .build();
    row.add_css_class("flat");
    row
}
