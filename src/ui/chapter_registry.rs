//! Chapter span map plus per-chapter view state keyed by UUID (FR-13, FR-53).
//!
//! [`ChapterTally`] is the GTK-free half: the core [`SpanMap`] and one word
//! count per chapter. [`ChapterTally::apply_report`] follows an edit from its
//! [`ChangeReport`] and recounts only the chapters the report touches, so the
//! cost of a keystroke does not grow with the length of the book. The counter
//! `scans` records how many chapters were counted, which is what the tests
//! assert. [`ChapterRegistry`] adds the widget state of each chapter (start
//! mark and head label) beside the tally, keyed by chapter UUID;
//! there is no index-keyed parallel vector (spike finding C2). No function here
//! returns a `Ref` or `RefMut`.

use std::collections::{HashMap, HashSet};
use stesura_core::editing_session::{ChangeReport, SpanMap, SpanStep};
use stesura_core::manuscript::{count_words, Alignment, Manuscript};
use stesura_core::page_kind::ChapterKind;
use stesura_core::{Error, Result};
use uuid::Uuid;

/// Spans and word counts of the chapters of one book, keyed by chapter UUID.
///
/// The word counts are kept here, not in [`ChapterView`], so that the part of
/// the registry that follows an edit needs no GTK object (M6D-08).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct ChapterTally {
    spans: SpanMap,
    words: HashMap<Uuid, usize>,
    /// Pages whose words are not the story: Parts and those of the front and of
    /// the back of the book.
    outside: HashSet<Uuid>,
    /// Chapters whose words were counted since the tally was built. A text edit
    /// adds one per touched chapter, a reorder adds none.
    scans: usize,
}

impl ChapterTally {
    /// Reads every chapter of `manuscript` once: O(chapters + text length).
    #[must_use]
    pub(super) fn from_manuscript(manuscript: &Manuscript) -> Self {
        let mut words = HashMap::with_capacity(manuscript.chapters().len());
        for chapter in manuscript.chapters() {
            words.insert(chapter.id(), count_words(&chapter.body().visible_text()));
        }
        Self {
            spans: SpanMap::from_manuscript(manuscript),
            scans: words.len(),
            outside: outside_the_story(manuscript),
            words,
        }
    }

    /// Follows the edit that produced `after`, described by `report`, without
    /// scanning the book (FR-53).
    ///
    /// A text report patches the span lengths and recounts the words of the
    /// chapters it names, nothing else. A structural report asks
    /// [`SpanMap::diff`] for the steps, keeps the count of every chapter the
    /// report does not touch (a moved chapter keeps its count) and counts the
    /// chapters that are new or whose text changed. The steps are returned so the
    /// view can add and remove its per-chapter state in the same order; a text
    /// report returns no steps.
    ///
    /// The map of spans is rebuilt from `after` after a structural report, which
    /// reads the length of each chapter but counts no words.
    ///
    /// # Errors
    /// The tally is unchanged on error.
    ///
    /// - [`Error::InvalidLocation`]: a text report names a chapter the tally
    ///   or `after` does not hold, or a range past the chapter.
    /// - [`Error::InvalidStructuralEdit`]: a structural report does not describe
    ///   the edit that produced `after`; the caller reads the projection again.
    pub(super) fn apply_report(
        &mut self,
        after: &Manuscript,
        report: &ChangeReport,
    ) -> Result<Vec<SpanStep>> {
        if report.structure_changed {
            return self.apply_structural(after, report);
        }
        // Every chapter the report names must exist before anything changes, so
        // a failure leaves the tally as it was.
        let mut touched: Vec<Uuid> = Vec::with_capacity(report.chapters.len());
        for change in &report.chapters {
            let known = self.words.contains_key(&change.chapter)
                && after.chapters().iter().any(|c| c.id() == change.chapter);
            if !known {
                return Err(Error::InvalidLocation);
            }
            if !touched.contains(&change.chapter) {
                touched.push(change.chapter);
            }
        }
        self.spans.apply(report)?;
        for id in touched {
            // Present: the loop above found it in `after`.
            let Some(chapter) = after.chapters().iter().find(|c| c.id() == id) else {
                return Err(Error::InvalidLocation);
            };
            self.words
                .insert(id, count_words(&chapter.body().visible_text()));
            self.scans += 1;
        }
        Ok(Vec::new())
    }

