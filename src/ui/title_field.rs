//! The field the title of a chapter is written in, the same in the list and on
//! the cards. A title goes to the book as a whole, when its field is left.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gettextrs::gettext;
use gtk::prelude::*;

pub(super) struct TitleField {
    text: gtk::Text,
    /// The title the book has, as last shown.
    shown: RefCell<String>,
}

impl TitleField {
    /// An empty field. `composing` is true while its input method composes.
    pub(super) fn new(composing: &Rc<Cell<bool>>) -> Self {
        let text = gtk::Text::builder()
            .placeholder_text(gettext("Untitled chapter"))
            .enable_undo(false)
            .hexpand(true)
            .build();
        text.add_css_class("outline-title");
        text.connect_preedit_changed({
            let composing = composing.clone();
            move |_, preedit| composing.set(!preedit.is_empty())
        });
        Self {
            text,
            shown: RefCell::new(String::new()),
        }
    }

    pub(super) fn text(&self) -> &gtk::Text {
        &self.text
    }

    /// The words that stand in place of an empty title.
    #[cfg(feature = "cards")]
    pub(super) fn set_prompt(&self, prompt: &str) {
        self.text.set_placeholder_text(Some(prompt));
    }

    /// Shows the title of the book. One that is being typed stays, unless the
    /// book has another title by now.
    pub(super) fn load(&self, title: &str) {
        let is_typed = self.text.text().trim() != self.shown.borrow().as_str();
        if is_typed && *self.shown.borrow() == title {
            return;
        }
        self.shown.replace(title.to_owned());
        if self.text.text() != title {
            let caret = self.text.position();
            self.text.set_text(title);
            self.text.set_position(caret);
        }
    }

    /// The title that was typed and is not in the book yet. It counts as told
    /// from here on.
    pub(super) fn take_typed(&self) -> Option<String> {
        let typed = self.text.text().trim().to_owned();
        if typed == *self.shown.borrow() {
            return None;
        }
        self.shown.replace(typed.clone());
        Some(typed)
    }

    /// Takes the focus with the caret at the end.
    pub(super) fn focus(&self) {
        self.text.grab_focus_without_selecting();
        self.text.set_position(-1);
    }
}
