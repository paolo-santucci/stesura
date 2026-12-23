//! Structural requests prepared against the current book, and composite
//! execution with compensation (M5D-11, M5D-13).
//!
//! A [`StructuralRequest`] names what the caller wants without capturing any
//! text: preparing a merge or a split reads the chapter texts of the baseline,
//! and they are only right once every earlier edit is durable. The functions of
//! this module therefore run after a flush barrier that the caller supplies.
//! Nothing here takes a lock, starts a thread or records history; the
//! `impl EditingSession` that owns those concerns calls into this module.

use super::failure::{FlushState, StorageFailure};
use super::history::Step;
use super::{BookSlot, EditingSession};
use crate::manuscript::{Manuscript, Position};
use crate::storage::{
    ChapterDeletion, ChapterMerge, ChapterMetadataChange, ChapterSplit, Library, OpenedBook,
    StructuralCommand,
};
use crate::{Error, Result};
use std::sync::Arc;
use uuid::Uuid;

/// A structural edit as the caller states it, before it is prepared against the
/// durable book. Offsets are Unicode scalar values.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StructuralRequest {
    /// Set the title of a chapter, or clear it with `None`.
    Rename {
        chapter: Uuid,
        title: Option<String>,
    },
    /// Move a chapter to the zero-based position `destination`.
    Reorder { chapter: Uuid, destination: usize },
    /// Delete a chapter. The last chapter of a book cannot be deleted.
    Delete { chapter: Uuid },
    /// Split a chapter at a scalar offset of its prose.
    Split { chapter: Uuid, offset: usize },
    /// Append the text of `removed` to `retained`; the chapters must be adjacent.
    Merge { retained: Uuid, removed: Uuid },
}

/// One step of a composite edit (FR-07): a text replacement or a structural
/// request, run in the order given.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CompositeStep {
    /// Replace the text between two logical positions.
    Text {
        start: Position,
        end: Position,
        text: String,
    },
    /// A structural edit, prepared after the preceding text is durable.
    Structure(StructuralRequest),
}

/// A step that took effect, with what is needed to revert it. The caller turns
/// these into one history entry.
pub(super) enum AppliedStep {
    /// A text step: the manuscript before and after it.
    Text {
        before: Manuscript,
        after: Manuscript,
    },
    /// A structural step that changed the manifest.
    Structure(Box<StructuralCommand>),
}

/// Prepare `request` against `book`, which the caller has made durable first.
/// Nothing is written.
///
/// # Errors
/// [`Error::InvalidLocation`] for an unknown chapter or offset,
/// [`Error::InvalidTitle`] for a title with control characters,
/// [`Error::InvalidStructuralEdit`] for a delete of the last chapter, a
/// non-adjacent merge or a titled chapter removed by a merge, and
/// [`Error::ProtectedContent`] or [`Error::DuplicateIdentifier`] when
/// `Body::merged` refuses the two chapters.
pub(super) fn prepare(request: &StructuralRequest, book: &OpenedBook) -> Result<StructuralCommand> {
    match request {
        StructuralRequest::Rename { chapter, title } => {
            ChapterMetadataChange::rename(book, *chapter, title.as_deref())
                .map(StructuralCommand::Metadata)
        }
        StructuralRequest::Reorder {
            chapter,
            destination,
        } => ChapterMetadataChange::reorder(book, *chapter, *destination)
            .map(StructuralCommand::Metadata),
        StructuralRequest::Delete { chapter } => {
            ChapterDeletion::prepare(book, *chapter).map(StructuralCommand::Delete)
        }
        StructuralRequest::Split { chapter, offset } => {
            ChapterSplit::prepare(book, *chapter, *offset).map(StructuralCommand::Split)
        }
        StructuralRequest::Merge { retained, removed } => {
            ChapterMerge::prepare(book, *retained, *removed).map(StructuralCommand::Merge)
        }
    }
}

/// The state of one composite run, borrowed from the caller for its duration.
struct Composite<'a, B> {
    library: &'a Library,
    book: &'a mut OpenedBook,
    /// The in-memory manuscript the text steps edit.
    live: &'a mut Manuscript,
    applied: Vec<AppliedStep>,
    /// Text edited since the barrier last ran.
    unflushed: bool,
    barrier: B,
}

