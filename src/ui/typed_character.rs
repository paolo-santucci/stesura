//! Commands that a typed character asks for (EDT-01, EDT-02, EDT-10).
//!
//! Only typed characters count: one character that a user action of the buffer wrote,
//! from a key or an input method, in any view of the pages. A paste, an Undo and a
//! command of the session are none.

use std::cell::Cell;
use std::rc::Rc;

use gtk::glib;
use gtk::prelude::*;

use super::before_input;
use super::book_editor::BookEditor;

/// The connection of [`connect`]. Dropping it ends it.
#[must_use = "dropping this ends the connection at once"]
pub(super) struct TypedCharacter {
    buffer: gtk::TextBuffer,
    handlers: Vec<glib::SignalHandlerId>,
}

impl Drop for TypedCharacter {
    fn drop(&mut self) {
        for handler in self.handlers.drain(..) {
            self.buffer.disconnect(handler);
        }
    }
}

/// Runs `then` right after the author typed a character that `asks`, which gets the
/// character before it in its paragraph too. By then the session has the character and
/// the caret is after it; nothing runs when something else wrote or moved in between.
///
/// Connect it after the edit bridge, so that the session has the character when the
/// user action ends.
pub(super) fn connect(
    editor: &Rc<BookEditor>,
    asks: impl Fn(Option<char>, char) -> bool + 'static,
    then: impl Fn(&Rc<BookEditor>) + 'static,
) -> TypedCharacter {
    let buffer = editor.view().buffer();
    // Where the caret is after a character that asks, until its user action ends.
    let typed: Rc<Cell<Option<i32>>> = Rc::default();

    let started = typed.clone();
    let begin = buffer.connect_begin_user_action(move |_| started.set(None));

    let inserted = typed.clone();
    let weak = Rc::downgrade(editor);
    let insert = buffer.connect_local("insert-text", true, move |values| {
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
        let is_wanted = !editor.applying().get() && asks(previous, character);
        inserted.set(is_wanted.then(|| end.offset()));
        None
    });

    let weak = Rc::downgrade(editor);
    let then = Rc::new(then);
    let end = buffer.connect_end_user_action(move |buffer| {
        let Some(caret) = typed.take() else {
            return;
        };
        let size = buffer.char_count();
        let (weak, then) = (weak.clone(), Rc::clone(&then));
        // The command writes the buffer, which this signal still belongs to.
        before_input::run(move || {
            let Some(editor) = weak.upgrade() else {
                return;
            };
            let buffer = editor.view().buffer();
            // Something else wrote or moved in between: the moment has passed.
            if (buffer.char_count(), buffer.cursor_position()) == (size, caret) {
                then(&editor);
            }
        });
    });
    TypedCharacter {
        buffer,
        handlers: vec![begin, insert, end],
    }
}
