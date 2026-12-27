//! Where the author was before a search, to go back to with Escape (BEN-10).

use gtk::prelude::*;

use super::book_editor::BookEditor;

/// The caret, the selection and the scroll of the page at one moment.
///
/// The caret and the selection are marks of the buffer, so they stay with their
/// words when a replacement changes the text before them. The marks go with the
/// value.
pub(super) struct FindOrigin {
    buffer: gtk::TextBuffer,
    insert: gtk::TextMark,
    bound: gtk::TextMark,
    scroll: f64,
    /// The page layout and the length of the text that `scroll` belongs to.
    layout: &'static str,
    length: i32,
}

impl FindOrigin {
    /// Remembers where the page of `editor` is now.
    pub(super) fn capture(editor: &BookEditor) -> Self {
        let buffer = editor.view().buffer();
        let copy = |mark: &gtk::TextMark| {
            let at = buffer.iter_at_mark(mark);
            buffer.create_mark(None, &at, true)
        };
        Self {
            insert: copy(&buffer.get_insert()),
            bound: copy(&buffer.selection_bound()),
            scroll: editor.surface().scroll().value(),
            layout: editor.page().hosts.pages.shown(),
            length: buffer.char_count(),
            buffer,
        }
    }

    /// The offset a search starts from: that of the caret, or the start of the
    /// selection.
    pub(super) fn start(&self) -> i32 {
        let offset = |mark: &gtk::TextMark| self.buffer.iter_at_mark(mark).offset();
        offset(&self.insert).min(offset(&self.bound))
    }

    /// Puts the page of `editor` back. The scroll means nothing in another layout
    /// or another text, which show the caret instead.
    pub(super) fn restore(&self, editor: &BookEditor) {
        let insert = self.buffer.iter_at_mark(&self.insert);
        let bound = self.buffer.iter_at_mark(&self.bound);
        self.buffer.select_range(&insert, &bound);
        let same = self.layout == editor.page().hosts.pages.shown()
            && self.length == self.buffer.char_count();
        if same {
            editor.surface().scroll().set_value(self.scroll);
        } else {
            editor.surface().reveal_caret();
        }
    }
}

impl Drop for FindOrigin {
    fn drop(&mut self) {
        self.buffer.delete_mark(&self.insert);
        self.buffer.delete_mark(&self.bound);
    }
}
