//! Application-level history of durable text and structural edits.
//! The storage layer owns transactions and the manuscript owns text semantics.

use crate::manuscript::{Manuscript, Position, Projection};
use crate::storage::{Library, OpenedBook, StructuralCommand};
use crate::{Error, Result};
use std::collections::VecDeque;
use uuid::Uuid;

const HISTORY_LIMIT: usize = 50;

mod boundary;
mod change_report;
mod clock;
mod failure;
mod flush_schedule;
mod flush_worker;
mod grouping;
mod history;
mod projected_group;
mod reconcile;
mod structure;
pub use projected_group::{ProjectedEdit, ProjectedGroup};

enum Action {
    Text {
        before: Manuscript,
        after: Manuscript,
    },
    Structure(Box<StructuralCommand>),
}

impl Action {
    fn apply(&self, library: &Library, book: &mut OpenedBook) -> Result<()> {
        match self {
            Self::Text { after, .. } => library.restore_manuscript(book, after),
            Self::Structure(command) => command.apply(library, book),
        }
    }

    fn revert(&self, library: &Library, book: &mut OpenedBook) -> Result<()> {
        match self {
            Self::Text { before, .. } => library.restore_manuscript(book, before),
            Self::Structure(command) => command.revert(library, book),
        }
    }
}

/// A session with exclusive ownership of the in-memory book and one ordered
/// history of the latest 50 successful edits. Each edit is persisted before
/// recording it. This is a synchronous domain integration, not an autosave
/// policy or a GTK editor. Recover and reopen after a storage failure; an
/// error can occur after an on-disk change has become visible. From then on
/// every edit, Undo and Redo reports [`Error::ReopenRequired`].
///
/// The session owns its [`Library`] handle, so it borrows nothing from its
/// creator. A caller that keeps a clone can still write to the same books;
/// the session's next mutation of a book changed that way is a conflict.
pub struct EditingSession {
    library: Library,
    book: OpenedBook,
    actions: VecDeque<Action>,
    cursor: usize,
    failed: bool,
}

impl EditingSession {
    /// Load a fresh book without history. Pending recovery prevents opening.
    ///
    /// # Errors
    /// Those of [`Library::load`], including [`Error::RecoveryRequired`].
    pub fn open(library: Library, id: Uuid) -> Result<Self> {
        let book = library.load(id)?;
        Ok(Self {
            library,
            book,
            actions: VecDeque::new(),
            cursor: 0,
            failed: false,
        })
    }

    /// The current in-memory snapshot, available for projection and command
    /// preparation. After a storage error it must not be used for new edits.
    pub fn book(&self) -> &OpenedBook {
        &self.book
    }

    /// Persist a text replacement and record it only if prose changes.
    ///
    /// # Errors
    /// Rejects invalid selections or text, and [`Error::ProtectedContent`] for a
    /// selection that would split or remove an unknown inline or block; none of
    /// these changes history. A storage failure, including
    /// [`Error::ExternalChange`] for a file changed behind the session,
    /// invalidates the session.
    pub fn replace(
        &mut self,
        start: Position,
        end: Position,
        replacement: &str,
    ) -> Result<Position> {
        self.require_active()?;
        let before = Manuscript::from_book(&self.book)?;
        self.replace_in(before, start, end, replacement)
    }

    /// Apply a buffer edit using Unicode scalar offsets in a known projection.
    /// Both text and chapter spans must still match, even if a reorder left
    /// the visible text unchanged. The returned caret is a logical position.
    ///
    /// # Errors
    /// Rejects stale projections, invalid offsets or text, and
    /// [`Error::ProtectedContent`], without changing history; storage errors
    /// (including [`Error::ExternalChange`]) invalidate the session.
    pub fn replace_projected(
        &mut self,
        expected: &Projection,
        start: usize,
        end: usize,
        replacement: &str,
    ) -> Result<Position> {
        self.require_active()?;
        let before = Manuscript::from_book(&self.book)?;
        if &before.project() != expected {
            return Err(Error::StaleProjection);
        }
        let start = expected.position(start)?;
        let end = expected.position(end)?;
        self.replace_in(before, start, end, replacement)
    }

