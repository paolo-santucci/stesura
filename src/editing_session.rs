//! Application-level history of durable text and structural edits.
//! The storage layer owns transactions and the manuscript owns text semantics.

use crate::manuscript::{Manuscript, Position, Projection};
use crate::storage::{Library, OpenedBook, StructuralCommand};
use std::collections::VecDeque;
use std::io;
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
    fn apply(&self, library: &Library, book: &mut OpenedBook) -> io::Result<()> {
        match self {
            Self::Text { after, .. } => library.save_manuscript(book, after),
            Self::Structure(command) => command.apply(library, book),
        }
    }

    fn revert(&self, library: &Library, book: &mut OpenedBook) -> io::Result<()> {
        match self {
            Self::Text { before, .. } => library.save_manuscript(book, before),
            Self::Structure(command) => command.revert(library, book),
        }
    }
}

/// A session with exclusive ownership of the in-memory book and one ordered
/// history of the latest 50 successful edits. Each edit is persisted before
/// recording it. This is a synchronous domain integration, not an autosave
/// policy or a GTK editor. Recover and reopen after a storage failure; an
/// error can occur after an on-disk change has become visible.
pub struct EditingSession<'a> {
    library: &'a Library,
    book: OpenedBook,
    actions: VecDeque<Action>,
    cursor: usize,
    failed: bool,
}