impl<B: FnMut(&mut OpenedBook, &Manuscript) -> Result<()>> Composite<'_, B> {
    fn run(&mut self, step: &CompositeStep) -> Result<()> {
        match step {
            CompositeStep::Text { start, end, text } => {
                let mut after = self.live.clone();
                after.replace(*start, *end, text)?;
                if after == *self.live {
                    return Ok(());
                }
                let before = std::mem::replace(self.live, after.clone());
                self.applied.push(AppliedStep::Text { before, after });
                self.unflushed = true;
            }
            CompositeStep::Structure(request) => {
                // Preparing reads the baseline, so earlier text must be on disk.
                if self.unflushed {
                    (self.barrier)(self.book, self.live)?;
                    self.unflushed = false;
                }
                let command = prepare(request, self.book)?;
                let manifest = self.book.manifest.clone();
                command.apply(self.library, self.book)?;
                if manifest == self.book.manifest {
                    return Ok(());
                }
                // Recorded before the rebuild below, so a failure there still
                // reverts the command that is already durable.
                self.applied.push(AppliedStep::Structure(Box::new(command)));
                *self.live = Manuscript::from_book(self.book)?;
            }
        }
        Ok(())
    }

    /// Undo the applied steps, last first, and write the restored text back.
    /// Stops at the first failure: a step that cannot be reverted leaves the
    /// earlier ones as they are.
    fn compensate(&mut self) -> Result<()> {
        while let Some(step) = self.applied.pop() {
            match step {
                AppliedStep::Text { before, .. } => *self.live = before,
                AppliedStep::Structure(command) => {
                    command.revert(self.library, self.book)?;
                    *self.live = Manuscript::from_book(self.book)?;
                }
            }
        }
        // A barrier may have made reverted text durable: write it back.
        if *self.live != Manuscript::from_book(self.book)? {
            self.library.restore_manuscript(self.book, self.live)?;
        }
        Ok(())
    }
}

/// Run `steps` in order against `live` and the durable `book` (FR-07).
///
/// Each structural step is preceded by `barrier`, which must make `live`
/// durable in `book`; it is not called when no text changed since its last
/// call, nor for an empty list. When a step fails, the applied steps are
/// reverted in reverse order (text in memory, structure with its own
/// `revert`) and the restored text is written back, so `live`, `book` and
/// the files return to their state before the call (FR-08, M5D-13). History is
/// not touched here.
///
/// Returns the steps that changed something, in order, or `None` for an empty
/// list or one that changed nothing (EC-08).
///
/// # Errors
/// The error of the failing step, after compensation. If compensation itself
/// fails, its error is returned instead, and the steps not yet reverted stay
/// applied; the caller must treat the session as needing a flush or a reopen.
pub(super) fn run_composite(
    library: &Library,
    book: &mut OpenedBook,
    live: &mut Manuscript,
    steps: &[CompositeStep],
    barrier: impl FnMut(&mut OpenedBook, &Manuscript) -> Result<()>,
) -> Result<Option<Vec<AppliedStep>>> {
    if steps.is_empty() {
        return Ok(None);
    }
    let mut run = Composite {
        library,
        book,
        live,
        applied: Vec::new(),
        unflushed: false,
        barrier,
    };
    for step in steps {
        if let Err(error) = run.run(step) {
            run.compensate()?;
            return Err(error);
        }
    }
    if run.applied.is_empty() {
        return Ok(None);
    }
    Ok(Some(run.applied))
}

/// The legacy structural entry point: a prepared command, not yet a
/// [`StructuralRequest`]. It keeps its signature until the request-based call
/// replaces it.
impl EditingSession {
    /// Persist a structural command and record it only if metadata changes.
    /// The open group is closed and earlier edits are made durable first
    /// (FR-05, M5D-11), so the command is prepared against the book as the
    /// text left it.
    ///
    /// # Errors
    /// The error of the command, or of the barrier flush when an earlier edit
    /// cannot be written. Nothing is recorded then, and the session stays
    /// usable (FR-24).
    pub fn execute(&mut self, command: StructuralCommand) -> Result<bool> {
        self.close_group();
        self.flush_and_wait().map_err(barrier_error)?;
        let BookSlot::Home(book) = &mut self.book else {
            return Err(Error::InvalidBook);
        };
        let before = book.manifest.clone();
        command.apply(&self.library, book)?;
        if before == book.manifest {
            return Ok(false);
        }
        let rebuilt = Manuscript::from_book(book);
        self.manifest = book.manifest.clone();
        // The command is durable. If the text cannot be rebuilt, the session
        // no longer matches the disk.
        match rebuilt {
            Ok(live) => self.live = live,
            Err(error) => {
                self.state = FlushState::Failed(StorageFailure::Unrecoverable {
                    cause: Arc::new(error),
                });
                return Err(Error::InvalidBook);
            }
        }
        let caret = Position {
            chapter: self.live.chapters()[0].id(),
            offset: 0,
        };
        let at = self.clock.now().saturating_duration_since(self.origin);
        self.history.record_group(
            vec![Step::Structure(Box::new(command))],
            caret,
            caret,
            Vec::new(),
            at,
        );
        Ok(true)
    }
}