    /// Persist a group of projected replacements as one text history action.
    /// Each range addresses the logical projection after preceding replacements,
    /// including preserved virtual chapter separators. Validate the entire group
    /// in memory before writing. Return the final caret, or None for an empty
    /// group. A net no-op does not discard redo history.
    ///
    /// # Errors
    /// Rejects stale projections, invalid offsets or text without persisting
    /// any part of the group; storage errors invalidate the session.
    pub fn replace_projected_batch(
        &mut self,
        expected: &Projection,
        edits: &[ProjectedEdit<'_>],
    ) -> Result<Option<Position>> {
        let mut group = self.begin_projected_group(expected)?;
        for edit in edits {
            group.replace(edit)?;
        }
        self.commit_projected_group(group)
    }

    /// Begin a temporary user action without writing to disk or history.
    /// The caller can preview replacements and discard the group on cancel.
    ///
    /// # Errors
    /// Rejects inactive sessions and stale projections.
    pub fn begin_projected_group(&self, expected: &Projection) -> Result<ProjectedGroup> {
        self.require_active()?;
        let before = Manuscript::from_book(&self.book)?;
        if &before.project() != expected {
            return Err(Error::StaleProjection);
        }
        Ok(ProjectedGroup::new(self.book.manifest.book.id, before))
    }

    /// Publish a validated group as one durable history action.
    ///
    /// # Errors
    /// Rejects failed groups, a different book or a changed baseline without
    /// recording any edit. Storage errors invalidate the session.
    pub fn commit_projected_group(&mut self, group: ProjectedGroup) -> Result<Option<Position>> {
        self.require_active()?;
        let before = Manuscript::from_book(&self.book)?;
        let (after, caret) = group.into_candidate(self.book.manifest.book.id, &before)?;
        self.persist_text(before, after)?;
        Ok(caret)
    }

    fn replace_in(
        &mut self,
        before: Manuscript,
        start: Position,
        end: Position,
        replacement: &str,
    ) -> Result<Position> {
        let mut after = before.clone();
        let caret = after.replace(start, end, replacement)?.caret;
        self.persist_text(before, after)?;
        Ok(caret)
    }

    /// Saves the edit and records it, with `before` as the state to restore on
    /// Undo and, as the state to restore on Redo, the manuscript the save left
    /// in the book. The save may have given identifiers to sections (FR-09,
    /// FR-12), so `after` as the caller built it is not what is on disk;
    /// recording the refreshed book makes Redo write the same identifiers
    /// (MR-08, EC-29). Undo and Redo do not assign again, and a section file the
    /// edit copied is outside the history (MR-12).
    fn persist_text(&mut self, before: Manuscript, after: Manuscript) -> Result<()> {
        if before != after {
            self.library
                .save_manuscript(&mut self.book, &after)
                .inspect_err(|_| self.failed = true)?;
            // The write is already durable: if the book cannot be read back as a
            // manuscript, the session no longer matches the disk.
            let persisted =
                Manuscript::from_book(&self.book).inspect_err(|_| self.failed = true)?;
            self.record(Action::Text {
                before,
                after: persisted,
            });
        }
        Ok(())
    }

    /// Persist a structural command and record it only if metadata changes.
    ///
    /// # Errors
    /// Command or storage errors invalidate the session.
    pub fn execute(&mut self, command: StructuralCommand) -> Result<bool> {
        self.require_active()?;
        let before = self.book.manifest.clone();
        command
            .apply(&self.library, &mut self.book)
            .inspect_err(|_| self.failed = true)?;
        if before == self.book.manifest {
            return Ok(false);
        }
        self.record(Action::Structure(Box::new(command)));
        Ok(true)
    }

    /// Revert the latest text or structural edit, advancing history only
    /// after a successful durable operation.
    ///
    /// # Errors
    /// Storage errors invalidate the session without moving the cursor.
    pub fn undo(&mut self) -> Result<bool> {
        self.require_active()?;
        let Some(index) = self.cursor.checked_sub(1) else {
            return Ok(false);
        };
        self.actions[index]
            .revert(&self.library, &mut self.book)
            .inspect_err(|_| self.failed = true)?;
        self.cursor = index;
        Ok(true)
    }

    /// Reapply the next edit, if present.
    ///
    /// # Errors
    /// Storage errors invalidate the session without moving the cursor.
    pub fn redo(&mut self) -> Result<bool> {
        self.require_active()?;
        let Some(action) = self.actions.get(self.cursor) else {
            return Ok(false);
        };
        action
            .apply(&self.library, &mut self.book)
            .inspect_err(|_| self.failed = true)?;
        self.cursor += 1;
        Ok(true)
    }

    /// Whether Undo can be offered without using a stale session.
    #[must_use]
    pub fn can_undo(&self) -> bool {
        !self.failed && self.cursor > 0
    }

    /// Whether Redo can be offered without using a stale session.
    #[must_use]
    pub fn can_redo(&self) -> bool {
        !self.failed && self.cursor < self.actions.len()
    }

    /// Whether a storage failure requires recovery or reopening the book.
    #[must_use]
    pub fn requires_reopen(&self) -> bool {
        self.failed
    }

    fn require_active(&self) -> Result<()> {
        if self.failed {
            return Err(Error::ReopenRequired);
        }
        Ok(())
    }

    fn record(&mut self, action: Action) {
        self.actions.truncate(self.cursor);
        self.actions.push_back(action);
        if self.actions.len() > HISTORY_LIMIT {
            self.actions.pop_front();
        }
        self.cursor = self.actions.len();
    }
}

#[cfg(test)]
mod section_identity_tests;
#[cfg(test)]
mod tests;
