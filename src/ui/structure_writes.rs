//! The structure commands on an open book: each is one call of the session, shown
//! on the page, in the panes and in the banner.
//!
//! The structure view and the MARGIN pane both run them.

use std::rc::Rc;

use gtk::prelude::TextViewExt;
use stesura_core::editing_session::{Card, SessionError, SketchOf};
use stesura_core::manuscript::{Position, SectionPlace};

use super::book_editor::BookEditor;
use super::card_edit::{self, CardEdit};
use super::edit_bridge::sanitize_paste;
use super::step_render::step_of;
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
    let letters_before = edit
        .carried()
        .and_then(|line| letters_before_caret(editor, line));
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

/// Writes `heading` in the scene at `scene`. The caret stays with its words.
pub(super) fn write_heading(
    editor: &Rc<BookEditor>,
    undo_toast: &UndoToast,
    scene: SectionPlace,
    heading: &str,
) {
    let line = Line::Section(scene);
    let letters_before = letters_before_caret(editor, line);
    let length_before = heading_length(editor, scene).unwrap_or(0);
    undo_toast.dismiss();
    let result = {
        let mut session = editor.session().borrow_mut();
        let result = session.write_scene_heading(scene, heading);
        result.map(step_of).map_err(SessionError::Rejected)
    };
    match result {
        Ok(None) => {}
        Ok(Some(step)) => {
            step_render::present_behind(editor, &step);
            if let (Some(letters), Some(start)) = (letters_before, start_of(editor, line)) {
                let length = heading_length(editor, scene).unwrap_or(0);
                let letters = match letters.checked_sub(length_before) {
                    Some(after_heading) => length + after_heading,
                    None => letters.min(length),
                };
                let offset = start.offset + letters;
                page_place::put_caret(editor, Position { offset, ..start });
            }
        }
        Err(error) => show_failure(editor, &error),
    }
}

/// The characters of the heading of `scene`.
fn heading_length(editor: &BookEditor, scene: SectionPlace) -> Option<usize> {
    let session = editor.session().borrow();
    let script = session.manuscript().outline_of(scene.chapter)?;
    let head = script.section(scene)?.scene.as_ref()?;
    Some(head.heading.chars().count())
}

/// Makes `edit` of cards and returns the first card it moved or added, `Some(None)`
/// when it only took cards away. `None` when nothing changed.
///
/// A caret in the text of the one card that moves goes along, as in [`run_edit`].
pub(super) fn run_cards(
    editor: &Rc<BookEditor>,
    undo_toast: &Rc<UndoToast>,
    edit: &CardEdit,
) -> Option<Option<Card>> {
    undo_toast.dismiss();
    let letters_before = edit
        .carried()
        .and_then(|line| letters_before_caret(editor, line));
    let darlings = |editor: &BookEditor| {
        let session = editor.session().borrow();
        session.manuscript().items().darlings().len()
    };
    let darlings_before = darlings(editor);
    let result = card_edit::apply(&mut editor.session().borrow_mut(), edit);
    let arranged = match result {
        Ok(arranged) => arranged?,
        Err(error) => {
            show_failure(editor, &error);
            return None;
        }
    };
    step_render::present_behind(editor, &arranged.step);
    let line = arranged.first.and_then(card_edit::line_of);
    let start = line.and_then(|line| start_of(editor, line));
    if let (Some(letters), Some(start)) = (letters_before, start) {
        let offset = start.offset + letters;
        page_place::put_caret(editor, Position { offset, ..start });
    }
    if let Some(told) = edit.told(darlings(editor) > darlings_before) {
        undo_toast.offer(&editor.view().buffer(), &told);
    }
    Some(arranged.first)
}

/// How far the caret is from the start of the text of `line`; `None` when it is
/// elsewhere.
fn letters_before_caret(editor: &BookEditor, line: Line) -> Option<usize> {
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
    of: SketchOf,
    text: &str,
) -> bool {
    undo_toast.dismiss();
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
            chapter.section(place)?.start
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
