//! Application-level history of durable text and structural edits.
//! The storage layer owns transactions and the manuscript owns text semantics.

use crate::manuscript::{Manuscript, Position, Projection};
use crate::storage::{Library, OpenedBook, StructuralCommand};
use crate::{Error, Result};
use std::collections::VecDeque;
use uuid::Uuid;

const HISTORY_LIMIT: usize = 50;

mod projected_group;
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
        let caret = after.replace(start, end, replacement)?;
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
mod tests {
    use super::*;
    use crate::document::model::{Block, Inline};
    use crate::storage::{ChapterDeletion, ChapterMerge, ChapterMetadataChange, ChapterSplit};
    use std::collections::BTreeMap;
    use std::fs;
    use std::path::{Path, PathBuf};

    #[test]
    fn text_and_structure_share_one_chronological_history() {
        let root = tempfile::tempdir().unwrap();
        let library = Library::open(root.path()).unwrap();
        let mut book = library.create("Book", "it-IT").unwrap();
        let id = book.manifest.book.id;
        let first = book.manifest.chapters[0].id;
        library.save_chapter(&mut book, first, "È 🌱").unwrap();
        let mut session = EditingSession::open(library.clone(), id).unwrap();
        let point = Position {
            chapter: first,
            offset: 3,
        };
        session.replace(point, point, " fine").unwrap();
        let split = ChapterSplit::prepare(session.book(), first, 2).unwrap();
        let suffix = split.inserted_id();
        assert!(session.execute(StructuralCommand::Split(split)).unwrap());
        let point = Position {
            chapter: suffix,
            offset: 1,
        };
        session.replace(point, point, "漢").unwrap();
        assert_eq!(session.book().chapter_prose(suffix).unwrap(), "🌱漢 fine");

        assert!(session.undo().unwrap());
        assert_eq!(session.book().chapter_prose(suffix).unwrap(), "🌱 fine");
        assert!(session.undo().unwrap());
        assert_eq!(session.book().chapter_prose(first).unwrap(), "È 🌱 fine");
        assert!(session.undo().unwrap());
        assert_eq!(session.book().chapter_prose(first).unwrap(), "È 🌱");
        assert!(!session.undo().unwrap());

        for _ in 0..3 {
            assert!(session.redo().unwrap());
        }
        assert!(!session.redo().unwrap());
        let saved = library.load(id).unwrap();
        assert_eq!(saved.manifest.chapters[1].id, suffix);
        assert_eq!(saved.chapter_prose(suffix).unwrap(), "🌱漢 fine");
    }

    #[test]
    fn noops_preserve_redo_and_new_text_discards_structural_redo() {
        let root = tempfile::tempdir().unwrap();
        let library = Library::open(root.path()).unwrap();
        let book = library.create("Book", "it-IT").unwrap();
        let id = book.manifest.book.id;
        let first = book.manifest.chapters[0].id;
        let mut session = EditingSession::open(library.clone(), id).unwrap();
        let rename = ChapterMetadataChange::rename(session.book(), first, Some("A")).unwrap();
        assert!(session
            .execute(StructuralCommand::Metadata(rename))
            .unwrap());
        assert!(session.undo().unwrap());

        let point = Position {
            chapter: first,
            offset: 0,
        };
        assert!(matches!(
            session.replace(point, point, "\0"),
            Err(Error::UnsupportedText)
        ));
        session.replace(point, point, "").unwrap();
        let noop = ChapterMetadataChange::rename(session.book(), first, None).unwrap();
        assert!(!session.execute(StructuralCommand::Metadata(noop)).unwrap());
        assert!(session.redo().unwrap());
        assert!(session.undo().unwrap());
        session.replace(point, point, "New").unwrap();
        assert!(!session.redo().unwrap());
        assert!(session.undo().unwrap());
        assert_eq!(session.book().chapter_prose(first).unwrap(), "");
        assert_eq!(session.book().manifest.chapters[0].title, None);
    }

    #[test]
    fn history_availability_tracks_branching_and_storage_failure() {
        let root = tempfile::tempdir().unwrap();
        let library = Library::open(root.path()).unwrap();
        let mut book = library.create("Book", "it-IT").unwrap();
        let id = book.manifest.book.id;
        let first = book.manifest.chapters[0].id;
        let mut session = EditingSession::open(library.clone(), id).unwrap();
        let point = Position {
            chapter: first,
            offset: 0,
        };

        assert!(!session.can_undo());
        assert!(!session.can_redo());
        assert!(!session.requires_reopen());
        session.replace(point, point, "Draft").unwrap();
        assert!(session.can_undo());
        assert!(!session.can_redo());
        assert!(session.undo().unwrap());
        assert!(!session.can_undo());
        assert!(session.can_redo());
        session.replace(point, point, "").unwrap();
        assert!(session.can_redo());
        session.replace(point, point, "New").unwrap();
        assert!(session.can_undo());
        assert!(!session.can_redo());

        book = library.load(id).unwrap();
        library.save_chapter(&mut book, first, "External").unwrap();
        assert_external_change(session.undo());
        assert!(session.requires_reopen());
        assert!(!session.can_undo());
        assert!(!session.can_redo());
        assert_eq!(
            library.load(id).unwrap().chapter_prose(first).unwrap(),
            "External"
        );
    }

    #[test]
    fn mixed_history_retains_exactly_the_latest_fifty_actions() {
        let root = tempfile::tempdir().unwrap();
        let library = Library::open(root.path()).unwrap();
        let book = library.create("Book", "it-IT").unwrap();
        let id = book.manifest.book.id;
        let first = book.manifest.chapters[0].id;
        let mut session = EditingSession::open(library.clone(), id).unwrap();

        let initial =
            ChapterMetadataChange::rename(session.book(), first, Some("Initial")).unwrap();
        assert!(session
            .execute(StructuralCommand::Metadata(initial))
            .unwrap());
        for offset in 0..25 {
            let title = format!("Chapter {offset}");
            let rename =
                ChapterMetadataChange::rename(session.book(), first, Some(&title)).unwrap();
            assert!(session
                .execute(StructuralCommand::Metadata(rename))
                .unwrap());
            let point = Position {
                chapter: first,
                offset,
            };
            session.replace(point, point, "è").unwrap();
        }

        for _ in 0..50 {
            assert!(session.can_undo());
            assert!(session.undo().unwrap());
        }
        assert!(!session.can_undo());
        assert!(!session.undo().unwrap());
        let saved = library.load(id).unwrap();
        assert_eq!(saved.manifest.chapters[0].title.as_deref(), Some("Initial"));
        assert_eq!(saved.chapter_prose(first).unwrap(), "");

        for _ in 0..50 {
            assert!(session.can_redo());
            assert!(session.redo().unwrap());
        }
        assert!(!session.can_redo());
        assert!(!session.redo().unwrap());
        let saved = library.load(id).unwrap();
        assert_eq!(
            saved.manifest.chapters[0].title.as_deref(),
            Some("Chapter 24")
        );
        assert_eq!(saved.chapter_prose(first).unwrap(), "è".repeat(25));
    }

