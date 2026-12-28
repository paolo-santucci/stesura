//! What the screenplay may do to the open book besides the common commands
//! (SCR-01 to SCR-05).

use std::ops::Range;

use gtk::prelude::*;
use stesura_core::editing_session::{EditOutcome, EditingSession};
use stesura_core::manuscript::Position;
use stesura_core::Result;

use super::BookCommands;
use crate::ui::book_editor::CornerSource;
use crate::ui::page_place;
use crate::ui::page_surface::ScriptPlace;

impl BookCommands {
    /// What `reads` finds in the book; `None` in the middle of a change of it, when it
    /// has to be asked again.
    pub(in crate::ui) fn read<T>(&self, reads: impl FnOnce(&EditingSession) -> T) -> Option<T> {
        let editor = self.editor.upgrade()?;
        let session = editor.session().try_borrow().ok()?;
        Some(reads(&session))
    }

    /// The place of the caret; `None` in the middle of a change of the page.
    pub(in crate::ui) fn caret(&self) -> Option<Position> {
        page_place::caret(&*self.editor.upgrade()?)
    }

    /// Runs `edit` as [`BookCommands::edit`] does, with the characters of the selection
    /// in the chapter of the caret, or none beside the caret.
    pub(in crate::ui) fn edit_selection(
        &self,
        edit: impl FnOnce(&mut EditingSession, Range<usize>, Position) -> Result<EditOutcome>,
    ) -> bool {
        let selected = self.editor.upgrade().and_then(|editor| {
            let (start, end) = page_place::selection(&editor)?;
            (start.chapter == end.chapter).then_some(start.offset..end.offset)
        });
        self.edit(|session, caret| {
            let range = selected.unwrap_or(caret.offset..caret.offset);
            edit(session, range, caret)
        })
    }

    /// Whether there is a selection, which every key of typing replaces.
    pub(in crate::ui) fn has_selection(&self) -> bool {
        let editor = self.editor.upgrade();
        editor.is_some_and(|editor| editor.view().buffer().has_selection())
    }

    /// Puts the caret at `place`, in the Manuscript or in a view that follows it.
    pub(in crate::ui) fn jump(&self, place: Position) {
        if let Some(editor) = self.editor.upgrade() {
            if page_place::put_caret(&editor, place) {
                editor.page().hosts.views.follow_jump();
            }
        }
    }

    /// Shows the Manuscript with the caret at `place`.
    pub(in crate::ui) fn go_to(&self, place: Position) {
        if let Some(editor) = self.editor.upgrade() {
            page_place::go_to(&editor, place);
        }
    }

    /// Scrolls to the head of the page the caret is in.
    pub(in crate::ui) fn show_page(&self) {
        if let Some(editor) = self.editor.upgrade() {
            editor.surface().reveal_page();
        }
    }

    /// Shows `widget` in the BOOK pane in place of the chapters, or these again.
    pub(in crate::ui) fn show_in_book_pane(&self, widget: Option<&gtk::Widget>) {
        if let Some(editor) = self.editor.upgrade() {
            editor.page().book_pane.show_instead(widget);
        }
    }

    /// Gives up the keys of the views, or takes them back.
    pub(in crate::ui) fn set_views_keyless(&self, keyless: bool) {
        if let Some(editor) = self.editor.upgrade() {
            editor.page().hosts.views.set_keyless(keyless);
        }
    }

    /// Lets `source` say what the corners show, or the chapter and the words again.
    pub(in crate::ui) fn set_corner(&self, source: Option<CornerSource>) {
        if let Some(editor) = self.editor.upgrade() {
            editor.set_corner(source);
        }
    }

    /// Asks for what the corners show again.
    pub(in crate::ui) fn refresh_corner(&self) {
        if let Some(editor) = self.editor.upgrade() {
            editor.refresh_status();
        }
    }

    /// Shows `words` after the caret in the ink of a hint, or none.
    pub(in crate::ui) fn show_ghost(&self, words: Option<&str>) {
        if let Some(editor) = self.editor.upgrade() {
            editor.surface().show_ghost(words);
        }
    }

    /// Where the caret is in the typed pages, while they are shown.
    pub(in crate::ui) fn script_place(&self) -> Option<ScriptPlace> {
        self.editor.upgrade()?.surface().script_place()
    }

    /// Presents `message` as a toast.
    pub(in crate::ui) fn say(&self, message: &str) {
        if let Some(editor) = self.editor.upgrade() {
            (editor.page().toast)(message);
        }
    }
}
