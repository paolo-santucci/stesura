//! Chronological history of text and structural groups.
//!
//! The history owns no storage and reads no clock: the session passes in the
//! time of every edit (see [`super::grouping`]) and applies the steps this
//! module hands back. It keeps at most [`CLOSED_GROUP_LIMIT`] closed groups
//! plus one open group (M5D-04, FR-02). The limit counts groups, not
//! keystrokes, and replaces the old count of edits (OQ-M5-02).
//!
//! Text states are whole [`Manuscript`] values. They are cheap because a
//! manuscript is a vector of `Arc` chapters: a group only allocates the
//! chapters it touched, and the other chapters stay shared by pointer with
//! every other state. [`History::adopt_saved`] relies on the same identity to
//! write the section identifiers of a flush into every stored state (M5D-06).
//!
//! Invariant: while a group is open, `cursor == closed.len()`. Any new group
//! discards the redo branch first (EC-17), so the open group is always the
//! newest thing in the history.

use super::change_report::{ChangeReport, NoteSubject, Place};
use super::grouping::{decide, ends_word, Decision, EditIntent, EditShape, GroupKind, OpenGroup};
use super::user_action::UserActionEnd;
use crate::manuscript::{ChapterChange, Manuscript, Position};
use crate::storage::StructuralCommand;
use crate::{Error, Result};
use std::collections::VecDeque;
use std::time::Duration;

/// Most closed groups the history keeps; closing one more evicts the oldest.
pub(super) const CLOSED_GROUP_LIMIT: usize = 50;

/// One reversible step of an entry.
pub(super) enum Step {
    /// A text change held as the whole manuscript before and after it.
    Text {
        before: Manuscript,
        after: Manuscript,
    },
    /// A structural change on the durable book.
    Structure(Box<StructuralCommand>),
}

/// One Undo step: every step of a group, in application order.
pub(super) struct Entry {
    steps: Vec<Step>,
    caret_before: Position,
    caret_after: Position,
    /// Forward changes in application order, each range in the coordinates
    /// left by the previous change.
    changes: Vec<ChapterChange>,
    /// The note the entry edited; its carets are then offsets in that note.
    note: Option<NoteSubject>,
    kind: GroupKind,
    last_edit_at: Duration,
    ends_word: bool,
    /// The words the entry brought into the story or took out of it without
    /// writing them; see `EditingSession::carried_words`.
    carried: i64,
}

/// What the session recorded for one text edit.
pub(super) struct TextRecord {
    pub before: Manuscript,
    pub after: Manuscript,
    pub caret_before: Position,
    pub caret_after: Position,
    pub changes: Vec<ChapterChange>,
    /// The note edited, when the edit was not in the manuscript.
    pub note: Option<NoteSubject>,
}

/// The entry to apply for an Undo or a Redo, with what the view needs.
pub(super) struct Replay<'a> {
    /// Steps in application order. Undo reverts them last to first; Redo
    /// applies them first to last.
    pub steps: &'a [Step],
    /// Caret before the group's first edit (Undo) or after its last (Redo).
    pub caret: Position,
    /// Where to reveal the result; `None` when no chapter text changed.
    pub place: Option<Place>,
    /// Inverse of the forward changes for Undo, the forward changes for Redo.
    pub report: ChangeReport,
    /// The note the entry edited, if any.
    pub note: Option<NoteSubject>,
    /// The words this replay carries into the story, negative for out of it.
    /// Zero for an entry with a structural step.
    pub carried: i64,
}

/// One text edit that an open user action holds back from the history: the
/// owned parts of its [`EditShape`] and the record of what it did.
struct DeferredEdit {
    intent: EditIntent,
    start: Position,
    at: Duration,
    replacement: String,
    deleted_scalars: usize,
    selection_non_empty: bool,
    record: TextRecord,
}

/// What an abandoned user action hands back to the session.
pub(super) struct Abandoned {
    /// The text as it was when the action began.
    pub before: Manuscript,
    /// The inverse of every edit the action recorded, in replay order.
    pub report: ChangeReport,
}

/// Closed groups, the open group and the Undo cursor.
#[derive(Default)]
pub(super) struct History {
    closed: VecDeque<Entry>,
    open: Option<Entry>,
    /// Number of closed groups that are applied. The groups from here to the
    /// end can be redone.
    cursor: usize,
    /// Nesting depth of user actions; edits are held back while it is above
    /// zero (M6D-06).
    action_depth: usize,
    /// Edits recorded since the last fold of the current user action, in
    /// order. Always empty while `action_depth` is zero.
    deferred: Vec<DeferredEdit>,
}

