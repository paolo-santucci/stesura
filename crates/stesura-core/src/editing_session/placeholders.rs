//! Placeholder commands of the session: insert, reword and resolve.
//!
//! A placeholder is one atomic inline of the text, so it follows the text
//! wherever a cut, a split, a merge or a reorder takes it, and no command here
//! has to track positions: each one finds its placeholder by identity.

use super::*;
use crate::manuscript::Placeholder;

impl EditingSession {
    /// Inserts a placeholder at `at` and returns its identity with the outcome;
    /// the caret follows the mark. One closed history entry, memory only.
    ///
    /// The first [`EditingSession::set_reminder`] on it, while nothing else was
    /// edited, completes this entry: one Undo removes the mark and its reminder.
    ///
    /// # Errors
    /// [`Error::InvalidLocation`] for an unknown chapter or an offset past the
    /// end, [`Error::ProtectedContent`] on a scene break or inside content this
    /// build does not edit. Nothing changes on error.
    pub fn insert_placeholder(
        &mut self,
        at: Position,
        reminder: &str,
    ) -> Result<(PlaceholderId, EditOutcome)> {
        let current = self
            .live
            .chapters()
            .iter()
            .find(|chapter| chapter.id() == at.chapter)
            .cloned()
            .ok_or(Error::InvalidLocation)?;
        let id = PlaceholderId::new();
        let edited = current.with_placeholder_at(at.offset, id, &one_line(reminder))?;
        let outcome = self.record_block_edit(&current, edited, at, 1);
        self.fresh_placeholder = Some(id);
        Ok((id, outcome))
    }

    /// Sets the reminder of placeholder `id`. Line breaks and other control
    /// characters become spaces, because a reminder is one line of the file.
    /// Memory only; the text of the manuscript does not change.
    ///
    /// # Errors
    /// [`Error::InvalidLocation`] when no chapter holds the placeholder, and
    /// [`Error::UnsupportedText`] for a reminder holding U+FFFC.
    pub fn set_reminder(&mut self, id: PlaceholderId, reminder: &str) -> Result<EditOutcome> {
        let placed = self.placed(id)?;
        let reminder = one_line(reminder);
        if placed.reminder == reminder {
            return Ok(EditOutcome::Unchanged);
        }
        let current = self
            .live
            .chapters()
            .iter()
            .find(|chapter| chapter.id() == placed.at.chapter)
            .cloned()
            .ok_or(Error::InvalidLocation)?;
        let edited = current
            .with_reminder(id, &reminder)?
            .ok_or(Error::InvalidLocation)?;
        let before = self.live.clone();
        self.live.replace_shared(&current, &Arc::new(edited));
        self.identify.insert(placed.at.chapter);
        self.deletion_run = None;
        // The mark keeps its place: one scalar is redrawn.
        let changes = vec![ChapterChange {
            chapter: placed.at.chapter,
            old: placed.at.offset..placed.at.offset + 1,
            new_len: 1,
        }];
        let caret = Position {
            chapter: placed.at.chapter,
            offset: placed.at.offset + 1,
        };
        let report = ChangeReport {
            chapters: changes.clone(),
            structure_changed: false,
        };
        let completes = self.fresh_placeholder.take() == Some(id)
            && self.history.amend_latest(&before, &self.live);
        if !completes {
            let after = self.live.clone();
            let when = self.clock.now().saturating_duration_since(self.origin);
            let step = vec![Step::Text { before, after }];
            self.history.record_group(step, caret, caret, changes, when);
        }
        self.mark_dirty();
        Ok(EditOutcome::Applied { caret, report })
    }

    /// Resolves placeholder `id`: the mark leaves the text and nothing else
    /// changes. One closed history entry, so Undo brings it back with its
    /// identity and its reminder.
    ///
    /// # Errors
    /// [`Error::InvalidLocation`] when no chapter holds the placeholder.
    pub fn resolve_placeholder(&mut self, id: PlaceholderId) -> Result<EditOutcome> {
        let start = self.placed(id)?.at;
        let end = Position {
            chapter: start.chapter,
            offset: start.offset + 1,
        };
        // A group of its own: the deletion must not join a run of Backspaces.
        self.close_group();
        let outcome = self.replace(TextEdit {
            start,
            end,
            text: "",
            source: EditSource::Paste,
        });
        self.close_group();
        outcome
    }

    fn placed(&self, id: PlaceholderId) -> Result<Placeholder> {
        self.live
            .placeholders()
            .into_iter()
            .find(|placeholder| placeholder.id == id)
            .ok_or(Error::InvalidLocation)
    }
}

/// `reminder` as one line: every run of white space and control characters is one
/// space, and none is left at the edges.
fn one_line(reminder: &str) -> String {
    reminder
        .split(|c: char| c.is_whitespace() || c.is_control())
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}
