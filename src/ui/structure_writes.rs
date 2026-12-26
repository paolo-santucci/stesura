//! The structure commands on an open book: each is one call of the session, shown
//! on the page, in the panes and in the banner.
//!
//! The structure view and the MARGIN pane both run them.

use std::rc::Rc;

use stesura_core::editing_session::{SessionError, SketchOf};
use stesura_core::manuscript::Position;

use super::book_editor::BookEditor;
use super::edit_bridge::sanitize_paste;
use super::structure_edit::{apply, line_at, plan, Command, Edit, Line, Plan};
use super::undo_toast::UndoToast;
use super::{error_text, failure_text, page_place, step_render};

/// Runs `command` on `line`, or tells why it does not apply. Returns the line it
/// left, or `None` when nothing changed.
pub(super) fn run(
    editor: &Rc<BookEditor>,
    undo_toast: &UndoToast,
    line: Line,
    command: Command,
) -> Option<Line> {
    let outline = editor.session().borrow().manuscript().outline();
    let plan = plan(&outline, line, command);
    if let Some(reason) = plan.refusal() {
        (editor.page().toast)(&reason);
    }
    match plan {
        Plan::Run(edit) => run_edit(editor, undo_toast, edit),
        _ => None,
    }
}

/// Makes `edit` and returns the line it left, or `None` when nothing changed.
///
/// A caret in the text that the edit carries goes along, so that the author
/// writes on where they were (NAT-04, BEN-14).
pub(super) fn run_edit(
    editor: &Rc<BookEditor>,
    undo_toast: &UndoToast,
    edit: Edit,
) -> Option<Line> {
    undo_toast.dismiss();
    let letters_before = letters_before_caret(editor, edit);
    let result = apply(&mut editor.session().borrow_mut(), edit);
    match result {
        Ok(applied) => applied.map(|applied| {
            step_render::present_behind(editor, &applied.step);
            if let (Some(letters), Some(start)) = (letters_before, start_of(editor, applied.line)) {
                let offset = start.offset + letters;
                page_place::put_caret(editor, Position { offset, ..start });
            }
            applied.line
        }),
        Err(error) => {
            show_failure(editor, &error);
            None
        }
    }
}

/// How far the caret is from the start of the text `edit` carries; `None` when it
/// is elsewhere.
fn letters_before_caret(editor: &BookEditor, edit: Edit) -> Option<usize> {
    let line = edit.carried()?;
    let caret = page_place::caret(editor)?;
    let is_there = match line {
        Line::Chapter(chapter) => chapter == caret.chapter,
        Line::Section(_) => line_at(&editor.session().borrow(), caret) == line,
    };
    let start = start_of(editor, line).filter(|_| is_there)?;
    caret.offset.checked_sub(start.offset)
}

/// Writes the sketch the author is typing. `false` when the book refused it, so
/// that the field shows something else than the book.
pub(super) fn write_sketch(
    editor: &Rc<BookEditor>,
    undo_toast: &UndoToast,
    line: Line,
    text: &str,
) -> bool {
    undo_toast.dismiss();
    let of = match line {
        Line::Chapter(chapter) => SketchOf::Chapter(chapter),
        Line::Section(place) => SketchOf::Section(place),
    };
    let result = {
        let mut session = editor.session().borrow_mut();
        session.write_sketch(of, sanitize_paste(text).as_ref())
    };
    match result {
        Ok(true) => {
            editor.pump().rearm();
            editor.queue_chrome();
            true
        }
        Ok(false) => true,
        Err(error) => {
            (editor.page().toast)(&error_text::message(&error));
            editor.queue_chrome();
            false
        }
    }
}

/// The focus entered `line` of a view of the structure: the caret of the
/// manuscript goes there, unless it is in the text of the line already.
pub(super) fn enter_line(editor: &BookEditor, line: Line) {
    let Some(caret) = page_place::caret(editor) else {
        return;
    };
    let is_there = match line {
        Line::Chapter(chapter) => chapter == caret.chapter,
        Line::Section(_) => line_at(&editor.session().borrow(), caret) == line,
    };
    if is_there {
        return;
    }
    if let Some(place) = start_of(editor, line) {
        page_place::put_caret(editor, place);
    }
}

/// The first letter of `line`, or `None` when the book does not have it.
pub(super) fn start_of(editor: &BookEditor, line: Line) -> Option<Position> {
    let offset = match line {
        Line::Chapter(_) => 0,
        Line::Section(place) => {
            let session = editor.session().borrow();
            let chapter = session.manuscript().outline_of(place.chapter)?;
            chapter.sections.get(place.index)?.start
        }
    };
    Some(Position {
        chapter: line.chapter(),
        offset,
    })
}

/// Tells a failed session call: a rejection as a toast, a storage failure through
/// the banner. The page is compared with the session either way, because a failed
/// write can have moved the text.
pub(super) fn show_failure(editor: &BookEditor, error: &SessionError) {
    if matches!(error, SessionError::Rejected(_)) {
        (editor.page().toast)(&failure_text::session_error(error));
    }
    editor.verify_full();
    editor.refresh_chrome();
    editor.pump().rearm();
}
