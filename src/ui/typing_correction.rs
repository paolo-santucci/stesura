//! Help with typing on the page (requirements EDT-01 and EDT-02): asks the session
//! to correct the character just typed.
//!
//! [`typed_character`] says when a character was typed. The session
//! decides the correction and keeps it as a step of its own; this module only says
//! when, and shows the outcome. The settings are read at each key, so a switch of
//! Preferences works at once.

use std::rc::Rc;

use stesura_core::typing::TypingHelp;
use stesura_core::Error;

use super::book_editor::BookEditor;
use super::typed_character::{self, TypedCharacter};
use super::{error_text, look, page_place, step_render};

/// The help the author has on.
pub(super) fn help() -> TypingHelp {
    let device = look::current().device;
    TypingHelp {
        typography: device.smart_typography,
        emphasis: device.markdown_emphasis,
    }
}

/// Follows the typing in the text of `editor`, as [`typed_character::connect`] does.
pub(super) fn connect(editor: &Rc<BookEditor>) -> TypedCharacter {
    let concerns = |previous, character| help().concerns(previous, character);
    typed_character::connect(editor, concerns, correct)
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