    #[test]
    fn projected_edit_maps_unicode_and_preserves_chapter_identity() {
        let root = tempfile::tempdir().unwrap();
        let library = Library::open(root.path()).unwrap();
        let mut book = library.create("Book", "it-IT").unwrap();
        let id = book.manifest.book.id;
        let first = book.manifest.chapters[0].id;
        library.save_chapter(&mut book, first, "È🌱").unwrap();
        let second = library.append_chapter(&mut book, None, "漢fine").unwrap();
        let mut session = EditingSession::open(library.clone(), id).unwrap();
        let projection = Manuscript::from_book(session.book()).unwrap().project();

        let caret = session.replace_projected(&projection, 1, 4, "é").unwrap();
        assert_eq!(
            caret,
            Position {
                chapter: first,
                offset: 2,
            }
        );
        let saved = library.load(id).unwrap();
        assert_eq!(saved.chapter_prose(first).unwrap(), "Èé");
        assert_eq!(saved.chapter_prose(second).unwrap(), "fine");
        assert_eq!(saved.manifest.chapters[1].id, second);

        assert!(session.undo().unwrap());
        let saved = library.load(id).unwrap();
        assert_eq!(saved.chapter_prose(first).unwrap(), "È🌱");
        assert_eq!(saved.chapter_prose(second).unwrap(), "漢fine");
        assert!(session.redo().unwrap());
        let saved = library.load(id).unwrap();
        assert_eq!(saved.chapter_prose(first).unwrap(), "Èé");
        assert_eq!(saved.chapter_prose(second).unwrap(), "fine");
    }

    #[test]
    fn stale_projection_with_identical_text_cannot_edit_reordered_chapters() {
        let root = tempfile::tempdir().unwrap();
        let library = Library::open(root.path()).unwrap();
        let mut book = library.create("Book", "it-IT").unwrap();
        let id = book.manifest.book.id;
        let first = book.manifest.chapters[0].id;
        library.save_chapter(&mut book, first, "same").unwrap();
        let second = library.append_chapter(&mut book, None, "same").unwrap();
        let mut session = EditingSession::open(library.clone(), id).unwrap();
        let stale = Manuscript::from_book(session.book()).unwrap().project();
        let reorder = ChapterMetadataChange::reorder(session.book(), second, 0).unwrap();
        assert!(session
            .execute(StructuralCommand::Metadata(reorder))
            .unwrap());
        let current = Manuscript::from_book(session.book()).unwrap().project();
        assert_eq!(stale.text, current.text);
        assert!(matches!(
            session.replace_projected(&stale, 0, 1, "X"),
            Err(Error::StaleProjection)
        ));
        assert!(matches!(
            session.replace_projected(&current, 0, 99, "X"),
            Err(Error::InvalidLocation)
        ));
        assert!(matches!(
            session.replace_projected(&current, 1, 0, "X"),
            Err(Error::InvalidLocation)
        ));
        assert!(!session.requires_reopen());
        assert!(session.undo().unwrap());
        assert!(!session.can_undo());
        assert!(session.can_redo());
        let saved = library.load(id).unwrap();
        assert_eq!(saved.manifest.chapters[0].id, first);
        assert_eq!(saved.chapter_prose(first).unwrap(), "same");
        assert_eq!(saved.chapter_prose(second).unwrap(), "same");
    }

    #[test]
    fn projected_batch_is_one_durable_history_action() {
        let root = tempfile::tempdir().unwrap();
        let library = Library::open(root.path()).unwrap();
        let mut book = library.create("Book", "it-IT").unwrap();
        let id = book.manifest.book.id;
        let first = book.manifest.chapters[0].id;
        library.save_chapter(&mut book, first, "È🌱").unwrap();
        let second = library.append_chapter(&mut book, None, "漢fine").unwrap();
        let mut session = EditingSession::open(library.clone(), id).unwrap();
        let projection = Manuscript::from_book(session.book()).unwrap().project();
        let edits = [
            ProjectedEdit {
                start: 1,
                end: 2,
                replacement: "",
            },
            ProjectedEdit {
                start: 2,
                end: 2,
                replacement: "é",
            },
        ];

        assert_eq!(
            session
                .replace_projected_batch(&projection, &edits)
                .unwrap(),
            Some(Position {
                chapter: second,
                offset: 1,
            })
        );
        let saved = library.load(id).unwrap();
        assert_eq!(saved.chapter_prose(first).unwrap(), "È");
        assert_eq!(saved.chapter_prose(second).unwrap(), "é漢fine");
        assert!(session.undo().unwrap());
        assert!(!session.can_undo());
        let saved = library.load(id).unwrap();
        assert_eq!(saved.chapter_prose(first).unwrap(), "È🌱");
        assert_eq!(saved.chapter_prose(second).unwrap(), "漢fine");
        assert!(session.redo().unwrap());
        assert!(!session.can_redo());
        let saved = library.load(id).unwrap();
        assert_eq!(saved.chapter_prose(first).unwrap(), "È");
        assert_eq!(saved.chapter_prose(second).unwrap(), "é漢fine");
    }

    #[test]
    fn invalid_projected_batch_preserves_prose_and_redo() {
        let root = tempfile::tempdir().unwrap();
        let library = Library::open(root.path()).unwrap();
        let mut book = library.create("Book", "it-IT").unwrap();
        let id = book.manifest.book.id;
        let first = book.manifest.chapters[0].id;
        library.save_chapter(&mut book, first, "È").unwrap();
        let mut session = EditingSession::open(library.clone(), id).unwrap();
        let point = Position {
            chapter: first,
            offset: 1,
        };
        session.replace(point, point, "🌱").unwrap();
        assert!(session.undo().unwrap());
        let projection = Manuscript::from_book(session.book()).unwrap().project();
        let edits = [
            ProjectedEdit {
                start: 0,
                end: 1,
                replacement: "漢",
            },
            ProjectedEdit {
                start: 1,
                end: 99,
                replacement: "",
            },
        ];

        assert!(matches!(
            session.replace_projected_batch(&projection, &edits),
            Err(Error::InvalidLocation)
        ));
        assert!(!session.requires_reopen());
        assert!(!session.can_undo());
        assert!(session.can_redo());
        assert_eq!(session.book().chapter_prose(first).unwrap(), "È");
        assert_eq!(library.load(id).unwrap().chapter_prose(first).unwrap(), "È");
        assert!(session.redo().unwrap());
        assert_eq!(
            library.load(id).unwrap().chapter_prose(first).unwrap(),
            "È🌱"
        );
    }

