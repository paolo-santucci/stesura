//! The field a sketch is written in, the same in the list, on the cards and in
//! the MARGIN pane (OUT-02, OUT-08).
//!
//! It shows a text and, while that is empty, words in its place. What the author
//! types goes out letter by letter; what the owner loads does not.

use std::cell::Cell;
use std::rc::Rc;

use gtk::glib;
use gtk::prelude::*;

use super::style;

/// Lines that the first words of a section may take on a card, above its foot.
#[cfg(feature = "cards")]
const PROMPT_LINES: i32 = 3;

/// The field. Cloning shares it.
#[derive(Clone)]
pub(super) struct SketchField {
    root: gtk::Overlay,
    text: gtk::TextView,
    prompt: gtk::Label,
    /// True while [`SketchField::load`] writes the text.
    loading: Rc<Cell<bool>>,
}

/// Has `text` measured again after the layout that is running, when the height of
/// its lines is not the one it was given.
fn measure_again(text: &gtk::TextView) {
    let text = text.downgrade();
    glib::idle_add_local_once(move || {
        let Some(text) = text.upgrade() else {
            return;
        };
        let (_, wanted, _, _) = text.measure(gtk::Orientation::Vertical, text.width());
        if wanted != text.height() {
            text.queue_resize();
        }
    });
}

impl SketchField {
    /// An empty field. `composing` is true while its input method composes.
    pub(super) fn new(composing: &Rc<Cell<bool>>) -> Self {
        let text = gtk::TextView::builder()
            .wrap_mode(gtk::WrapMode::WordChar)
            .accepts_tab(false)
            .build();
        text.add_css_class("sketch");
        // The editing session owns the history, as for the manuscript.
        text.buffer().set_enable_undo(false);
        text.connect_preedit_changed({
            let composing = composing.clone();
            move |_, preedit| composing.set(!preedit.is_empty())
        });
        // A text view lays its lines out after it was measured, and does not always
        // ask for the height they need at a new width.
        for change in [text.hadjustment(), text.vadjustment()] {
            let text = text.downgrade();
            change.inspect(|change| {
                change.connect_changed(move |_| {
                    if let Some(text) = text.upgrade() {
                        measure_again(&text);
                    }
                });
            });
        }
        let prompt = gtk::Label::builder()
            .xalign(0.0)
            .valign(gtk::Align::Start)
            .ellipsize(gtk::pango::EllipsizeMode::End)
            .can_target(false)
            .build();
        prompt.add_css_class("sketch-prompt");
        text.buffer().connect_changed({
            let prompt = prompt.downgrade();
            move |buffer| {
                if let Some(prompt) = prompt.upgrade() {
                    prompt.set_visible(buffer.char_count() == 0);
                }
            }
        });
        let root = gtk::Overlay::builder().child(&text).hexpand(true).build();
        root.add_overlay(&prompt);
        Self {
            root,
            text,
            prompt,
            loading: Rc::new(Cell::new(false)),
        }
    }

    pub(super) fn widget(&self) -> &gtk::Overlay {
        &self.root
    }

    pub(super) fn text(&self) -> &gtk::TextView {
        &self.text
    }

    /// Lets the words in place of the text take up to [`PROMPT_LINES`] lines. For
    /// a field that is high enough for them from the start: it does not grow for
    /// them.
    #[cfg(feature = "cards")]
    pub(super) fn wrap_prompt(&self) {
        self.prompt.set_wrap(true);
        self.prompt.set_lines(PROMPT_LINES);
    }

    /// Like [`SketchField::wrap_prompt`], for a field that grows for the words too.
    #[cfg(feature = "cards")]
    pub(super) fn fit_prompt(&self) {
        self.wrap_prompt();
        self.root.set_measure_overlay(&self.prompt, true);
    }

    /// Whether the caret is at the start and at the end of the text, with nothing
    /// selected, so that an arrow key leaves the field.
    #[cfg(feature = "cards")]
    pub(super) fn caret_ends(&self) -> (bool, bool) {
        let buffer = self.text.buffer();
        let caret = buffer.iter_at_mark(&buffer.get_insert());
        let alone = !buffer.has_selection();
        (alone && caret.is_start(), alone && caret.is_end())
    }

    /// Names the field for assistive technology.
    pub(super) fn set_name(&self, name: &str) {
        let label = gtk::accessible::Property::Label(name);
        self.text.update_property(&[label]);
    }

    /// Shows `text`, with the caret where it was as far as that is possible, and
    /// `prompt` while the text is empty.
    pub(super) fn load(&self, text: &str, prompt: &str) {
        self.prompt.set_label(prompt);
        self.text
            .update_property(&[gtk::accessible::Property::Placeholder(prompt)]);
        let buffer = self.text.buffer();
        if style::buffer_text(&buffer) == text {
            return;
        }
        let caret = buffer.cursor_position();
        self.loading.set(true);
        buffer.set_text(text);
        self.loading.set(false);
        buffer.place_cursor(&buffer.iter_at_offset(caret));
    }

    /// Calls `listener` with the whole text after each edit of the author.
    pub(super) fn connect_edited(&self, listener: impl Fn(&str) + 'static) {
        let loading = self.loading.clone();
        self.text.buffer().connect_changed(move |buffer| {
            if !loading.get() {
                listener(&style::buffer_text(buffer));
            }
        });
    }

    /// Puts the caret at `offset`, or at the end, and takes the focus.
    pub(super) fn focus_at(&self, offset: Option<usize>) {
        let buffer = self.text.buffer();
        // An offset past the end is the end.
        let offset = offset.and_then(|offset| i32::try_from(offset).ok());
        buffer.place_cursor(&buffer.iter_at_offset(offset.unwrap_or(-1)));
        self.text.grab_focus();
    }

    /// Whether the caret is on the first (`up`) or the last line on screen, so
    /// that an arrow key leaves the field.
    pub(super) fn at_edge(&self, up: bool) -> bool {
        let buffer = self.text.buffer();
        let caret = buffer.iter_at_mark(&buffer.get_insert());
        let edge = if up {
            buffer.start_iter()
        } else {
            buffer.end_iter()
        };
        let top = |iter| self.text.iter_location(iter).y();
        top(&caret) == top(&edge)
    }
}
