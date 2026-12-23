//! Folding of a GTK user action into one history entry (M6D-06).
//!
//! GTK wraps one user gesture (typing over a selection, an IME commit, a drag)
//! in a `begin-user-action` / `end-user-action` pair, and the gesture can
//! reach the session as several edits. The pair lets the session record them
//! as one Undo step. The edits themselves are applied to the live text as they
//! arrive; only their history entry is deferred until the outermost
//! [`EditingSession::end_user_action`].

use super::{ChangeReport, EditingSession};
use crate::Result;

/// How a user action ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UserActionEnd {
    /// Keep the edits; two or more become one history entry.
    Commit,
    /// A step of the action was refused: revert the edits recorded since the
    /// action began and return the report the view replays.
    Abandon,
}

impl EditingSession {
    /// Marks the start of one user action. Calls nest, and only the outermost
    /// pair folds. It does not close the open group, so an action with one
    /// edit still coalesces like a plain edit (FR-03).
    pub fn begin_user_action(&mut self) {
        self.history.begin_action();
    }

    /// Ends one level of a user action; the outermost end decides.
    ///
    /// `Commit`: two or more edits recorded since the outermost begin become
    /// exactly one closed history entry whose Undo restores the text from
    /// before the begin. One edit follows the unchanged grouping rule and
    /// none leaves the history alone. It returns `Ok(None)`.
    ///
    /// `Abandon`: the live text returns to what it was at the begin, the
    /// history gets no entry, and the redo branch the edits would have
    /// discarded is discarded. It returns the report that undoes what was
    /// recorded, or `Ok(None)` when nothing was recorded, in which case the
    /// redo branch stays.
    ///
    /// A structural call, Undo or Redo between begin and end folds the edits
    /// recorded so far first, so a fold never holds a structural step. The
    /// action keeps running; `Abandon` reverts only what came after that
    /// point.
    ///
    /// # Errors
    /// [`Error::InvalidStructuralEdit`](crate::Error::InvalidStructuralEdit)
    /// when no action is running; nothing changes.
    pub fn end_user_action(&mut self, end: UserActionEnd) -> Result<Option<ChangeReport>> {
        let Some(abandoned) = self.history.end_action(end)? else {
            return Ok(None);
        };
        self.live = abandoned.before;
        self.deletion_run = None;
        Ok(Some(abandoned.report))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editing_session::clock::ManualClock;
    use crate::editing_session::{EditOutcome, EditSource, StructuralRequest, TextEdit};
    use crate::manuscript::Position;
    use crate::storage::Library;
    use crate::Error;
    use std::sync::Arc;
    use std::time::Duration;
    use uuid::Uuid;

    /// A session on a one-chapter book with the prose `abc` and a manual clock.
    struct Rig {
        _root: tempfile::TempDir,
        clock: Arc<ManualClock>,
        chapter: Uuid,
        session: EditingSession,
    }

    fn rig() -> Rig {
        let root = tempfile::tempdir().unwrap();
        let library = Library::open(root.path()).unwrap();
        let mut book = library.create("Book", "it-IT").unwrap();
        let chapter = book.manifest.chapters[0].id;
        library.save_chapter(&mut book, chapter, "abc").unwrap();
        let clock = Arc::new(ManualClock::new());
        let session =
            EditingSession::open_with_clock(library, book.manifest.book.id, clock.clone()).unwrap();
        Rig {
            _root: root,
            clock,
            chapter,
            session,
        }
    }

    impl Rig {
        fn at(&self, offset: usize) -> Position {
            Position {
                chapter: self.chapter,
                offset,
            }
        }

        fn replace(&mut self, start: usize, end: usize, text: &str) -> Result<EditOutcome> {
            let edit = TextEdit {
                start: self.at(start),
                end: self.at(end),
                text,
                source: EditSource::Typing,
            };
            self.session.replace(edit)
        }

        fn text(&self) -> String {
            self.session.manuscript().project().text
        }

        fn undo_all(&mut self) -> usize {
            let mut steps = 0;
            while self.session.undo().unwrap().is_some() {
                steps += 1;
            }
            steps
        }
    }

    #[test]
    fn two_edits_between_begin_and_commit_are_one_undo_step() {
        let mut rig = rig();
        rig.session.begin_user_action();
        let _ = rig.replace(1, 2, "X").unwrap();
        let _ = rig.replace(2, 3, "Y").unwrap();
        assert!(rig
            .session
            .end_user_action(UserActionEnd::Commit)
            .unwrap()
            .is_none());

        assert_eq!(rig.text(), "aXY");
        assert!(rig.session.can_undo());
        assert_eq!(rig.session.history.closed_len(), 1);
        assert!(rig.session.undo().unwrap().is_some());
        assert_eq!(rig.text(), "abc");
        assert!(!rig.session.can_undo());
        assert!(rig.session.redo().unwrap().is_some());
        assert_eq!(rig.text(), "aXY");
    }

    #[test]
    fn single_edit_actions_keep_the_typing_grouping() {
        let mut rig = rig();
        for offset in 0..5 {
            rig.session.begin_user_action();
            let _ = rig.replace(offset, offset, "x").unwrap();
            rig.session.end_user_action(UserActionEnd::Commit).unwrap();
            rig.clock.advance(Duration::from_millis(100));
        }
        assert_eq!(rig.text(), "xxxxxabc");
        assert_eq!(rig.undo_all(), 1);
        assert_eq!(rig.text(), "abc");
    }

    #[test]
    fn only_the_outermost_end_folds() {
        let mut rig = rig();
        for _ in 0..3 {
            rig.session.begin_user_action();
        }
        let _ = rig.replace(0, 1, "X").unwrap();
        let _ = rig.replace(1, 2, "Y").unwrap();
        for _ in 0..2 {
            assert!(rig
                .session
                .end_user_action(UserActionEnd::Commit)
                .unwrap()
                .is_none());
            assert_eq!(rig.session.history.closed_len(), 0);
        }
        assert!(rig.session.can_undo());
        rig.session.end_user_action(UserActionEnd::Commit).unwrap();
        assert_eq!(rig.session.history.closed_len(), 1);
        assert_eq!(rig.undo_all(), 1);
        assert_eq!(rig.text(), "abc");
    }

    #[test]
    fn abandon_reverts_the_recorded_edits_and_drops_redo() {
        let mut rig = rig();
        let _ = rig.replace(0, 0, "z").unwrap();
        rig.session.close_group();
        assert!(rig.session.undo().unwrap().is_some());
        assert!(rig.session.can_redo());

        rig.session.begin_user_action();
        let _ = rig.replace(1, 2, "X").unwrap();
        assert!(rig.replace(9, 10, "Y").is_err());
        let report = rig
            .session
            .end_user_action(UserActionEnd::Abandon)
            .unwrap()
            .expect("an abandoned action returns the report to replay");

        assert_eq!(rig.text(), "abc");
        assert!(!rig.session.can_redo());
        assert!(!rig.session.can_undo());
        assert_eq!(report.chapters.len(), 1);
        assert_eq!(report.chapters[0].chapter, rig.chapter);
        assert_eq!(report.chapters[0].old, 1..2);
        assert_eq!(report.chapters[0].new_len, 1);
        assert!(!report.structure_changed);
    }

    #[test]
    fn abandon_with_nothing_recorded_keeps_redo() {
        let mut rig = rig();
        let _ = rig.replace(0, 0, "z").unwrap();
        assert!(rig.session.undo().unwrap().is_some());

        rig.session.begin_user_action();
        assert!(rig
            .session
            .end_user_action(UserActionEnd::Abandon)
            .unwrap()
            .is_none());
        assert!(rig.session.can_redo());
    }

    #[test]
    fn end_without_begin_is_refused_and_changes_nothing() {
        let mut rig = rig();
        let _ = rig.replace(0, 0, "z").unwrap();
        let result = rig.session.end_user_action(UserActionEnd::Commit);
        assert!(matches!(result, Err(Error::InvalidStructuralEdit)));
        let result = rig.session.end_user_action(UserActionEnd::Abandon);
        assert!(matches!(result, Err(Error::InvalidStructuralEdit)));
        assert_eq!(rig.text(), "zabc");
        assert_eq!(rig.undo_all(), 1);
    }

    #[test]
    fn a_structural_call_inside_closes_the_fold_first() {
        let mut rig = rig();
        rig.session.begin_user_action();
        let _ = rig.replace(1, 2, "X").unwrap();
        let _ = rig.replace(2, 3, "Y").unwrap();
        rig.session
            .execute(StructuralRequest::Rename {
                chapter: rig.chapter,
                title: Some("T".to_owned()),
            })
            .unwrap()
            .expect("the rename changes the book");
        rig.session.end_user_action(UserActionEnd::Commit).unwrap();

        assert_eq!(rig.session.history.closed_len(), 2);
        // The rename is its own entry; the text fold is the entry below it.
        assert!(rig.session.undo().unwrap().is_some());
        assert_eq!(rig.text(), "aXY");
        assert!(rig.session.undo().unwrap().is_some());
        assert_eq!(rig.text(), "abc");
        assert!(rig.session.undo().unwrap().is_none());
    }

    #[test]
    fn a_fold_of_unchanged_edits_records_nothing_and_keeps_redo() {
        let mut rig = rig();
        let _ = rig.replace(0, 0, "z").unwrap();
        assert!(rig.session.undo().unwrap().is_some());

        rig.session.begin_user_action();
        assert_eq!(rig.replace(1, 2, "b").unwrap(), EditOutcome::Unchanged);
        assert_eq!(rig.replace(0, 0, "").unwrap(), EditOutcome::Unchanged);
        rig.session.end_user_action(UserActionEnd::Commit).unwrap();

        assert!(rig.session.can_redo());
        assert_eq!(rig.text(), "abc");
    }

    #[test]
    fn sixty_folded_actions_keep_fifty_entries() {
        let mut rig = rig();
        let mut states = vec![rig.text()];
        for _ in 0..60 {
            let end = rig.text().chars().count();
            rig.session.begin_user_action();
            let _ = rig.replace(end, end, "p").unwrap();
            let _ = rig.replace(end + 1, end + 1, "q").unwrap();
            rig.session.end_user_action(UserActionEnd::Commit).unwrap();
            states.push(rig.text());
        }
        assert_eq!(rig.session.history.closed_len(), 50);
        assert_eq!(rig.undo_all(), 50);
        // The oldest ten entries were dropped: Undo stops at the state after
        // the tenth action.
        assert_eq!(rig.text(), states[10]);
    }
}
