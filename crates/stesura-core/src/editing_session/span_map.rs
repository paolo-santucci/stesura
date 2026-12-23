//! Chapter spans keyed by UUID and offset conversion for the view (M6D-08, M6D-09).
//!
//! A [`SpanMap`] knows where each chapter lies in the continuous projection
//! without holding any text. It answers the questions of the view, "which chapter
//! and offset is this buffer offset" and "where does this chapter start", in
//! O(log chapters), and follows an edit from its [`ChangeReport`] instead of
//! reading the manuscript again.
//!
//! Every offset counts Unicode scalar values. One virtual separator scalar lies
//! between adjacent chapters. The map stores, for each chapter, the weight
//! `length + 1` (the chapter and the separator after it) in a Fenwick tree, so
//! a prefix sum is a chapter start and a descent over the tree is the search for
//! the chapter that holds an offset. Text changes touch one weight; structural
//! changes rebuild the tree, which is O(chapters) and rare.

use super::change_report::ChangeReport;
use crate::manuscript::{ChapterChange, Manuscript, Position};
use crate::{Error, Result};
use std::collections::{HashMap, HashSet};
use std::ops::Range;
use uuid::Uuid;

/// Chapter spans of the projection, keyed by chapter UUID, in book order.
/// One virtual separator (one scalar) lies between adjacent spans.
///
/// Two maps are equal when they hold the same chapters, in the same order,
/// with the same lengths.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpanMap {
    /// Chapter IDs in book order.
    ids: Vec<Uuid>,
    /// Scalars of each chapter's text, parallel to `ids`.
    lens: Vec<usize>,
    /// Fenwick tree (1-based) over the weights `lens[i] + 1`; a pure function
    /// of `lens`, kept in step by every mutation.
    tree: Vec<usize>,
    /// Index of each chapter ID in `ids`.
    index: HashMap<Uuid, usize>,
}

/// One step of a structural diff, in the order the view must apply it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SpanStep {
    /// Remove the chapter and the separator before it (after it for the
    /// first chapter).
    Remove { chapter: Uuid },
    /// Insert a chapter of `len` scalars so that it ends up at `index`, counted
    /// after the earlier steps. The length is the chapter's length in the new
    /// manuscript, so no `Text` step follows for it.
    Insert {
        chapter: Uuid,
        index: usize,
        len: usize,
    },
    /// A text change inside a chapter that exists after the step.
    Text(ChapterChange),
}

impl SpanMap {
    /// Reads the length of every chapter of `manuscript`.
    ///
    /// Costs O(chapters + text length) once: it counts the visible scalars of
    /// each chapter.
    #[must_use]
    pub fn from_manuscript(manuscript: &Manuscript) -> Self {
        let entries: Vec<(Uuid, usize)> = manuscript
            .chapters()
            .iter()
            .map(|chapter| (chapter.id(), chapter.body().visible_text().chars().count()))
            .collect();
        Self::from_entries(&entries)
    }

    /// Total scalars of the projection, separators included.
    #[must_use]
    pub fn len(&self) -> usize {
        self.weight_before(self.ids.len()).saturating_sub(1)
    }

