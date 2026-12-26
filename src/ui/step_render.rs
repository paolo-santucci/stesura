//! Writing the step of a session call into the page.
//!
//! Undo, Redo, the structural chapter commands and the Enter gestures all end
//! with the session handing back a [`HistoryStep`]. [`render`] applies it to
//! the buffer through [`buffer_render::apply`], which follows the report in the
//! registry and the tags instead of writing the whole book again (M6D-09).
//! The modules that own those commands receive it as their
//! [`StepRenderer`](super::edit_actions::StepRenderer).
//!
//! # Borrow discipline (M6D-03)
//!
//! The session is borrowed once, in a visible block, to copy the manuscript
//! after the step and the layouts the write needs. The borrow ends before the
//! buffer is touched, because the buffer's signals re-enter the edit bridge.

use std::rc::Rc;

use gtk::prelude::*;
use stesura_core::editing_session::{EditOutcome, HistoryStep, Place};
use stesura_core::manuscript::ChapterLayout;
use uuid::Uuid;

use super::book_editor::BookEditor;
use super::buffer_render::{self, ApplyRequest};

/// Applies `step` to the page of `editor`: the text and the tags of the
/// chapters it names, the caret and the reveal of its place.
///
/// A step that made the chapter of its caret shows the page of that chapter, so
/// that the author sees the page they are about to write on.
///
/// Returns `false` when the registry and the buffer disagree or a layout cannot
/// be read; the caller then runs [`BookEditor::verify_full`], which refills the
/// buffer from the session.
///
/// A text report names the chapters it changed. A structural report can move,
/// add or remove any chapter, so every chapter's layout is read for it, which
/// is the same cost as the full comparison that follows a structural event.
///
/// A step on a note leaves the page as it is: its caret and its place only name
/// the chapter the note belongs to.
pub(super) fn render(editor: &Rc<BookEditor>, step: &HistoryStep) -> bool {
    if step.note.is_some() {
        return true;
    }
    // The only borrow of the session: it ends with this block.
    let read = {
        let session = editor.session().borrow();
        let manuscript = session.manuscript();
        let mut wanted: Vec<Uuid> = Vec::new();
        if step.report.structure_changed {
            wanted.extend(manuscript.chapters().iter().map(|chapter| chapter.id()));
        } else {
            // Walks the changes in order, keeping each chapter once.
            for change in &step.report.chapters {
                if !wanted.contains(&change.chapter) {
                    wanted.push(change.chapter);
                }
            }
        }
        let mut layouts: Vec<ChapterLayout> = Vec::with_capacity(wanted.len());
        let mut readable = true;
        for chapter in wanted {
            match manuscript.chapter_layout(chapter) {
                Ok(layout) => layouts.push(layout),
                Err(_) => {
                    readable = false;
                    break;
                }
            }
        }
        // `apply` reads the manuscript after the step; an owned copy keeps the
        // session unborrowed while the buffer is written.
        readable.then(|| (manuscript.clone(), layouts))
    };
    let Some((after, layouts)) = read else {
        return false;
    };

    let buffer = editor.view().buffer();
    let caret_chapter = step.caret.chapter;
    let is_new_page = editor.registry().borrow().view(caret_chapter).is_none();
    let request = ApplyRequest {
        after: &after,
        report: &step.report,
        layouts: &layouts,
        caret: Some(step.caret),
        reveal: (!is_new_page).then(|| step.place.clone()),
        view: Some(editor.view().upcast_ref::<gtk::TextView>()),
    };
    let applied = buffer_render::apply(&buffer, editor.applying(), editor.registry(), &request);
    if step.report.structure_changed {
        editor.view().buffer_applied();
    } else {
        editor.view().text_applied();
    }
    if is_new_page {
        editor.show_new_page(caret_chapter);
    } else {
        editor.note_written();
    }
    applied.is_ok()
}

/// Shows the Manuscript with `step` written into it, and brings the panes, the
/// status and the flush pump up to date: the whole effect of a command that
/// changed the text and is not typing.
pub(super) fn present(editor: &Rc<BookEditor>, step: &HistoryStep) {
    editor.show_manuscript();
    present_behind(editor, step);
}

/// The step that `outcome` is for the page, or `None` when it changed nothing.
pub(super) fn step_of(outcome: EditOutcome) -> Option<HistoryStep> {
    let EditOutcome::Applied { caret, report } = outcome else {
        return None;
    };
    let place = report.place().unwrap_or(Place {
        chapter: caret.chapter,
        range: caret.offset..caret.offset,
    });
    Some(HistoryStep {
        caret,
        place,
        report,
        note: None,
    })
}

/// [`present`] for the outcome of an edit; `false` when it changed nothing.
pub(super) fn present_edit(editor: &Rc<BookEditor>, outcome: EditOutcome) -> bool {
    let Some(step) = step_of(outcome) else {
        return false;
    };
    present(editor, &step);
    true
}

/// Writes `step` into the page behind the view on screen, for a view that shows
/// the change itself.
pub(super) fn present_behind(editor: &Rc<BookEditor>, step: &HistoryStep) {
    if render(editor, step) {
        editor.verify_edit(&step.report);
    } else {
        editor.verify_full();
    }
    editor.pump().rearm();
    editor.refresh_chrome();
}
