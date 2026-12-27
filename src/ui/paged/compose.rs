//! The input method of the pages (FR-28): what it composes, and what it asks.
//!
//! The words being composed are shown in the page and never written in the buffer;
//! only a commit is an edit. The rules are those of the probe of Milestone 5.

use gtk::gdk;
use gtk::prelude::*;
use gtk::subclass::prelude::*;

use super::display::Preedit;
use super::view::PagedView;

impl PagedView {
    pub(super) fn connect_input_method(&self) {
        let method: gtk::IMContext = gtk::IMMulticontext::new().upcast();
        method.set_client_widget(Some(self));
        let weak = self.downgrade();
        method.connect_commit(move |_, text| {
            if let Some(view) = weak.upgrade() {
                // A commit ends the composition it answers.
                view.show_preedit(None);
                view.insert(text);
            }
        });
        let weak = self.downgrade();
        method.connect_preedit_changed(move |method| {
            let Some(view) = weak.upgrade() else {
                return;
            };
            let (text, _, cursor) = method.preedit_string();
            let preedit = (!text.is_empty()).then(|| Preedit {
                at: view.caret(),
                text: text.to_string(),
                cursor: usize::try_from(cursor).unwrap_or(0),
            });
            view.show_preedit(preedit);
        });
        let weak = self.downgrade();
        method.connect_preedit_end(move |_| {
            if let Some(view) = weak.upgrade() {
                view.show_preedit(None);
            }
        });
        let weak = self.downgrade();
        method.connect_retrieve_surrounding(move |method| {
            weak.upgrade()
                .is_some_and(|view| view.tell_surrounding(method))
        });
        let weak = self.downgrade();
        method.connect_delete_surrounding(move |_, offset, count| {
            weak.upgrade()
                .is_some_and(|view| view.delete_surrounding(offset, count))
        });
        let fresh = self.imp().input_method.set(method).is_ok();
        debug_assert!(fresh, "the input method is connected once");
    }

    /// Shows `preedit` at the caret, or nothing.
    fn show_preedit(&self, preedit: Option<Preedit>) {
        let composing = preedit.is_some();
        if self.imp().preedit.replace(preedit).is_none() && !composing {
            return;
        }
        if let Some(area) = self.text().area.upgrade() {
            area.set_composing(composing);
        }
        self.mark_stale();
        self.show_caret();
    }

    /// Ends a composition: the author moved, or used a command.
    pub(super) fn finish_composing(&self) {
        // The borrow ends before the input method answers with its signals.
        let composing = self.imp().preedit.borrow().is_some();
        if let (true, Some(method)) = (composing, self.imp().input_method.get()) {
            method.reset();
            self.show_preedit(None);
        }
    }

    /// Tells the input method the paragraph of the caret; the places are bytes.
    fn tell_surrounding(&self, method: &gtk::IMContext) -> bool {
        let buffer = self.buffer();
        let caret = buffer.iter_at_mark(&buffer.get_insert());
        let anchor = buffer.iter_at_mark(&buffer.selection_bound());
        let (mut start, mut end) = (caret, caret);
        start.set_line_offset(0);
        if !end.ends_line() {
            end.forward_to_line_end();
        }
        let text = buffer.slice(&start, &end, true);
        let before = |iter: &gtk::TextIter| {
            // The other end of a long selection may be out of the paragraph.
            let iter = if *iter < start {
                &start
            } else if *iter > end {
                &end
            } else {
                iter
            };
            i32::try_from(buffer.slice(&start, iter, true).len()).unwrap_or(i32::MAX)
        };
        method.set_surrounding_with_selection(&text, before(&caret), before(&anchor));
        true
    }

    /// Deletes `count` characters from `offset` characters after the caret.
    fn delete_surrounding(&self, offset: i32, count: i32) -> bool {
        let buffer = self.buffer();
        let mut from = buffer.iter_at_mark(&buffer.get_insert());
        let mut to = from;
        from.forward_chars(offset);
        to.forward_chars(offset + count);
        buffer.begin_user_action();
        let deleted = buffer.delete_interactive(&mut from, &mut to, true);
        buffer.end_user_action();
        deleted
    }

    pub(super) fn focus_changed(&self, focused: bool) {
        if let Some(method) = self.imp().input_method.get() {
            if focused {
                method.focus_in();
            } else {
                method.focus_out();
            }
        }
        self.restart_blinking();
        self.place_input_method();
    }

    /// Tells the input method where the caret is, for its window of proposals.
    pub(super) fn place_input_method(&self) {
        // Between an edit and the next frame there is no place to tell; the
        // allocation tells it.
        if !self.has_focus() || self.is_stale() {
            return;
        }
        let (Some(area), Some(method)) =
            (self.area(self.caret_spot()), self.imp().input_method.get())
        else {
            return;
        };
        let place = gdk::Rectangle::new(area.x as i32, area.y as i32, 1, area.height as i32);
        method.set_cursor_location(&place);
    }
}
