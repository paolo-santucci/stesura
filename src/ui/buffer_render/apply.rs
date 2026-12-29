//! Applies a change report to the buffer under the applying guard (FR-11,
//! FR-12, FR-13, FR-37, FR-14; M6D-09).
//!
//! Two halves with one seam. [`plan`] is a pure function: from the chapter
//! lengths before an edit and the ordered [`SpanStep`]s of its report it
//! returns the [`WriteOp`]s to run on the buffer, in order, with every offset
//! in buffer scalars. It is tested without GTK. [`apply`] runs a plan on the
//! `GtkTextBuffer` with the applying guard set, moves the chapter start marks,
//! retags the chapters it wrote, restores the caret and reveals the place.
//!
//! A text report patches only the chapters it names. A structural report
//! applies the steps of `SpanMap::diff` (remove, insert, text), so a rename
//! rewrites nothing and a reorder rewrites only the chapters that moved; the
//! buffer is never refilled here. When the registry and the buffer disagree
//! the function returns [`RenderMismatch`] and the caller runs `verify_full`,
//! which refills.

use super::super::chapter_registry::{ChapterRegistry, ChapterView};
use super::super::format_tags::{
    tag_spans, BOLD, CENTRED, CHAPTER_GAP, FLUSH, INDENT, INDENT_NONE, ITALIC, KEPT_INLINE, LITRPG,
    LITRPG_END, LITRPG_FIRST, LITRPG_LAST, LITRPG_TOP, POETRY, RAGGED, RIGHT, SCENE_BREAK, STRIKE,
    UNDERLINE,
};
use super::{chapter_pieces, insert_pieces, Piece};
use gtk::prelude::*;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ops::Range;
use stesura_core::editing_session::{ChangeReport, ChapterChange, Place, SpanStep};
use stesura_core::manuscript::{ChapterLayout, Manuscript, Position};
use uuid::Uuid;

/// Name of the mark that the reveal scrolls to. One mark is reused so that a
/// scroll queued before the layout is validated still has a mark to follow.
const REVEAL_MARK: &str = "stesura-reveal";

/// Tags that follow the layout of a chapter and are therefore cleared and
/// applied again when a chapter is retagged.
const LAYOUT_TAGS: [&str; 19] = [
    CENTRED,
    RIGHT,
    RAGGED,
    INDENT_NONE,
    INDENT,
    FLUSH,
    POETRY,
    LITRPG,
    LITRPG_FIRST,
    LITRPG_TOP,
    LITRPG_LAST,
    LITRPG_END,
    SCENE_BREAK,
    KEPT_INLINE,
    CHAPTER_GAP,
    ITALIC,
    BOLD,
    UNDERLINE,
    STRIKE,
];

/// Tags of whole paragraphs: their range includes the separator the paragraph
/// owns.
const PARAGRAPH_TAGS: [&str; 13] = [
    INDENT_NONE,
    INDENT,
    FLUSH,
    CENTRED,
    RIGHT,
    RAGGED,
    POETRY,
    LITRPG,
    LITRPG_FIRST,
    LITRPG_TOP,
    LITRPG_LAST,
    LITRPG_END,
    SCENE_BREAK,
];

/// The registry and the buffer disagree, or the report does not fit them. The
/// caller reads the projection again (`verify_full`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct RenderMismatch;

/// Where the separator of a written chapter goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Separator {
    /// The chapter is the only one: no separator.
    None,
    /// The chapter follows another: `\n` then the text.
    Before,
    /// The chapter is first and another follows: the text then `\n`.
    After,
}

/// One write on the buffer. Offsets are Unicode scalars of the buffer at the
/// time the operation runs, so the operations run in order.
#[derive(Clone, Debug, PartialEq, Eq)]
enum WriteOp {
    /// Replace `range` of the buffer with `source` of the chapter's layout text.
    Replace {
        chapter: Uuid,
        range: Range<usize>,
        source: Range<usize>,
    },
    /// Delete `range`: the chapter's text and one separator.
    Remove { chapter: Uuid, range: Range<usize> },
    /// Insert the whole text of the chapter (`len` scalars) with its
    /// separator at `at`. `displaced` is the chapter that started at `at` and
    /// whose start mark must move behind the inserted text.
    Insert {
        chapter: Uuid,
        at: usize,
        len: usize,
        separator: Separator,
        displaced: Option<Uuid>,
    },
}

/// What one call of [`apply`] needs besides the buffer, the guard and the
/// registry.
pub(crate) struct ApplyRequest<'a> {
    /// The manuscript after the edit; the registry follows it.
    pub(crate) after: &'a Manuscript,
    /// The report of the edit.
    pub(crate) report: &'a ChangeReport,
    /// The layout of every chapter the edit wrote (text changed, inserted or
    /// moved) and of every chapter whose title changed.
    pub(crate) layouts: &'a [ChapterLayout],
    /// Where the caret goes afterwards, if the edit names one.
    pub(crate) caret: Option<Position>,
    /// The place to scroll into view afterwards.
    pub(crate) reveal: Option<Place>,
    /// The view to scroll; `None` skips the scroll.
    pub(crate) view: Option<&'a gtk::TextView>,
}

/// Scalars of the chapters in front of chapter number `index`, separators
/// included: the buffer offset where that chapter starts.
fn start_of(model: &[(Uuid, usize)], index: usize) -> usize {
    model[..index].iter().map(|(_, len)| len + 1).sum()
}