    #[test]
    fn empty_and_net_noop_batches_preserve_redo() {
        let root = tempfile::tempdir().unwrap();
        let library = Library::open(root.path()).unwrap();
        let book = library.create("Book", "it-IT").unwrap();
        let id = book.manifest.book.id;
        let first = book.manifest.chapters[0].id;
        let mut session = EditingSession::open(library.clone(), id).unwrap();
        let point = Position {
            chapter: first,
            offset: 0,
        };
        session.replace(point, point, "Draft").unwrap();
        assert!(session.undo().unwrap());
        let projection = Manuscript::from_book(session.book()).unwrap().project();
        assert_eq!(
            session.replace_projected_batch(&projection, &[]).unwrap(),
            None
        );
        let edits = [
            ProjectedEdit {
                start: 0,
                end: 0,
                replacement: "🌱",
            },
            ProjectedEdit {
                start: 0,
                end: 1,
                replacement: "",
            },
        ];
        assert_eq!(
            session
                .replace_projected_batch(&projection, &edits)
                .unwrap(),
            Some(point)
        );
        assert!(!session.can_undo());
        assert!(session.can_redo());
        assert_eq!(library.load(id).unwrap().chapter_prose(first).unwrap(), "");
        assert!(session.redo().unwrap());
        assert_eq!(
            library.load(id).unwrap().chapter_prose(first).unwrap(),
            "Draft"
        );
    }

    #[test]
    fn staged_group_previews_without_writing_and_commits_one_action() {
        let root = tempfile::tempdir().unwrap();
        let library = Library::open(root.path()).unwrap();
        let mut book = library.create("Book", "it-IT").unwrap();
        let id = book.manifest.book.id;
        let first = book.manifest.chapters[0].id;
        library.save_chapter(&mut book, first, "È🌱").unwrap();
        let second = library.append_chapter(&mut book, None, "漢").unwrap();
        let mut session = EditingSession::open(library.clone(), id).unwrap();
        let projection = Manuscript::from_book(session.book()).unwrap().project();
        let mut group = session.begin_projected_group(&projection).unwrap();
        group
            .replace(&ProjectedEdit {
                start: 1,
                end: 4,
                replacement: "é",
            })
            .unwrap();
        assert_eq!(group.preview().text, "Èé\n");
        group
            .replace(&ProjectedEdit {
                start: 3,
                end: 3,
                replacement: "漢",
            })
            .unwrap();
        assert_eq!(group.preview().text, "Èé\n漢");
        let saved = library.load(id).unwrap();
        assert_eq!(saved.chapter_prose(first).unwrap(), "È🌱");
        assert!(!session.can_undo());

        assert_eq!(
            session.commit_projected_group(group).unwrap(),
            Some(Position {
                chapter: second,
                offset: 1,
            })
        );
        let saved = library.load(id).unwrap();
        assert_eq!(saved.chapter_prose(first).unwrap(), "Èé");
        assert!(session.undo().unwrap());
        assert!(!session.can_undo());
        let saved = library.load(id).unwrap();
        assert_eq!(saved.chapter_prose(first).unwrap(), "È🌱");
        assert!(session.redo().unwrap());
        let saved = library.load(id).unwrap();
        assert_eq!(saved.chapter_prose(first).unwrap(), "Èé");
    }

    #[test]
    fn discarded_or_invalid_staged_group_preserves_redo() {
        let root = tempfile::tempdir().unwrap();
        let library = Library::open(root.path()).unwrap();
        let book = library.create("Book", "it-IT").unwrap();
        let id = book.manifest.book.id;
        let first = book.manifest.chapters[0].id;
        let mut session = EditingSession::open(library.clone(), id).unwrap();
        let point = Position {
            chapter: first,
            offset: 0,
        };
        session.replace(point, point, "Draft").unwrap();
        assert!(session.undo().unwrap());
        let projection = Manuscript::from_book(session.book()).unwrap().project();
        let insert = ProjectedEdit {
            start: 0,
            end: 0,
            replacement: "🌱",
        };
        let mut abandoned = session.begin_projected_group(&projection).unwrap();
        abandoned.replace(&insert).unwrap();
        drop(abandoned);
        let mut invalid = session.begin_projected_group(&projection).unwrap();
        invalid.replace(&insert).unwrap();
        let out_of_range = ProjectedEdit {
            start: 1,
            end: 99,
            replacement: "",
        };
        assert!(matches!(
            invalid.replace(&out_of_range),
            Err(Error::InvalidLocation)
        ));
        assert!(matches!(
            invalid.replace(&insert),
            Err(Error::StaleProjection)
        ));
        assert!(matches!(
            session.commit_projected_group(invalid),
            Err(Error::StaleProjection)
        ));
        assert!(!session.requires_reopen());
        assert!(!session.can_undo());
        assert!(session.can_redo());
        assert_eq!(library.load(id).unwrap().chapter_prose(first).unwrap(), "");
        assert!(session.redo().unwrap());
    }

    #[test]
    fn staged_group_rejects_reordered_identical_chapters() {
        let root = tempfile::tempdir().unwrap();
        let library = Library::open(root.path()).unwrap();
        let mut book = library.create("Book", "it-IT").unwrap();
        let id = book.manifest.book.id;
        let first = book.manifest.chapters[0].id;
        library.save_chapter(&mut book, first, "same").unwrap();
        let second = library.append_chapter(&mut book, None, "same").unwrap();
        let mut session = EditingSession::open(library.clone(), id).unwrap();
        let projection = Manuscript::from_book(session.book()).unwrap().project();
        let mut group = session.begin_projected_group(&projection).unwrap();
        group
            .replace(&ProjectedEdit {
                start: 0,
                end: 1,
                replacement: "X",
            })
            .unwrap();
        let reorder = ChapterMetadataChange::reorder(session.book(), second, 0).unwrap();
        assert!(session
            .execute(StructuralCommand::Metadata(reorder))
            .unwrap());
        assert!(matches!(
            session.commit_projected_group(group),
            Err(Error::StaleProjection)
        ));
        assert!(!session.requires_reopen());
        let saved = library.load(id).unwrap();
        assert_eq!(saved.manifest.chapters[0].id, second);
        assert_eq!(saved.chapter_prose(first).unwrap(), "same");
        assert_eq!(saved.chapter_prose(second).unwrap(), "same");
        assert!(session.undo().unwrap());
        assert!(!session.can_undo());
    }

