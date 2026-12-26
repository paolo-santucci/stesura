//! Reports of an edit and the inversion of forward changes for Undo.
//!
//! A [`ChangeReport`] lists, in application order, the chapters an edit
//! changed. Each [`ChapterChange`] range is in the coordinates left by the
//! previous entry, and every offset counts Unicode scalar values, never bytes
//! or graphemes. Everything here is pure: no storage, no clock, no GTK.

// Not yet read by the session; a later M5 task wires it in.

use crate::document::{NoteRole, NoteTarget};
use crate::manuscript::{Manuscript, Position, ReplaceOutcome};
use std::ops::Range;
use std::sync::Arc;
use uuid::Uuid;

pub use crate::manuscript::ChapterChange;

/// What an edit changed, for views that redraw only what moved.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChangeReport {
    /// In application order; each range is in the coordinates left by the
    /// previous entry. Empty when nothing changed.
    pub chapters: Vec<ChapterChange>,
    /// True when chapters were added, removed, reordered or retitled: the
    /// view must re-read the projection.
    pub structure_changed: bool,
}

/// The span a view should reveal after an edit, Undo or Redo (OQ-M5-05).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place {
    pub chapter: Uuid,
    /// Scalar range in the chapter after the step; empty at a join or after
    /// a deletion.
    pub range: Range<usize>,
}

/// The outcome of one Undo, Redo or structural step.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HistoryStep {
    pub caret: Position,
    pub place: Place,
    pub report: ChangeReport,
    /// The note the step changed; the caret and the place then only name the
    /// chapter it belongs to, and the text of the manuscript is as it was.
    pub note: Option<NotePlace>,
}

/// Which note an edit is about, whether or not it exists at the moment: a note
/// starts with its first character and goes with its last.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NoteSubject {
    pub target: NoteTarget,
    pub role: NoteRole,
}

/// Where in a note a history step leaves the caret.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotePlace {
    pub note: NoteSubject,
    /// Unicode scalar offset in the text of the note.
    pub offset: usize,
}

impl ChangeReport {
    /// The report of a text replacement; `structure_changed` is false.
    pub fn from_replace(outcome: &ReplaceOutcome) -> Self {
        Self {
            chapters: outcome.changes.clone(),
            structure_changed: false,
        }
    }

    /// The report of a structural step (merge, split, delete, reorder,
    /// rename), possibly with chapter text changes; `structure_changed` is
    /// true.
    pub fn structural(chapters: Vec<ChapterChange>) -> Self {
        Self {
            chapters,
            structure_changed: true,
        }
    }

    /// The report that undoes this one.
    ///
    /// Entries are in application order, each range in the coordinates left
    /// by the previous entry. Undoing therefore walks the list backwards, and
    /// each entry swaps its roles: the scalars that took the place of `old`
    /// (`old.start..old.start + new_len`) become the range to replace, and
    /// the length of the former `old` becomes `new_len`.
    pub fn invert(&self) -> Self {
        let mut chapters = Vec::with_capacity(self.chapters.len());
        for change in self.chapters.iter().rev() {
            chapters.push(ChapterChange {
                chapter: change.chapter,
                old: change.old.start..change.old.start + change.new_len,
                new_len: change.old.len(),
            });
        }
        Self {
            chapters,
            structure_changed: self.structure_changed,
        }
    }

    /// The text this report left in its first touched chapter, in that
    /// chapter's scalar offsets, or `None` when no chapter text changed.
    /// The range is empty after a pure deletion.
    pub fn place(&self) -> Option<Place> {
        let first = self.chapters.first()?;
        Some(Place {
            chapter: first.chapter,
            range: first.old.start..first.old.start + first.new_len,
        })
    }
}

/// The text change of every chapter that `before` and `after` both hold, in the
/// order of `after`: one range for a chapter, between what its two texts have in
/// common at the start and at the end.
///
/// For an entry that mixes text steps with structural ones. The ranges of such
/// steps count in texts between the two states, which no page ever shows; a
/// range from here counts in `before`, and its inverse in `after`. Chapters that
/// are the same allocation are not read.
pub(super) fn net_changes(before: &Manuscript, after: &Manuscript) -> Vec<ChapterChange> {
    let mut changes = Vec::new();
    for new in after.chapters() {
        let old = before.chapters().iter().find(|old| old.id() == new.id());
        let Some(old) = old.filter(|old| !Arc::ptr_eq(old, new)) else {
            continue;
        };
        let old: Vec<char> = old.body().visible_text().chars().collect();
        let new_text: Vec<char> = new.body().visible_text().chars().collect();
        if old == new_text {
            continue;
        }
        let same = |(a, b): &(&char, &char)| a == b;
        let head = old.iter().zip(&new_text).take_while(same).count();
        // The common end stops where the common start does: a letter counts once.
        let (old_rest, new_rest) = (old[head..].iter().rev(), new_text[head..].iter().rev());
        let tail = old_rest.zip(new_rest).take_while(same).count();
        changes.push(ChapterChange {
            chapter: new.id(),
            old: head..old.len() - tail,
            new_len: new_text.len() - tail - head,
        });
    }
    changes
}