/// The write plan: the operations that turn a buffer holding the chapters
/// `before` (identity and scalar length, in book order, one separator between
/// neighbours) into the buffer the `steps` describe.
///
/// `layout_lens` holds the scalar length of the layout of each chapter the
/// caller can write. Every chapter the plan writes must have one, equal to the
/// length the steps leave, so a plan never writes text of the wrong size.
/// Changes to one chapter are folded: a lone change patches its range; several
/// changes replace the whole chapter at its first mention (their ranges name
/// coordinates of intermediate texts that the final layout does not hold), and
/// the later changes of that chapter write nothing.
///
/// Costs O(steps * chapters): the model of lengths is walked to find a start.
///
/// # Errors
/// [`RenderMismatch`] for a step that names an unknown or repeated chapter, a
/// range past a chapter, an insert past the end, or a written chapter with no
/// layout or a layout of another length. No operation is returned then.
fn plan(
    before: &[(Uuid, usize)],
    steps: &[SpanStep],
    layout_lens: &HashMap<Uuid, usize>,
) -> Result<Vec<WriteOp>, RenderMismatch> {
    let mut model: Vec<(Uuid, usize)> = before.to_vec();
    let mut ops: Vec<WriteOp> = Vec::new();
    // Chapters the plan writes whole or in part; each needs a layout.
    let mut written: Vec<Uuid> = Vec::new();
    // Chapters whose text steps were already folded into one operation.
    let mut text_done: Vec<Uuid> = Vec::new();

    for (position, step) in steps.iter().enumerate() {
        match step {
            SpanStep::Remove { chapter } => {
                let index = model
                    .iter()
                    .position(|(id, _)| id == chapter)
                    .ok_or(RenderMismatch)?;
                let start = start_of(&model, index);
                let len = model[index].1;
                // The first chapter takes the separator after it, the others
                // the one before; the only chapter has none.
                let range = if model.len() == 1 {
                    start..start + len
                } else if index == 0 {
                    start..start + len + 1
                } else {
                    start - 1..start + len
                };
                ops.push(WriteOp::Remove {
                    chapter: *chapter,
                    range,
                });
                model.remove(index);
            }
            SpanStep::Insert {
                chapter,
                index,
                len,
            } => {
                if *index > model.len() || model.iter().any(|(id, _)| id == chapter) {
                    return Err(RenderMismatch);
                }
                let (at, separator, displaced) = if model.is_empty() {
                    (0, Separator::None, None)
                } else if *index == 0 {
                    (0, Separator::After, Some(model[0].0))
                } else {
                    let end_of_previous = start_of(&model, *index - 1) + model[*index - 1].1;
                    (end_of_previous, Separator::Before, None)
                };
                ops.push(WriteOp::Insert {
                    chapter: *chapter,
                    at,
                    len: *len,
                    separator,
                    displaced,
                });
                model.insert(*index, (*chapter, *len));
                written.push(*chapter);
            }
            SpanStep::Text(first) => {
                if text_done.contains(&first.chapter) {
                    continue;
                }
                text_done.push(first.chapter);
                let index = model
                    .iter()
                    .position(|(id, _)| *id == first.chapter)
                    .ok_or(RenderMismatch)?;
                // Every change of this chapter, in order, from here on.
                let group: Vec<&ChapterChange> = steps[position..]
                    .iter()
                    .filter_map(|later| match later {
                        SpanStep::Text(change) if change.chapter == first.chapter => Some(change),
                        _ => None,
                    })
                    .collect();
                let start = start_of(&model, index);
                let len_before = model[index].1;
                let mut len = len_before;
                for change in &group {
                    if change.old.start > change.old.end || change.old.end > len {
                        return Err(RenderMismatch);
                    }
                    len = len - change.old.len() + change.new_len;
                }
                let (range, source) = if group.len() == 1 {
                    (
                        start + first.old.start..start + first.old.end,
                        first.old.start..first.old.start + first.new_len,
                    )
                } else {
                    (start..start + len_before, 0..len)
                };
                // Also when both are empty: an empty paragraph has only its look to
                // change, and the chapters of the operations get their tags again.
                ops.push(WriteOp::Replace {
                    chapter: first.chapter,
                    range,
                    source,
                });
                model[index].1 = len;
                written.push(first.chapter);
            }
        }
    }

    for chapter in &written {
        // A chapter written and removed later has nothing left to check.
        let Some((_, len)) = model.iter().find(|(id, _)| id == chapter) else {
            continue;
        };
        if layout_lens.get(chapter) != Some(len) {
            return Err(RenderMismatch);
        }
    }
    Ok(ops)
}

/// The tags of one chapter in buffer offsets. `start` is where the chapter
/// starts and `owned_end` the end of what it owns: its text and the separator
/// after it, if any. A paragraph tag spans the separator the paragraph owns;
/// every chapter but the first also carries the chapter gap on its first paragraph.
///
/// The gap tag on the first paragraph follows the tag description in
/// `format_tags` ("space above the first paragraph of a chapter"); the range
/// is not named by the layout.
fn tag_ranges(
    layout: &ChapterLayout,
    start: usize,
    owned_end: usize,
) -> Vec<(Range<usize>, &'static str)> {
    let mut ranges = Vec::new();
    for span in tag_spans(layout) {
        let end = if PARAGRAPH_TAGS.contains(&span.name) {
            (start + span.range.end + 1).min(owned_end)
        } else {
            start + span.range.end
        };
        ranges.push((start + span.range.start..end, span.name));
    }
    // The first chapter has no sheet above it, so it gets no gap (the same rule
    // as `chapter_tags` in the parent module).
    if let (Some(first), true) = (layout.blocks.first(), start > 0) {
        let end = (start + first.range.end + 1).min(owned_end);
        ranges.push((start + first.range.start..end, CHAPTER_GAP));
    }
    ranges
}