    #[test]
    fn staged_group_rejects_another_book_and_changed_prose() {
        let root = tempfile::tempdir().unwrap();
        let library = Library::open(root.path()).unwrap();
        let book = library.create("Book", "it-IT").unwrap();
        let id = book.manifest.book.id;
        let first = book.manifest.chapters[0].id;
        let another = library.create("Another", "it-IT").unwrap();
        let mut other = EditingSession::open(library.clone(), another.manifest.book.id).unwrap();
        let mut session = EditingSession::open(library.clone(), id).unwrap();
        let projection = Manuscript::from_book(session.book()).unwrap().project();
        let edit = ProjectedEdit {
            start: 0,
            end: 0,
            replacement: "🌱",
        };
        let mut wrong_book = session.begin_projected_group(&projection).unwrap();
        wrong_book.replace(&edit).unwrap();
        assert!(matches!(
            other.commit_projected_group(wrong_book),
            Err(Error::StaleProjection)
        ));
        assert!(!other.can_undo());
        let mut stale = session.begin_projected_group(&projection).unwrap();
        stale.replace(&edit).unwrap();
        let point = Position {
            chapter: first,
            offset: 0,
        };
        session.replace(point, point, "New").unwrap();
        assert!(matches!(
            session.commit_projected_group(stale),
            Err(Error::StaleProjection)
        ));
        let saved = library.load(id).unwrap();
        assert_eq!(saved.chapter_prose(first).unwrap(), "New");
        assert!(session.undo().unwrap());
        assert!(!session.can_undo());
    }

    #[test]
    fn storage_conflict_blocks_further_history_until_reopen() {
        let root = tempfile::tempdir().unwrap();
        let library = Library::open(root.path()).unwrap();
        let mut book = library.create("Book", "it-IT").unwrap();
        let id = book.manifest.book.id;
        let first = book.manifest.chapters[0].id;
        let mut session = EditingSession::open(library.clone(), id).unwrap();
        let point = Position {
            chapter: first,
            offset: 0,
        };
        session.replace(point, point, "Draft").unwrap();
        book = library.load(id).unwrap();
        library.save_chapter(&mut book, first, "External").unwrap();

        assert_external_change(session.undo());
        assert!(matches!(session.redo(), Err(Error::ReopenRequired)));
        assert!(matches!(
            session.replace(point, point, "New"),
            Err(Error::ReopenRequired)
        ));
        assert_eq!(
            library.load(id).unwrap().chapter_prose(first).unwrap(),
            "External"
        );
        let mut reopened = EditingSession::open(library.clone(), id).unwrap();
        assert!(!reopened.undo().unwrap());
        assert_eq!(reopened.book().chapter_prose(first).unwrap(), "External");
    }

    // Text and structural history behaviour, observed through the session.

    /// A fresh library holding one book with a chapter per entry of `prose`.
    fn book_with(prose: &[&str]) -> (tempfile::TempDir, Library, OpenedBook) {
        let root = tempfile::tempdir().unwrap();
        let library = Library::open(root.path()).unwrap();
        let mut book = library.create("Book", "it-IT").unwrap();
        let first = book.manifest.chapters[0].id;
        library.save_chapter(&mut book, first, prose[0]).unwrap();
        for text in &prose[1..] {
            library.append_chapter(&mut book, None, text).unwrap();
        }
        (root, library, book)
    }

