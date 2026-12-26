//! Help with typing on the page (requirements EDT-01 and EDT-02): asks the session
//! to correct the character just typed.
//!
//! Only typed characters count: one character that a user action of the buffer
//! wrote, from a key or an input method, in any view of the pages. The session
//! decides the correction and keeps it as a step of its own; this module only says
//! when, and shows the outcome. The settings are read at each key, so a switch of
//! Preferences works at once.

use std::cell::Cell;
use std::rc::Rc;

use gtk::prelude::*;
use stesura_core::typing::TypingHelp;
use stesura_core::Error;

use super::book_editor::BookEditor;
use super::{before_input, error_text, look, page_place, step_render};

/// The help the author has on.
pub(super) fn help() -> TypingHelp {
    let device = look::current().device;
    TypingHelp {
        typography: device.smart_typography,
        emphasis: device.markdown_emphasis,
    }
}

/// Follows the typing in the text of `editor`.
///
/// Connect it after the edit bridge, so that the session has the character when the
/// user action ends.
pub(super) fn connect(editor: &Rc<BookEditor>) {
    let buffer = editor.view().buffer();
    // Where the caret is after a character that can ask for a correction, until its
    // user action ends.
    let typed: Rc<Cell<Option<i32>>> = Rc::default();

    let started = typed.clone();
    buffer.connect_begin_user_action(move |_| started.set(None));

    let inserted = typed.clone();
    let weak = Rc::downgrade(editor);
    buffer.connect_local("insert-text", true, move |values| {
        let editor = weak.upgrade()?;
        let end = values.get(1)?.get::<gtk::TextIter>().ok()?;
        let text = values.get(2)?.get::<&str>().ok()?;
        let mut chars = text.chars();
        let (Some(character), None) = (chars.next(), chars.next()) else {
            inserted.set(None);
            return None;
        };
        let mut before = end;
        before.backward_char();
        let starts = before.starts_line();
        let previous = (!starts && before.backward_char()).then(|| before.char());
        let asks = !editor.applying().get() && help().concerns(previous, character);
        inserted.set(asks.then(|| end.offset()));
        None
    });

    let weak = Rc::downgrade(editor);
    buffer.connect_end_user_action(move |buffer| {
        let Some(caret) = typed.take() else {
            return;
        };
        let size = buffer.char_count();
        let weak = weak.clone();
        // The correction writes the buffer, which this signal still belongs to.
        before_input::run(move || {
            let Some(editor) = weak.upgrade() else {
                return;
            };
            let buffer = editor.view().buffer();
            // Something else wrote or moved in between: the moment has passed.
            if (buffer.char_count(), buffer.cursor_position()) == (size, caret) {
                correct(&editor);
            }
        });
    });
}

/// Corrects the character before the caret.
fn correct(editor: &Rc<BookEditor>) {
    let Some(caret) = page_place::caret(editor) else {
        return;
    };
    let result = editor.session().borrow_mut().finish_typing(caret, help());
    match result {
        Ok(outcome) => {
            if let Some(step) = step_render::step_of(outcome) {
                step_render::present_behind(editor, &step);
            }
        }
        // What was typed has no spelling with the correction: it stays as typed.
        Err(Error::ProtectedContent) => {}
        Err(error) => (editor.page().toast)(&error_text::message(&error)),
    }
}
