//! Temporary projected edits, isolated from storage and history.

use crate::manuscript::{Manuscript, Position, Projection};
use std::io;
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
    invalid: bool,
}

impl ProjectedGroup {
    pub(super) fn new(book_id: Uuid, before: Manuscript) -> Self {
        Self {
            book_id,
            after: before.clone(),
            before,
            caret: None,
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
    /// An invalid edit permanently invalidates this group.
    pub fn replace(&mut self, edit: &ProjectedEdit<'_>) -> io::Result<Position> {
        if self.invalid {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Projected group is invalid",
            ));
        }
        let projection = self.after.project();
        let result = projection.position(edit.start).and_then(|start| {
            let end = projection.position(edit.end)?;
            self.after.replace(start, end, edit.replacement)
        });
        let caret = result.inspect_err(|_| self.invalid = true)?;
        self.caret = Some(caret);
        Ok(caret)
    }

    pub(super) fn into_candidate(
        self,
        book_id: Uuid,
        current: &Manuscript,
    ) -> io::Result<(Manuscript, Option<Position>)> {
        if self.invalid || self.book_id != book_id || &self.before != current {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Projected group is invalid or stale",
            ));
        }
        Ok((self.after, self.caret))
    }
}