    /// Every file below the books directory with its bytes, to prove that a
    /// refused operation wrote nothing.
    fn snapshot(root: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
        let mut files = BTreeMap::new();
        let mut pending = vec![root.join("books")];
        // Walk the whole tree: chapters, manifests, archives and journals.
        while let Some(directory) = pending.pop() {
            for entry in fs::read_dir(directory).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    pending.push(path);
                } else {
                    let bytes = fs::read(&path).unwrap();
                    files.insert(path, bytes);
                }
            }
        }
        files
    }

    fn chapter_ids(book: &OpenedBook) -> Vec<Uuid> {
        book.manifest.chapters.iter().map(|c| c.id).collect()
    }

    fn prose(book: &OpenedBook) -> Vec<String> {
        chapter_ids(book)
            .into_iter()
            .map(|id| book.chapter_prose(id).unwrap().to_owned())
            .collect()
    }

    /// A file changed by another handle since this session read it (FR-20).
    fn assert_external_change<T: std::fmt::Debug>(result: Result<T>) {
        assert!(matches!(result, Err(Error::ExternalChange)), "{result:?}");
    }

    #[test]
    fn mixed_structural_commands_undo_and_redo_in_order() {
        // The first pass edits a restored chapter externally between two Undo
        // steps; the second completes the round trip undisturbed.
        for external_save in [true, false] {
            let (_root, library, start) = book_with(&["È 🌱", "漢字"]);
            let id = start.manifest.book.id;
            let first = start.manifest.chapters[0].id;
            let other = start.manifest.chapters[1].id;
            let mut session = EditingSession::open(library.clone(), id).unwrap();

            let split = ChapterSplit::prepare(session.book(), first, 2).unwrap();
            let suffix = split.inserted_id();
            assert!(session.execute(StructuralCommand::Split(split)).unwrap());
            let merge = ChapterMerge::prepare(session.book(), first, suffix).unwrap();
            assert!(session.execute(StructuralCommand::Merge(merge)).unwrap());
            let rename =
                ChapterMetadataChange::rename(session.book(), first, Some("Title")).unwrap();
            assert!(session
                .execute(StructuralCommand::Metadata(rename))
                .unwrap());
            let movement = ChapterMetadataChange::reorder(session.book(), other, 0).unwrap();
            assert!(session
                .execute(StructuralCommand::Metadata(movement))
                .unwrap());
            let deletion = ChapterDeletion::prepare(session.book(), other).unwrap();
            assert!(session
                .execute(StructuralCommand::Delete(deletion))
                .unwrap());
            let final_manifest = session.book().manifest.clone();

            assert!(session.undo().unwrap());
            if external_save {
                let mut external = library.load(id).unwrap();
                library
                    .save_chapter(&mut external, other, "Later 漢字")
                    .unwrap();
                assert_external_change(session.undo());
                assert!(session.requires_reopen());
                let saved = library.load(id).unwrap();
                assert_eq!(saved.chapter_prose(other).unwrap(), "Later 漢字");
                continue;
            }
            for _ in 0..4 {
                assert!(session.undo().unwrap());
            }
            assert!(!session.undo().unwrap());
            assert_eq!(session.book().manifest, start.manifest);
            assert_eq!(chapter_ids(session.book()), [first, other]);
            assert_eq!(prose(session.book()), ["È 🌱", "漢字"]);

            for _ in 0..5 {
                assert!(session.redo().unwrap());
            }
            assert!(!session.redo().unwrap());
            let saved = library.load(id).unwrap();
            assert_eq!(saved.manifest, final_manifest);
            // Merging the halves of a split paragraph keeps two paragraphs:
            // visible text is left + virtual newline + right (plan TASK-31).
            assert_eq!(prose(&saved), ["È \n🌱"]);
        }
    }

    #[test]
    fn text_edit_after_structural_undo_shares_the_single_history() {
        let (_root, library, start) = book_with(&["È 🌱", "漢字"]);
        let id = start.manifest.book.id;
        let first = start.manifest.chapters[0].id;
        let mut session = EditingSession::open(library.clone(), id).unwrap();

        let split = ChapterSplit::prepare(session.book(), first, 2).unwrap();
        assert!(session.execute(StructuralCommand::Split(split)).unwrap());
        assert!(session.undo().unwrap());
        let point = Position {
            chapter: first,
            offset: 0,
        };
        session.replace(point, point, "A ").unwrap();
        assert!(!session.redo().unwrap());

        let split = ChapterSplit::prepare(session.book(), first, 4).unwrap();
        assert!(session.execute(StructuralCommand::Split(split)).unwrap());
        assert_eq!(prose(session.book()), ["A È ", "🌱", "漢字"]);

        assert!(session.undo().unwrap());
        assert_eq!(prose(session.book()), ["A È 🌱", "漢字"]);
        assert!(session.undo().unwrap());
        assert!(!session.undo().unwrap());
        let saved = library.load(id).unwrap();
        assert_eq!(saved.manifest, start.manifest);
        assert_eq!(prose(&saved), ["È 🌱", "漢字"]);
    }

    #[test]
    fn cross_chapter_replace_undo_redo_preserves_ids_and_unicode() {
        let (_root, library, start) = book_with(&["È 🌱", "漢字 due", "terzo"]);
        let id = start.manifest.book.id;
        let ids = chapter_ids(&start);
        let mut session = EditingSession::open(library.clone(), id).unwrap();
        let from = Position {
            chapter: ids[0],
            offset: 2,
        };
        let to = Position {
            chapter: ids[1],
            offset: 3,
        };

        session.replace(from, to, "nuovo").unwrap();
        let edited = ["È nuovo", "due", "terzo"];
        assert_eq!(prose(&library.load(id).unwrap()), edited);

        assert!(session.undo().unwrap());
        let saved = library.load(id).unwrap();
        assert_eq!(chapter_ids(&saved), ids);
        assert_eq!(prose(&saved), ["È 🌱", "漢字 due", "terzo"]);

        assert!(session.redo().unwrap());
        let saved = library.load(id).unwrap();
        assert_eq!(chapter_ids(&saved), ids);
        assert_eq!(prose(&saved), edited);
    }

    const PLACEHOLDER_ID: &str = "0b9f3a4e-6c1d-4a52-9d7e-3f8a1c2b4d5e";

    /// Replaces the bytes of the only chapter of a fresh book, so that a session
    /// opened afterwards reads `source` from disk. Returns the book id, the chapter
    /// id and the chapter file.
    fn book_with_source(source: &str) -> (tempfile::TempDir, Library, Uuid, Uuid, PathBuf) {
        let (root, library, start) = book_with(&["seed"]);
        let book = start.manifest.book.id;
        let chapter = start.manifest.chapters[0].id;
        let file = root
            .path()
            .join("books")
            .join(book.to_string())
            .join("manuscript")
            .join(format!("{chapter}.md"));
        fs::write(&file, source).unwrap();
        (root, library, book, chapter, file)
    }

    #[test]
    fn resolving_a_placeholder_is_a_replace_over_its_one_scalar_and_undo_restores_the_bytes() {
        let original = format!("x[long reminder]{{#p-{PLACEHOLDER_ID} .placeholder}}y");
        let (_root, library, book, chapter, file) = book_with_source(&original);
        let mut session = EditingSession::open(library, book).unwrap();
        let at = |offset| Position { chapter, offset };

        session.replace(at(1), at(2), "").unwrap();
        assert_eq!(fs::read_to_string(&file).unwrap(), "xy");

        assert!(session.undo().unwrap());
        assert_eq!(fs::read_to_string(&file).unwrap(), original);

        assert!(session.redo().unwrap());
        assert_eq!(fs::read_to_string(&file).unwrap(), "xy");
    }

    #[test]
    fn a_note_anchor_keeps_its_identifier_across_edit_save_and_reload() {
        let original = format!("a[]{{#a-{PLACEHOLDER_ID}}}b");
        let (_root, library, book, chapter, file) = book_with_source(&original);
        let mut session = EditingSession::open(library.clone(), book).unwrap();
        let at = |offset| Position { chapter, offset };

        session.replace(at(0), at(0), "Z").unwrap();
        session.replace(at(3), at(3), "Z").unwrap();
        let edited = format!("Za[]{{#a-{PLACEHOLDER_ID}}}Zb");
        assert_eq!(fs::read_to_string(&file).unwrap(), edited);

        let reloaded = library.load(book).unwrap();
        let body = reloaded.document().chapters().next().unwrap().body();
        let [Block::Paragraph(paragraph)] = body.blocks() else {
            panic!("expected one paragraph, got {:?}", body.blocks());
        };
        let anchors: Vec<Uuid> = paragraph
            .content()
            .iter()
            .filter_map(|inline| match inline {
                Inline::Anchor(id) => Some(id.uuid()),
                _ => None,
            })
            .collect();
        assert_eq!(anchors, [Uuid::parse_str(PLACEHOLDER_ID).unwrap()]);
    }

    #[test]
    fn invalid_and_noop_text_edits_add_no_history() {
        let (_root, library, start) = book_with(&["È 🌱", "漢字"]);
        let id = start.manifest.book.id;
        let first = start.manifest.chapters[0].id;
        let mut session = EditingSession::open(library.clone(), id).unwrap();
        let point = Position {
            chapter: first,
            offset: 1,
        };

        assert!(matches!(
            session.replace(point, point, "\0"),
            Err(Error::UnsupportedText)
        ));
        assert!(!session.requires_reopen());
        assert!(!session.can_undo());
        session.replace(point, point, "").unwrap();
        assert!(!session.can_undo());

        session.replace(point, point, "A").unwrap();
        assert!(session.undo().unwrap());
        session.replace(point, point, "B").unwrap();
        assert!(!session.redo().unwrap());
        assert!(session.undo().unwrap());
        assert!(!session.undo().unwrap());
        assert_eq!(prose(&library.load(id).unwrap()), ["È 🌱", "漢字"]);
    }

    #[test]
    fn failed_inverse_changes_nothing_and_requires_reopen() {
        let (root, library, start) = book_with(&["È 🌱", "漢字"]);
        let id = start.manifest.book.id;
        let first = start.manifest.chapters[0].id;
        let mut session = EditingSession::open(library.clone(), id).unwrap();
        let split = ChapterSplit::prepare(session.book(), first, 2).unwrap();
        let suffix = split.inserted_id();
        assert!(session.execute(StructuralCommand::Split(split)).unwrap());
        let mut external = library.load(id).unwrap();
        library
            .save_chapter(&mut external, suffix, "Later")
            .unwrap();
        let manifest = session.book().manifest.clone();
        let in_memory = prose(session.book());
        let files = snapshot(root.path());

        assert_external_change(session.undo());

        assert_eq!(snapshot(root.path()), files);
        assert_eq!(session.book().manifest, manifest);
        assert_eq!(prose(session.book()), in_memory);
        assert!(session.requires_reopen());
        let point = Position {
            chapter: first,
            offset: 0,
        };
        assert!(matches!(session.undo(), Err(Error::ReopenRequired)));
        assert!(matches!(session.redo(), Err(Error::ReopenRequired)));
        assert!(matches!(
            session.replace(point, point, "New"),
            Err(Error::ReopenRequired)
        ));
        assert_eq!(snapshot(root.path()), files);
    }

    #[test]
    fn command_prepared_for_another_book_is_rejected() {
        let (root, library, book) = book_with(&["È 🌱", "漢字"]);
        let other = library.create("Other", "en").unwrap();
        let first = book.manifest.chapters[0].id;
        let rename = ChapterMetadataChange::rename(&book, first, Some("A")).unwrap();
        let mut session = EditingSession::open(library.clone(), other.manifest.book.id).unwrap();
        let files = snapshot(root.path());

        assert_external_change(session.execute(StructuralCommand::Metadata(rename)));

        assert!(!session.can_undo());
        assert!(session.requires_reopen());
        assert_eq!(snapshot(root.path()), files);
    }

    #[test]
    fn out_of_band_structure_change_blocks_execute_and_undo() {
        // One session per operation: a conflict invalidates its session.
        for use_undo in [false, true] {
            let (root, library, start) = book_with(&["È 🌱", "漢字"]);
            let id = start.manifest.book.id;
            let first = start.manifest.chapters[0].id;
            let mut session = EditingSession::open(library.clone(), id).unwrap();
            let rename = ChapterMetadataChange::rename(session.book(), first, Some("A")).unwrap();
            assert!(session
                .execute(StructuralCommand::Metadata(rename))
                .unwrap());
            let mut external = library.load(id).unwrap();
            library
                .set_chapter_title(&mut external, first, Some("B"))
                .unwrap();
            let files = snapshot(root.path());

            if use_undo {
                assert_external_change(session.undo());
            } else {
                let next = ChapterMetadataChange::rename(session.book(), first, Some("C")).unwrap();
                assert_external_change(session.execute(StructuralCommand::Metadata(next)));
            }

            assert!(session.requires_reopen());
            assert_eq!(snapshot(root.path()), files);
            let saved = library.load(id).unwrap();
            assert_eq!(saved.manifest.chapters[0].title.as_deref(), Some("B"));
        }
    }

    #[test]
    fn deletion_undo_redo_restores_chapter_and_rejects_tampered_archive() {
        let (root, library, mut book) = book_with(&["È 🌱", "漢字", "terzo"]);
        let id = book.manifest.book.id;
        let middle = book.manifest.chapters[1].id;
        library
            .set_chapter_title(&mut book, middle, Some("Titolo"))
            .unwrap();
        let mut session = EditingSession::open(library.clone(), id).unwrap();
        let deletion = ChapterDeletion::prepare(session.book(), middle).unwrap();
        assert!(session
            .execute(StructuralCommand::Delete(deletion))
            .unwrap());
        let detached = session.book().manifest.clone();

        assert!(session.undo().unwrap());
        let saved = library.load(id).unwrap();
        assert_eq!(saved.manifest, book.manifest);
        assert_eq!(saved.manifest.chapters[1].id, middle);
        assert_eq!(saved.manifest.chapters[1].title.as_deref(), Some("Titolo"));
        assert_eq!(prose(&saved), ["È 🌱", "漢字", "terzo"]);
        assert!(session.redo().unwrap());
        assert_eq!(library.load(id).unwrap().manifest, detached);

        let archive = root
            .path()
            .join(format!("books/{id}/.deleted-{middle}.toml"));
        let record = fs::read_to_string(&archive).unwrap();
        fs::write(&archive, record.replace("Titolo", "Altered")).unwrap();
        let files = snapshot(root.path());

        assert_external_change(session.undo());

        assert!(session.requires_reopen());
        assert_eq!(snapshot(root.path()), files);
        assert_eq!(session.book().manifest, detached);
    }

    // Owned library handle: a session does not borrow from its creator.

    /// A session on a one-chapter book, returned after the handle that created
    /// the library was dropped, next to a clone of that handle.
    fn open_session() -> (tempfile::TempDir, Library, EditingSession) {
        let root = tempfile::tempdir().unwrap();
        let creator = Library::open(root.path()).unwrap();
        let id = creator.create("Book", "it-IT").unwrap().manifest.book.id;
        let session = EditingSession::open(creator.clone(), id).unwrap();
        (root, creator.clone(), session)
    }

    fn start_of_first_chapter(session: &EditingSession) -> Position {
        Position {
            chapter: session.book().manifest.chapters[0].id,
            offset: 0,
        }
    }

    #[test]
    fn session_edits_and_replays_after_its_creator_handle_is_dropped() {
        let (_root, library, mut session) = open_session();
        let id = session.book().manifest.book.id;
        let point = start_of_first_chapter(&session);
        session.replace(point, point, "È 🌱").unwrap();
        assert!(session.undo().unwrap());
        assert_eq!(prose(&library.load(id).unwrap()), [""]);
        assert!(session.redo().unwrap());
        assert_eq!(prose(&library.load(id).unwrap()), ["È 🌱"]);
    }

    #[test]
    fn cloned_library_saves_after_the_session_is_dropped() {
        let (_root, library, mut session) = open_session();
        let id = session.book().manifest.book.id;
        let point = start_of_first_chapter(&session);
        session.replace(point, point, "Draft").unwrap();
        drop(session);

        let mut book = library.load(id).unwrap();
        library.save(&mut book, "漢字").unwrap();

        assert_eq!(prose(&library.load(id).unwrap()), ["漢字"]);
    }

    #[test]
    fn change_through_a_clone_conflicts_with_the_live_session() {
        let (root, library, mut session) = open_session();
        let id = session.book().manifest.book.id;
        let point = start_of_first_chapter(&session);
        let mut external = library.load(id).unwrap();
        library.save(&mut external, "Clone 漢字").unwrap();
        let files = snapshot(root.path());

        assert_external_change(session.replace(point, point, "Session"));

        assert!(session.requires_reopen());
        assert_eq!(snapshot(root.path()), files);
    }

    #[test]
    fn second_of_two_independently_opened_libraries_conflicts() {
        let (root, library, start) = book_with(&["È 🌱"]);
        let id = start.manifest.book.id;
        let mut first = EditingSession::open(library, id).unwrap();
        let other = Library::open(root.path()).unwrap();
        let mut second = EditingSession::open(other, id).unwrap();
        let point = start_of_first_chapter(&first);
        first.replace(point, point, "First ").unwrap();
        let files = snapshot(root.path());

        assert_external_change(second.replace(point, point, "Second "));

        assert!(second.requires_reopen());
        assert_eq!(snapshot(root.path()), files);
    }

    #[test]
    fn edit_across_a_chapter_holding_an_unknown_block_is_protected_and_writes_nothing() {
        let (root, library, start) = book_with(&["first", "second", "third"]);
        let id = start.manifest.book.id;
        let middle = start.manifest.chapters[1].id;
        let file = root
            .path()
            .join("books")
            .join(id.to_string())
            .join("manuscript")
            .join(format!("{middle}.md"));
        fs::write(&file, "> quoted").unwrap();
        let mut session = EditingSession::open(library, id).unwrap();
        let projection = Manuscript::from_book(session.book()).unwrap().project();
        let end = projection.text.chars().count() - 2;
        let files = snapshot(root.path());

        let result = session.replace_projected(&projection, 2, end, "x");

        assert!(matches!(result, Err(Error::ProtectedContent)), "{result:?}");
        assert!(!session.requires_reopen());
        assert!(!session.can_undo());
        assert_eq!(snapshot(root.path()), files);
    }

    // Typed failures: what is refused before a write, and what a write reports.

    #[test]
    fn requests_refused_before_a_write_keep_the_session_and_the_files() {
        let (root, library, start) = book_with(&["È 🌱", "漢字"]);
        let id = start.manifest.book.id;
        let first = start.manifest.chapters[0].id;
        let mut session = EditingSession::open(library, id).unwrap();
        let projection = Manuscript::from_book(session.book()).unwrap().project();
        let at = |offset| Position {
            chapter: first,
            offset,
        };
        let files = snapshot(root.path());

        assert!(matches!(
            session.replace(at(9), at(9), "x"),
            Err(Error::InvalidLocation)
        ));
        assert!(matches!(
            session.replace(at(2), at(1), "x"),
            Err(Error::InvalidLocation)
        ));
        assert!(matches!(
            session.replace_projected(&projection, 0, 99, "x"),
            Err(Error::InvalidLocation)
        ));
        assert!(matches!(
            session.replace_projected(&projection, 2, 1, "x"),
            Err(Error::InvalidLocation)
        ));
        for text in ["\r", "\0"] {
            assert!(matches!(
                session.replace(at(0), at(0), text),
                Err(Error::UnsupportedText)
            ));
            assert!(matches!(
                session.replace_projected(&projection, 0, 0, text),
                Err(Error::UnsupportedText)
            ));
        }

        assert!(!session.requires_reopen());
        assert!(!session.can_undo());
        assert_eq!(prose(session.book()), ["È 🌱", "漢字"]);
        assert_eq!(snapshot(root.path()), files);
    }

    #[derive(Clone, Copy, Debug)]
    enum Write {
        Text,
        Execute,
        Undo,
        Redo,
    }

    #[test]
    fn a_failed_write_is_typed_and_requires_reopen() {
        for write in [Write::Text, Write::Execute, Write::Undo, Write::Redo] {
            for delete_chapter in [false, true] {
                let (root, library, start) = book_with(&["È 🌱"]);
                let id = start.manifest.book.id;
                let first = start.manifest.chapters[0].id;
                let mut session = EditingSession::open(library.clone(), id).unwrap();
                let point = Position {
                    chapter: first,
                    offset: 0,
                };
                session.replace(point, point, "Draft ").unwrap();
                if matches!(write, Write::Redo) {
                    assert!(session.undo().unwrap());
                }
                let projection = Manuscript::from_book(session.book()).unwrap().project();
                if delete_chapter {
                    let chapter = format!("books/{id}/manuscript/{first}.md");
                    fs::remove_file(root.path().join(chapter)).unwrap();
                } else {
                    let mut external = library.load(id).unwrap();
                    library.save(&mut external, "External").unwrap();
                }
                let files = snapshot(root.path());

                let error = match write {
                    Write::Text => session.replace(point, point, "New").map(drop),
                    Write::Execute => {
                        let rename =
                            ChapterMetadataChange::rename(session.book(), first, Some("A"))
                                .unwrap();
                        session
                            .execute(StructuralCommand::Metadata(rename))
                            .map(drop)
                    }
                    Write::Undo => session.undo().map(drop),
                    Write::Redo => session.redo().map(drop),
                }
                .unwrap_err();

                // A deleted chapter and a rewritten one both differ from the
                // baseline, so both are an external change (FR-20, EC-34).
                assert!(
                    matches!(error, Error::ExternalChange),
                    "{write:?}, deleted: {delete_chapter}: {error:?}"
                );
                assert!(session.requires_reopen());
                assert!(!session.can_undo());
                assert!(!session.can_redo());
                assert!(matches!(
                    session.replace(point, point, "New"),
                    Err(Error::ReopenRequired)
                ));
                assert!(matches!(
                    session.begin_projected_group(&projection),
                    Err(Error::ReopenRequired)
                ));
                assert_eq!(snapshot(root.path()), files);
            }
        }
    }

    #[test]
    fn a_new_session_has_nothing_to_replay_and_writes_nothing() {
        let (root, library, start) = book_with(&[""]);
        let mut session = EditingSession::open(library, start.manifest.book.id).unwrap();
        let files = snapshot(root.path());

        assert!(!session.undo().unwrap());
        assert!(!session.redo().unwrap());

        assert!(!session.can_undo());
        assert!(!session.can_redo());
        assert_eq!(snapshot(root.path()), files);
    }
}

