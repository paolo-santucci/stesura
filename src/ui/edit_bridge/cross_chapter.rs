//! The writes the edit bridge makes itself: replaying a deletion or a paste
//! chapter by chapter, following an applied edit in the registry and the tags,
//! and rebuilding the page from the session.
//!
//! Each function that writes the buffer sets the editor's applying guard in a
//! visible block with no early return inside it, so the bridge's own handlers
//! ignore the signals of these writes. No registry or session borrow is alive
//! while the buffer is written.

use std::ops::Range;
use std::rc::Rc;

use gtk::prelude::*;
use stesura_core::editing_session::ChangeReport;
use stesura_core::manuscript::{ChapterLayout, Position};

use super::paragraph_span;
use crate::ui::book_editor::BookEditor;
use crate::ui::buffer_render::{self, RenderTarget};
use crate::ui::chapter_registry::{ChapterRegistry, ChapterTally};

/// A buffer offset as the `i32` GTK takes.
fn gtk_offset(offset: usize) -> i32 {
    i32::try_from(offset).unwrap_or(i32::MAX)
}

/// Writes `report` into the buffer: the replaced range of each chapter is
/// deleted, last chapter first so that earlier offsets stay valid, and
/// `inserted` goes where a chapter's change has a replacement (the first
/// chapter of a selection). The separators between chapters are never touched.
///
/// The session has applied the edit already; the registry is patched and the
/// touched paragraphs are retagged afterwards by [`follow`].
pub(super) fn replay(editor: &Rc<BookEditor>, report: &ChangeReport, inserted: &str) {
    // The ranges are read from the registry before it follows the report.
    let ranges: Option<Vec<Range<usize>>> = {
        let registry = editor.registry().borrow();
        let spans = registry.tally().spans();
        report
            .chapters
            .iter()
            .map(|change| {
                spans
                    .span(change.chapter)
                    .map(|span| span.start + change.old.start..span.start + change.old.end)
            })
            .collect()
    };
    let Some(ranges) = ranges else {
        // The registry does not know a chapter of the report: show the session.
        editor.stats().note_refill();
        rebuild(editor);
        return;
    };

    let buffer = editor.view().buffer();
    editor.applying().set(true);
    for (change, range) in report.chapters.iter().zip(&ranges).rev() {
        let mut from = buffer.iter_at_offset(gtk_offset(range.start));
        let mut to = buffer.iter_at_offset(gtk_offset(range.end));
        buffer.delete(&mut from, &mut to);
        if change.new_len > 0 {
            let mut at = buffer.iter_at_offset(gtk_offset(range.start));
            buffer.insert(&mut at, inserted);
        }
    }
    editor.applying().set(false);
    follow(editor, report);
}

/// Follows an applied edit: the registry takes the report, the paragraphs it
/// touched are retagged from fresh layouts, the buffer is checked against the
/// session and the flush pump is re-armed.
///
/// A registry, layout or tag step that does not fit the buffer rebuilds the
/// page from the session instead of leaving it half followed.
pub(super) fn follow(editor: &Rc<BookEditor>, report: &ChangeReport) {
    let patched = {
        let session = editor.session().borrow();
        let mut registry = editor.registry().borrow_mut();
        registry.apply_report(session.manuscript(), report)
    };
    if patched.is_err() {
        editor.stats().note_refill();
        rebuild(editor);
        return;
    }
    for change in &report.chapters {
        let layout: Option<ChapterLayout> = {
            let session = editor.session().borrow();
            session.manuscript().chapter_layout(change.chapter).ok()
        };
        let Some(layout) = layout else {
            editor.stats().note_refill();
            rebuild(editor);
            return;
        };
        let edited = change.old.start..change.old.start + change.new_len;
        let target = RenderTarget {
            view: editor.view().upcast_ref::<gtk::TextView>(),
            applying: editor.applying(),
            registry: editor.registry(),
        };
        if !buffer_render::retag(&target, &layout, paragraph_span(&layout, edited)) {
            editor.stats().note_refill();
            rebuild(editor);
            return;
        }
    }
    editor.view().text_applied();
    editor.verify_edit(report);
    editor.pump().rearm();
}

/// Writes the whole book again from the session and rebuilds the registry,
/// then refreshes the chrome. It is the interim form of a structural apply: it
/// costs O(book), so the bridge uses it only after a join, an abandoned user
/// action or a mismatch. Returns `false` when a layout cannot be built, in which
/// case the buffer is left as it was.
pub(super) fn rebuild(editor: &Rc<BookEditor>) -> bool {
    let layouts: Result<Vec<ChapterLayout>, _> = {
        let session = editor.session().borrow();
        let manuscript = session.manuscript();
        manuscript
            .chapters()
            .iter()
            .map(|chapter| manuscript.chapter_layout(chapter.id()))
            .collect()
    };
    let Ok(layouts) = layouts else {
        return false;
    };

    let buffer = editor.view().buffer();
    // The marks of the old registry are deleted before the new one is built.
    let stale: Vec<gtk::TextMark> = {
        let registry = editor.registry().borrow();
        registry
            .tally()
            .spans()
            .chapters()
            .filter_map(|(chapter, _)| registry.view(chapter).map(|view| view.start.clone()))
            .collect()
    };
    for mark in &stale {
        buffer.delete_mark(mark);
    }
    let tally = ChapterTally::from_manuscript(editor.session().borrow().manuscript());
    *editor.registry().borrow_mut() = ChapterRegistry::new(tally);

    let target = RenderTarget {
        view: editor.view().upcast_ref::<gtk::TextView>(),
        applying: editor.applying(),
        registry: editor.registry(),
    };
    buffer_render::fill(&target, &layouts);
    editor.view().buffer_applied();
    editor.refresh_chrome();
    true
}

/// Puts the caret at `caret` and scrolls it into view. Does nothing when the
/// registry cannot place it.
pub(super) fn place_caret(editor: &Rc<BookEditor>, caret: Position) {
    let offset = editor.registry().borrow().tally().spans().offset(caret);
    let Ok(offset) = offset else {
        return;
    };
    let buffer = editor.view().buffer();
    buffer.place_cursor(&buffer.iter_at_offset(gtk_offset(offset)));
    editor.surface().reveal_caret();
}
