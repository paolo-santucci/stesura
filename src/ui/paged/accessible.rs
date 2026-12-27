//! The text of the pages for assistive technologies (FR-28, NFR-04).
//!
//! GTK's own text view answers these questions for the continuous view; the pages
//! answer them from the same buffer, so a screen reader finds the same text,
//! offsets and caret in both. The words an input method is composing are not part
//! of it. Offsets are characters.
//!
//! Every function is answered: the defaults of the bindings call a parent that is
//! not there, and an empty list of attributes is a null pointer that GTK reads.

use gettextrs::gettext;
use gtk::prelude::*;
use gtk::subclass::accessible_text::AccessibleTextImpl;
use gtk::subclass::prelude::*;
use gtk::{glib, graphene};
use gtk::{AccessibleTextContentChange, AccessibleTextGranularity, AccessibleTextRange};

use super::chapter::Spot;
use super::geometry::Area;
use super::view::{imp, PagedView};
use crate::ui::format_tags::{BOLD, ITALIC, SPELLING, STRIKE, UNDERLINE};

/// The tags of the buffer that are told, each as an attribute and its value.
const TOLD_TAGS: [(&str, &str, &str); 5] = [
    (BOLD, "weight", "700"),
    (ITALIC, "style", "italic"),
    (UNDERLINE, "underline", "single"),
    (STRIKE, "strikethrough", "true"),
    (SPELLING, "underline", "error"),
];

/// UTF-8 bytes of `text` with the null at the end that GTK asks for.
fn contents(text: &str) -> glib::Bytes {
    let mut data = Vec::with_capacity(text.len() + 1);
    data.extend_from_slice(text.as_bytes());
    data.push(0);
    glib::Bytes::from_owned(data)
}

fn offset(value: u32) -> i32 {
    i32::try_from(value).unwrap_or(i32::MAX)
}

fn told(value: i32) -> u32 {
    u32::try_from(value).unwrap_or(0)
}

fn spot(offset: i32) -> Spot {
    Spot {
        offset: usize::try_from(offset).unwrap_or(0),
        upstream: false,
    }
}

impl PagedView {
    /// Tells assistive technologies of the changes of the buffer, as they happen.
    pub(super) fn connect_accessible(&self) {
        let buffer = self.buffer().clone();
        let weak = self.downgrade();
        // Told before the text goes, with the places it still has.
        let handler = buffer.connect_delete_range(move |_, start, end| {
            if let Some(view) = weak.upgrade() {
                let (start, end) = (told(start.offset()), told(end.offset()));
                view.update_contents(AccessibleTextContentChange::Remove, start, end);
            }
        });
        self.own_handler(&buffer, handler);
        // Told after the text came: the place is then after it.
        for signal in ["insert-text", "insert-child-anchor"] {
            let weak = self.downgrade();
            let handler = buffer.connect_local(signal, true, move |values| {
                let view = weak.upgrade()?;
                let end = values.get(1)?.get::<gtk::TextIter>().ok()?.offset();
                // An anchor is one character, a text as many as it has.
                let text = values.get(2)?.get::<String>();
                let count = text.map_or(1, |text| text.chars().count());
                let start = end - i32::try_from(count).unwrap_or(end);
                let change = AccessibleTextContentChange::Insert;
                view.update_contents(change, told(start), told(end));
                None
            });
            self.own_handler(&buffer, handler);
        }
        let weak = self.downgrade();
        let handler = buffer.connect_mark_set(move |buffer, _, mark| {
            let Some(view) = weak.upgrade() else {
                return;
            };
            if *mark == buffer.get_insert() {
                view.update_caret_position();
            }
            if *mark == buffer.selection_bound() {
                view.update_selection_bound();
            }
        });
        self.own_handler(&buffer, handler);
    }

    /// Says the reminder of the placeholder or the footnote at `offset` when the caret
    /// comes to it: the text has one character there, which says nothing.
    pub(super) fn announce_mark(&self, offset: usize) {
        let (chip, footnote) = {
            let mut pages = self.pages().borrow_mut();
            (pages.chip_at(offset), pages.footnote_at(offset))
        };
        let name = if let Some(chip) = chip {
            gettext("Placeholder: {note}").replace("{note}", &chip.reminder)
        } else if let Some((number, words)) = footnote {
            gettext("Footnote {number}: {note}")
                .replace("{number}", &number.to_string())
                .replace("{note}", &words.text())
        } else {
            return;
        };
        self.announce(&name, gtk::AccessibleAnnouncementPriority::Medium);
    }

    /// The two ends of the unit around `at`.
    fn unit(
        &self,
        at: gtk::TextIter,
        granularity: AccessibleTextGranularity,
    ) -> (gtk::TextIter, gtk::TextIter) {
        let (mut start, mut end) = (at, at);
        match granularity {
            AccessibleTextGranularity::Character => {
                end.forward_cursor_position();
            }
            AccessibleTextGranularity::Word => {
                if !start.starts_word() {
                    start.backward_word_start();
                }
                end = start;
                end.forward_word_end();
            }
            AccessibleTextGranularity::Sentence => {
                if !start.starts_sentence() {
                    start.backward_sentence_start();
                }
                end = start;
                end.forward_sentence_end();
            }
            AccessibleTextGranularity::Line => {
                self.sync();
                let line = self.pages().borrow_mut().line_of(spot(at.offset()));
                if let Some((line, _)) = line {
                    // The last line has no line break after it.
                    start.set_offset(i32::try_from(line.start).unwrap_or(i32::MAX));
                    end.set_offset(i32::try_from(line.end).unwrap_or(i32::MAX));
                }
            }
            _ => {
                start.set_line_offset(0);
                end.forward_line();
            }
        }
        (start, end)
    }