#[cfg(test)]
mod section_identity_tests {
    use super::*;
    use crate::document::model::{SectionId, SectionMark};
    use crate::markdown::parse_body;
    use std::fs;
    use std::path::PathBuf;

    const BARE: &str = "a\n\n***\n\nb";
    const CARD: &str = "+++\nschema_version = 2\n+++\n\ncard";

    struct Fixture {
        root: tempfile::TempDir,
        library: Library,
        id: Uuid,
        chapters: Vec<Uuid>,
    }

    impl Fixture {
        /// A book with one chapter file per entry of `texts`, not yet opened.
        fn with(texts: &[&str]) -> Self {
            let root = tempfile::tempdir().unwrap();
            let library = Library::open(root.path()).unwrap();
            let mut book = library.create("Book", "en").unwrap();
            for _ in 1..texts.len() {
                library.append_chapter(&mut book, None, "x").unwrap();
            }
            let chapters: Vec<Uuid> = book.manifest.chapters.iter().map(|c| c.id).collect();
            let this = Self {
                root,
                library,
                id: book.manifest.book.id,
                chapters,
            };
            for (index, text) in texts.iter().enumerate() {
                fs::write(this.chapter_path(index), text).unwrap();
            }
            this
        }

        fn dir(&self) -> PathBuf {
            self.root.path().join("books").join(self.id.to_string())
        }