    /// True when the projection holds no scalar at all (every chapter is
    /// empty and there is a single chapter).
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Each chapter with its half-open scalar range, in book order.
    pub fn chapters(&self) -> impl Iterator<Item = (Uuid, Range<usize>)> + '_ {
        let mut start = 0;
        self.ids.iter().zip(&self.lens).map(move |(id, len)| {
            let range = start..start + len;
            // The next chapter starts after this one and its separator.
            start += len + 1;
            (*id, range)
        })
    }

    /// The range of `chapter`, or `None` for an unknown chapter. O(log chapters).
    #[must_use]
    pub fn span(&self, chapter: Uuid) -> Option<Range<usize>> {
        let at = *self.index.get(&chapter)?;
        let start = self.weight_before(at);
        Some(start..start + self.lens[at])
    }

    /// The logical position of a projected offset, with the tie-break of
    /// `Projection::position`: a separator offset belongs to the end of the
    /// chapter before it. O(log chapters).
    ///
    /// # Errors
    /// [`Error::InvalidLocation`] when the offset is past the end.
    pub fn position(&self, offset: usize) -> Result<Position> {
        // The chapter holding the offset is the first whose cumulative weight
        // reaches offset + 1, because its end (before the separator) is
        // cumulative weight - 1.
        let at = self
            .first_reaching(offset + 1)
            .ok_or(Error::InvalidLocation)?;
        Ok(Position {
            chapter: self.ids[at],
            offset: offset - self.weight_before(at),
        })
    }

    /// The projected offset of a logical position. O(log chapters).
    ///
    /// # Errors
    /// [`Error::InvalidLocation`] for an unknown chapter or an offset past the
    /// end of the chapter.
    pub fn offset(&self, position: Position) -> Result<usize> {
        let at = *self
            .index
            .get(&position.chapter)
            .ok_or(Error::InvalidLocation)?;
        if position.offset > self.lens[at] {
            return Err(Error::InvalidLocation);
        }
        Ok(self.weight_before(at) + position.offset)
    }

    /// Follows a text report: each change replaces a range of one chapter, in
    /// the coordinates the previous change left. O(changes * log chapters).
    ///
    /// # Errors
    /// The map is unchanged on error.
    ///
    /// - [`Error::InvalidStructuralEdit`]: the report has
    ///   `structure_changed`; use [`SpanMap::diff`].
    /// - [`Error::InvalidLocation`]: a change names an unknown chapter or a
    ///   range past the chapter's length.
    pub fn apply(&mut self, report: &ChangeReport) -> Result<()> {
        if report.structure_changed {
            return Err(Error::InvalidStructuralEdit);
        }
        // Validate every change against the lengths the earlier changes of the
        // same report leave, before touching the map: (chapter index, length).
        let mut lengths: Vec<(usize, usize)> = Vec::with_capacity(report.chapters.len());
        for change in &report.chapters {
            let at = *self
                .index
                .get(&change.chapter)
                .ok_or(Error::InvalidLocation)?;
            // The latest entry for this chapter is its current length.
            let current = lengths
                .iter()
                .rev()
                .find(|(chapter_at, _)| *chapter_at == at)
                .map_or(self.lens[at], |(_, len)| *len);
            if change.old.start > change.old.end || change.old.end > current {
                return Err(Error::InvalidLocation);
            }
            lengths.push((at, current - change.old.len() + change.new_len));
        }
        // In order, so the last length of a chapter is the one that stays.
        for (at, len) in lengths {
            self.set_len(at, len);
        }
        Ok(())
    }

    /// The steps that turn this map into the map of `after`, given the report
    /// of the structural edit that produced `after`.
    ///
    /// Chapters that keep their relative order stay. Removed chapters, and the
    /// chapters that moved against the longest kept order, become a `Remove`
    /// and, when they exist after the edit, an `Insert` of their new length.
    /// The text changes of the report follow for the chapters that stayed; a
    /// chapter that stayed but still has another length than in `after` (a
    /// split lists no change for the chapter it cuts) gets one change that
    /// replaces its whole text. The result is checked: replaying the steps must equal
    /// `SpanMap::from_manuscript(after)`.
    ///
    /// Costs O(chapters + text length) because it reads `after` once.
    ///
    /// # Errors
    /// [`Error::InvalidStructuralEdit`] when the steps cannot turn the current
    /// chapters and lengths into those of `after` (the report does not describe
    /// the edit); the caller then reads the projection again. This map is never
    /// changed.
    pub fn diff(&self, after: &Manuscript, report: &ChangeReport) -> Result<Vec<SpanStep>> {
        let target = Self::from_manuscript(after);
        // Chapters present before and after, in the old order, with their new
        // index; the longest increasing run of new indexes is what can stay.
        let shared: Vec<(Uuid, usize)> = self
            .ids
            .iter()
            .filter_map(|id| target.index.get(id).map(|new_at| (*id, *new_at)))
            .collect();
        let new_indexes: Vec<usize> = shared.iter().map(|(_, new_at)| *new_at).collect();
        let kept: HashSet<Uuid> = longest_increasing(&new_indexes)
            .into_iter()
            .map(|at| shared[at].0)
            .collect();

        let mut steps = Vec::new();
        for id in &self.ids {
            if !kept.contains(id) {
                steps.push(SpanStep::Remove { chapter: *id });
            }
        }
        // Ascending, so each insertion lands where everything before it is final.
        for (index, (id, len)) in target
            .chapters()
            .enumerate()
            .map(|(i, (id, r))| (i, (id, r.len())))
        {
            if !kept.contains(&id) {
                steps.push(SpanStep::Insert {
                    chapter: id,
                    index,
                    len,
                });
            }
        }
        for change in &report.chapters {
            if kept.contains(&change.chapter) {
                steps.push(SpanStep::Text(change.clone()));
            }
        }

        // A structural report need not list every text change (a split shortens
        // the chapter it cuts without naming a range). Where a chapter that
        // stayed still has the wrong length, replace its whole text.
        let replayed = self.replay(&steps)?;
        if replayed.ids != target.ids {
            return Err(Error::InvalidStructuralEdit);
        }
        for (at, chapter) in target.ids.iter().enumerate() {
            if replayed.lens[at] != target.lens[at] {
                steps.push(SpanStep::Text(ChapterChange {
                    chapter: *chapter,
                    old: 0..replayed.lens[at],
                    new_len: target.lens[at],
                }));
            }
        }
        if self.replay(&steps)? != target {
            return Err(Error::InvalidStructuralEdit);
        }
        Ok(steps)
    }

    /// The map that results from applying `steps` in order, without touching
    /// this one. O(steps * chapters): the caller of a structural edit pays a
    /// rebuild anyway.
    ///
    /// # Errors
    /// [`Error::InvalidStructuralEdit`] for a step that names a missing chapter,
    /// repeats a chapter, inserts past the end or changes a range past the
    /// chapter's length.
    fn replay(&self, steps: &[SpanStep]) -> Result<Self> {
        let mut entries: Vec<(Uuid, usize)> = self
            .ids
            .iter()
            .copied()
            .zip(self.lens.iter().copied())
            .collect();
        for step in steps {
            match step {
                SpanStep::Remove { chapter } => {
                    let at = entries
                        .iter()
                        .position(|(id, _)| id == chapter)
                        .ok_or(Error::InvalidStructuralEdit)?;
                    entries.remove(at);
                }
                SpanStep::Insert {
                    chapter,
                    index,
                    len,
                } => {
                    if *index > entries.len() || entries.iter().any(|(id, _)| id == chapter) {
                        return Err(Error::InvalidStructuralEdit);
                    }
                    entries.insert(*index, (*chapter, *len));
                }
                SpanStep::Text(change) => {
                    let (_, len) = entries
                        .iter_mut()
                        .find(|(id, _)| *id == change.chapter)
                        .ok_or(Error::InvalidStructuralEdit)?;
                    if change.old.start > change.old.end || change.old.end > *len {
                        return Err(Error::InvalidStructuralEdit);
                    }
                    *len = *len - change.old.len() + change.new_len;
                }
            }
        }
        Ok(Self::from_entries(&entries))
    }

    /// Builds the map of ordered chapters and their lengths in O(chapters).
    fn from_entries(entries: &[(Uuid, usize)]) -> Self {
        let count = entries.len();
        let ids: Vec<Uuid> = entries.iter().map(|(id, _)| *id).collect();
        let lens: Vec<usize> = entries.iter().map(|(_, len)| *len).collect();
        let index = ids.iter().enumerate().map(|(at, id)| (*id, at)).collect();
        let mut tree = vec![0; count + 1];
        for (at, len) in lens.iter().enumerate() {
            tree[at + 1] = len + 1;
        }
        // Linear Fenwick construction: push each node into its parent.
        for node in 1..=count {
            let parent = node + node.isolate_lowest_one();
            if parent <= count {
                tree[parent] += tree[node];
            }
        }
        Self {
            ids,
            lens,
            tree,
            index,
        }
    }

    /// Sum of the weights of the first `count` chapters, which is where chapter
    /// number `count` starts.
    fn weight_before(&self, mut count: usize) -> usize {
        let mut sum = 0;
        while count > 0 {
            sum += self.tree[count];
            // Drop the lowest set bit: the next node covering earlier chapters.
            count &= count - 1;
        }
        sum
    }

    /// Index of the first chapter whose cumulative weight is at least
    /// `target`, or `None` when the total is smaller. `target` is at least 1.
    fn first_reaching(&self, target: usize) -> Option<usize> {
        let count = self.ids.len();
        if count == 0 {
            return None;
        }
        // Descend from the highest power of two within the tree, taking every
        // block that still falls short of the target; the chapter after the
        // blocks taken is the answer.
        let mut step = 1 << (usize::BITS - 1 - count.leading_zeros());
        let mut taken = 0;
        let mut remaining = target;
        while step > 0 {
            let next = taken + step;
            if next <= count && self.tree[next] < remaining {
                taken = next;
                remaining -= self.tree[next];
            }
            step >>= 1;
        }
        (taken < count).then_some(taken)
    }

    /// Sets the length of the chapter at `at` and updates the tree.
    fn set_len(&mut self, at: usize, len: usize) {
        let old = self.lens[at];
        self.lens[at] = len;
        let mut node = at + 1;
        while node < self.tree.len() {
            // Grow or shrink the weight of every node that covers the chapter.
            if len >= old {
                self.tree[node] += len - old;
            } else {
                self.tree[node] -= old - len;
            }
            node += node.isolate_lowest_one();
        }
    }
}

