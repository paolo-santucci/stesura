//! Formatted passages between the text and the clipboard.
//!
//! The system clipboard carries plain text, where a placeholder has no place. A
//! [`Passage`] is what Stesura remembers beside it, so text that is
//! moved by cut and paste keeps its placeholders and its formatting (NOT-02).

use super::*;
use crate::document::fragment::{collect_identifiers, with_fresh_identifiers};
use crate::document::model::{Body, LineEnding, SectionMark};
use crate::document::plain_text::{plain_text, Reminders};
use crate::manuscript::ChapterChange;
use crate::markdown::demote::InTextId;
use std::ops::Range;

/// A passage taken from the text with its formatting.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Passage {
    body: Body,
}

impl Passage {
    /// The text for the system clipboard, where other programs read it: a scene
    /// break is three asterisks and a placeholder leaves nothing behind.
    #[must_use]
    pub fn text(&self) -> String {
        plain_text(&self.body, Reminders::LeftOut)
    }
}

impl EditingSession {
    /// The passage between two positions, with its formatting. A selection across
    /// chapters gives one passage; its chapter boundaries become paragraph ones.
    ///
    /// # Errors
    /// [`Error::InvalidLocation`] for a position the book does not have, and
    /// [`Error::ProtectedContent`] when the selection touches content this build
    /// does not edit.
    pub fn passage(&self, start: Position, end: Position) -> Result<Passage> {
        let mut blocks = Vec::new();
        for (index, range) in self.chapter_ranges(start, end)? {
            let fragment = self.live.chapters()[index].fragment(range)?;
            blocks.extend_from_slice(fragment.blocks());
        }
        // Positions inside one another's chapters may repeat no identifier: they
        // are unique in the book the passage comes from.
        let body = Body::new(SectionMark::Unmarked, blocks, LineEnding::None)?;
        Ok(Passage { body })
    }

    /// Replaces the text between two positions with `passage`, as one closed
    /// history entry; the caret follows it. Memory only.
    ///
    /// `moved` tells that the passage was cut and not copied: it then keeps the
    /// identity of its placeholders, unless the book holds them again (after an
    /// Undo of the cut, or a second paste). A copy always gets new ones.
    ///
    /// # Errors
    /// As [`EditingSession::replace`]; nothing changes on error.
    pub fn insert_passage(
        &mut self,
        start: Position,
        end: Position,
        passage: &Passage,
        moved: bool,
    ) -> Result<EditOutcome> {
        let mut live = self.live.clone();
        let mut changes = live.replace(start, end, "")?.changes;
        let mut taken = identifiers(&live);
        if !moved {
            collect_identifiers(&passage.body, &mut taken);
        }
        let body = with_fresh_identifiers(&passage.body, &taken)?;
        let (caret, change) = insert_body(&mut live, start, &body)?;
        changes.push(change);
        Ok(self.record_passage_edit(live, start, caret, changes))
    }

    /// The part of each chapter between two positions, as (index, range).
    ///
    /// # Errors
    /// [`Error::InvalidLocation`]: an unknown chapter, an offset past the end or
    /// a reversed selection.
    pub(super) fn chapter_ranges(
        &self,
        start: Position,
        end: Position,
    ) -> Result<Vec<(usize, Range<usize>)>> {
        let chapters = self.live.chapters();
        let index_of = |at: Position| {
            chapters
                .iter()
                .position(|chapter| chapter.id() == at.chapter)
                .ok_or(Error::InvalidLocation)
        };
        let (first, last) = (index_of(start)?, index_of(end)?);
        if (first, start.offset) > (last, end.offset) {
            return Err(Error::InvalidLocation);
        }
        Ok((first..=last)
            .map(|index| {
                let len = chapters[index].body().offsets().len();
                let from = if index == first { start.offset } else { 0 };
                let to = if index == last { end.offset } else { len };
                (index, from..to)
            })
            .collect())
    }

    /// Makes `live` the text of the session and records the change from the
    /// current text as one closed entry.
    pub(super) fn record_passage_edit(
        &mut self,
        live: Manuscript,
        caret_before: Position,
        caret: Position,
        changes: Vec<ChapterChange>,
    ) -> EditOutcome {
        let report = ChangeReport {
            chapters: changes.clone(),
            structure_changed: false,
        };
        self.identify
            .extend(changes.iter().map(|change| change.chapter));
        let before = std::mem::replace(&mut self.live, live.clone());
        let at = self.clock.now().saturating_duration_since(self.origin);
        let step = vec![Step::Text {
            before,
            after: live,
        }];
        self.history
            .record_group(step, caret_before, caret, changes, at);
        self.deletion_run = None;
        self.mark_dirty();
        EditOutcome::Applied { caret, report }
    }
}

/// Every identifier the text of the book holds.
pub(super) fn identifiers(live: &Manuscript) -> HashSet<InTextId> {
    let mut ids = HashSet::new();
    for chapter in live.chapters() {
        collect_identifiers(chapter.body(), &mut ids);
    }
    ids
}

/// Inserts `body` in `live` at `at` and returns the caret after it with the
/// change it made.
///
/// # Errors
/// [`Error::InvalidLocation`] for an unknown chapter, and those of the insertion.
pub(super) fn insert_body(
    live: &mut Manuscript,
    at: Position,
    body: &Body,
) -> Result<(Position, ChapterChange)> {
    let chapter = live
        .chapters()
        .iter()
        .find(|chapter| chapter.id() == at.chapter)
        .cloned()
        .ok_or(Error::InvalidLocation)?;
    let (edited, grown) = chapter.with_fragment_at(at.offset, body)?;
    live.replace_shared(&chapter, &Arc::new(edited));
    let caret = Position {
        chapter: at.chapter,
        offset: at.offset + grown,
    };
    let change = ChapterChange {
        chapter: at.chapter,
        old: at.offset..at.offset,
        new_len: grown,
    };
    Ok((caret, change))
}