    /// The structural half of [`ChapterTally::apply_report`].
    fn apply_structural(
        &mut self,
        after: &Manuscript,
        report: &ChangeReport,
    ) -> Result<Vec<SpanStep>> {
        let steps = self.spans.diff(after, report)?;
        // Chapters whose text changed: the report names them, and the diff adds a
        // whole-text change for a kept chapter the report did not describe.
        let mut touched: HashSet<Uuid> = report.chapters.iter().map(|c| c.chapter).collect();
        for step in &steps {
            if let SpanStep::Text(change) = step {
                touched.insert(change.chapter);
            }
        }
        let mut words = HashMap::with_capacity(after.chapters().len());
        let mut scans = 0;
        for chapter in after.chapters() {
            let id = chapter.id();
            match self.words.get(&id) {
                Some(count) if !touched.contains(&id) => {
                    words.insert(id, *count);
                }
                _ => {
                    words.insert(id, count_words(&chapter.body().visible_text()));
                    scans += 1;
                }
            }
        }
        // The diff verified that replaying its steps gives this map.
        self.spans = SpanMap::from_manuscript(after);
        self.words = words;
        self.outside = outside_the_story(after);
        self.scans += scans;
        Ok(steps)
    }

    /// The spans of the chapters in the continuous buffer.
    #[must_use]
    pub(super) fn spans(&self) -> &SpanMap {
        &self.spans
    }

    /// How many chapters were counted since the tally was built.
    #[cfg(test)]
    #[must_use]
    pub(super) fn scans(&self) -> usize {
        self.scans
    }

    /// Words of one chapter, or `None` for an unknown chapter.
    #[must_use]
    pub(super) fn words(&self, chapter: Uuid) -> Option<usize> {
        self.words.get(&chapter).copied()
    }

    /// Words of the story, from the counts of its chapters, prologue and epilogue.
    #[must_use]
    pub(super) fn total_words(&self) -> usize {
        let story = self.words.iter();
        story
            .filter(|(page, _)| !self.outside.contains(page))
            .map(|(_, words)| words)
            .sum()
    }
}

fn outside_the_story(manuscript: &Manuscript) -> HashSet<Uuid> {
    let pages = manuscript.chapters().iter();
    pages
        .filter(|page| !page.kind().tells_story())
        .map(|page| page.id())
        .collect()
}

/// Widget state of one chapter. The start mark sits at the first scalar of the
/// chapter in the continuous buffer; the head is the label of the chapter head
/// space (bible 6.4). The sheet rectangle is not kept here: the manuscript view
/// measures it from the text layout at every draw, so a cached copy could only
/// be stale (FR-13 names it, the view owns it).
#[derive(Clone, Debug)]
pub(super) struct ChapterView {
    pub(super) start: gtk::TextMark,
    pub(super) head: gtk::Label,
    pub(super) title: Option<String>,
    /// The kind whose look the text has in the buffer.
    pub(super) kind: ChapterKind,
    /// Where the prose of the book stood when the tags were set.
    pub(super) alignment: Alignment,
}

/// The tally and the view state of every chapter, keyed by chapter UUID. There
/// is no index-keyed parallel vector: a reorder moves no widget state.
#[derive(Debug)]
pub(super) struct ChapterRegistry {
    tally: ChapterTally,
    views: HashMap<Uuid, ChapterView>,
}

impl ChapterRegistry {
    /// A registry with a tally and no view state yet; the renderer adds a view
    /// per chapter with [`ChapterRegistry::insert_view`].
    #[must_use]
    pub(super) fn new(tally: ChapterTally) -> Self {
        Self {
            tally,
            views: HashMap::new(),
        }
    }

    /// Follows an edit as [`ChapterTally::apply_report`] does, then drops the
    /// view state of chapters that no longer exist. The returned steps name the
    /// chapters the renderer must give a view with [`ChapterRegistry::insert_view`]:
    /// every `SpanStep::Insert` whose chapter has no view.
    ///
    /// # Errors
    /// As [`ChapterTally::apply_report`]; the registry is unchanged on error.
    pub(super) fn apply_report(
        &mut self,
        after: &Manuscript,
        report: &ChangeReport,
    ) -> Result<Vec<SpanStep>> {
        let steps = self.tally.apply_report(after, report)?;
        if report.structure_changed {
            let tally = &self.tally;
            self.views.retain(|id, _| tally.words(*id).is_some());
        }
        Ok(steps)
    }

    /// Stores the view state of `chapter`, replacing any earlier one.
    pub(super) fn insert_view(&mut self, chapter: Uuid, view: ChapterView) {
        self.views.insert(chapter, view);
    }

    /// The view state of `chapter`, if the renderer has created it.
    #[must_use]
    pub(super) fn view(&self, chapter: Uuid) -> Option<&ChapterView> {
        self.views.get(&chapter)
    }

    /// Mutable view state of `chapter` (title, sheet rectangle).
    pub(super) fn view_mut(&mut self, chapter: Uuid) -> Option<&mut ChapterView> {
        self.views.get_mut(&chapter)
    }

