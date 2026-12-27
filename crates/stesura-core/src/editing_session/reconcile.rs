//! Planning of reload-and-reapply and keep-my-text recovery.
//!
//! After an external change the session offers two ways forward (M5D-09,
//! FR-26). Both are plans over explicit arguments: the library, the book as the
//! session last knew it on disk (`opened`) and the text the session holds
//! (`session`). Neither touches a chapter file, the manifest or the journal;
//! the only thing written is a retained copy in the conflicts area, so an
//! externally changed file is never overwritten and the baseline is never
//! re-baselined silently. What the result means for the session (clear the
//! history, adopt the returned book and manuscript) is the caller's decision.

use super::failure::{FlushState, StorageFailure};
use super::history::History;
use super::{BookSlot, EditingSession};
use crate::manuscript::Manuscript;
use crate::markdown::serialise_chapter;
use crate::storage::{Library, OpenedBook, RetainedCopy};
use crate::{Error, Result};
use uuid::Uuid;

/// The user's choice after an external change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reconcile {
    /// Keep the session text in the conflicts area and continue from the disk.
    KeepMine,
    /// Load the disk again and put the session text back where only the
    /// session changed it.
    ReloadAndReapply,
}

/// A chapter changed both by the session and on disk: the book holds the disk
/// text and `retained` holds the session text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChapterConflict {
    /// The chapter, which may no longer exist on disk (EC-39).
    pub chapter: Uuid,
    /// The copy of the session text, readable with [`Library::read_retained`].
    pub retained: RetainedCopy,
}

/// What a reconciliation kept.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reconciled {
    /// Every chapter the session changed was retained; the manuscript is the
    /// disk text. Notes and Darlings the session changed are put back.
    KeptMine {
        /// One copy per chapter changed since the last durable state, in
        /// manuscript order.
        retained: Vec<RetainedCopy>,
    },
    /// Session-only changes were reapplied on the fresh disk text.
    Reapplied {
        /// Chapters changed on both sides, in manuscript order.
        conflicts: Vec<ChapterConflict>,
    },
}

/// The result the session adopts, replacing its book and manuscript and
/// clearing its history (the old actions describe text that no longer exists).
pub(super) struct Reconciliation {
    /// The book freshly loaded from disk; its baseline is the disk as it is now.
    pub(super) book: OpenedBook,
    /// The text the session continues with.
    pub(super) manuscript: Manuscript,
    /// What was retained or conflicted.
    pub(super) outcome: Reconciled,
}

/// Reconciles the session text with a book that changed on disk.
///
/// * `opened`: the book as the session last read or wrote it; its chapter set
///   must be the session's.
/// * `session`: the manuscript the session holds, including unsaved text.
///
/// [`Reconcile::KeepMine`] retains every chapter whose text differs from
/// `opened`, then loads the book again: afterwards the manuscript is the disk
/// text and the session text lives in the retained copies (OQ-M5-26).
/// [`Reconcile::ReloadAndReapply`] loads the book again and decides per chapter
/// id: the session text wins where only the session changed it, the disk text
/// where only the disk did, and where both did the disk text stays in the book
/// and the session text is retained as a [`ChapterConflict`]. A chapter the
/// session changed and the disk removed is such a conflict, and its text is
/// kept, not dropped (EC-39).
///
/// On failure nothing the arguments describe changed: no chapter file, manifest
/// or journal is written. Retained copies already written stay in the conflicts
/// area. The error is classified like a failed flush, with no write pending.
///
/// # Errors
/// A [`StorageFailure`]: `ExternalChange` when a retained path holds other
/// bytes (EC-38); `Unrecoverable` for a damaged book, journal or conflicts
/// area; `RecoveryRequired` or `PartiallyPublished` (not yet recovered) when
/// an intent is pending; `NothingWritten` otherwise, including a session whose
/// chapter set is not that of `opened`.
pub(super) fn reconcile(
    library: &Library,
    opened: &OpenedBook,
    session: &Manuscript,
    choice: Reconcile,
) -> std::result::Result<Reconciliation, StorageFailure> {
    let attempt = match choice {
        Reconcile::KeepMine => keep_mine(library, opened, session),
        Reconcile::ReloadAndReapply => reload_and_reapply(library, opened, session),
    };
    let Err(cause) = attempt else {
        return Ok(attempt.ok().unwrap());
    };
    let probe = library
        .pending_progress(opened.manifest.book.id)
        .map(|progress| progress.map(|progress| progress.applied));
    Err(StorageFailure::classify(cause, probe, false))
}