impl Entry {
    /// The shape the grouping rule compares the next edit against.
    fn open_shape(&self) -> OpenGroup {
        OpenGroup {
            kind: self.kind,
            caret: self.caret_after,
            last_edit_at: self.last_edit_at,
            ends_word: self.ends_word,
        }
    }

    /// The forward report: structural when any step is a structural command.
    fn forward_report(&self) -> ChangeReport {
        let has_structure = self
            .steps
            .iter()
            .any(|step| matches!(step, Step::Structure(_)));
        ChangeReport {
            chapters: self.changes.clone(),
            structure_changed: has_structure,
        }
    }
}

/// Folds `next`, a change in the coordinates left by the changes already in
/// `changes`, into the last of them when both touch the same chapter and
/// `next` overlaps or abuts the text the last change left. A typing or
/// deletion run then reports one range, so Undo reveals the whole run.
/// Otherwise `next` is appended.
///
/// The merged change replaces, in the original text, what the pair replaced
/// together: the region `lo..hi` of the middle text covers the text the
/// first change left and the range the second removed.
fn push_change(changes: &mut Vec<ChapterChange>, next: ChapterChange) {
    let Some(last) = changes.last_mut() else {
        changes.push(next);
        return;
    };
    let left_end = last.old.start + last.new_len;
    let touches = last.chapter == next.chapter
        && next.old.start <= left_end
        && next.old.end >= last.old.start;
    if !touches {
        changes.push(next);
        return;
    }
    let lo = last.old.start.min(next.old.start);
    let hi = left_end.max(next.old.end);
    last.old = lo..last.old.end + (hi - left_end);
    last.new_len = (hi - lo) - next.old.len() + next.new_len;
}

impl History {
    /// Number of closed groups, at most [`CLOSED_GROUP_LIMIT`]. The open group
    /// does not count until it closes.
    #[cfg(test)]
    pub(super) fn closed_len(&self) -> usize {
        self.closed.len()
    }

    /// Whether an Undo would do something: a group is open or an applied
    /// closed group exists. Independent of any storage state (FR-24).
    pub(super) fn can_undo(&self) -> bool {
        self.open.is_some() || self.cursor > 0 || !self.deferred.is_empty()
    }

    /// Whether a Redo would do something: an Undo left a group to replay.
    pub(super) fn can_redo(&self) -> bool {
        self.cursor < self.closed.len()
    }

    /// Whether a group is open and can still grow.
    #[cfg(test)]
    pub(super) fn has_open_group(&self) -> bool {
        self.open.is_some()
    }

    /// Records one text edit: it extends the open group when the grouping
    /// rule says so, and otherwise closes it and opens a new group from this
    /// edit. Opening a group discards the redo branch (EC-17).
    ///
    /// An extended group keeps the manuscript from before its first edit and
    /// takes `record.after` as its end state. `shape.at` is the time of this
    /// edit on the timeline of the previous ones.
    ///
    /// Inside a user action the edit is held back instead, and
    /// [`History::end_action`] decides what becomes of the held edits
    /// (M6D-06). The edit has already changed the live text.
    pub(super) fn record_text(&mut self, shape: &EditShape<'_>, record: TextRecord) {
        if self.action_depth > 0 {
            self.deferred.push(DeferredEdit {
                intent: shape.intent,
                start: shape.start,
                at: shape.at,
                replacement: shape.replacement.to_owned(),
                deleted_scalars: shape.deleted_scalars,
                selection_non_empty: shape.selection_non_empty,
                record,
            });
            return;
        }
        self.record_text_now(shape, record);
    }

    /// The grouping path of [`History::record_text`], outside any action.
    fn record_text_now(&mut self, shape: &EditShape<'_>, record: TextRecord) {
        if let Some(open) = &mut self.open {
            if decide(&open.open_shape(), shape) == Decision::Extend {
                if let Some(Step::Text { after, .. }) = open.steps.first_mut() {
                    *after = record.after;
                }
                for change in record.changes {
                    push_change(&mut open.changes, change);
                }
                open.caret_after = record.caret_after;
                open.last_edit_at = shape.at;
                open.ends_word = ends_word(shape.replacement);
                return;
            }
        }
        self.close_open_group();
        self.closed.truncate(self.cursor);
        let mut changes = Vec::with_capacity(record.changes.len());
        for change in record.changes {
            push_change(&mut changes, change);
        }
        self.open = Some(Entry {
            steps: vec![Step::Text {
                before: record.before,
                after: record.after,
            }],
            caret_before: record.caret_before,
            caret_after: record.caret_after,
            changes,
            note: record.note,
            kind: shape.group_kind(),
            last_edit_at: shape.at,
            ends_word: ends_word(shape.replacement),
            carried: 0,
        });
    }

