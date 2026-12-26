//! Space under a paragraph of a text buffer that is no part of its text.
//!
//! A GTK tag holds one size, so each place has a tag of its own, by name. Only
//! what changed is written: a tag that is set again starts a new layout.

use gtk::prelude::*;

/// Puts `pixels` of space under the paragraph from `from` to `to` with the tag
/// `name`, and nowhere else; no tag at all for no space. Returns whether anything
/// had to be written, which starts a new layout.
pub(super) fn set_below(
    buffer: &gtk::TextBuffer,
    name: &str,
    from: &gtk::TextIter,
    to: &gtk::TextIter,
    pixels: i32,
) -> bool {
    let table = buffer.tag_table();
    let tag = match table.lookup(name) {
        Some(tag) => tag,
        None if pixels == 0 => return false,
        None => {
            // Added last, so it wins over the space of a scene break.
            let tag = gtk::TextTag::builder().name(name).build();
            table.add(&tag);
            tag
        }
    };
    if pixels == 0 {
        return clear(buffer, &tag);
    }
    let is_resized = tag.pixels_below_lines() != pixels;
    if is_resized {
        tag.set_pixels_below_lines(pixels);
    }
    // Typing at the end of a paragraph spreads its tags over the new one.
    let is_in_place = from.starts_tag(Some(&tag)) && to.ends_tag(Some(&tag));
    if !is_in_place {
        clear(buffer, &tag);
        buffer.apply_tag(&tag, from, to);
    }
    is_resized || !is_in_place
}

/// Takes `tag` off the buffer, one tagged run at a time: removing it from the
/// whole buffer at once would make GTK lay the whole book out again. Returns
/// whether there was any.
pub(super) fn clear(buffer: &gtk::TextBuffer, tag: &gtk::TextTag) -> bool {
    let mut found = false;
    let mut from = buffer.start_iter();
    // Each turn removes the first run left, so the search ends when none is.
    while from.has_tag(tag) || from.forward_to_tag_toggle(Some(tag)) {
        let mut to = from;
        to.forward_to_tag_toggle(Some(tag));
        buffer.remove_tag(tag, &from, &to);
        found = true;
        from = buffer.start_iter();
    }
    found
}