fn keep_mine(
    library: &Library,
    opened: &OpenedBook,
    session: &Manuscript,
) -> Result<Reconciliation> {
    // Retain first: the session text is safe before anything is reloaded.
    let retained = library.retain_unsaved(opened, session)?;
    let book = library.load(opened.manifest.book.id)?;
    let mut manuscript = Manuscript::from_book(&book)?;
    reapply_items(opened, session, &mut manuscript)?;
    Ok(Reconciliation {
        book,
        manuscript,
        outcome: Reconciled::KeptMine { retained },
    })
}

fn reload_and_reapply(
    library: &Library,
    opened: &OpenedBook,
    session: &Manuscript,
) -> Result<Reconciliation> {
    let id = opened.manifest.book.id;
    let fresh = library.load(id)?;
    let known = Manuscript::from_book(opened)?;
    let same_chapters = known
        .chapters()
        .iter()
        .map(|chapter| chapter.id())
        .eq(session.chapters().iter().map(|chapter| chapter.id()));
    if !same_chapters {
        return Err(Error::InvalidStructuralEdit);
    }

    // `merged` starts as the disk and takes the session text where only the
    // session changed a chapter. `conflicted` starts as the text `opened`
    // knew and takes the session text of the chapters changed on both sides, so
    // retaining it against `opened` keeps exactly those chapters.
    let mut merged = Manuscript::from_book(&fresh)?;
    let mut conflicted = known.clone();
    let mut conflict_chapters = Vec::new();
    // Walk the chapters `opened` knew, with the session's version of each, to
    // find those the session changed and to see what the disk did to them.
    for (was, mine) in known.chapters().iter().zip(session.chapters()) {
        if serialise_chapter(was) == serialise_chapter(mine) {
            continue;
        }
        let theirs = merged
            .chapters()
            .iter()
            .find(|chapter| chapter.id() == was.id())
            .cloned();
        match theirs {
            Some(theirs) if serialise_chapter(&theirs) == serialise_chapter(was) => {
                merged.replace_shared(&theirs, mine);
            }
            _ => {
                conflicted.replace_shared(was, mine);
                conflict_chapters.push(was.id());
            }
        }
    }

    reapply_items(opened, session, &mut merged)?;

    let copies = library.retain_unsaved(opened, &conflicted)?;
    let conflicts = conflict_chapters
        .into_iter()
        .zip(copies)
        .map(|(chapter, retained)| ChapterConflict { chapter, retained })
        .collect();
    Ok(Reconciliation {
        book: fresh,
        manuscript: merged,
        outcome: Reconciled::Reapplied { conflicts },
    })
}

/// Puts the notes and Darlings the session changed on top of those of `onto`.
///
/// Whatever the author chooses for the text, no note is a rival of another: an
/// item changed on both sides is kept twice, so there is nothing to retain in
/// the conflicts area and nothing is lost (see `ItemLists::reapplied`).
fn reapply_items(opened: &OpenedBook, session: &Manuscript, onto: &mut Manuscript) -> Result<()> {
    let known = opened.document().items();
    if session.items().shares(known) {
        return Ok(());
    }
    let merged = session.items().reapplied(known, onto.items())?;
    if merged != *onto.items() {
        onto.set_items(merged);
    }
    Ok(())
}