    /// The area that shows the characters from `start` to `end`, the last one too:
    /// GTK asks for one character with its offset twice.
    fn area_of_text(&self, start: i32, end: i32) -> Option<graphene::Rect> {
        let on_line = |one: Area, other: Area| (one.y - other.y).abs() < 1.0;
        let end = end.max(start);
        let first = self.area(spot(start))?;
        let last = self.area(spot(end))?;
        let after = self.area(spot((end + 1).min(self.buffer().char_count())))?;
        let (left, right) = if on_line(first, after) {
            (first.x.min(after.x), first.x.max(after.x))
        } else {
            // Text that reaches the end of a line takes the width that is left, and
            // on more than one line the whole width.
            let desk = self.imp().desk.get()?;
            let page = self.pages().borrow_mut().place(spot(start))?.page;
            let width = self.pages().borrow().typesetter().page().body_width();
            let width = width * desk.scale();
            let edge = desk.body_origin(page).0 - self.scroll_offset().0;
            let left = if on_line(first, last) { first.x } else { edge };
            (left, edge + width)
        };
        Some(graphene::Rect::new(
            left as f32,
            first.y as f32,
            (right - left).max(1.0) as f32,
            (last.y + last.height - first.y).max(first.height) as f32,
        ))
    }
}

impl AccessibleTextImpl for imp::PagedView {
    /// `end` can be the highest number, for the end of the text.
    fn contents(&self, start: u32, end: u32) -> Option<glib::Bytes> {
        if start > end {
            return None;
        }
        let view = self.obj();
        let buffer = view.buffer();
        let (from, to) = (
            buffer.iter_at_offset(offset(start)),
            buffer.iter_at_offset(offset(end)),
        );
        Some(contents(&buffer.slice(&from, &to, true)))
    }

    fn contents_at(
        &self,
        at: u32,
        granularity: AccessibleTextGranularity,
    ) -> Option<(u32, u32, glib::Bytes)> {
        let view = self.obj();
        let buffer = view.buffer();
        if offset(at) > buffer.char_count() {
            return None;
        }
        let (start, end) = view.unit(buffer.iter_at_offset(offset(at)), granularity);
        let text = contents(&buffer.slice(&start, &end, true));
        Some((told(start.offset()), told(end.offset()), text))
    }

    fn caret_position(&self) -> u32 {
        told(self.obj().buffer().cursor_position())
    }

    fn selection(&self) -> Vec<AccessibleTextRange> {
        self.obj()
            .selection()
            .map(|range| AccessibleTextRange::new(range.start, range.len()))
            .into_iter()
            .collect()
    }

    fn default_attributes(&self) -> Vec<(glib::GString, glib::GString)> {
        vec![
            ("weight".into(), "400".into()),
            ("style".into(), "normal".into()),
        ]
    }

    /// The marks of the text at `at`, each over the characters that have it, and at
    /// least one attribute where there is no mark.
    fn attributes(&self, at: u32) -> Vec<(AccessibleTextRange, glib::GString, glib::GString)> {
        let view = self.obj();
        let buffer = view.buffer();
        let place = buffer.iter_at_offset(offset(at));
        let range = |start: &gtk::TextIter, end: &gtk::TextIter| {
            let length = end.offset() - start.offset();
            AccessibleTextRange::new(
                usize::try_from(start.offset()).unwrap_or(0),
                usize::try_from(length).unwrap_or(0),
            )
        };
        let table = buffer.tag_table();
        let mut found = Vec::new();
        for (tag, name, value) in TOLD_TAGS {
            let Some(tag) = table.lookup(tag).filter(|tag| place.has_tag(tag)) else {
                continue;
            };
            let (mut start, mut end) = (place, place);
            if !start.starts_tag(Some(&tag)) {
                start.backward_to_tag_toggle(Some(&tag));
            }
            end.forward_to_tag_toggle(Some(&tag));
            found.push((range(&start, &end), name.into(), value.into()));
        }
        if found.is_empty() {
            let (mut start, mut end) = (place, place);
            if !start.toggles_tag(None::<&gtk::TextTag>) {
                start.backward_to_tag_toggle(None::<&gtk::TextTag>);
            }
            end.forward_to_tag_toggle(None::<&gtk::TextTag>);
            found.push((range(&start, &end), "style".into(), "normal".into()));
        }
        found
    }

    fn extents(&self, start: u32, end: u32) -> Option<graphene::Rect> {
        self.obj().area_of_text(offset(start), offset(end))
    }

    fn offset(&self, point: &graphene::Point) -> Option<u32> {
        let (x, y) = (f64::from(point.x()), f64::from(point.y()));
        let spot = self.obj().spot_at(x, y)?;
        u32::try_from(spot.offset).ok()
    }

    fn set_caret_position(&self, position: u32) -> bool {
        let view = self.obj();
        if offset(position) > view.buffer().char_count() {
            return false;
        }
        view.place_caret(spot(offset(position)), false);
        true
    }

    /// The text has one selection.
    fn set_selection(&self, selection: usize, range: AccessibleTextRange) -> bool {
        let view = self.obj();
        let buffer = view.buffer();
        let end = range.start() + range.length();
        let (Ok(start), Ok(end)) = (i32::try_from(range.start()), i32::try_from(end)) else {
            return false;
        };
        if selection > 0 || end > buffer.char_count() {
            return false;
        }
        buffer.select_range(&buffer.iter_at_offset(end), &buffer.iter_at_offset(start));
        view.show_caret();
        true
    }
}
