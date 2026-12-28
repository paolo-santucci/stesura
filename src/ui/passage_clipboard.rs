//! Copy, cut and paste of the text of the book (NOT-02, SCR-04).
//!
//! The system clipboard carries plain text, which other programs read, and plain
//! text has no formatting and no placeholders. So a copy also keeps the
//! [`Passage`] it was made from, and a paste of that same text puts the passage
//! back: formatting survives, and a placeholder that was cut keeps its identity
//! where it lands. A text from anywhere else is pasted as text, in a screenplay as Fountain,
//! and its Markdown emphasis becomes formatting when that help is on (EDT-01).

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use gtk::prelude::*;
use stesura_core::editing_session::{Passage, Pasting};
use stesura_core::manuscript::Position;
use stesura_core::Error;

use super::book_editor::BookEditor;
use super::edit_bridge::{sanitize_paste, EditBridge};
use super::manuscript_view::{CopyHandler, PasteHandler};
use super::{error_text, page_place, step_render, typing_correction};

/// The last passage the author copied or cut in this book.
struct Kept {
    /// What the system clipboard holds while the passage is the last copy.
    text: String,
    passage: Passage,
    /// It was cut and not pasted yet: its placeholders keep their identity.
    moved: bool,
}

struct State {
    editor: Weak<BookEditor>,
    bridge: Rc<EditBridge>,
    kept: RefCell<Option<Kept>>,
    /// True while a cut takes its text away.
    cutting: Rc<Cell<bool>>,
}

/// Pastes the text of the clipboard at the caret in a way of its own.
pub(super) type PasteAsHandler = Rc<dyn Fn(&str, Pasting)>;

/// Takes over copy, cut and paste of the text of `editor`, and returns the three
/// handlers for the other widgets that show it. The handlers keep the state;
/// `bridge` pastes the texts that are not a kept passage. `cutting` is true while the
/// text of a cut leaves the buffer: that text is not lost.
pub(super) fn connect(
    editor: &Rc<BookEditor>,
    bridge: Rc<EditBridge>,
    cutting: Rc<Cell<bool>>,
) -> (CopyHandler, PasteHandler, PasteAsHandler) {
    let state = Rc::new(State {
        editor: Rc::downgrade(editor),
        bridge,
        kept: RefCell::new(None),
        cutting,
    });
    let copying = state.clone();
    let copy: CopyHandler = Rc::new(move |cut| copying.copy(cut));
    let pasting = state.clone();
    let paste_as: PasteAsHandler = Rc::new(move |text, how| pasting.paste(text, how));
    let paste: PasteHandler = Rc::new(move |clipboard| match clipboard {
        Ok(text) => state.paste(&text, Pasting::PLAIN),
        Err(error) => {
            gtk::glib::g_warning!("stesura", "the clipboard text could not be read: {error}");
        }
    });
    editor.view().set_copy_handler(copy.clone());
    editor.view().set_paste_handler(paste.clone());
    (copy, paste, paste_as)
}

impl State {
    /// Copies the selection, and deletes it for a cut. `false` when there is no
    /// passage to take: the text view then copies in its own way, which is how
    /// content that is only kept and not edited is copied.
    fn copy(&self, cut: bool) -> bool {
        let Some(editor) = self.editor.upgrade() else {
            return false;
        };
        let Some((start, end)) = page_place::selection(&editor) else {
            return false;
        };
        let passage = editor.session().borrow().passage(start, end);
        let Ok(passage) = passage else {
            return false;
        };
        let text = passage.text();
        let view = editor.view();
        view.clipboard().set_text(&text);
        self.kept.replace(Some(Kept {
            text,
            passage,
            moved: cut,
        }));
        if cut {
            // Through the buffer, as any deletion: the edit bridge asks the session.
            self.cutting.set(true);
            view.buffer().delete_selection(true, true);
            self.cutting.set(false);
            editor.surface().reveal_caret();
        }
        true
    }

    fn paste(&self, text: &str, pasting: Pasting) {
        let Some(editor) = self.editor.upgrade() else {
            return;
        };
        let kept = {
            let mut kept = self.kept.borrow_mut();
            let same = kept.as_mut().filter(|kept| kept.text == text);
            // Only the first paste of a cut is the move; the next ones are copies.
            same.map(|kept| (kept.passage.clone(), std::mem::take(&mut kept.moved)))
        };
        let place = page_place::selection(&editor)
            .or_else(|| page_place::caret(&editor).map(|caret| (caret, caret)));
        if kept.is_none() && self.paste_script(&editor, place, text, pasting) {
            return;
        }
        let (Some((passage, moved)), Some((start, end))) = (kept, place) else {
            self.bridge.paste_selection(&pasting.of_text(text));
            if let Some((start, _)) = place {
                emphasise(&editor, start);
            }
            return;
        };
        let result = {
            let mut session = editor.session().borrow_mut();
            session.paste_passage(start, end, &passage, moved, pasting)
        };
        match result {
            Ok(outcome) => {
                step_render::present_edit(&editor, outcome);
            }
            Err(error) => (editor.page().toast)(&error_text::message(&error)),
        }
    }
}

impl State {
    /// Pastes `text` from elsewhere in a screenplay, line by line as its elements
    /// (SCR-06). `false` when it is to be pasted as any text.
    fn paste_script(
        &self,
        editor: &Rc<BookEditor>,
        place: Option<(Position, Position)>,
        text: &str,
        pasting: Pasting,
    ) -> bool {
        let Some((start, end)) = place else {
            return false;
        };
        let result = {
            let mut session = editor.session().borrow_mut();
            session.paste_script(start, end, &sanitize_paste(text), pasting)
        };
        match result {
            Ok(None) => return false,
            Ok(Some(outcome)) => {
                step_render::present_edit(editor, outcome);
            }
            Err(error) => (editor.page().toast)(&error_text::message(&error)),
        }
        true
    }
}

/// Formats the Markdown emphasis of the text pasted from `start` to the caret, when
/// the author has that help on.
fn emphasise(editor: &Rc<BookEditor>, start: Position) {
    if !typing_correction::help().emphasis {
        return;
    }
    let pasted = page_place::caret(editor)
        .filter(|end| end.chapter == start.chapter && end.offset > start.offset);
    let Some(end) = pasted else {
        return;
    };
    let result = {
        let mut session = editor.session().borrow_mut();
        session.emphasise_pasted(start, end)
    };
    match result {
        Ok(outcome) => {
            step_render::present_edit(editor, outcome);
        }
        // Text that has no spelling with the formatting stays as it was pasted.
        Err(Error::ProtectedContent) => {}
        Err(error) => (editor.page().toast)(&error_text::message(&error)),
    }
}
