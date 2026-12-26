//! Places in the text of the book, between the buffer and the session.

use gtk::prelude::*;
use stesura_core::manuscript::Position;

use super::book_editor::BookEditor;

/// The place of buffer offset `offset`; `None` while the registry and the
/// buffer disagree.
fn position(editor: &BookEditor, offset: i32) -> Option<Position> {
    let offset = usize::try_from(offset).ok()?;
    let registry = editor.registry().try_borrow().ok()?;
    registry.tally().spans().position(offset).ok()
}

/// The place of the caret.
pub(super) fn caret(editor: &BookEditor) -> Option<Position> {
    position(editor, editor.view().buffer().cursor_position())
}

/// The two ends of the selection, or `None` when nothing is selected.
pub(super) fn selection(editor: &BookEditor) -> Option<(Position, Position)> {
    let (start, end) = editor.view().buffer().selection_bounds()?;
    Some((
        position(editor, start.offset())?,
        position(editor, end.offset())?,
    ))
}

/// Puts the caret at `place`, scrolled into view, whichever view is on screen.
/// `false` for a place the book does not have, which changes nothing.
pub(super) fn put_caret(editor: &BookEditor, place: Position) -> bool {
    let offset = editor.registry().borrow().tally().spans().offset(place);
    let Some(offset) = offset.ok().and_then(|at| i32::try_from(at).ok()) else {
        return false;
    };
    let view = editor.view();
    let buffer = view.buffer();
    buffer.place_cursor(&buffer.iter_at_offset(offset));
    view.scroll_to_mark(&buffer.get_insert(), REVEAL_MARGIN, false, 0.0, 0.0);
    true
}

/// Shows the Manuscript with the caret at `place`, scrolled into view and with
/// the focus. A place the book does not have changes nothing.
pub(super) fn go_to(editor: &BookEditor, place: Position) {
    if put_caret(editor, place) {
        editor.show_manuscript();
        editor.view().grab_focus();
    }
}

/// Part of the window's height kept free above and below a place shown.
const REVEAL_MARGIN: f64 = 0.2;