/// The session side of the choice after an external change (FR-26, M5D-09).
impl EditingSession {
    /// Applies the author's choice after an external change. Only in
    /// `Failed(ExternalChange)`; in any other state it returns `Ok(None)` and
    /// touches nothing.
    ///
    /// `KeepMine` keeps the session text in the conflicts area and continues
    /// from the disk. `ReloadAndReapply` continues from the disk with the
    /// session's own changes put back where the disk did not change them; a
    /// chapter changed on both sides keeps the disk text and its session text is
    /// retained, so no text is dropped. Neither overwrites a file changed
    /// outside Stesura or re-baselines silently.
    ///
    /// On success the session adopts the reloaded book and manuscript, the
    /// history is cleared (its actions describe text that no longer exists) and
    /// the state is `Clean`, or `Dirty` when reapplied text still has to be
    /// written. A job still in flight is waited for first.
    ///
    /// # Errors
    /// The classified [`StorageFailure`] of the retention or the reload:
    /// `ExternalChange` when a retained path holds other bytes (the author may
    /// choose again), `Unrecoverable` for a damaged book, journal or conflicts
    /// area, and `NothingWritten` otherwise. The prose, the history and the
    /// state are then unchanged.
    pub fn reconcile(
        &mut self,
        choice: Reconcile,
    ) -> std::result::Result<Option<Reconciled>, StorageFailure> {
        if self.worker.in_flight.is_some() {
            match self.worker.wait_reply() {
                Ok(reply) => self.receive_reply(reply),
                Err(failure) => self.lose_book(failure),
            }
        }
        if !matches!(
            self.state,
            FlushState::Failed(StorageFailure::ExternalChange)
        ) {
            return Ok(None);
        }
        let BookSlot::Home(opened) = &self.book else {
            return Err(StorageFailure::Unrecoverable {
                cause: std::sync::Arc::new(Error::InvalidBook),
            });
        };
        let Reconciliation {
            book,
            manuscript,
            outcome,
        } = reconcile(&self.library, opened, &self.live, choice)?;
        // The book on disk is the new baseline; what the session holds beyond
        // it still has to be written.
        let persisted =
            Manuscript::from_book(&book).map_err(|error| StorageFailure::Unrecoverable {
                cause: std::sync::Arc::new(error),
            })?;
        let in_step = manuscript == persisted;
        self.manifest = book.manifest.clone();
        self.book = BookSlot::Home(Box::new(book));
        self.take_over(manuscript);
        self.history = History::default();
        self.deletion_run = None;
        let live = &self.live;
        self.identify
            .retain(|chapter| live.chapters().iter().any(|c| c.id() == *chapter));
        self.schedule.clear();
        self.schedule.resume();
        if in_step {
            self.identify.clear();
            self.state = FlushState::Clean;
        } else {
            self.schedule.note_edit(self.clock.now());
            self.state = FlushState::Dirty;
        }
        Ok(Some(outcome))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manuscript::Position;
    use std::fs;
    use std::path::PathBuf;

    struct Fixture {
        root: tempfile::TempDir,
        library: Library,
        book: OpenedBook,
        ids: Vec<Uuid>,
    }

    /// A book of chapters one, two and three, loaded as the session knows it.
    fn fixture() -> Fixture {
        let root = tempfile::tempdir().unwrap();
        let library = Library::open(root.path()).unwrap();
        let mut book = library.create("Book", "it-IT").unwrap();
        let first = book.manifest.chapters[0].id;
        library.save_chapter(&mut book, first, "one").unwrap();
        library.append_chapter(&mut book, None, "two").unwrap();
        library.append_chapter(&mut book, None, "three").unwrap();
        let book = library.load(book.manifest.book.id).unwrap();
        let ids = book.manifest.chapters.iter().map(|c| c.id).collect();
        Fixture {
            root,
            library,
            book,
            ids,
        }
    }

    impl Fixture {
        fn id(&self) -> Uuid {
            self.book.manifest.book.id
        }

        fn chapter_path(&self, chapter: Uuid) -> PathBuf {
            self.root
                .path()
                .join("books")
                .join(self.id().to_string())
                .join("manuscript")
                .join(format!("{chapter}.md"))
        }

        /// The session manuscript with `text` typed at the start of a chapter.
        fn session_with(&self, edits: &[(usize, &str)]) -> Manuscript {
            let mut manuscript = Manuscript::from_book(&self.book).unwrap();
            for (index, text) in edits {
                let at = Position {
                    chapter: self.ids[*index],
                    offset: 0,
                };
                manuscript.replace(at, at, text).unwrap();
            }
            manuscript
        }

        /// Another handle on the same library, as an external writer.
        fn external(&self) -> (Library, OpenedBook) {
            let other = Library::open(self.root.path()).unwrap();
            let book = other.load(self.id()).unwrap();
            (other, book)
        }
    }

    fn text(manuscript: &Manuscript, chapter: Uuid) -> String {
        let found = manuscript.chapters().iter().find(|c| c.id() == chapter);
        serialise_chapter(found.unwrap())
    }

    #[test]
    fn reapply_keeps_session_only_and_disk_only_changes_without_conflicts() {
        let f = fixture();
        let session = f.session_with(&[(0, "S")]);
        let (other, mut theirs) = f.external();
        other.save_chapter(&mut theirs, f.ids[2], "three!").unwrap();
        let external_bytes = fs::read(f.chapter_path(f.ids[2])).unwrap();

        let done = reconcile(&f.library, &f.book, &session, Reconcile::ReloadAndReapply).unwrap();

        assert_eq!(done.outcome, Reconciled::Reapplied { conflicts: vec![] });
        assert_eq!(text(&done.manuscript, f.ids[0]), text(&session, f.ids[0]));
        assert_eq!(text(&done.manuscript, f.ids[1]), "two");
        assert_eq!(text(&done.manuscript, f.ids[2]), "three!");
        assert_eq!(fs::read(f.chapter_path(f.ids[2])).unwrap(), external_bytes);
        assert!(f.library.retained_copies(f.id()).unwrap().is_empty());
    }

    #[test]
    fn reapply_keeps_the_disk_text_and_retains_the_session_text_when_both_changed() {
        let f = fixture();
        let session = f.session_with(&[(1, "S")]);
        let (other, mut theirs) = f.external();
        other
            .save_chapter(&mut theirs, f.ids[1], "disk two")
            .unwrap();

        let done = reconcile(&f.library, &f.book, &session, Reconcile::ReloadAndReapply).unwrap();

        let Reconciled::Reapplied { conflicts } = &done.outcome else {
            panic!("expected Reapplied, got {:?}", done.outcome);
        };
        assert_eq!(conflicts.len(), 1);
        assert_eq!(conflicts[0].chapter, f.ids[1]);
        assert_eq!(text(&done.manuscript, f.ids[1]), "disk two");
        let kept = f.library.read_retained(f.id(), &conflicts[0].retained);
        assert_eq!(kept.unwrap(), text(&session, f.ids[1]));
    }

    #[test]
    fn reapply_retains_a_session_change_to_a_chapter_removed_on_disk() {
        let f = fixture();
        let session = f.session_with(&[(1, "S")]);
        let (other, mut theirs) = f.external();
        other.delete_chapter(&mut theirs, f.ids[1]).unwrap();

        let done = reconcile(&f.library, &f.book, &session, Reconcile::ReloadAndReapply).unwrap();

        let Reconciled::Reapplied { conflicts } = &done.outcome else {
            panic!("expected Reapplied, got {:?}", done.outcome);
        };
        assert_eq!(conflicts.len(), 1);
        assert_eq!(conflicts[0].chapter, f.ids[1]);
        assert!(done
            .manuscript
            .chapters()
            .iter()
            .all(|c| c.id() != f.ids[1]));
        let kept = f.library.read_retained(f.id(), &conflicts[0].retained);
        assert_eq!(kept.unwrap(), text(&session, f.ids[1]));
    }

    #[test]
    fn keep_mine_retains_the_changed_chapters_and_continues_from_the_disk() {
        let f = fixture();
        let session = f.session_with(&[(0, "S")]);
        let (other, mut theirs) = f.external();
        other.save_chapter(&mut theirs, f.ids[2], "three!").unwrap();
        let files: Vec<Vec<u8>> = f
            .ids
            .iter()
            .map(|id| fs::read(f.chapter_path(*id)).unwrap())
            .collect();

        let done = reconcile(&f.library, &f.book, &session, Reconcile::KeepMine).unwrap();

        let Reconciled::KeptMine { retained } = &done.outcome else {
            panic!("expected KeptMine, got {:?}", done.outcome);
        };
        assert_eq!(retained.len(), 1);
        let kept = f.library.read_retained(f.id(), &retained[0]).unwrap();
        assert_eq!(kept, text(&session, f.ids[0]));
        let after: Vec<Vec<u8>> = f
            .ids
            .iter()
            .map(|id| fs::read(f.chapter_path(*id)).unwrap())
            .collect();
        assert_eq!(after, files);
        assert_eq!(done.manuscript, Manuscript::from_book(&done.book).unwrap());
        assert_eq!(text(&done.manuscript, f.ids[0]), "one");
        assert_eq!(text(&done.manuscript, f.ids[2]), "three!");
    }

    #[test]
    fn a_failure_is_typed_and_leaves_the_files_alone() {
        let f = fixture();
        let session = f.session_with(&[(0, "S")]);
        let conflicts = f.chapter_path(f.ids[0]).parent().unwrap().to_path_buf();
        let conflicts = conflicts.parent().unwrap().join("conflicts");
        let outside = f.root.path().join("outside");
        fs::create_dir(&outside).unwrap();
        std::os::unix::fs::symlink(&outside, &conflicts).unwrap();
        let (other, mut theirs) = f.external();
        other
            .save_chapter(&mut theirs, f.ids[0], "disk one")
            .unwrap();
        let before = fs::read(f.chapter_path(f.ids[0])).unwrap();

        for choice in [Reconcile::KeepMine, Reconcile::ReloadAndReapply] {
            let failure = reconcile(&f.library, &f.book, &session, choice)
                .err()
                .unwrap();
            assert!(failure.requires_reopen(), "{choice:?}: {failure:?}");
        }

        assert_eq!(fs::read(f.chapter_path(f.ids[0])).unwrap(), before);
        assert_eq!(fs::read_dir(&outside).unwrap().count(), 0);
    }
}
