//! Snapshots taken and restored from the session (STO-07, STO-09).
//!
//! The session knows when a day's first change is about to be written, so it asks
//! for the snapshot of that day: the flush worker takes it before a save, and
//! [`EditingSession::barrier`] before a structural change. A failure there never
//! holds back the text; the application asks for it with
//! [`EditingSession::take_day_failure`] and tells the author.

use super::darlings::{chapter_darling, passage_darling};
use super::*;
use crate::calendar::Calendar;
use crate::document::model::ChapterDocument;
use crate::document::CutDate;
use crate::storage::{ChapterReplacement, Snapshot, SnapshotInfo, SnapshotKind};
use std::ops::Range;

/// The daily snapshot as the session follows it.
#[derive(Default)]
pub(super) struct DaySnapshot {
    /// Tells the writing day. Without one no snapshot is taken automatically.
    pub(super) calendar: Option<Arc<dyn Calendar>>,
    /// The last day whose snapshot is known to be there.
    begun: Option<CutDate>,
    /// The failure of the last try, until the application takes it.
    failure: Option<Error>,
}

impl DaySnapshot {
    /// The moment to take the snapshot of the day at, or `None` when it is there.
    pub(super) fn due(&self) -> Option<Moment> {
        let now = self.calendar.as_ref()?.now()?;
        (self.begun != Some(now.day)).then_some(now)
    }

    /// Notes how the snapshot of `day` went. After a failure the next change
    /// tries again.
    pub(super) fn settle(&mut self, day: CutDate, result: Result<()>) {
        match result {
            Ok(()) => {
                self.begun = Some(day);
                self.failure = None;
            }
            Err(error) => self.failure = Some(error),
        }
    }
}

/// What a restore gives back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RestoreScope {
    /// The text of one chapter, which comes back if the book lost it.
    Chapter(Uuid),
    /// The chapters of the whole book: titles, order and texts.
    Book,
}

impl EditingSession {
    /// Takes the snapshots of this session with the time `calendar` tells: one
    /// before the first change of each writing day, and those the author asks for.
    pub fn set_calendar(&mut self, calendar: Arc<dyn Calendar>) {
        self.day.calendar = Some(calendar);
    }

    /// Why the snapshot of the day could not be taken, once per failure.
    pub fn take_day_failure(&mut self) -> Option<Error> {
        self.day.failure.take()
    }

    /// Makes every earlier edit durable before a structural change, and takes the
    /// snapshot of the day if that change is its first.
    ///
    /// # Errors
    /// [`SessionError::Storage`] of the flush.
    pub(super) fn barrier(&mut self) -> std::result::Result<(), SessionError> {
        self.flush_and_wait().map_err(SessionError::Storage)?;
        if let (Some(moment), BookSlot::Home(book)) = (self.day.due(), &self.book) {
            let result = self.library.begin_day(book, moment);
            self.day.settle(moment.day, result);
        }
        Ok(())
    }

    /// Copies the text of `range` in `chapter`, a chapter of a snapshot, to the
    /// Darlings, dated `cut`, as one history entry. The book keeps its text. Memory
    /// only, like a cut.
    ///
    /// A passage without a word in it is [`EditOutcome::Unchanged`].
    ///
    /// # Errors
    /// [`Error::InvalidLocation`] for a range past the text, and
    /// [`Error::ProtectedContent`] for one with content this build does not edit.
    pub fn keep_in_darlings(
        &mut self,
        chapter: &ChapterDocument,
        range: Range<usize>,
        cut: Option<CutDate>,
    ) -> Result<EditOutcome> {
        let items = self.live.items();
        let order = items.next_darling_order();
        let Some(darling) = passage_darling(chapter, range, order, cut)? else {
            return Ok(EditOutcome::Unchanged);
        };
        let mut darlings = items.darlings().to_vec();
        darlings.push(darling);
        let mut live = self.live.clone();
        live.set_items(items.with_darlings(darlings)?);
        let caret = Position {
            chapter: live.chapters()[0].id(),
            offset: 0,
        };
        Ok(self.record_passage_edit(live, caret, caret, Vec::new()))
    }

    fn snapshot_now(
        &self,
        kind: SnapshotKind,
    ) -> std::result::Result<Option<SnapshotInfo>, SessionError> {
        let now = self.day.calendar.as_ref().and_then(|c| c.now());
        let no_clock = || Error::Io(std::io::Error::other("the system has no usable clock"));
        let moment = now.ok_or_else(|| SessionError::Rejected(no_clock()))?;
        let BookSlot::Home(book) = &self.book else {
            return Err(SessionError::Rejected(Error::ReopenRequired));
        };
        self.library
            .take_snapshot(book, kind, moment)
            .map_err(SessionError::Rejected)
    }

    /// Gives back what `scope` says of `snapshot`, as one history entry. The book as
    /// it is now goes into a snapshot first; without that nothing is restored.
    ///
    /// A chapter that is not in the snapshot leaves the book as if it had been
    /// deleted on the day `cut`: its text goes to the Darlings. Notes and sketches
    /// stay as they are.
    ///
    /// `None` when the book already holds what would be restored; no snapshot is
    /// taken then.
    ///
    /// # Errors
    /// [`SessionError::Rejected`] with [`Error::InvalidSnapshot`] when a text of the
    /// snapshot is missing, [`Error::InvalidLocation`] for a chapter it does not
    /// list, or the error of the snapshot that goes before. [`SessionError::Storage`]
    /// when a write fails. The text and the history are then as before.
    pub fn restore_snapshot(
        &mut self,
        snapshot: &Snapshot,
        scope: RestoreScope,
        cut: Option<CutDate>,
    ) -> std::result::Result<Option<HistoryStep>, SessionError> {
        self.close_group();
        self.flush_and_wait().map_err(SessionError::Storage)?;
        let BookSlot::Home(book) = &self.book else {
            return Err(SessionError::Rejected(Error::ReopenRequired));
        };
        let replacement = match scope {
            RestoreScope::Chapter(id) => ChapterReplacement::one_chapter(book, snapshot, id),
            RestoreScope::Book => ChapterReplacement::whole_book(book, snapshot),
        }
        .map_err(SessionError::Rejected)?;
        if replacement.is_empty() {
            return Ok(None);
        }
        let mut steps = Vec::new();
        let mut items = self.live.items().clone();
        for leaving in replacement.leaving() {
            let chapters = self.live.chapters().iter();
            let Some(chapter) = chapters.clone().find(|chapter| chapter.id() == leaving) else {
                continue;
            };
            if let Some(darling) = chapter_darling(chapter, items.next_darling_order(), cut) {
                let mut darlings = items.darlings().to_vec();
                darlings.push(darling);
                items = items
                    .with_darlings(darlings)
                    .map_err(SessionError::Rejected)?;
            }
        }
        if !items.shares(self.live.items()) {
            steps.push(CompositeStep::Items(items));
        }
        steps.push(CompositeStep::Chapters(Box::new(replacement)));
        self.barrier()?;
        self.snapshot_now(SnapshotKind::BeforeRestore)?;

        let start = |chapter| Position { chapter, offset: 0 };
        let before = start(self.live.chapters()[0].id());
        self.run_steps(&steps, |after| {
            let after = match scope {
                RestoreScope::Chapter(chapter) => start(chapter),
                RestoreScope::Book => start(after.chapters()[0].id()),
            };
            (before, after)
        })
    }
}
