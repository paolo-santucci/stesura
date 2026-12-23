//! Temporary projected edits, isolated from storage and history.

use crate::manuscript::{ChapterChange, Manuscript, Position, Projection};
use crate::{Error, Result};
use uuid::Uuid;

/// A replacement in the projected manuscript, measured in Unicode scalars.
/// In a batch, offsets refer to the projection after preceding edits.
pub struct ProjectedEdit<'a> {
    /// Inclusive start offset.
    pub start: usize,
    /// Exclusive end offset.
    pub end: usize,
    /// Prose to insert in place of the selected range.
    pub replacement: &'a str,
}

/// One staged user action. A rejected replacement invalidates the entire
/// action. Dropping the group never writes or records history.
pub struct ProjectedGroup {
    book_id: Uuid,
    before: Manuscript,
    after: Manuscript,
    caret: Option<Position>,
    /// Per-chapter changes of every accepted replacement, in application order.
    changes: Vec<ChapterChange>,
    invalid: bool,
}

impl ProjectedGroup {
    pub(super) fn new(book_id: Uuid, before: Manuscript) -> Self {
        Self {
            book_id,
            after: before.clone(),
            before,
            caret: None,
            changes: Vec::new(),
            invalid: false,
        }
    }

    /// Preview the logical buffer, including protected virtual separators.
    /// An invalid group retains its last valid preview but cannot be committed.
    pub fn preview(&self) -> Projection {
        self.after.project()
    }

    /// Apply an edit relative to the preceding preview.
    ///
    /// # Errors
    /// An invalid edit reports [`Error::InvalidLocation`],
    /// [`Error::UnsupportedText`] or [`Error::ProtectedContent`] and permanently
    /// invalidates this group,
    /// which then reports [`Error::StaleProjection`].
    pub fn replace(&mut self, edit: &ProjectedEdit<'_>) -> Result<Position> {
        if self.invalid {
            return Err(Error::StaleProjection);
        }
        let projection = self.after.project();
        let result = projection.position(edit.start).and_then(|start| {
            let end = projection.position(edit.end)?;
            self.after.replace(start, end, edit.replacement)
        });
        let outcome = result.inspect_err(|_| self.invalid = true)?;
        self.changes.extend(outcome.changes);
        self.caret = Some(outcome.caret);
        Ok(outcome.caret)
    }

    /// The staged text, the final caret and the per-chapter changes, when the
    /// group is valid, belongs to `book_id` and started from `current`, the
    /// session's live manuscript.
    ///
    /// # Errors
    /// [`Error::StaleProjection`] for an invalid, foreign or outdated group.
    pub(super) fn into_candidate(
        self,
        book_id: Uuid,
        current: &Manuscript,
    ) -> Result<(Manuscript, Option<Position>, Vec<ChapterChange>)> {
        if self.invalid || self.book_id != book_id || &self.before != current {
            return Err(Error::StaleProjection);
        }
        Ok((self.after, self.caret, self.changes))
    }
}