/// A buffer offset as the `i32` GTK takes.
fn gtk_offset(offset: usize) -> Result<i32, RenderMismatch> {
    i32::try_from(offset).map_err(|_| RenderMismatch)
}

/// Follows `request.report` in the buffer and the registry.
///
/// The applying `guard` is true while the buffer is written, so the edit
/// bridge ignores the signals of these writes; it is false again on every
/// return. The registry is borrowed shared to plan and verify and mutably only
/// to follow the report, and never while a signal could run.
///
/// A text report writes only the chapters it names. A structural report runs
/// the steps of `SpanMap::diff`. Afterwards the registry equals the book after
/// the edit, the written chapters are retagged, the caret is placed and the
/// place is scrolled into view.
///
/// # Errors
/// [`RenderMismatch`] when the registry and the buffer disagree before or
/// after the writes, or the report does not fit the registry. Before the
/// first write nothing is changed; after it the caller must run `verify_full`.
pub(crate) fn apply(
    buffer: &gtk::TextBuffer,
    guard: &Cell<bool>,
    registry: &RefCell<ChapterRegistry>,
    request: &ApplyRequest<'_>,
) -> Result<(), RenderMismatch> {
    let report = request.report;
    let layout_lens: HashMap<Uuid, usize> = request
        .layouts
        .iter()
        .map(|layout| (layout.chapter, layout.text.chars().count()))
        .collect();

    // Read phase. The shared borrow ends before the first write.
    let reg = registry.borrow();
    let spans = reg.tally().spans();
    let buffer_len = usize::try_from(buffer.char_count()).map_err(|_| RenderMismatch)?;
    if buffer_len != spans.len() {
        return Err(RenderMismatch);
    }
    let before: Vec<(Uuid, usize)> = spans.chapters().map(|(id, r)| (id, r.len())).collect();
    let steps: Vec<SpanStep> = if report.structure_changed {
        spans
            .diff(request.after, report)
            .map_err(|_| RenderMismatch)?
    } else {
        report
            .chapters
            .iter()
            .cloned()
            .map(SpanStep::Text)
            .collect()
    };
    let ops = plan(&before, &steps, &layout_lens)?;
    let mut removed_marks: Vec<(Uuid, gtk::TextMark)> = Vec::new();
    for op in &ops {
        match op {
            WriteOp::Replace { chapter, .. } if reg.view(*chapter).is_none() => {
                return Err(RenderMismatch);
            }
            WriteOp::Remove { chapter, .. } => {
                let view = reg.view(*chapter).ok_or(RenderMismatch)?;
                removed_marks.push((*chapter, view.start.clone()));
            }
            _ => {}
        }
    }
    drop(reg);

    guard.set(true);
    let written = write_ops(buffer, registry, request, &ops);
    let finished = match written {
        Ok(new_views) => finish(buffer, registry, request, &ops, new_views, &removed_marks),
        Err(mismatch) => Err(mismatch),
    };
    guard.set(false);
    finished
}

/// Runs `ops` on the buffer and moves the start marks they displace. Returns
/// the view state of the chapters that had none (new chapters), which the
/// registry takes once it follows the report.
fn write_ops(
    buffer: &gtk::TextBuffer,
    registry: &RefCell<ChapterRegistry>,
    request: &ApplyRequest<'_>,
    ops: &[WriteOp],
) -> Result<Vec<(Uuid, ChapterView)>, RenderMismatch> {
    let layouts = request.layouts;
    let mut new_views: Vec<(Uuid, ChapterView)> = Vec::new();
    for op in ops {
        match op {
            WriteOp::Replace {
                chapter,
                range,
                source,
            } => {
                let layout = layouts
                    .iter()
                    .find(|layout| layout.chapter == *chapter)
                    .ok_or(RenderMismatch)?;
                let pieces = chapter_pieces(layout, source.clone());
                let mut from = buffer.iter_at_offset(gtk_offset(range.start)?);
                let mut to = buffer.iter_at_offset(gtk_offset(range.end)?);
                buffer.delete(&mut from, &mut to);
                let mut at = buffer.iter_at_offset(gtk_offset(range.start)?);
                insert_pieces(buffer, request.view, &mut at, &pieces);
            }
            WriteOp::Remove { range, .. } => {
                let mut from = buffer.iter_at_offset(gtk_offset(range.start)?);
                let mut to = buffer.iter_at_offset(gtk_offset(range.end)?);
                buffer.delete(&mut from, &mut to);
            }
            WriteOp::Insert {
                chapter,
                at,
                len,
                separator,
                displaced,
            } => {
                let layout = layouts
                    .iter()
                    .find(|layout| layout.chapter == *chapter)
                    .ok_or(RenderMismatch)?;
                let mut pieces = chapter_pieces(layout, 0..*len);
                match separator {
                    Separator::None => {}
                    Separator::Before => pieces.insert(0, Piece::Text("\n".to_owned())),
                    Separator::After => pieces.push(Piece::Text("\n".to_owned())),
                }
                let mut iter = buffer.iter_at_offset(gtk_offset(*at)?);
                insert_pieces(buffer, request.view, &mut iter, &pieces);

                let start = if *separator == Separator::Before {
                    at + 1
                } else {
                    *at
                };
                let start_iter = buffer.iter_at_offset(gtk_offset(start)?);
                let known = new_views
                    .iter()
                    .find(|(id, _)| id == chapter)
                    .map(|(_, view)| view.start.clone())
                    .or_else(|| registry.borrow().view(*chapter).map(|v| v.start.clone()));
                match known {
                    Some(mark) => buffer.move_mark(&mark, &start_iter),
                    None => {
                        let mark = buffer.create_mark(None, &start_iter, true);
                        new_views.push((
                            *chapter,
                            ChapterView {
                                start: mark,
                                head: gtk::Label::new(layout.title.as_deref()),
                                title: layout.title.clone(),
                                kind: layout.kind,
                                alignment: layout.alignment,
                            },
                        ));
                    }
                }
                if let Some(next) = displaced {
                    let next_mark = new_views
                        .iter()
                        .find(|(id, _)| id == next)
                        .map(|(_, view)| view.start.clone())
                        .or_else(|| registry.borrow().view(*next).map(|v| v.start.clone()))
                        .ok_or(RenderMismatch)?;
                    let behind = buffer.iter_at_offset(gtk_offset(at + len + 1)?);
                    buffer.move_mark(&next_mark, &behind);
                }
            }
        }
    }
    Ok(new_views)
}