/// Indexes into `values` of one longest strictly increasing subsequence, in
/// order, in O(n log n) (patience sorting).
fn longest_increasing(values: &[usize]) -> Vec<usize> {
    // tails[k] is the index of the smallest value that ends an increasing run
    // of length k + 1; previous[i] links a value to the one before it in its run.
    let mut tails: Vec<usize> = Vec::new();
    let mut previous: Vec<Option<usize>> = vec![None; values.len()];
    for (at, value) in values.iter().enumerate() {
        let slot = tails.partition_point(|tail| values[*tail] < *value);
        previous[at] = slot.checked_sub(1).map(|before| tails[before]);
        if slot == tails.len() {
            tails.push(at);
        } else {
            tails[slot] = at;
        }
    }
    let mut run = Vec::with_capacity(tails.len());
    let mut cursor = tails.last().copied();
    while let Some(at) = cursor {
        run.push(at);
        cursor = previous[at];
    }
    run.reverse();
    run
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editing_session::{
        EditOutcome, EditSource, EditingSession, StructuralRequest, TextEdit,
    };
    use crate::storage::Library;

    /// A session on a book with one chapter per entry of `prose`.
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

    impl Rig {
        fn at(&self, chapter: usize, offset: usize) -> Position {
            Position {
                chapter: self.chapters[chapter],
                offset,
            }
        }

        fn map(&self) -> SpanMap {
            SpanMap::from_manuscript(self.session.manuscript())
        }

        /// A typed replacement that must change the text; returns its report.
        fn edit(&mut self, start: Position, end: Position, text: &str) -> ChangeReport {
            let edit = TextEdit {
                start,
                end,
                text,
                source: EditSource::Typing,
            };
            match self.session.replace(edit).unwrap() {
                EditOutcome::Applied { report, .. } => report,
                other => panic!("expected an applied edit, got {other:?}"),
            }
        }

        fn run(&mut self, request: StructuralRequest) -> ChangeReport {
            self.session
                .execute(request)
                .unwrap()
                .expect("the request changes the book")
                .report
        }
    }

    /// The map agrees with the projection on every conversion.
    fn assert_matches_projection(map: &SpanMap, manuscript: &Manuscript) {
        let projection = manuscript.project();
        assert_eq!(*map, SpanMap::from_manuscript(manuscript));
        assert_eq!(map.len(), projection.text.chars().count());
        for offset in 0..=map.len() {
            let position = projection.position(offset).unwrap();
            assert_eq!(map.position(offset).unwrap(), position, "offset {offset}");
            assert_eq!(map.offset(position).unwrap(), offset);
        }
        assert!(matches!(
            map.position(map.len() + 1),
            Err(Error::InvalidLocation)
        ));
        let spans: Vec<_> = projection
            .spans
            .iter()
            .map(|span| (span.chapter, span.characters.clone()))
            .collect();
        assert_eq!(map.chapters().collect::<Vec<_>>(), spans);
        for (chapter, range) in spans {
            assert_eq!(map.span(chapter), Some(range));
        }
    }

    #[test]
    fn u01_conversions_equal_the_projection_with_an_empty_middle_chapter() {
        let rig = rig(&["È🌱", "", "È🌱a"]);
        assert_matches_projection(&rig.map(), rig.session.manuscript());
    }

    #[test]
    fn u02_unknown_chapter_and_offset_past_the_end_are_invalid_locations() {
        let rig = rig(&["ab", "cd"]);
        let map = rig.map();
        let unknown = Position {
            chapter: Uuid::from_u128(9),
            offset: 0,
        };
        assert!(matches!(map.offset(unknown), Err(Error::InvalidLocation)));
        assert!(matches!(
            map.offset(rig.at(0, 3)),
            Err(Error::InvalidLocation)
        ));
        assert_eq!(map.span(unknown.chapter), None);
        assert!(matches!(map.position(6), Err(Error::InvalidLocation)));
        assert!(map.position(5).is_ok());
    }

    #[test]
    fn u03_a_separator_offset_resolves_to_the_end_of_the_earlier_chapter() {
        let rig = rig(&["ab", "", "cd"]);
        let map = rig.map();
        assert_eq!(map.position(2).unwrap(), rig.at(0, 2));
        assert_eq!(map.position(3).unwrap(), rig.at(1, 0));
        assert_eq!(map.position(4).unwrap(), rig.at(2, 0));
    }

    #[test]
    fn u04_a_delete_across_two_chapters_applies_to_the_map() {
        let mut rig = rig(&["È🌱x", "", "ab🌱"]);
        let mut map = rig.map();
        let (start, end) = (rig.at(0, 1), rig.at(2, 1));
        let report = rig.edit(start, end, "");
        map.apply(&report).unwrap();
        assert_eq!(map, rig.map());
        assert_matches_projection(&map, rig.session.manuscript());
    }

    #[test]
    fn u05_a_structural_report_is_refused_and_leaves_the_map_unchanged() {
        let mut rig = rig(&["ab", "cd"]);
        let mut map = rig.map();
        let report = rig.run(StructuralRequest::Merge {
            retained: rig.chapters[0],
            removed: rig.chapters[1],
        });
        assert!(report.structure_changed);
        let before = map.clone();
        assert!(matches!(
            map.apply(&report),
            Err(Error::InvalidStructuralEdit)
        ));
        assert_eq!(map, before);
    }

    #[test]
    fn u06_a_bad_change_leaves_the_map_unchanged_even_after_a_good_one() {
        let rig = rig(&["ab", "cd"]);
        let mut map = rig.map();
        let before = map.clone();
        let good = ChapterChange {
            chapter: rig.chapters[0],
            old: 0..1,
            new_len: 5,
        };
        for bad in [
            ChapterChange {
                chapter: Uuid::from_u128(9),
                old: 0..0,
                new_len: 1,
            },
            ChapterChange {
                chapter: rig.chapters[1],
                old: 1..3,
                new_len: 0,
            },
            // The first change left the chapter with 6 scalars, so 0..7 is past it.
            ChapterChange {
                chapter: rig.chapters[0],
                old: 0..7,
                new_len: 0,
            },
        ] {
            let report = ChangeReport {
                chapters: vec![good.clone(), bad],
                structure_changed: false,
            };
            assert!(matches!(map.apply(&report), Err(Error::InvalidLocation)));
            assert_eq!(map, before);
        }
    }

    #[test]
    fn u07_successive_changes_to_one_chapter_use_the_coordinates_the_previous_one_left() {
        let rig = rig(&["ab", "cd"]);
        let mut map = rig.map();
        let report = ChangeReport {
            chapters: vec![
                ChapterChange {
                    chapter: rig.chapters[0],
                    old: 0..2,
                    new_len: 6,
                },
                ChapterChange {
                    chapter: rig.chapters[0],
                    old: 4..6,
                    new_len: 0,
                },
            ],
            structure_changed: false,
        };
        map.apply(&report).unwrap();
        assert_eq!(map.span(rig.chapters[0]), Some(0..4));
        assert_eq!(map.span(rig.chapters[1]), Some(5..7));
    }

    #[test]
    fn u08_reorder_diffs_to_remove_and_insert_and_replays_to_the_new_map() {
        let mut rig = rig(&["a", "bb", "ccc", "dddd"]);
        let map = rig.map();
        let report = rig.run(StructuralRequest::Reorder {
            chapter: rig.chapters[0],
            destination: 3,
        });
        let after = rig.session.manuscript();
        let steps = map.diff(after, &report).unwrap();
        assert_eq!(
            steps,
            vec![
                SpanStep::Remove {
                    chapter: rig.chapters[0]
                },
                SpanStep::Insert {
                    chapter: rig.chapters[0],
                    index: 3,
                    len: 1
                },
            ]
        );
        assert_eq!(map.replay(&steps).unwrap(), SpanMap::from_manuscript(after));
    }

    #[test]
    fn u09_split_merge_delete_and_rename_diff_to_the_new_map() {
        let mut rig = rig(&["È🌱ab", "cd", "ef"]);
        let requests = [
            StructuralRequest::Split {
                chapter: rig.chapters[0],
                offset: 2,
            },
            StructuralRequest::Rename {
                chapter: rig.chapters[1],
                title: Some("T".to_owned()),
            },
            StructuralRequest::Merge {
                retained: rig.chapters[1],
                removed: rig.chapters[2],
            },
            StructuralRequest::Delete {
                chapter: rig.chapters[0],
            },
        ];
        for request in requests {
            let map = rig.map();
            let report = rig.run(request);
            let after = rig.session.manuscript();
            let steps = map.diff(after, &report).unwrap();
            assert_eq!(
                map.replay(&steps).unwrap(),
                SpanMap::from_manuscript(after),
                "{steps:?}"
            );
        }
    }

    #[test]
    fn u10_a_report_with_a_range_past_a_kept_chapter_is_refused() {
        let mut rig = rig(&["ab", "cd"]);
        let map = rig.map();
        rig.run(StructuralRequest::Delete {
            chapter: rig.chapters[1],
        });
        let id = rig.chapters[0];
        let bad_range = ChangeReport {
            chapters: vec![ChapterChange {
                chapter: id,
                old: 0..9,
                new_len: 0,
            }],
            structure_changed: true,
        };
        assert!(matches!(
            map.diff(rig.session.manuscript(), &bad_range),
            Err(Error::InvalidStructuralEdit)
        ));
    }

    #[test]
    fn u11_a_session_driven_model_stays_equal_to_the_projection() {
        let mut rig = rig(&["È🌱ab", "", "cd🌱", "ef"]);
        let mut map = rig.map();
        let replacements = ["", "a", "È🌱", "xyz", "", "é"];
        let mut state: u64 = 0x2545_F491_4F6C_DD1D;
        let mut next = |bound: usize| {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            usize::try_from(state >> 33).unwrap() % bound
        };
        let mut applied = 0;
        for _ in 0..300 {
            let projection = rig.session.manuscript().project();
            let (a, b) = (next(map.len() + 1), next(map.len() + 1));
            let (low, high) = (a.min(b), a.max(b));
            let edit = TextEdit {
                start: projection.position(low).unwrap(),
                end: projection.position(high).unwrap(),
                text: replacements[next(replacements.len())],
                source: EditSource::Typing,
            };
            if let Ok(EditOutcome::Applied { report, .. }) = rig.session.replace(edit) {
                map.apply(&report).unwrap();
                applied += 1;
            }
            assert_matches_projection(&map, rig.session.manuscript());
        }
        assert!(applied > 100, "only {applied} edits applied");
    }
}