        fn chapter_path(&self, index: usize) -> PathBuf {
            self.dir()
                .join(format!("manuscript/{}.md", self.chapters[index]))
        }

        fn text(&self, index: usize) -> String {
            fs::read_to_string(self.chapter_path(index)).unwrap()
        }

        fn session(&self) -> EditingSession {
            EditingSession::open(self.library.clone(), self.id).unwrap()
        }

        fn start(&self, index: usize) -> Position {
            Position {
                chapter: self.chapters[index],
                offset: 0,
            }
        }
    }

    fn marked(text: &str) -> usize {
        parse_body(text)
            .sections()
            .filter(|mark| matches!(mark, SectionMark::Marked(_)))
            .count()
    }

    #[test]
    fn undo_writes_the_bare_bytes_and_redo_the_same_identifiers() {
        let fixture = Fixture::with(&[BARE]);
        let mut session = fixture.session();
        let start = fixture.start(0);

        session.replace(start, start, "X").unwrap();
        let identified = fixture.text(0);
        assert_eq!(marked(&identified), 2);

        for _ in 0..2 {
            assert!(session.undo().unwrap());
            assert_eq!(
                fixture.text(0),
                BARE,
                "Undo writes the bytes before the edit"
            );
            assert!(session.redo().unwrap());
            assert_eq!(
                fixture.text(0),
                identified,
                "Redo writes the same identifiers"
            );
        }
        assert!(!session.requires_reopen());
    }