/// Makes the registry follow the report, then checks it against the buffer,
/// retags the written chapters and restores the caret and the scroll.
fn finish(
    buffer: &gtk::TextBuffer,
    registry: &RefCell<ChapterRegistry>,
    request: &ApplyRequest<'_>,
    ops: &[WriteOp],
    new_views: Vec<(Uuid, ChapterView)>,
    removed_marks: &[(Uuid, gtk::TextMark)],
) -> Result<(), RenderMismatch> {
    // Commit phase: the only mutable borrow, held while no buffer signal can
    // be emitted.
    let mut reg = registry.borrow_mut();
    reg.apply_report(request.after, request.report)
        .map_err(|_| RenderMismatch)?;
    for (chapter, view) in new_views {
        if reg.tally().spans().span(chapter).is_some() {
            reg.insert_view(chapter, view);
        } else {
            buffer.delete_mark(&view.start);
        }
    }
    for (chapter, mark) in removed_marks {
        if reg.view(*chapter).is_none() {
            buffer.delete_mark(mark);
        }
    }
    // A page that became one of another kind keeps its text and is set anew, as every
    // page is when the prose of the book stands elsewhere.
    let mut written: Vec<Uuid> = Vec::new();
    for layout in request.layouts {
        if let Some(view) = reg.view_mut(layout.chapter) {
            if view.kind != layout.kind || view.alignment != layout.alignment {
                view.kind = layout.kind;
                view.alignment = layout.alignment;
                written.push(layout.chapter);
            }
            if view.title != layout.title {
                view.title.clone_from(&layout.title);
                view.head.set_label(layout.title.as_deref().unwrap_or(""));
            }
        }
    }
    drop(reg);

    // Verify phase.
    let reg = registry.borrow();
    let spans = reg.tally().spans();
    let buffer_len = usize::try_from(buffer.char_count()).map_err(|_| RenderMismatch)?;
    if buffer_len != spans.len() {
        return Err(RenderMismatch);
    }
    for op in ops {
        match op {
            WriteOp::Replace { chapter, .. } | WriteOp::Insert { chapter, .. } => {
                if !written.contains(chapter) {
                    written.push(*chapter);
                }
            }
            WriteOp::Remove { .. } => {}
        }
    }
    // Another page may be the first now. The first has no gap above it and every
    // other has one, so look for the pages where that is no longer so.
    if request.report.structure_changed {
        let gap = buffer.tag_table().lookup(CHAPTER_GAP);
        let gap = gap.ok_or(RenderMismatch)?;
        for (chapter, span) in spans.chapters() {
            // An empty last page has no character to carry the gap.
            let has_paragraph = span.start < buffer_len;
            let has_gap = buffer.iter_at_offset(gtk_offset(span.start)?).has_tag(&gap);
            if has_paragraph && has_gap != (span.start > 0) && !written.contains(&chapter) {
                written.push(chapter);
            }
        }
    }
    // A structural edit can move any start; a text edit only those it wrote.
    let to_check: Vec<(Uuid, Range<usize>)> = if request.report.structure_changed {
        spans.chapters().collect()
    } else {
        let mut named = Vec::with_capacity(written.len());
        for chapter in &written {
            named.push((*chapter, spans.span(*chapter).ok_or(RenderMismatch)?));
        }
        named
    };
    for (chapter, span) in to_check {
        let view = reg.view(chapter).ok_or(RenderMismatch)?;
        let at = buffer.iter_at_mark(&view.start).offset();
        if usize::try_from(at) != Ok(span.start) {
            return Err(RenderMismatch);
        }
    }
    for chapter in &written {
        let layout = request
            .layouts
            .iter()
            .find(|layout| layout.chapter == *chapter)
            .ok_or(RenderMismatch)?;
        let span = spans.span(*chapter).ok_or(RenderMismatch)?;
        let owned_end = (span.end + 1).min(buffer_len);
        let from = buffer.iter_at_offset(gtk_offset(span.start)?);
        let to = buffer.iter_at_offset(gtk_offset(owned_end)?);
        for name in LAYOUT_TAGS {
            let tag = buffer.tag_table().lookup(name).ok_or(RenderMismatch)?;
            buffer.remove_tag(&tag, &from, &to);
        }
        for (range, name) in tag_ranges(layout, span.start, owned_end) {
            if range.is_empty() {
                continue;
            }
            let tag = buffer.tag_table().lookup(name).ok_or(RenderMismatch)?;
            let from = buffer.iter_at_offset(gtk_offset(range.start)?);
            let to = buffer.iter_at_offset(gtk_offset(range.end)?);
            buffer.apply_tag(&tag, &from, &to);
        }
    }

    if let Some(position) = request.caret {
        let offset = spans.offset(position).map_err(|_| RenderMismatch)?;
        buffer.place_cursor(&buffer.iter_at_offset(gtk_offset(offset)?));
    }
    if let (Some(place), Some(view)) = (&request.reveal, request.view) {
        let span = spans.span(place.chapter).ok_or(RenderMismatch)?;
        let iter = buffer.iter_at_offset(gtk_offset(span.start + place.range.start)?);
        let mark = match buffer.mark(REVEAL_MARK) {
            Some(mark) => {
                buffer.move_mark(&mark, &iter);
                mark
            }
            None => buffer.create_mark(Some(REVEAL_MARK), &iter, false),
        };
        view.scroll_to_mark(&mark, 0.1, false, 0.0, 0.0);
    }
    Ok(())
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use std::collections::HashMap;
    use stesura_core::editing_session::{EditingSession, SpanMap, StructuralRequest};
    use stesura_core::storage::Library;

    fn id(n: u128) -> Uuid {
        Uuid::from_u128(n)
    }

    fn text_step(chapter: Uuid, old: Range<usize>, new_len: usize) -> SpanStep {
        SpanStep::Text(ChapterChange {
            chapter,
            old,
            new_len,
        })
    }

    /// Runs `ops` on the chapters `before` joined by separators, taking
    /// replacement text from `texts`: the buffer a renderer would hold.
    fn simulate(before: &[(Uuid, &str)], ops: &[WriteOp], texts: &HashMap<Uuid, String>) -> String {
        let joined: Vec<&str> = before.iter().map(|(_, text)| *text).collect();
        let mut buffer: Vec<char> = joined.join("\n").chars().collect();
        for op in ops {
            match op {
                WriteOp::Replace {
                    chapter,
                    range,
                    source,
                } => {
                    let new: Vec<char> = texts[chapter].chars().collect();
                    buffer.splice(range.clone(), new[source.clone()].iter().copied());
                }
                WriteOp::Remove { range, .. } => {
                    buffer.drain(range.clone());
                }
                WriteOp::Insert {
                    chapter,
                    at,
                    separator,
                    ..
                } => {
                    let mut new: Vec<char> = texts[chapter].chars().collect();
                    match separator {
                        Separator::None => {}
                        Separator::Before => new.insert(0, '\n'),
                        Separator::After => new.push('\n'),
                    }
                    buffer.splice(*at..*at, new);
                }
            }
        }
        buffer.into_iter().collect()
    }

    fn lens(texts: &HashMap<Uuid, String>) -> HashMap<Uuid, usize> {
        texts
            .iter()
            .map(|(id, text)| (*id, text.chars().count()))
            .collect()
    }

    #[test]
    fn a_text_change_is_one_replace_at_the_chapter_start_plus_the_offset() {
        let before = [(id(1), 4), (id(2), 6), (id(3), 2)];
        let steps = [text_step(id(2), 3..5, 1)];
        let layout_lens = HashMap::from([(id(2), 5)]);
        let ops = plan(&before, &steps, &layout_lens).unwrap();
        assert_eq!(
            ops,
            [WriteOp::Replace {
                chapter: id(2),
                range: 8..10,
                source: 3..4,
            }]
        );
    }

    #[test]
    fn a_reorder_moves_one_chapter_and_the_length_is_the_projection_length() {
        let before = [(id(1), 4), (id(2), 6), (id(3), 2)];
        let steps = [
            SpanStep::Remove { chapter: id(3) },
            SpanStep::Insert {
                chapter: id(3),
                index: 0,
                len: 2,
            },
        ];
        let texts = HashMap::from([
            (id(1), "aaaa".to_owned()),
            (id(2), "bbbbbb".to_owned()),
            (id(3), "cc".to_owned()),
        ]);
        let ops = plan(&before, &steps, &lens(&texts)).unwrap();
        assert_eq!(
            ops,
            [
                WriteOp::Remove {
                    chapter: id(3),
                    range: 11..14,
                },
                WriteOp::Insert {
                    chapter: id(3),
                    at: 0,
                    len: 2,
                    separator: Separator::After,
                    displaced: Some(id(1)),
                },
            ]
        );
        let rendered = simulate(
            &[(id(1), "aaaa"), (id(2), "bbbbbb"), (id(3), "cc")],
            &ops,
            &texts,
        );
        assert_eq!(rendered, "cc\naaaa\nbbbbbb");
        assert_eq!(rendered.chars().count(), 4 + 1 + 6 + 1 + 2);
    }

    #[test]
    fn a_chapter_the_registry_does_not_hold_is_a_mismatch() {
        let before = [(id(1), 4)];
        let layout_lens = HashMap::from([(id(9), 1)]);
        assert_eq!(
            plan(&before, &[text_step(id(9), 0..0, 1)], &layout_lens),
            Err(RenderMismatch)
        );
        assert_eq!(
            plan(
                &before,
                &[SpanStep::Remove { chapter: id(9) }],
                &layout_lens
            ),
            Err(RenderMismatch)
        );
    }

    #[test]
    fn a_missing_or_wrong_layout_is_a_mismatch_before_any_write() {
        let before = [(id(1), 4), (id(2), 6)];
        let steps = [text_step(id(2), 0..1, 3)];
        assert_eq!(plan(&before, &steps, &HashMap::new()), Err(RenderMismatch));
        assert_eq!(
            plan(&before, &steps, &HashMap::from([(id(2), 9)])),
            Err(RenderMismatch)
        );
    }

    #[test]
    fn a_range_past_the_chapter_is_a_mismatch() {
        let before = [(id(1), 4)];
        let layout_lens = HashMap::from([(id(1), 5)]);
        assert_eq!(
            plan(&before, &[text_step(id(1), 3..6, 4)], &layout_lens),
            Err(RenderMismatch)
        );
    }

    #[test]
    fn undo_of_one_typed_scalar_touches_one_chapter_and_refills_nothing() {
        let before = [(id(1), 4), (id(2), 7), (id(3), 2)];
        let steps = [text_step(id(2), 3..4, 0)];
        let layout_lens = HashMap::from([(id(2), 6)]);
        let ops = plan(&before, &steps, &layout_lens).unwrap();
        assert_eq!(ops.len(), 1);
        let inserted = ops
            .iter()
            .filter(|op| matches!(op, WriteOp::Insert { .. }))
            .count();
        assert_eq!(inserted, 0, "no chapter is written again");
    }

    #[test]
    fn several_changes_of_one_chapter_become_one_whole_chapter_replace() {
        let before = [(id(1), 5), (id(2), 5)];
        let steps = [
            text_step(id(1), 1..2, 3),
            text_step(id(2), 0..1, 0),
            text_step(id(1), 0..0, 1),
        ];
        let texts = HashMap::from([(id(1), "QaXYZcde".to_owned()), (id(2), "cdef".to_owned())]);
        let ops = plan(&before, &steps, &lens(&texts)).unwrap();
        assert_eq!(
            ops,
            [
                WriteOp::Replace {
                    chapter: id(1),
                    range: 0..5,
                    source: 0..8,
                },
                WriteOp::Replace {
                    chapter: id(2),
                    range: 9..10,
                    source: 0..0,
                },
            ]
        );
        let rendered = simulate(&[(id(1), "abcde"), (id(2), "bcdef")], &ops, &texts);
        assert_eq!(rendered, "QaXYZcde\ncdef");
    }

    #[test]
    fn removing_the_first_or_the_only_chapter_deletes_the_right_separator() {
        let texts = HashMap::new();
        let first = plan(
            &[(id(1), 2), (id(2), 3)],
            &[SpanStep::Remove { chapter: id(1) }],
            &texts.clone(),
        )
        .unwrap();
        assert_eq!(
            first,
            [WriteOp::Remove {
                chapter: id(1),
                range: 0..3,
            }]
        );
        let only = plan(
            &[(id(1), 2)],
            &[SpanStep::Remove { chapter: id(1) }],
            &texts,
        )
        .unwrap();
        assert_eq!(
            only,
            [WriteOp::Remove {
                chapter: id(1),
                range: 0..2,
            }]
        );
    }

    /// A book with one chapter per entry of `prose`.
    struct Rig {
        _root: tempfile::TempDir,
        session: EditingSession,
        chapters: Vec<Uuid>,
    }

    fn rig(prose: &[&str]) -> Rig {
        let root = tempfile::tempdir().unwrap();
        let library = Library::open(root.path()).unwrap();
        let mut book = library.create("Book", "it-IT").unwrap();
        let first = book.manifest.chapters[0].id;
        library.save_chapter(&mut book, first, prose[0]).unwrap();
        for text in &prose[1..] {
            library.append_chapter(&mut book, None, text).unwrap();
        }
        let chapters = book.manifest.chapters.iter().map(|c| c.id).collect();
        let session = EditingSession::open(library, book.manifest.book.id).unwrap();
        Rig {
            _root: root,
            session,
            chapters,
        }
    }

    fn chapter_texts(rig: &Rig) -> Vec<(Uuid, String)> {
        rig.session
            .manuscript()
            .chapters()
            .iter()
            .map(|c| (c.id(), c.body().visible_text()))
            .collect()
    }

    /// Runs `request` on a session, plans the diff of its report and checks
    /// that the plan turns the old buffer into the new projection.
    fn plan_matches_projection(prose: &[&str], request: impl Fn(&[Uuid]) -> StructuralRequest) {
        let mut rig = rig(prose);
        let before_texts = chapter_texts(&rig);
        let before_map = SpanMap::from_manuscript(rig.session.manuscript());
        let step = rig
            .session
            .execute(request(&rig.chapters))
            .unwrap()
            .expect("the request changes the book");
        let after_texts = chapter_texts(&rig);
        let steps = before_map
            .diff(rig.session.manuscript(), &step.report)
            .unwrap();
        let before: Vec<(Uuid, usize)> = before_texts
            .iter()
            .map(|(id, text)| (*id, text.chars().count()))
            .collect();
        let texts: HashMap<Uuid, String> = after_texts.iter().cloned().collect();
        let ops = plan(&before, &steps, &lens(&texts)).unwrap();

        let old: Vec<(Uuid, &str)> = before_texts
            .iter()
            .map(|(id, t)| (*id, t.as_str()))
            .collect();
        let expected: Vec<&str> = after_texts.iter().map(|(_, t)| t.as_str()).collect();
        assert_eq!(simulate(&old, &ops, &texts), expected.join("\n"));
    }

    #[test]
    fn the_diff_of_a_reorder_a_delete_a_split_and_a_merge_renders_the_projection() {
        let prose = ["uno due tre", "", "quattro cinque"];
        plan_matches_projection(&prose, |c| StructuralRequest::Reorder {
            chapter: c[2],
            destination: 0,
        });
        plan_matches_projection(&prose, |c| StructuralRequest::Reorder {
            chapter: c[0],
            destination: 2,
        });
        plan_matches_projection(&prose, |c| StructuralRequest::Delete { chapter: c[1] });
        plan_matches_projection(&prose, |c| StructuralRequest::Delete { chapter: c[0] });
        plan_matches_projection(&prose, |c| StructuralRequest::Split {
            chapter: c[0],
            offset: 3,
        });
        plan_matches_projection(&prose, |c| StructuralRequest::Merge {
            retained: c[1],
            removed: c[2],
        });
        plan_matches_projection(&prose, |c| StructuralRequest::Rename {
            chapter: c[1],
            title: Some("Nuovo".to_owned()),
        });
    }

    #[test]
    fn a_rename_plans_no_write() {
        let mut rig = rig(&["uno", "due"]);
        let before_map = SpanMap::from_manuscript(rig.session.manuscript());
        let step = rig
            .session
            .execute(StructuralRequest::Rename {
                chapter: rig.chapters[0],
                title: Some("T".to_owned()),
            })
            .unwrap()
            .expect("the request changes the book");
        let steps = before_map
            .diff(rig.session.manuscript(), &step.report)
            .unwrap();
        let before = [(rig.chapters[0], 3), (rig.chapters[1], 3)];
        assert_eq!(plan(&before, &steps, &HashMap::new()).unwrap(), []);
    }

    /// The buffer, registry and guard of a book, filled the way the renderer
    /// fills them at open.
    struct Rendered {
        buffer: gtk::TextBuffer,
        guard: Cell<bool>,
        registry: RefCell<ChapterRegistry>,
    }

    fn render(manuscript: &Manuscript) -> Rendered {
        use crate::ui::chapter_registry::ChapterTally;
        use crate::ui::format_tags::{build_tag_table, TagMetrics};
        use crate::ui::page_theme::PageTheme;
        let table = build_tag_table(&PageTheme::paper(), TagMetrics::new(17.0, 1.0));
        let buffer = gtk::TextBuffer::new(Some(&table));
        let mut registry = ChapterRegistry::new(ChapterTally::from_manuscript(manuscript));
        for (index, chapter) in manuscript.chapters().iter().enumerate() {
            if index > 0 {
                let mut end = buffer.end_iter();
                buffer.insert(&mut end, "\n");
            }
            let mut end = buffer.end_iter();
            let mark = buffer.create_mark(None, &end, true);
            buffer.insert(&mut end, &chapter.body().visible_text());
            registry.insert_view(
                chapter.id(),
                ChapterView {
                    start: mark,
                    head: gtk::Label::new(None),
                    title: None,
                    kind: chapter.kind(),
                    alignment: Default::default(),
                },
            );
        }
        for (_, span) in registry.tally().spans().chapters().skip(1) {
            let from = buffer.iter_at_offset(span.start as i32);
            let mut to = from;
            to.forward_line();
            buffer.apply_tag_by_name(CHAPTER_GAP, &from, &to);
        }
        Rendered {
            buffer,
            guard: Cell::new(false),
            registry: RefCell::new(registry),
        }
    }

    fn buffer_text(buffer: &gtk::TextBuffer) -> String {
        buffer
            .text(&buffer.start_iter(), &buffer.end_iter(), true)
            .to_string()
    }

    fn projection(manuscript: &Manuscript) -> String {
        let texts: Vec<String> = manuscript
            .chapters()
            .iter()
            .map(|c| c.body().visible_text())
            .collect();
        texts.join("\n")
    }

    fn layouts(manuscript: &Manuscript) -> Vec<ChapterLayout> {
        manuscript
            .chapters()
            .iter()
            .map(|c| manuscript.chapter_layout(c.id()).unwrap())
            .collect()
    }

    /// Applies `report` after the session reached `manuscript` and checks the
    /// buffer, the registry and the marks against the projection.
    fn apply_and_check(
        rendered: &Rendered,
        manuscript: &Manuscript,
        report: &ChangeReport,
        caret: Option<Position>,
    ) {
        let layouts = layouts(manuscript);
        let request = ApplyRequest {
            after: manuscript,
            report,
            layouts: &layouts,
            caret,
            reveal: report.place(),
            view: None,
        };
        let result = apply(
            &rendered.buffer,
            &rendered.guard,
            &rendered.registry,
            &request,
        );
        assert_eq!(result, Ok(()));
        assert!(!rendered.guard.get(), "the guard is released");
        assert_eq!(buffer_text(&rendered.buffer), projection(manuscript));
        let registry = rendered.registry.borrow();
        assert_eq!(
            *registry.tally().spans(),
            SpanMap::from_manuscript(manuscript)
        );
        for (chapter, span) in registry.tally().spans().chapters() {
            let mark = &registry.view(chapter).expect("a view per chapter").start;
            assert_eq!(
                usize::try_from(rendered.buffer.iter_at_mark(mark).offset()),
                Ok(span.start)
            );
            // Between two sheets there is a gap, and above the first none.
            if span.start < projection(manuscript).chars().count() {
                let gap = rendered.buffer.tag_table().lookup(CHAPTER_GAP).unwrap();
                let at = rendered.buffer.iter_at_offset(span.start as i32);
                assert_eq!(at.has_tag(&gap), span.start > 0, "page at {}", span.start);
            }
        }
        if let Some(position) = caret {
            let offset = registry.tally().spans().offset(position).unwrap();
            assert_eq!(
                usize::try_from(rendered.buffer.cursor_position()),
                Ok(offset)
            );
        }
    }

    /// The GTK half of the apply tests. It is not a `#[test]`: GTK may be
    /// initialised on one thread only, so the single test of
    /// `buffer_render::tests` initialises it and calls this body.
    pub(crate) fn the_buffer_and_the_registry_follow_text_and_structural_reports() {
        use stesura_core::editing_session::{EditOutcome, EditSource, TextEdit};
        let mut rig = rig(&["uno due tre", "", "quattro cinque"]);
        let rendered = render(rig.session.manuscript());
        let [a, b, c] = [rig.chapters[0], rig.chapters[1], rig.chapters[2]];

        // Typing in the middle chapter, then its Undo: one chapter, no refill.
        let at = Position {
            chapter: b,
            offset: 0,
        };
        let edit = TextEdit {
            start: at,
            end: at,
            text: "x\u{301}y",
            source: EditSource::Typing,
        };
        let EditOutcome::Applied { report, .. } = rig.session.replace(edit).unwrap() else {
            panic!("the edit must apply");
        };
        apply_and_check(&rendered, rig.session.manuscript(), &report, None);
        let step = rig.session.undo().unwrap().expect("one step to undo");
        apply_and_check(
            &rendered,
            rig.session.manuscript(),
            &step.report,
            Some(step.caret),
        );
        assert_eq!(
            buffer_text(&rendered.buffer),
            "uno due tre\n\nquattro cinque"
        );

        // A reorder, a delete, a split, a merge and a rename.
        for request in [
            StructuralRequest::Reorder {
                chapter: c,
                destination: 0,
            },
            StructuralRequest::Delete { chapter: b },
            StructuralRequest::Split {
                chapter: a,
                offset: 3,
            },
            StructuralRequest::Rename {
                chapter: c,
                title: Some("Titolo".to_owned()),
            },
        ] {
            let step = rig.session.execute(request).unwrap().expect("a change");
            apply_and_check(
                &rendered,
                rig.session.manuscript(),
                &step.report,
                Some(step.caret),
            );
        }
        let title = rendered.registry.borrow().view(c).unwrap().head.label();
        assert_eq!(title, "Titolo");

        // Undo and Redo of the whole run.
        while rig.session.can_undo() {
            let step = rig.session.undo().unwrap().expect("a step");
            apply_and_check(
                &rendered,
                rig.session.manuscript(),
                &step.report,
                Some(step.caret),
            );
        }
        assert_eq!(
            buffer_text(&rendered.buffer),
            "uno due tre\n\nquattro cinque"
        );
        while rig.session.can_redo() {
            let step = rig.session.redo().unwrap().expect("a step");
            apply_and_check(
                &rendered,
                rig.session.manuscript(),
                &step.report,
                Some(step.caret),
            );
        }

        // Paragraph tags follow the chapter that was written.
        let first = rendered.buffer.iter_at_offset(0);
        assert!(!first.tags().is_empty(), "the first paragraph is tagged");
        // The first chapter has no sheet above it, so no gap (the sheet would float
        // below the top of the view).
        assert!(
            first
                .tags()
                .iter()
                .all(|tag| tag.name().as_deref() != Some(CHAPTER_GAP)),
            "the first chapter has no chapter gap"
        );

        // The buffer was changed behind the registry's back: a mismatch, and
        // nothing is written.
        let mut end = rendered.buffer.end_iter();
        rendered.buffer.insert(&mut end, "!");
        let before = buffer_text(&rendered.buffer);
        let layouts = layouts(rig.session.manuscript());
        let request = ApplyRequest {
            after: rig.session.manuscript(),
            report: &ChangeReport::default(),
            layouts: &layouts,
            caret: None,
            reveal: None,
            view: None,
        };
        assert_eq!(
            apply(
                &rendered.buffer,
                &rendered.guard,
                &rendered.registry,
                &request
            ),
            Err(RenderMismatch)
        );
        assert_eq!(buffer_text(&rendered.buffer), before);
        assert!(!rendered.guard.get());
    }
}