    /// Records a finished group of one or more steps as a single closed
    /// entry that nothing joins: a structural command, a composite action or
    /// a projected batch. It closes the open group first (FR-05) and
    /// discards the redo branch.
    pub(super) fn record_group(
        &mut self,
        steps: Vec<Step>,
        caret_before: Position,
        caret_after: Position,
        changes: Vec<ChapterChange>,
        at: Duration,
    ) {
        self.close_group();
        self.closed.truncate(self.cursor);
        self.closed.push_back(Entry {
            steps,
            caret_before,
            caret_after,
            changes,
            note: None,
            kind: GroupKind::Single,
            last_edit_at: at,
            ends_word: false,
            carried: 0,
        });
        self.evict_oldest_beyond_limit();
        self.cursor = self.closed.len();
    }

    /// Puts `after` in place of the end state of the latest entry, when that
    /// entry is one text step that ended exactly in `live` and nothing has been
    /// undone since. Returns whether it did.
    ///
    /// It lets an edit complete the one before it, as the reminder typed right
    /// after a placeholder was inserted does: one Undo removes both.
    pub(super) fn amend_latest(&mut self, live: &Manuscript, after: &Manuscript) -> bool {
        if self.open.is_some() || !self.deferred.is_empty() || self.cursor != self.closed.len() {
            return false;
        }
        let Some(entry) = self.closed.back_mut() else {
            return false;
        };
        let [Step::Text { after: end, .. }] = entry.steps.as_mut_slice() else {
            return false;
        };
        if !end.shares(live) {
            return false;
        }
        *end = after.clone();
        true
    }

    /// Notes that the text entry just closed carried `words` into the story.
    pub(super) fn carry_latest(&mut self, words: i64) {
        if let Some(entry) = self.closed.back_mut() {
            entry.carried = words;
        }
    }

    /// Starts a user action, or nests inside the one that is running. The
    /// open group stays open: a single-edit action must still join it.
    pub(super) fn begin_action(&mut self) {
        self.action_depth += 1;
    }

    /// Ends one level of a user action. Only the outermost end acts.
    ///
    /// `Commit` folds the held edits: none leave the history alone, one is
    /// recorded by the unchanged grouping rule, and two or more become one
    /// closed entry that nothing joins. `Abandon` drops the held edits,
    /// discards the redo branch they would have discarded, and returns what
    /// the session needs to restore the text; with nothing held it returns
    /// `None` and keeps the redo branch.
    ///
    /// # Errors
    /// [`Error::InvalidStructuralEdit`] when no action is running; nothing
    /// changes.
    pub(super) fn end_action(&mut self, end: UserActionEnd) -> Result<Option<Abandoned>> {
        if self.action_depth == 0 {
            return Err(Error::InvalidStructuralEdit);
        }
        self.action_depth -= 1;
        if self.action_depth > 0 {
            return Ok(None);
        }
        match end {
            UserActionEnd::Commit => {
                self.fold_deferred();
                Ok(None)
            }
            UserActionEnd::Abandon => Ok(self.abandon_deferred()),
        }
    }

    /// Drops the held edits and returns their inverse; `None` when none are
    /// held. Recording them would have discarded the redo branch, so it goes.
    fn abandon_deferred(&mut self) -> Option<Abandoned> {
        let edits = std::mem::take(&mut self.deferred);
        let first = edits.first()?;
        let before = first.record.before.clone();
        let mut chapters = Vec::new();
        for edit in edits {
            chapters.extend(edit.record.changes);
        }
        self.closed.truncate(self.cursor);
        let report = ChangeReport {
            chapters,
            structure_changed: false,
        }
        .invert();
        Some(Abandoned { before, report })
    }