    #[test]
    fn a_refusal_by_the_document_layer_leaves_the_session_active() {
        let fixture = Fixture::with(&[BARE]);
        let mut session = fixture.session();
        let start = fixture.start(0);

        assert!(session.replace(start, start, "a\rb").is_err());

        assert!(!session.requires_reopen());
        assert!(!session.can_undo());
        session.replace(start, start, "X").unwrap();
        assert!(session.can_undo());
    }

    #[test]
    fn a_change_behind_the_session_invalidates_it() {
        let fixture = Fixture::with(&[BARE]);
        let mut session = fixture.session();
        let start = fixture.start(0);
        fs::write(fixture.chapter_path(0), "other").unwrap();

        let result = session.replace(start, start, "X");

        assert!(matches!(result, Err(Error::ExternalChange)), "{result:?}");
        assert!(session.requires_reopen());
    }

    #[test]
    fn redo_after_an_external_change_fails_and_requires_reopening() {
        let fixture = Fixture::with(&[BARE]);
        let mut session = fixture.session();
        let start = fixture.start(0);
        session.replace(start, start, "X").unwrap();
        session.undo().unwrap();
        fs::write(fixture.chapter_path(0), "other").unwrap();

        let result = session.redo();

        assert!(matches!(result, Err(Error::ExternalChange)), "{result:?}");
        assert!(session.requires_reopen());
    }

    #[test]
    fn a_section_file_copied_by_an_edit_is_an_orphan_after_undo() {
        let shared = SectionId::new();
        let marker = format!("[]{{#s-{}}}", shared.uuid().hyphenated());
        let fixture = Fixture::with(&[&format!("{marker}\n\none"), &format!("{marker}\n\ntwo")]);
        let card = format!("sections/{}.md", shared.uuid());
        fs::create_dir_all(fixture.dir().join("sections")).unwrap();
        fs::write(fixture.dir().join(&card), CARD).unwrap();
        let mut session = fixture.session();
        let start = fixture.start(1);

        session.replace(start, start, "X").unwrap();
        let [reassignment] = *session.book().section_reassignments() else {
            panic!("one reassignment expected");
        };
        let copy = format!("sections/{}.md", reassignment.to);
        assert_eq!(fs::read_to_string(fixture.dir().join(&copy)).unwrap(), CARD);

        session.undo().unwrap();

        assert_eq!(fixture.text(1), format!("{marker}\n\ntwo"));
        assert_eq!(fs::read_to_string(fixture.dir().join(&copy)).unwrap(), CARD);
        let reopened = fixture.library.load(fixture.id).unwrap();
        assert_eq!(reopened.load_report().orphan_sections, [reassignment.to]);
        assert_eq!(reopened.load_report().duplicate_sections.len(), 1);
        session.redo().unwrap();
        assert_eq!(marked(&fixture.text(1)), 1);
        assert!(fixture
            .library
            .load(fixture.id)
            .unwrap()
            .load_report()
            .orphan_sections
            .is_empty());
    }
}