impl HistoryStep {
    /// Builds a step from the caret and a report; `None` when the report
    /// touches no chapter, because then there is no place to reveal.
    pub fn from_report(caret: Position, report: ChangeReport) -> Option<Self> {
        let place = report.place()?;
        Some(Self {
            caret,
            place,
            report,
            note: None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::markdown::parse_chapter;

    fn id(n: u128) -> Uuid {
        Uuid::from_u128(n)
    }

    fn change(chapter: Uuid, old: Range<usize>, new_len: usize) -> ChapterChange {
        ChapterChange {
            chapter,
            old,
            new_len,
        }
    }

    fn outcome(changes: Vec<ChapterChange>) -> ReplaceOutcome {
        let chapter = changes.first().map_or(id(1), |c| c.chapter);
        ReplaceOutcome {
            caret: Position { chapter, offset: 0 },
            changes,
        }
    }

    /// Length of a chapter after one change.
    fn apply_len(len: usize, change: &ChapterChange) -> usize {
        len - change.old.len() + change.new_len
    }

    /// A book with chapter `n` for the `n`th text, counted from 1.
    fn book(texts: &[&str]) -> Manuscript {
        let chapters = (1..).zip(texts);
        let chapters = chapters.map(|(number, text)| parse_chapter(id(number), None, text));
        Manuscript::new(chapters.collect()).expect("synthetic book")
    }

    #[test]
    fn the_net_change_is_one_range_in_each_chapter_that_differs() {
        let before = book(&["lume èè spento", "uguale", "aa", "solo prima"]);
        let after = book(&["lume è🌱è spento", "uguale", "aaa"]);
        let forward = net_changes(&before, &after);
        // A repeated letter counts for the common start, not for the end too.
        assert_eq!(forward, [change(id(1), 6..6, 1), change(id(3), 2..2, 1)]);
        let back = net_changes(&after, &before);
        assert_eq!(back, [change(id(1), 6..7, 0), change(id(3), 2..3, 0)]);
    }

    #[test]
    fn a_shared_chapter_has_no_net_change() {
        let text = book(&["uno", "due"]);
        assert_eq!(net_changes(&text, &text.clone()), []);
    }

    #[test]
    fn inverse_swaps_old_and_new_and_restores_length() {
        let forward = ChangeReport::from_replace(&outcome(vec![change(id(1), 1..2, 2)]));
        let inverse = forward.invert();
        assert_eq!(inverse.chapters, vec![change(id(1), 1..3, 1)]);
        let after = apply_len(10, &forward.chapters[0]);
        assert_eq!(apply_len(after, &inverse.chapters[0]), 10);
    }

    #[test]
    fn cross_chapter_inverse_runs_in_reverse_order() {
        let forward = ChangeReport::from_replace(&outcome(vec![
            change(id(1), 4..9, 3),
            change(id(2), 0..6, 0),
        ]));
        let inverse = forward.invert();
        assert_eq!(
            inverse.chapters,
            vec![change(id(2), 0..0, 6), change(id(1), 4..7, 5)]
        );
        assert_eq!(inverse.invert(), forward);
    }

    #[test]
    fn inverse_keeps_the_structure_flag() {
        let report = ChangeReport::structural(vec![change(id(1), 3..3, 4)]);
        assert!(report.invert().structure_changed);
    }

    #[test]
    fn typing_places_the_inserted_scalar() {
        let report = ChangeReport::from_replace(&outcome(vec![change(id(1), 3..3, 1)]));
        assert_eq!(
            report.place(),
            Some(Place {
                chapter: id(1),
                range: 3..4
            })
        );
    }

    #[test]
    fn deletion_places_an_empty_range_at_the_join() {
        let report = ChangeReport::from_replace(&outcome(vec![change(id(1), 5..7, 0)]));
        assert_eq!(
            report.place(),
            Some(Place {
                chapter: id(1),
                range: 5..5
            })
        );
    }

    #[test]
    fn place_is_the_first_touched_chapter() {
        let report = ChangeReport::from_replace(&outcome(vec![
            change(id(1), 4..9, 3),
            change(id(2), 0..6, 0),
        ]));
        assert_eq!(
            report.place(),
            Some(Place {
                chapter: id(1),
                range: 4..7
            })
        );
    }

    #[test]
    fn place_of_an_inverse_names_the_restored_text() {
        let forward = ChangeReport::from_replace(&outcome(vec![change(id(1), 3..3, 1)]));
        assert_eq!(
            forward.invert().place(),
            Some(Place {
                chapter: id(1),
                range: 3..3
            })
        );
    }

    #[test]
    fn empty_report_has_no_place_and_no_step() {
        let report = ChangeReport::from_replace(&outcome(Vec::new()));
        assert_eq!(report, ChangeReport::default());
        assert_eq!(report.place(), None);
        let caret = Position {
            chapter: id(1),
            offset: 0,
        };
        assert_eq!(HistoryStep::from_report(caret, report), None);
    }

    #[test]
    fn structure_flag_is_false_for_text_and_true_for_a_merge() {
        let text = ChangeReport::from_replace(&outcome(vec![change(id(1), 0..0, 1)]));
        assert!(!text.structure_changed);
        let merge = ChangeReport::structural(vec![change(id(1), 12..12, 7)]);
        assert!(merge.structure_changed);
        assert_eq!(merge.chapters.len(), 1);
    }

    #[test]
    fn combining_sequence_counts_two_scalars() {
        let inserted = "e\u{301}";
        let report = ChangeReport::from_replace(&outcome(vec![change(
            id(1),
            2..2,
            inserted.chars().count(),
        )]));
        assert_eq!(
            report.place(),
            Some(Place {
                chapter: id(1),
                range: 2..4
            })
        );
    }

    #[test]
    fn history_step_carries_caret_place_and_report() {
        let caret = Position {
            chapter: id(1),
            offset: 4,
        };
        let report = ChangeReport::from_replace(&outcome(vec![change(id(1), 3..3, 1)]));
        let step = HistoryStep::from_report(caret, report.clone());
        assert_eq!(
            step,
            Some(HistoryStep {
                caret,
                place: Place {
                    chapter: id(1),
                    range: 3..4,
                },
                note: None,
                report,
            })
        );
    }
}