    /// Turns the held edits into history: nothing, one ordinary edit, or one
    /// closed entry for two or more. The action keeps running, so edits after
    /// a structural call start a new fold.
    fn fold_deferred(&mut self) {
        let mut edits = std::mem::take(&mut self.deferred);
        if edits.len() <= 1 {
            let Some(edit) = edits.pop() else {
                return;
            };
            let shape = EditShape {
                intent: edit.intent,
                start: edit.start,
                at: edit.at,
                replacement: &edit.replacement,
                deleted_scalars: edit.deleted_scalars,
                selection_non_empty: edit.selection_non_empty,
            };
            self.record_text_now(&shape, edit.record);
            return;
        }
        let at = edits[edits.len() - 1].at;
        let caret_before = edits[0].record.caret_before;
        let caret_after = edits[edits.len() - 1].record.caret_after;
        let before = edits[0].record.before.clone();
        let after = edits[edits.len() - 1].record.after.clone();
        // Every change is in the coordinates the previous one left, so the
        // concatenation in order replays the whole action.
        let mut changes = Vec::new();
        for edit in edits {
            for change in edit.record.changes {
                push_change(&mut changes, change);
            }
        }
        self.record_group(
            vec![Step::Text { before, after }],
            caret_before,
            caret_after,
            changes,
            at,
        );
    }

    /// Closes the open group, if any, after folding the edits a user action
    /// still holds, so a structural call, Undo or Redo never sees them
    /// pending. Idempotent, and it never creates an empty entry.
    pub(super) fn close_group(&mut self) {
        self.fold_deferred();
        self.close_open_group();
    }

    /// Closes the open group, if any. The 51st closed group evicts the oldest
    /// one, which releases the chapter allocations only that group held
    /// (M5D-04).
    fn close_open_group(&mut self) {
        let Some(entry) = self.open.take() else {
            return;
        };
        self.closed.push_back(entry);
        self.evict_oldest_beyond_limit();
        self.cursor = self.closed.len();
    }

    fn evict_oldest_beyond_limit(&mut self) {
        if self.closed.len() > CLOSED_GROUP_LIMIT {
            self.closed.pop_front();
        }
    }