impl<'a> EditingSession<'a> {
    /// Load a fresh book without history. Pending recovery prevents opening.
    ///
    /// # Errors
    /// Propagates storage and validation errors.
    pub fn open(library: &'a Library, id: Uuid) -> io::Result<Self> {
        Ok(Self {
            library,
            book: library.load(id)?,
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
    /// Rejects invalid selections or text; storage errors invalidate the session.
    pub fn replace(
        &mut self,
        start: Position,
        end: Position,
        replacement: &str,
    ) -> io::Result<Position> {
        self.require_active()?;
        let before = Manuscript::from_book(&self.book)?;
        self.replace_in(before, start, end, replacement)
    }

    /// Apply a buffer edit using Unicode scalar offsets in a known projection.
    /// Both text and chapter spans must still match, even if a reorder left
    /// the visible text unchanged. The returned caret is a logical position.
    ///
    /// # Errors
    /// Rejects stale projections, invalid offsets or text without changing
    /// history; storage errors invalidate the session.
    pub fn replace_projected(
        &mut self,
        expected: &Projection,
        start: usize,
        end: usize,
        replacement: &str,
    ) -> io::Result<Position> {
        self.require_active()?;
        let before = Manuscript::from_book(&self.book)?;
        if &before.project() != expected {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Manuscript projection is stale",
            ));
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
    ) -> io::Result<Option<Position>> {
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
    pub fn begin_projected_group(&self, expected: &Projection) -> io::Result<ProjectedGroup> {
        self.require_active()?;
        let before = Manuscript::from_book(&self.book)?;
        if &before.project() != expected {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Manuscript projection is stale",
            ));
        }
        Ok(ProjectedGroup::new(self.book.manifest.book.id, before))
    }

    /// Publish a validated group as one durable history action.
    ///
    /// # Errors
    /// Rejects failed groups, a different book or a changed baseline without
    /// recording any edit. Storage errors invalidate the session.
    pub fn commit_projected_group(
        &mut self,
        group: ProjectedGroup,
    ) -> io::Result<Option<Position>> {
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
    ) -> io::Result<Position> {
        let mut after = before.clone();
        let caret = after.replace(start, end, replacement)?;
        self.persist_text(before, after)?;
        Ok(caret)
    }

    fn persist_text(&mut self, before: Manuscript, after: Manuscript) -> io::Result<()> {
        if before != after {
            self.library
                .save_manuscript(&mut self.book, &after)
                .inspect_err(|_| self.failed = true)?;
            self.record(Action::Text { before, after });
        }
        Ok(())
    }

    /// Persist a structural command and record it only if metadata changes.
    ///
    /// # Errors
    /// Command or storage errors invalidate the session.
    pub fn execute(&mut self, command: StructuralCommand) -> io::Result<bool> {
        self.require_active()?;
        let before = self.book.manifest.clone();
        command
            .apply(self.library, &mut self.book)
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
    pub fn undo(&mut self) -> io::Result<bool> {
        self.require_active()?;
        let Some(index) = self.cursor.checked_sub(1) else {
            return Ok(false);
        };
        self.actions[index]
            .revert(self.library, &mut self.book)
            .inspect_err(|_| self.failed = true)?;
        self.cursor = index;
        Ok(true)
    }

    /// Reapply the next edit, if present.
    ///
    /// # Errors
    /// Storage errors invalidate the session without moving the cursor.
    pub fn redo(&mut self) -> io::Result<bool> {
        self.require_active()?;
        let Some(action) = self.actions.get(self.cursor) else {
            return Ok(false);
        };
        action
            .apply(self.library, &mut self.book)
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

    fn require_active(&self) -> io::Result<()> {
        if self.failed {
            return Err(io::Error::other("Reopen book after storage failure"));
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
    use crate::storage::{ChapterMetadataChange, ChapterSplit};

    #[test]
    fn text_and_structure_share_one_chronological_history() {
        let root = tempfile::tempdir().unwrap();
        let library = Library::open(root.path()).unwrap();
        let mut book = library.create("Book", "it-IT").unwrap();
        let id = book.manifest.book.id;
        let first = book.manifest.chapters[0].id;
        library.save_chapter(&mut book, first, "È 🌱").unwrap();
        let mut session = EditingSession::open(&library, id).unwrap();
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
        let mut session = EditingSession::open(&library, id).unwrap();
        let rename = ChapterMetadataChange::rename(session.book(), first, Some("A")).unwrap();
        assert!(session
            .execute(StructuralCommand::Metadata(rename))
            .unwrap());
        assert!(session.undo().unwrap());

        let point = Position {
            chapter: first,
            offset: 0,
        };
        assert!(session.replace(point, point, "\0").is_err());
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
        let mut session = EditingSession::open(&library, id).unwrap();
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
        assert!(session.undo().is_err());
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
        let mut session = EditingSession::open(&library, id).unwrap();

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
        let mut session = EditingSession::open(&library, id).unwrap();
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
        let mut session = EditingSession::open(&library, id).unwrap();
        let stale = Manuscript::from_book(session.book()).unwrap().project();
        let reorder = ChapterMetadataChange::reorder(session.book(), second, 0).unwrap();
        assert!(session
            .execute(StructuralCommand::Metadata(reorder))
            .unwrap());
        let current = Manuscript::from_book(session.book()).unwrap().project();
        assert_eq!(stale.text, current.text);
        assert!(session.replace_projected(&stale, 0, 1, "X").is_err());
        assert!(session.replace_projected(&current, 0, 99, "X").is_err());
        assert!(session.replace_projected(&current, 1, 0, "X").is_err());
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
        let mut session = EditingSession::open(&library, id).unwrap();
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
        let mut session = EditingSession::open(&library, id).unwrap();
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

        assert!(session
            .replace_projected_batch(&projection, &edits)
            .is_err());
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
        let mut session = EditingSession::open(&library, id).unwrap();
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
        let mut session = EditingSession::open(&library, id).unwrap();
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
        let mut session = EditingSession::open(&library, id).unwrap();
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
        assert!(invalid
            .replace(&ProjectedEdit {
                start: 1,
                end: 99,
                replacement: "",
            })
            .is_err());
        assert!(invalid.replace(&insert).is_err());
        assert!(session.commit_projected_group(invalid).is_err());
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
        let mut session = EditingSession::open(&library, id).unwrap();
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
        assert!(session.commit_projected_group(group).is_err());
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
        let mut other = EditingSession::open(&library, another.manifest.book.id).unwrap();
        let mut session = EditingSession::open(&library, id).unwrap();
        let projection = Manuscript::from_book(session.book()).unwrap().project();
        let edit = ProjectedEdit {
            start: 0,
            end: 0,
            replacement: "🌱",
        };
        let mut wrong_book = session.begin_projected_group(&projection).unwrap();
        wrong_book.replace(&edit).unwrap();
        assert!(other.commit_projected_group(wrong_book).is_err());
        assert!(!other.can_undo());
        let mut stale = session.begin_projected_group(&projection).unwrap();
        stale.replace(&edit).unwrap();
        let point = Position {
            chapter: first,
            offset: 0,
        };
        session.replace(point, point, "New").unwrap();
        assert!(session.commit_projected_group(stale).is_err());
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
        let mut session = EditingSession::open(&library, id).unwrap();
        let point = Position {
            chapter: first,
            offset: 0,
        };
        session.replace(point, point, "Draft").unwrap();
        book = library.load(id).unwrap();
        library.save_chapter(&mut book, first, "External").unwrap();

        assert!(session.undo().is_err());
        assert!(session.redo().is_err());
        assert!(session.replace(point, point, "New").is_err());
        assert_eq!(
            library.load(id).unwrap().chapter_prose(first).unwrap(),
            "External"
        );
        let mut reopened = EditingSession::open(&library, id).unwrap();
        assert!(!reopened.undo().unwrap());
        assert_eq!(reopened.book().chapter_prose(first).unwrap(), "External");
    }
}