/// The crate error that stands for a failed barrier flush in the legacy
/// signature of [`EditingSession::execute`].
fn barrier_error(failure: StorageFailure) -> Error {
    match failure {
        StorageFailure::ExternalChange => Error::ExternalChange,
        StorageFailure::PartiallyPublished { .. } | StorageFailure::RecoveryRequired { .. } => {
            Error::RecoveryRequired
        }
        StorageFailure::NothingWritten { .. } | StorageFailure::Unrecoverable { .. } => {
            Error::Io(std::io::Error::other(failure.to_string()))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Error;
    use std::fs;
    use std::path::Path;

    struct Fixture {
        root: tempfile::TempDir,
        library: Library,
        book: OpenedBook,
        ids: Vec<Uuid>,
    }

    /// A book of three chapters with distinct prose.
    fn fixture() -> Fixture {
        let root = tempfile::tempdir().unwrap();
        let library = Library::open(root.path()).unwrap();
        let mut book = library.create("Book", "en").unwrap();
        let first = book.manifest.chapters[0].id;
        library.save_chapter(&mut book, first, "alpha").unwrap();
        library.append_chapter(&mut book, None, "beta").unwrap();
        library.append_chapter(&mut book, None, "gamma").unwrap();
        let ids = book.manifest.chapters.iter().map(|c| c.id).collect();
        Fixture {
            root,
            library,
            book,
            ids,
        }
    }

    /// Every manifest and chapter file under `dir`, sorted, with its bytes.
    fn snapshot(dir: &Path) -> Vec<(String, Vec<u8>)> {
        let mut files = Vec::new();
        let mut pending = vec![dir.to_path_buf()];
        while let Some(path) = pending.pop() {
            for entry in fs::read_dir(&path).unwrap() {
                let entry = entry.unwrap().path();
                if entry.is_dir() {
                    pending.push(entry);
                    continue;
                }
                let name = entry.strip_prefix(dir).unwrap().display().to_string();
                if name.ends_with(".md") || name.ends_with(".toml") {
                    files.push((name, fs::read(&entry).unwrap()));
                }
            }
        }
        files.sort();
        files
    }

    #[test]
    fn deleting_the_only_chapter_is_refused() {
        let root = tempfile::tempdir().unwrap();
        let library = Library::open(root.path()).unwrap();
        let book = library.create("Book", "en").unwrap();
        let only = book.manifest.chapters[0].id;
        let result = prepare(&StructuralRequest::Delete { chapter: only }, &book);
        assert!(matches!(result, Err(Error::InvalidStructuralEdit)));
    }

    #[test]
    fn rename_prepares_and_an_invalid_title_is_refused() {
        let f = fixture();
        let rename = StructuralRequest::Rename {
            chapter: f.ids[0],
            title: Some("T".to_owned()),
        };
        assert!(matches!(
            prepare(&rename, &f.book),
            Ok(StructuralCommand::Metadata(_))
        ));
        let bad = StructuralRequest::Rename {
            chapter: f.ids[0],
            title: Some("bad\ntitle".to_owned()),
        };
        assert!(matches!(prepare(&bad, &f.book), Err(Error::InvalidTitle)));
        let missing = StructuralRequest::Rename {
            chapter: Uuid::new_v4(),
            title: None,
        };
        assert!(matches!(
            prepare(&missing, &f.book),
            Err(Error::InvalidLocation)
        ));
    }

    #[test]
    fn every_request_kind_prepares_its_command() {
        let f = fixture();
        let (a, b) = (f.ids[0], f.ids[1]);
        let reorder = StructuralRequest::Reorder {
            chapter: b,
            destination: 0,
        };
        let delete = StructuralRequest::Delete { chapter: b };
        let split = StructuralRequest::Split {
            chapter: a,
            offset: 2,
        };
        let merge = StructuralRequest::Merge {
            retained: a,
            removed: b,
        };
        assert!(matches!(
            prepare(&reorder, &f.book),
            Ok(StructuralCommand::Metadata(_))
        ));
        assert!(matches!(
            prepare(&delete, &f.book),
            Ok(StructuralCommand::Delete(_))
        ));
        assert!(matches!(
            prepare(&split, &f.book),
            Ok(StructuralCommand::Split(_))
        ));
        assert!(matches!(
            prepare(&merge, &f.book),
            Ok(StructuralCommand::Merge(_))
        ));
    }

    #[test]
    fn empty_composite_is_none_and_never_calls_the_barrier() {
        let mut f = fixture();
        let mut live = Manuscript::from_book(&f.book).unwrap();
        let mut calls = 0;
        let outcome = run_composite(&f.library, &mut f.book, &mut live, &[], |_, _| {
            calls += 1;
            Ok(())
        });
        assert!(matches!(outcome, Ok(None)));
        assert_eq!(calls, 0);
    }

    #[test]
    fn composite_flushes_text_once_before_the_structural_step() {
        let mut f = fixture();
        let first = f.ids[0];
        let mut live = Manuscript::from_book(&f.book).unwrap();
        let at = Position {
            chapter: first,
            offset: 0,
        };
        let steps = [
            CompositeStep::Text {
                start: at,
                end: at,
                text: "X".to_owned(),
            },
            CompositeStep::Structure(StructuralRequest::Split {
                chapter: first,
                offset: 1,
            }),
        ];
        let library = f.library.clone();
        let mut calls = 0;
        let applied = run_composite(&f.library, &mut f.book, &mut live, &steps, |book, text| {
            calls += 1;
            // The barrier sees the text step, not yet the split.
            assert_eq!(book.manifest.chapters.len(), 3);
            library.save_manuscript(book, text)
        })
        .unwrap()
        .unwrap();
        assert_eq!(calls, 1);
        assert_eq!(applied.len(), 2);
        let AppliedStep::Text { before, after } = &applied[0] else {
            panic!("the first applied step is the text edit");
        };
        assert_ne!(before, after);
        assert!(matches!(applied[1], AppliedStep::Structure(_)));
        assert_eq!(f.book.manifest.chapters.len(), 4);
        assert_eq!(f.book.chapter_prose(first).unwrap(), "X");
        assert_eq!(live, Manuscript::from_book(&f.book).unwrap());
    }

    #[test]
    fn failing_step_reverts_text_and_leaves_the_files_untouched() {
        let mut f = fixture();
        let first = f.ids[0];
        let original = Manuscript::from_book(&f.book).unwrap();
        let mut live = original.clone();
        let before = snapshot(f.root.path());
        let at = Position {
            chapter: first,
            offset: 0,
        };
        let steps = [
            CompositeStep::Text {
                start: at,
                end: at,
                text: "X".to_owned(),
            },
            CompositeStep::Structure(StructuralRequest::Split {
                chapter: Uuid::new_v4(),
                offset: 0,
            }),
        ];
        let library = f.library.clone();
        let mut calls = 0;
        let outcome = run_composite(&f.library, &mut f.book, &mut live, &steps, |book, text| {
            calls += 1;
            library.save_manuscript(book, text)
        });
        assert!(matches!(outcome, Err(Error::InvalidLocation)));
        assert_eq!(calls, 1);
        assert_eq!(live, original);
        assert_eq!(live, Manuscript::from_book(&f.book).unwrap());
        assert_eq!(snapshot(f.root.path()), before);
    }

    #[test]
    fn failing_step_after_a_split_reverts_the_split_too() {
        let mut f = fixture();
        let first = f.ids[0];
        let original = Manuscript::from_book(&f.book).unwrap();
        let mut live = original.clone();
        let before = snapshot(f.root.path());
        let steps = [
            CompositeStep::Structure(StructuralRequest::Split {
                chapter: first,
                offset: 2,
            }),
            CompositeStep::Structure(StructuralRequest::Delete {
                chapter: Uuid::new_v4(),
            }),
        ];
        let outcome = run_composite(&f.library, &mut f.book, &mut live, &steps, |_, _| Ok(()));
        assert!(outcome.is_err());
        assert_eq!(f.book.manifest.chapters.len(), 3);
        assert_eq!(live, original);
        // A reverted split keeps the detached chapter file (storage never deletes
        // prose); every file that existed before is byte-identical.
        let after = snapshot(f.root.path());
        for file in &before {
            assert!(after.contains(file), "{} changed", file.0);
        }
    }

    #[test]
    fn failing_barrier_reverts_the_text_step() {
        let mut f = fixture();
        let first = f.ids[0];
        let original = Manuscript::from_book(&f.book).unwrap();
        let mut live = original.clone();
        let at = Position {
            chapter: first,
            offset: 0,
        };
        let steps = [
            CompositeStep::Text {
                start: at,
                end: at,
                text: "X".to_owned(),
            },
            CompositeStep::Structure(StructuralRequest::Rename {
                chapter: first,
                title: None,
            }),
        ];
        let outcome = run_composite(&f.library, &mut f.book, &mut live, &steps, |_, _| {
            Err(Error::ExternalChange)
        });
        assert!(matches!(outcome, Err(Error::ExternalChange)));
        assert_eq!(live, original);
    }
}