    /// Steps back over the latest applied group, closing the open group
    /// first, and returns what to revert; `None` at the oldest end. The
    /// cursor moves here, before the caller reverts the steps.
    ///
    /// The caret is the one before the group's first edit; the report is the
    /// inverse of the forward changes.
    pub(super) fn undo(&mut self) -> Option<Replay<'_>> {
        self.close_group();
        if self.cursor == 0 {
            return None;
        }
        self.cursor -= 1;
        let entry = &self.closed[self.cursor];
        let report = entry.forward_report().invert();
        Some(Replay {
            steps: &entry.steps,
            caret: entry.caret_before,
            place: report.place(),
            report,
            note: entry.note,
            carried: -entry.carried,
        })
    }

    /// Steps forward over the next group left by an Undo and returns what to
    /// apply; `None` at the newest end. The caret is the one after the
    /// group's last edit; the report is the forward changes.
    pub(super) fn redo(&mut self) -> Option<Replay<'_>> {
        self.close_group();
        let entry = self.closed.get(self.cursor)?;
        self.cursor += 1;
        let report = entry.forward_report();
        Some(Replay {
            steps: &entry.steps,
            caret: entry.caret_after,
            place: report.place(),
            report,
            note: entry.note,
            carried: entry.carried,
        })
    }

    /// Gives every stored text state what a save of `sent` added to it, as
    /// `saved` holds it (M5D-06, FR-22); see [`Manuscript::adopt_saved`]. A second
    /// call finds nothing left to replace.
    pub(super) fn adopt_saved(&mut self, sent: &Manuscript, saved: &Manuscript) {
        for entry in self.closed.iter_mut().chain(self.open.iter_mut()) {
            for step in &mut entry.steps {
                if let Step::Text { before, after } = step {
                    before.adopt_saved(sent, saved);
                    after.adopt_saved(sent, saved);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::model::ChapterDocument;
    use crate::manuscript::Manuscript;
    use crate::markdown::parse_chapter;
    use std::collections::HashSet;
    use std::sync::{Arc, Weak};
    use uuid::Uuid;

    fn chapter(number: u128, text: &str) -> ChapterDocument {
        let mut chapter = parse_chapter(Uuid::from_u128(number), None, "");
        chapter.replace(0..0, text).unwrap();
        chapter
    }

    fn fixture(chapters: usize) -> Manuscript {
        Manuscript::new(
            (0..chapters)
                .map(|index| chapter(index as u128 + 1, "seed"))
                .collect(),
        )
        .unwrap()
    }

    fn ms(value: u64) -> Duration {
        Duration::from_millis(value)
    }

    fn at(chapter: usize, offset: usize) -> Position {
        Position {
            chapter: Uuid::from_u128(chapter as u128 + 1),
            offset,
        }
    }

    /// Types `text` into chapter `chapter` at `offset` at time `time_ms`.
    fn type_text(
        history: &mut History,
        live: &mut Manuscript,
        chapter: usize,
        offset: usize,
        text: &str,
        time_ms: u64,
    ) {
        let start = at(chapter, offset);
        let before = live.clone();
        let outcome = live.replace(start, start, text).unwrap();
        let shape = EditShape {
            intent: super::super::grouping::EditIntent::Typing,
            start,
            at: ms(time_ms),
            replacement: text,
            deleted_scalars: 0,
            selection_non_empty: false,
        };
        history.record_text(
            &shape,
            TextRecord {
                note: None,
                before,
                after: live.clone(),
                caret_before: start,
                caret_after: outcome.caret,
                changes: outcome.changes,
            },
        );
    }

    /// Deletes one scalar at `offset` with the Backspace intent.
    fn backspace(history: &mut History, live: &mut Manuscript, offset: usize, time_ms: u64) {
        let start = at(0, offset);
        let end = at(0, offset + 1);
        let before = live.clone();
        let outcome = live.replace(start, end, "").unwrap();
        let shape = EditShape {
            intent: super::super::grouping::EditIntent::Backspace,
            start,
            at: ms(time_ms),
            replacement: "",
            deleted_scalars: 1,
            selection_non_empty: false,
        };
        history.record_text(
            &shape,
            TextRecord {
                note: None,
                before,
                after: live.clone(),
                caret_before: end,
                caret_after: start,
                changes: outcome.changes,
            },
        );
    }

    fn undo_count(history: &mut History) -> usize {
        let mut count = 0;
        while history.undo().is_some() {
            count += 1;
        }
        count
    }

    /// The text of the first chapter in the first step of a replay.
    fn first_chapter_text(replay: &Replay<'_>, use_before: bool) -> String {
        let Step::Text { before, after } = &replay.steps[0] else {
            panic!("expected a text step");
        };
        let manuscript = if use_before { before } else { after };
        manuscript.project().text
    }

    #[test]
    fn fifty_groups_undo_then_none() {
        let mut history = History::default();
        let mut live = fixture(1);
        for index in 0..50 {
            type_text(
                &mut history,
                &mut live,
                0,
                4 + index,
                "x",
                index as u64 * 1000,
            );
        }
        assert_eq!(undo_count(&mut history), 50);
        assert!(history.undo().is_none());
    }

    #[test]
    fn closing_the_fifty_first_group_evicts_the_oldest() {
        let mut history = History::default();
        let mut live = fixture(1);
        for index in 0..51 {
            type_text(
                &mut history,
                &mut live,
                0,
                4 + index,
                "x",
                index as u64 * 1000,
            );
        }
        assert!(history.has_open_group());
        history.close_group();
        assert_eq!(history.closed_len(), CLOSED_GROUP_LIMIT);
        let mut last_caret = None;
        while let Some(replay) = history.undo() {
            last_caret = Some(replay.caret);
        }
        // The oldest group (caret 4) is gone; the oldest kept one starts at 5.
        assert_eq!(last_caret, Some(at(0, 5)));
    }

    #[test]
    fn limit_counts_groups_not_keystrokes() {
        let mut history = History::default();
        let mut live = fixture(1);
        let mut offset = 4;
        for group in 0..40 {
            for key in 0..12 {
                let time = group * 5000 + key * 50;
                type_text(&mut history, &mut live, 0, offset, "x", time);
                offset += 1;
            }
        }
        assert_eq!(undo_count(&mut history), 40);
    }

    #[test]
    fn quick_typing_splits_after_the_space() {
        let mut history = History::default();
        let mut live = fixture(1);
        for (index, key) in ["a", "b", " ", "c", "d"].into_iter().enumerate() {
            type_text(
                &mut history,
                &mut live,
                0,
                4 + index,
                key,
                index as u64 * 100,
            );
        }
        let replay = history.undo().unwrap();
        assert_eq!(replay.caret, at(0, 7));
        assert_eq!(first_chapter_text(&replay, false), "seedab cd");
        assert_eq!(first_chapter_text(&replay, true), "seedab ");
        let replay = history.undo().unwrap();
        assert_eq!(replay.caret, at(0, 4));
        assert_eq!(first_chapter_text(&replay, true), "seed");
        assert!(history.undo().is_none());
    }

    #[test]
    fn undo_closes_the_open_group_and_reports_caret_and_place() {
        let mut history = History::default();
        let mut live = fixture(1);
        type_text(&mut history, &mut live, 0, 4, "é", 0);
        type_text(&mut history, &mut live, 0, 5, "😀", 100);
        assert!(history.has_open_group());
        assert!(history.can_undo());
        let replay = history.undo().unwrap();
        assert_eq!(replay.caret, at(0, 4));
        let place = replay.place.unwrap();
        assert_eq!(place.chapter, Uuid::from_u128(1));
        assert_eq!(place.range, 4..4);
        assert!(!replay.report.structure_changed);
        assert_eq!(
            replay.report.chapters,
            [ChapterChange {
                chapter: Uuid::from_u128(1),
                old: 4..6,
                new_len: 0
            }]
        );
        assert!(!history.has_open_group());
        assert!(history.can_redo());
    }

    #[test]
    fn redo_replays_the_forward_report_and_end_caret() {
        let mut history = History::default();
        let mut live = fixture(1);
        type_text(&mut history, &mut live, 0, 4, "ab", 0);
        assert!(history.undo().is_some());
        let replay = history.redo().unwrap();
        assert_eq!(replay.caret, at(0, 6));
        assert_eq!(replay.place.as_ref().unwrap().range, 4..6);
        assert_eq!(first_chapter_text(&replay, false), "seedab");
        assert!(history.redo().is_none());
    }

    #[test]
    fn backspace_run_is_one_group_with_one_merged_change() {
        let mut history = History::default();
        let mut live = fixture(1);
        backspace(&mut history, &mut live, 3, 0);
        backspace(&mut history, &mut live, 2, 100);
        let replay = history.undo().unwrap();
        assert_eq!(
            replay.report.chapters,
            [ChapterChange {
                chapter: Uuid::from_u128(1),
                old: 2..2,
                new_len: 2
            }]
        );
        assert_eq!(replay.caret, at(0, 4));
        assert!(history.undo().is_none());
    }

    #[test]
    fn empty_history_and_both_ends_return_none_without_moving() {
        let mut history = History::default();
        assert!(history.undo().is_none());
        assert!(history.redo().is_none());
        assert!(!history.can_undo() && !history.can_redo());
        let mut live = fixture(1);
        type_text(&mut history, &mut live, 0, 4, "a", 0);
        assert!(history.redo().is_none());
        assert!(history.undo().is_some());
        assert!(history.undo().is_none());
        assert!(history.redo().is_some());
        assert!(history.redo().is_none());
    }

    #[test]
    fn new_group_after_undo_truncates_redo() {
        let mut history = History::default();
        let mut live = fixture(1);
        for index in 0..3 {
            type_text(
                &mut history,
                &mut live,
                0,
                4 + index,
                "x",
                index as u64 * 1000,
            );
        }
        assert!(history.undo().is_some());
        assert!(history.undo().is_some());
        type_text(&mut history, &mut live, 0, 4, "y", 10_000);
        assert!(!history.can_redo());
        assert!(history.redo().is_none());
        assert_eq!(undo_count(&mut history), 2);
    }

    #[test]
    fn close_group_is_idempotent_and_never_creates_an_empty_entry() {
        let mut history = History::default();
        history.close_group();
        assert_eq!(history.closed_len(), 0);
        let mut live = fixture(1);
        type_text(&mut history, &mut live, 0, 4, "a", 0);
        history.close_group();
        history.close_group();
        assert_eq!(history.closed_len(), 1);
    }

    #[test]
    fn record_group_closes_the_open_group_and_is_one_entry() {
        let mut history = History::default();
        let mut live = fixture(1);
        type_text(&mut history, &mut live, 0, 4, "a", 0);
        let before = live.clone();
        let start = at(0, 0);
        let outcome = live.replace(start, start, "Z").unwrap();
        history.record_group(
            vec![Step::Text {
                before,
                after: live.clone(),
            }],
            start,
            outcome.caret,
            outcome.changes,
            ms(50),
        );
        assert!(!history.has_open_group());
        assert_eq!(history.closed_len(), 2);
        // A later edit may not join the structural group, however close.
        type_text(&mut history, &mut live, 0, 5, "b", 60);
        assert_eq!(undo_count(&mut history), 3);
    }

    #[test]
    fn eviction_releases_chapters_held_only_by_the_oldest_group() {
        let mut history = History::default();
        let mut live = fixture(60);
        let original: Weak<ChapterDocument> = Arc::downgrade(&live.chapters()[0]);
        let shared: Weak<ChapterDocument> = Arc::downgrade(&live.chapters()[59]);
        for index in 0..51 {
            type_text(&mut history, &mut live, index, 4, "x", index as u64 * 1000);
        }
        assert!(original.upgrade().is_some());
        history.close_group();
        assert!(original.upgrade().is_none());
        assert!(shared.upgrade().is_some());
    }

    /// Every chapter allocation held by any stored state.
    fn allocations(history: &History) -> HashSet<*const ChapterDocument> {
        let mut pointers = HashSet::new();
        for entry in history.closed.iter().chain(history.open.iter()) {
            for step in &entry.steps {
                if let Step::Text { before, after } = step {
                    for manuscript in [before, after] {
                        for chapter in manuscript.chapters() {
                            pointers.insert(Arc::as_ptr(chapter));
                        }
                    }
                }
            }
        }
        pointers
    }

    #[test]
    fn fifty_groups_over_a_hundred_chapters_share_untouched_chapters() {
        let mut history = History::default();
        let mut live = fixture(100);
        for index in 0..50 {
            type_text(&mut history, &mut live, index, 4, "x", index as u64 * 1000);
        }
        history.close_group();
        // 100 original chapters, plus one new allocation per group.
        assert_eq!(allocations(&history).len(), 150);
        let first = &history.closed[0];
        let last = &history.closed[49];
        let (
            Step::Text {
                before: first_before,
                ..
            },
            Step::Text {
                after: last_after, ..
            },
        ) = (&first.steps[0], &last.steps[0])
        else {
            panic!("expected text steps");
        };
        assert!(Arc::ptr_eq(
            &first_before.chapters()[99],
            &last_after.chapters()[99]
        ));
    }

    #[test]
    fn a_save_replaces_every_state_that_shares_the_chapter() {
        let mut history = History::default();
        let mut live = fixture(3);
        let sent = live.clone();
        let from = Arc::clone(&live.chapters()[0]);
        let unrelated = Arc::clone(&live.chapters()[1]);
        type_text(&mut history, &mut live, 1, 4, "x", 0);
        type_text(&mut history, &mut live, 2, 4, "y", 5000);
        let mut saved = (*from).clone();
        saved.replace(0..0, "S").unwrap();
        let to = Arc::new(saved);
        let mut persisted = sent.clone();
        persisted.replace_shared(&from, &to);
        history.adopt_saved(&sent, &persisted);
        history.adopt_saved(&sent, &persisted);
        let mut states = 0;
        for entry in history.closed.iter().chain(history.open.iter()) {
            for step in &entry.steps {
                let Step::Text { before, after } = step else {
                    continue;
                };
                for manuscript in [before, after] {
                    states += 1;
                    assert!(Arc::ptr_eq(&manuscript.chapters()[0], &to));
                }
            }
        }
        assert_eq!(states, 4);
        let Step::Text { before, .. } = &history.closed[0].steps[0] else {
            panic!("expected a text step");
        };
        assert!(Arc::ptr_eq(&before.chapters()[1], &unrelated));
    }

    #[test]
    fn a_save_leaves_a_chapter_edited_after_the_snapshot() {
        let mut history = History::default();
        let mut live = fixture(2);
        let sent = live.clone();
        let snapshot_chapter = Arc::clone(&live.chapters()[0]);
        type_text(&mut history, &mut live, 0, 4, "x", 0);
        let mut saved = (*snapshot_chapter).clone();
        saved.replace(0..0, "S").unwrap();
        let to = Arc::new(saved);
        let mut persisted = sent.clone();
        persisted.replace_shared(&snapshot_chapter, &to);
        history.adopt_saved(&sent, &persisted);
        let Step::Text { before, after } = &history.open.as_ref().unwrap().steps[0] else {
            panic!("expected a text step");
        };
        assert!(Arc::ptr_eq(&before.chapters()[0], &to));
        assert!(!Arc::ptr_eq(&after.chapters()[0], &to));
    }
}