    /// The tally of spans and word counts.
    #[must_use]
    pub(super) fn tally(&self) -> &ChapterTally {
        &self.tally
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use stesura_core::editing_session::{
        EditOutcome, EditSource, EditingSession, StructuralRequest, TextEdit,
    };
    use stesura_core::manuscript::Position;
    use stesura_core::storage::Library;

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

    fn words_of(tally: &ChapterTally, ids: &[Uuid]) -> Vec<usize> {
        ids.iter().map(|id| tally.words(*id).unwrap()).collect()
    }

    #[test]
    fn u58_a_text_report_patches_one_chapter_and_scans_only_it() {
        let mut rig = rig(&["uno due tre", "", "a b c d e"]);
        let mut tally = ChapterTally::from_manuscript(rig.session.manuscript());
        assert_eq!(words_of(&tally, &rig.chapters), [3, 0, 5]);
        let scans_at_open = tally.scans();

        let at = Position {
            chapter: rig.chapters[1],
            offset: 0,
        };
        let edit = TextEdit {
            start: at,
            end: at,
            text: "two more",
            source: EditSource::Typing,
        };
        let EditOutcome::Applied { report, .. } = rig.session.replace(edit).unwrap() else {
            panic!("the edit must apply");
        };
        let steps = tally
            .apply_report(rig.session.manuscript(), &report)
            .unwrap();

        assert!(steps.is_empty());
        assert_eq!(words_of(&tally, &rig.chapters), [3, 2, 5]);
        assert_eq!(tally.total_words(), 10);
        assert_eq!(
            *tally.spans(),
            SpanMap::from_manuscript(rig.session.manuscript())
        );
        assert_eq!(tally.scans() - scans_at_open, 1);
    }

    #[test]
    fn u58_a_reorder_keeps_the_counts_and_scans_nothing() {
        let mut rig = rig(&["uno due tre", "", "a b c d e"]);
        let mut tally = ChapterTally::from_manuscript(rig.session.manuscript());
        let scans_at_open = tally.scans();

        let report = rig
            .session
            .execute(StructuralRequest::Reorder {
                chapter: rig.chapters[2],
                destination: 0,
            })
            .unwrap()
            .expect("the request changes the book")
            .report;
        let steps = tally
            .apply_report(rig.session.manuscript(), &report)
            .unwrap();

        assert!(!steps.is_empty());
        let order: Vec<Uuid> = tally.spans().chapters().map(|(id, _)| id).collect();
        assert_eq!(order, [rig.chapters[2], rig.chapters[0], rig.chapters[1]]);
        assert_eq!(words_of(&tally, &order), [5, 3, 0]);
        assert_eq!(
            *tally.spans(),
            SpanMap::from_manuscript(rig.session.manuscript())
        );
        assert_eq!(tally.scans(), scans_at_open);
    }

    #[test]
    fn only_the_words_of_the_story_make_the_total() {
        let mut rig = rig(&["per te", "uno due tre"]);
        let mut tally = ChapterTally::from_manuscript(rig.session.manuscript());
        assert_eq!(tally.total_words(), 5);
        let scans_at_open = tally.scans();

        let step = rig.session.execute(StructuralRequest::SetKind {
            chapter: rig.chapters[0],
            kind: ChapterKind::Dedication,
        });
        let report = step.unwrap().expect("the kind changes").report;
        tally
            .apply_report(rig.session.manuscript(), &report)
            .unwrap();

        assert_eq!(tally.total_words(), 3);
        assert_eq!(tally.words(rig.chapters[0]), Some(2));
        assert_eq!(tally.scans(), scans_at_open);
        assert_eq!(
            tally.total_words(),
            ChapterTally::from_manuscript(rig.session.manuscript()).total_words()
        );
    }

    #[test]
    fn u58_an_unknown_chapter_is_invalid_and_leaves_the_tally_unchanged() {
        let rig = rig(&["uno due", "tre"]);
        let mut tally = ChapterTally::from_manuscript(rig.session.manuscript());
        let before = tally.clone();
        let report = ChangeReport {
            chapters: vec![stesura_core::editing_session::ChapterChange {
                chapter: Uuid::new_v4(),
                old: 0..0,
                new_len: 1,
            }],
            structure_changed: false,
        };
        assert!(matches!(
            tally.apply_report(rig.session.manuscript(), &report),
            Err(Error::InvalidLocation)
        ));
        assert_eq!(tally, before);
    }

    #[test]
    fn u58_a_merge_recounts_the_chapter_that_grew_and_drops_the_removed_one() {
        let mut rig = rig(&["uno due", "tre quattro cinque"]);
        let mut tally = ChapterTally::from_manuscript(rig.session.manuscript());
        let report = rig
            .session
            .execute(StructuralRequest::Merge {
                retained: rig.chapters[0],
                removed: rig.chapters[1],
            })
            .unwrap()
            .expect("the request changes the book")
            .report;
        tally
            .apply_report(rig.session.manuscript(), &report)
            .unwrap();
        assert_eq!(tally.words(rig.chapters[0]), Some(5));
        assert_eq!(tally.words(rig.chapters[1]), None);
        assert_eq!(
            *tally.spans(),
            SpanMap::from_manuscript(rig.session.manuscript())
        );
    }
}
