//! Space under a paragraph of a text buffer that is no part of its text.
//!
//! A GTK tag holds one size, so each place has a tag of its own, by name. Only
//! what changed is written: a tag that is set again starts a new layout.

use gtk::prelude::*;

/// Puts `pixels` of space under the paragraph from `from` to `to` with the tag
/// `name`, and nowhere else; no tag at all for no space.
pub(super) fn set_below(
    buffer: &gtk::TextBuffer,
    name: &str,
    from: &gtk::TextIter,
    to: &gtk::TextIter,
    pixels: i32,
) {
    let table = buffer.tag_table();
    let tag = match table.lookup(name) {
        Some(tag) => tag,
        None if pixels == 0 => return,
        None => {
            // Added last, so it wins over the space of a scene break.
            let tag = gtk::TextTag::builder().name(name).build();
            table.add(&tag);
            tag
        }
    };
    if pixels == 0 {
        clear(buffer, &tag);
        return;
    }
    if tag.pixels_below_lines() != pixels {
        tag.set_pixels_below_lines(pixels);
    }
    // Typing at the end of a paragraph spreads its tags over the new one.
    if !(from.starts_tag(Some(&tag)) && to.ends_tag(Some(&tag))) {
        clear(buffer, &tag);
        buffer.apply_tag(&tag, from, to);
    }
}

/// Takes `tag` off the buffer, one tagged run at a time: removing it from the
/// whole buffer at once would make GTK lay the whole book out again.
pub(super) fn clear(buffer: &gtk::TextBuffer, tag: &gtk::TextTag) {
    let mut from = buffer.start_iter();
    // Each turn removes the first run left, so the search ends when none is.
    while from.has_tag(tag) || from.forward_to_tag_toggle(Some(tag)) {
        let mut to = from;
        to.forward_to_tag_toggle(Some(tag));
        buffer.remove_tag(tag, &from, &to);
        from = buffer.start_iter();
    }
}
