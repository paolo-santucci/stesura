//! Structural requests prepared against the current book, and composite
//! execution with compensation (M5D-11, M5D-13).
//!
//! A [`StructuralRequest`] names what the caller wants without capturing any
//! text: preparing a merge or a split reads the chapter texts of the baseline,
//! and they are only right once every earlier edit is durable. The functions of
//! this module therefore run after a flush barrier that the caller supplies.
//! [`prepare`] and [`run_composite`] take no lock, start no thread and record no
//! history. The `impl EditingSession` at the end of the file owns those
//! concerns: it closes the open group, runs the barrier, calls them and records
//! one history entry.

use super::change_report::{net_changes, ChangeReport, HistoryStep};
use super::failure::{FlushState, SessionError, StorageFailure};
use super::history::Step;
use super::outline::{section_moved, sketch_to_chapter};
use super::{classify_failure, has_structure, step_of, BookSlot, EditingSession};
use crate::document::model::{Alignment, Body, ChapterDocument, SectionId};
use crate::document::{ItemLists, NoteTarget};
use crate::manuscript::{ChapterChange, Manuscript, Position, SectionPlace};
use crate::page_kind::ChapterKind;
use crate::storage::{
    ChapterDeletion, ChapterMerge, ChapterMetadataChange, ChapterReplacement, ChapterRestoration,
    ChapterSplit, Library, OpenedBook, StructuralCommand,
};
use crate::{Error, Result};
use std::collections::HashSet;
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
    /// Make a page one of another kind, where it is. A page with text cannot
    /// become the Contents, and a book has only one of these (DOC-04).
    SetKind { chapter: Uuid, kind: ChapterKind },
    /// Number the chapters from 1 in each Part, or through the book (DOC-05).
    RestartNumbering { by_part: bool },
    /// Set where the prose of the whole book stands (EDT-05), from the place `caret`,
    /// where the author stays.
    Align {
        caret: Position,
        alignment: Alignment,
    },
    /// Delete a chapter. The last chapter of a book cannot be deleted.
    Delete { chapter: Uuid },
    /// Split a chapter at a scalar offset of its prose.
    Split { chapter: Uuid, offset: usize },
    /// Bring back a deleted chapter from the archive of the book, with its
    /// identity and title, at the place it had or the nearest there is.
    Restore { chapter: Uuid },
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
    /// Replace the notes, the Darlings and the sketches; written together with
    /// the text.
    Items(ItemLists),
    /// Replace one chapter by a version whose visible text is the same.
    Marks(Arc<ChapterDocument>),
    /// Make the sketch of a section that opens a chapter the sketch of that
    /// chapter. The chapter is looked up when the step runs, because a split
    /// just before it names the new chapter.
    SketchToChapter(SectionId),
    /// Make the page right after `following` one of `kind` and move it to the
    /// zero-based position `destination`. The page is looked up when the step
    /// runs, for the same reason.
    Place {
        following: Uuid,
        kind: ChapterKind,
        destination: usize,
    },
    /// Move a section, as [`EditingSession::move_section`].
    MoveSection {
        from: SectionPlace,
        to: SectionPlace,
    },
    /// The chapters of a snapshot in place of those of the book. Prepared against
    /// the book as it is before the first step, so only [`CompositeStep::Items`] may
    /// go before it.
    Chapters(Box<ChapterReplacement>),
    /// A structural edit, prepared after the preceding text is durable.
    Structure(StructuralRequest),
}

/// A step that took effect, with what is needed to revert it. The caller turns
/// these into one history entry.
pub(super) enum AppliedStep {
    /// A text step: the manuscript before and after it, and the chapters it
    /// changed.
    Text {
        before: Manuscript,
        after: Manuscript,
        changes: Vec<ChapterChange>,
    },
    /// A structural step that changed the manifest.
    Structure(Box<StructuralCommand>),
}

/// Why a composite did not complete. Every variant is reported after the
/// applied steps were reverted, except [`CompositeFailure::Compensation`].
#[derive(Debug)]
pub(super) enum CompositeFailure {
    /// A step was invalid. Nothing was written for it.
    Rejected(Error),
    /// The barrier flush, a structural write or the rebuild of the text from
    /// the book failed. The disk state is for the caller to classify.
    Write(Error),
    /// Reverting the applied steps failed; the steps not yet reverted stay
    /// applied.
    Compensation(Error),
}

/// Prepare `request` against `book`, which the caller has made durable first.
/// Nothing is written.
///
/// # Errors
/// [`Error::InvalidLocation`] for an unknown chapter or offset,
/// [`Error::InvalidTitle`] for a title with control characters,
/// [`Error::InvalidStructuralEdit`] for a delete of the last chapter, a
/// non-adjacent merge or a titled chapter removed by a merge, the errors of
/// [`ChapterRestoration::prepare`] for a restore, and
/// [`Error::ProtectedContent`] or [`Error::DuplicateIdentifier`] when
/// `Body::merged` refuses the two chapters.
pub(super) fn prepare(
    library: &Library,
    request: &StructuralRequest,
    book: &OpenedBook,
) -> Result<StructuralCommand> {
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
        StructuralRequest::SetKind { chapter, kind } => {
            let place = book.chapter_index(*chapter)?;
            ChapterMetadataChange::place(book, *chapter, *kind, place)
                .map(StructuralCommand::Metadata)
        }
        StructuralRequest::RestartNumbering { by_part } => Ok(StructuralCommand::Metadata(
            ChapterMetadataChange::restart_numbering(book, *by_part),
        )),
        StructuralRequest::Align { alignment, .. } => Ok(StructuralCommand::Metadata(
            ChapterMetadataChange::align(book, *alignment),
        )),
        StructuralRequest::Delete { chapter } => {
            ChapterDeletion::prepare(book, *chapter).map(StructuralCommand::Delete)
        }
        StructuralRequest::Restore { chapter } => {
            ChapterRestoration::prepare(library, book, *chapter).map(StructuralCommand::Restore)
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
    fn run(&mut self, step: &CompositeStep) -> std::result::Result<(), CompositeFailure> {
        match step {
            CompositeStep::Text { start, end, text } => {
                let mut after = self.live.clone();
                let outcome = after
                    .replace(*start, *end, text)
                    .map_err(CompositeFailure::Rejected)?;
                if after == *self.live {
                    return Ok(());
                }
                let before = std::mem::replace(self.live, after.clone());
                self.applied.push(AppliedStep::Text {
                    before,
                    after,
                    changes: outcome.changes,
                });
                self.unflushed = true;
            }
            CompositeStep::MoveSection { from, to } => {
                let moved =
                    section_moved(self.live, *from, *to).map_err(CompositeFailure::Rejected)?;
                let Some((after, changes)) = moved else {
                    return Ok(());
                };
                let before = std::mem::replace(self.live, after.clone());
                self.applied.push(AppliedStep::Text {
                    before,
                    after,
                    changes,
                });
                self.unflushed = true;
            }
            CompositeStep::Items(items) => {
                if items == self.live.items() {
                    return Ok(());
                }
                let mut after = self.live.clone();
                after.set_items(items.clone());
                self.replace_unseen(after);
            }
            CompositeStep::Marks(chapter) => {
                let current = self.live.chapters().iter();
                let current = current
                    .filter(|current| current.id() == chapter.id())
                    .find(|current| current.body().visible_text() == chapter.body().visible_text())
                    .cloned()
                    .ok_or(CompositeFailure::Rejected(Error::InvalidStructuralEdit))?;
                let mut after = self.live.clone();
                after.replace_shared(&current, chapter);
                self.replace_unseen(after);
            }
            CompositeStep::SketchToChapter(section) => {
                let items =
                    sketch_to_chapter(self.live, *section).map_err(CompositeFailure::Rejected)?;
                let mut after = self.live.clone();
                after.set_items(items);
                self.replace_unseen(after);
            }
            CompositeStep::Structure(request) => {
                self.settle()?;
                let command = prepare(self.library, request, self.book)
                    .map_err(CompositeFailure::Rejected)?;
                self.apply(command)?;
            }
            CompositeStep::Chapters(replacement) => {
                self.settle()?;
                self.apply(StructuralCommand::Replace(replacement.clone()))?;
            }
            CompositeStep::Place {
                following,
                kind,
                destination,
            } => {
                self.settle()?;
                let before = self.book.chapter_index(*following);
                let before = before.map_err(CompositeFailure::Rejected)?;
                let page = self.book.manifest.chapters.get(before + 1);
                let page = page.ok_or(CompositeFailure::Rejected(Error::InvalidLocation))?;
                let change = ChapterMetadataChange::place(self.book, page.id, *kind, *destination)
                    .map_err(CompositeFailure::Rejected)?;
                self.apply(StructuralCommand::Metadata(change))?;
            }
        }
        Ok(())
    }

    /// Makes the text on disk that of the steps so far: preparing a command reads
    /// the baseline.
    fn settle(&mut self) -> std::result::Result<(), CompositeFailure> {
        if self.unflushed {
            (self.barrier)(self.book, self.live).map_err(CompositeFailure::Write)?;
            self.unflushed = false;
            self.adopt_saved().map_err(CompositeFailure::Write)?;
        }
        Ok(())
    }

    /// Applies `command` and rebuilds the text from the book. A command that left
    /// the book as it was is not recorded.
    fn apply(&mut self, command: StructuralCommand) -> std::result::Result<(), CompositeFailure> {
        let manifest = self.book.manifest.clone();
        command
            .apply(self.library, self.book)
            .map_err(CompositeFailure::Write)?;
        // A replacement can change the texts alone; the caller drops an empty one.
        let replaces = matches!(command, StructuralCommand::Replace(_));
        if manifest == self.book.manifest && !replaces {
            return Ok(());
        }
        // Recorded before the rebuild below, so a failure there still reverts the
        // command that is already durable.
        self.applied.push(AppliedStep::Structure(Box::new(command)));
        *self.live = Manuscript::from_book(self.book).map_err(CompositeFailure::Write)?;
        Ok(())
    }

    /// Takes over what the barrier added while it wrote `live`: the identifiers of
    /// sections, and the sketches copied for them (FR-22).
    ///
    /// The command prepared next captures the text with them. Redo writes the
    /// recorded text before it applies that command, so without them it would
    /// find another text than the captured one and take it for a change made
    /// outside the session.
    fn adopt_saved(&mut self) -> Result<()> {
        let sent = self.live.clone();
        let saved = Manuscript::from_book(self.book)?;
        self.live.adopt_saved(&sent, &saved);
        for step in &mut self.applied {
            if let AppliedStep::Text { before, after, .. } = step {
                before.adopt_saved(&sent, &saved);
                after.adopt_saved(&sent, &saved);
            }
        }
        Ok(())
    }

    /// Makes `after` the live state, as one step that changes no visible text.
    fn replace_unseen(&mut self, after: Manuscript) {
        let before = std::mem::replace(self.live, after.clone());
        self.applied.push(AppliedStep::Text {
            before,
            after,
            changes: Vec::new(),
        });
        self.unflushed = true;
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
/// [`CompositeFailure::Rejected`] or [`CompositeFailure::Write`] with the
/// error of the failing step, after compensation. If compensation itself
/// fails, [`CompositeFailure::Compensation`] is returned instead, and the
/// steps not yet reverted stay applied; the caller must treat the session as
/// needing a flush or a reopen.
pub(super) fn run_composite(
    library: &Library,
    book: &mut OpenedBook,
    live: &mut Manuscript,
    steps: &[CompositeStep],
    barrier: impl FnMut(&mut OpenedBook, &Manuscript) -> Result<()>,
) -> std::result::Result<Option<Vec<AppliedStep>>, CompositeFailure> {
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
        if let Err(failure) = run.run(step) {
            run.compensate().map_err(CompositeFailure::Compensation)?;
            return Err(failure);
        }
    }
    if run.applied.is_empty() {
        return Ok(None);
    }
    Ok(Some(run.applied))
}

/// The notes and Darlings of a book whose chapter `removed` is joined to
/// `retained`: each note of the one becomes a note of the other, and is appended
/// to the note `retained` has in the same role. `None` when `removed` has none.
///
/// # Errors
/// None for valid lists: item bodies hold no identifier that could clash.
pub(super) fn joined_notes(
    items: &ItemLists,
    retained: Uuid,
    removed: Uuid,
) -> Result<Option<ItemLists>> {
    let (moved, mut notes): (Vec<_>, Vec<_>) = items
        .notes()
        .iter()
        .cloned()
        .partition(|note| note.target == NoteTarget::Chapter(removed));
    if moved.is_empty() {
        return Ok(None);
    }
    for mut note in moved {
        note.target = NoteTarget::Chapter(retained);
        let same = notes
            .iter_mut()
            .find(|kept| kept.target == note.target && kept.role == note.role);
        match same {
            Some(kept) => kept.body = Body::merged(&kept.body, &note.body)?,
            None => notes.push(note),
        }
    }
    items.with_notes(notes).map(Some)
}

/// The chapters of `live` whose text is not the book's: the ones an edit of
/// this session produced, so the next flush gives them section identity.
fn edited_chapters(live: &Manuscript, book: &OpenedBook) -> Result<HashSet<Uuid>> {
    let baseline = Manuscript::from_book(book)?;
    let edited = live.changed_chapters(&baseline)?;
    Ok(edited.into_iter().map(|chapter| chapter.id()).collect())
}

/// The caret before and after `request`, from the book and the live text as
/// they were before the command ran. Undo puts the caret where it was before; Redo and the returned
/// step put it where the request leaves the reader: at the new chapter after a
/// split, at the join after a merge, at the chapter that takes the place of a
/// deleted one, at the start of a restored one.
///
/// `command` is needed for a split only, whose new chapter has no other name.
///
/// # Errors
/// [`Error::InvalidLocation`] when the request names a chapter the book does
/// not hold, [`Error::InvalidStructuralEdit`] when `command` is not the one
/// prepared from `request`.
fn request_carets(
    request: &StructuralRequest,
    command: Option<&StructuralCommand>,
    book: &OpenedBook,
    live: &Manuscript,
) -> Result<(Position, Position)> {
    let start_of = |chapter| Position { chapter, offset: 0 };
    match request {
        StructuralRequest::Rename { chapter, .. }
        | StructuralRequest::Reorder { chapter, .. }
        | StructuralRequest::SetKind { chapter, .. } => {
            Ok((start_of(*chapter), start_of(*chapter)))
        }
        StructuralRequest::Align { caret, .. } => Ok((*caret, *caret)),
        StructuralRequest::RestartNumbering { .. } => {
            let first = start_of(live.chapters()[0].id());
            Ok((first, first))
        }
        StructuralRequest::Delete { chapter } => {
            let chapters = &book.manifest.chapters;
            let index = chapters
                .iter()
                .position(|candidate| candidate.id == *chapter)
                .ok_or(Error::InvalidLocation)?;
            let following = chapters.get(index + 1);
            let previous = index.checked_sub(1).and_then(|before| chapters.get(before));
            let successor = following.or(previous).ok_or(Error::InvalidLocation)?;
            Ok((start_of(*chapter), start_of(successor.id)))
        }
        StructuralRequest::Restore { chapter } => {
            let first = book.manifest.chapters.first();
            let before = first.ok_or(Error::InvalidLocation)?.id;
            Ok((start_of(before), start_of(*chapter)))
        }
        StructuralRequest::Split { chapter, offset } => {
            let Some(StructuralCommand::Split(split)) = command else {
                return Err(Error::InvalidStructuralEdit);
            };
            let before = Position {
                chapter: *chapter,
                offset: *offset,
            };
            Ok((before, start_of(split.inserted_id())))
        }
        StructuralRequest::Merge { retained, removed } => {
            // The end of the retained chapter, read from the projection because
            // a chapter with an anchor or a placeholder has no plain prose.
            let projection = live.project();
            let span = projection
                .spans
                .iter()
                .find(|span| span.chapter == *retained)
                .ok_or(Error::InvalidLocation)?;
            let after = Position {
                chapter: *retained,
                offset: span.characters.len(),
            };
            Ok((start_of(*removed), after))
        }
    }
}

/// The caret before and after a composite. Undo returns to the start of the
/// first step when it is a text step, Redo to the end of the last one;
/// otherwise the first chapter of the book as it was and as it is.
fn composite_carets(
    steps: &[CompositeStep],
    first_chapter_before: Uuid,
    after: &Manuscript,
) -> (Position, Position) {
    let before = match steps.first() {
        Some(CompositeStep::Text { start, .. }) => *start,
        _ => Position {
            chapter: first_chapter_before,
            offset: 0,
        },
    };
    let after = match steps.last() {
        Some(CompositeStep::Text { start, text, .. }) => Position {
            chapter: start.chapter,
            offset: start.offset + text.chars().count(),
        },
        _ => Position {
            chapter: after.chapters()[0].id(),
            offset: 0,
        },
    };
    (before, after)
}

/// The failure of a session whose book is not at home, which a barrier that
/// succeeded should have left there.
fn book_not_home() -> SessionError {
    SessionError::Storage(StorageFailure::Unrecoverable {
        cause: Arc::new(Error::InvalidBook),
    })
}

/// Structural requests and composites. Each one closes the open group, makes
/// every earlier edit durable and only then reads the book (M5D-11).
impl EditingSession {
    /// Prepare `request` against the durable book, apply it and record it as
    /// one history entry (FR-05, M5D-11), then rebuild the live text from the
    /// book. The returned step carries the caret the request leaves and a
    /// report with `structure_changed` set.
    ///
    /// Returns `None` when the request changes nothing: no entry is recorded and
    /// a pending redo stays available.
    ///
    /// # Errors
    /// [`SessionError::Rejected`] with [`Error::InvalidLocation`],
    /// [`Error::InvalidTitle`], [`Error::InvalidStructuralEdit`] (including the
    /// delete of the last chapter, a non-adjacent merge or a merge that would
    /// absorb a titled chapter), [`Error::ProtectedContent`] or
    /// [`Error::DuplicateIdentifier`]; nothing changed.
    /// [`SessionError::Storage`] when the barrier flush or the write fails.
    /// Memory and history are then as before the call, except after a write that
    /// left an intent pending: the text is read back from the book, and the
    /// failure says so.
    pub fn execute(
        &mut self,
        request: StructuralRequest,
    ) -> std::result::Result<Option<HistoryStep>, SessionError> {
        self.close_group();
        self.barrier()?;
        self.apply_request(&request)
    }

    /// The part of [`EditingSession::execute`] that runs after the barrier,
    /// shared with the join of two chapters.
    ///
    /// # Errors
    /// As [`EditingSession::execute`], without the barrier.
    pub(super) fn apply_request(
        &mut self,
        request: &StructuralRequest,
    ) -> std::result::Result<Option<HistoryStep>, SessionError> {
        if let StructuralRequest::Merge { retained, removed } = request {
            let joined = joined_notes(self.live.items(), *retained, *removed)
                .map_err(SessionError::Rejected)?;
            // The notes follow the text they are about, in the same Undo step.
            if let Some(items) = joined {
                return self.run_composite(vec![
                    CompositeStep::Items(items),
                    CompositeStep::Structure(request.clone()),
                ]);
            }
        }
        let BookSlot::Home(book) = &mut self.book else {
            return Err(book_not_home());
        };
        let command = prepare(&self.library, request, book).map_err(SessionError::Rejected)?;
        let (caret_before, caret_after) = request_carets(request, Some(&command), book, &self.live)
            .map_err(SessionError::Rejected)?;
        let manifest_before = book.manifest.clone();
        if let Err(error) = command.apply(&self.library, book) {
            let rebuilt = Manuscript::from_book(book);
            let manifest = book.manifest.clone();
            let failure = classify_failure(&self.library, manifest.book.id, error);
            // An external change or a write that never started leaves the text
            // as it was. Otherwise the disk moved: follow it, as Undo does.
            let disk_moved = !matches!(
                failure,
                StorageFailure::ExternalChange | StorageFailure::NothingWritten { .. }
            );
            if disk_moved {
                if let Ok(live) = rebuilt {
                    self.take_over(live);
                    self.manifest = manifest;
                }
            }
            return Err(SessionError::Storage(failure));
        }
        if manifest_before == book.manifest {
            return Ok(None);
        }
        let rebuilt = Manuscript::from_book(book);
        self.manifest = book.manifest.clone();
        // The command is durable. If the text cannot be rebuilt, the session
        // no longer matches the disk.
        match rebuilt {
            Ok(live) => self.take_over(live),
            Err(error) => {
                let failure = StorageFailure::Unrecoverable {
                    cause: Arc::new(error),
                };
                self.state = FlushState::Failed(failure.clone());
                return Err(SessionError::Storage(failure));
            }
        }
        let at = self.clock.now().saturating_duration_since(self.origin);
        self.history.record_group(
            vec![Step::Structure(Box::new(command))],
            caret_before,
            caret_after,
            Vec::new(),
            at,
        );
        let report = ChangeReport {
            chapters: Vec::new(),
            structure_changed: true,
        };
        Ok(Some(step_of(caret_after, report.place(), report)))
    }

    /// Run `steps` in order as one history entry and one Undo step (FR-07).
    ///
    /// The open group is closed and every earlier edit is made durable first. A
    /// structural step is preceded by a flush of the text steps before it
    /// (M5D-13). If a step fails, the applied steps are reverted and written
    /// back, so the text, the history and the files are as before the call
    /// (FR-08). An empty list returns `None` at once, with no barrier and
    /// without closing the group (EC-08); so does a list that changes nothing.
    ///
    /// A composite that ends in text steps leaves that text in memory and the
    /// session dirty, like any recorded edit.
    ///
    /// # Errors
    /// [`SessionError::Rejected`] with the error of an invalid step.
    /// [`SessionError::Storage`] when the barrier or a write fails; the steps
    /// were reverted first. If reverting fails too, the text is restored in
    /// memory and the session is dirty, so the next flush writes it.
    pub fn run_composite(
        &mut self,
        steps: Vec<CompositeStep>,
    ) -> std::result::Result<Option<HistoryStep>, SessionError> {
        if steps.is_empty() {
            return Ok(None);
        }
        self.close_group();
        self.barrier()?;
        let BookSlot::Home(book) = &mut self.book else {
            return Err(book_not_home());
        };
        // One structural request that carries notes or Darlings with it leaves the
        // reader where the request alone would.
        let request = match steps.as_slice() {
            [CompositeStep::Items(_), CompositeStep::Structure(request)]
            | [CompositeStep::Structure(request), CompositeStep::Items(_)] => Some(request),
            _ => None,
        };
        let request_carets = request
            .map(|request| request_carets(request, None, book, &self.live))
            .transpose()
            .map_err(SessionError::Rejected)?;
        let first_chapter_before = self.live.chapters()[0].id();
        self.run_steps(&steps, |after| {
            request_carets.unwrap_or_else(|| composite_carets(&steps, first_chapter_before, after))
        })
    }

    /// The part of [`EditingSession::run_composite`] that runs after the barrier.
    /// `carets` gives the caret before and after the steps, from the text they
    /// left.
    ///
    /// # Errors
    /// As [`EditingSession::run_composite`], without the barrier.
    pub(super) fn run_steps(
        &mut self,
        steps: &[CompositeStep],
        carets: impl FnOnce(&Manuscript) -> (Position, Position),
    ) -> std::result::Result<Option<HistoryStep>, SessionError> {
        let BookSlot::Home(book) = &mut self.book else {
            return Err(book_not_home());
        };
        let mut working = self.live.clone();
        let library = &self.library;
        let outcome = run_composite(library, book, &mut working, steps, |book, live| {
            let identify = edited_chapters(live, book)?;
            library.flush_manuscript(book, live, &identify)
        });
        let applied = match outcome {
            Ok(Some(applied)) => applied,
            Ok(None) => return Ok(None),
            Err(CompositeFailure::Rejected(error)) => return Err(SessionError::Rejected(error)),
            Err(CompositeFailure::Write(error)) => {
                let failure = classify_failure(library, book.manifest.book.id, error);
                return Err(SessionError::Storage(failure));
            }
            Err(CompositeFailure::Compensation(error)) => {
                let failure = classify_failure(library, book.manifest.book.id, error);
                // The text is back in memory; the disk may still hold part of
                // the composite. Mark what differs so the next flush writes it.
                match edited_chapters(&working, book) {
                    Ok(differing) => {
                        self.manifest = book.manifest.clone();
                        self.take_over(working);
                        self.identify.extend(differing);
                        self.mark_dirty();
                    }
                    Err(_) => self.state = FlushState::Failed(failure.clone()),
                }
                return Err(SessionError::Storage(failure));
            }
        };
        let unwritten_items = !working.items().shares(book.document().items());
        let unwritten = match edited_chapters(&working, book) {
            Ok(unwritten) => unwritten,
            Err(error) => {
                let failure = StorageFailure::Unrecoverable {
                    cause: Arc::new(error),
                };
                self.state = FlushState::Failed(failure.clone());
                return Err(SessionError::Storage(failure));
            }
        };
        self.manifest = book.manifest.clone();
        let (caret_before, caret_after) = carets(&working);
        // One entry holds every applied step. Without a structural step the forward
        // changes are the text steps' changes, in order; with one, those count in
        // texts between the two states, and the page needs the net change.
        let mut recorded = Vec::with_capacity(applied.len());
        let mut changes = Vec::new();
        for step in applied {
            match step {
                AppliedStep::Text {
                    before,
                    after,
                    changes: step_changes,
                } => {
                    changes.extend(step_changes);
                    recorded.push(Step::Text { before, after });
                }
                AppliedStep::Structure(command) => recorded.push(Step::Structure(command)),
            }
        }
        let structure_changed = has_structure(&recorded);
        if structure_changed {
            changes = net_changes(&self.live, &working);
        }
        let report = ChangeReport {
            chapters: changes.clone(),
            structure_changed,
        };
        self.take_over(working);
        let unwritten_text = !unwritten.is_empty() || unwritten_items;
        self.identify.extend(unwritten);
        let at = self.clock.now().saturating_duration_since(self.origin);
        self.history
            .record_group(recorded, caret_before, caret_after, changes, at);
        if unwritten_text {
            self.mark_dirty();
        }
        Ok(Some(step_of(caret_after, report.place(), report)))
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
        let result = prepare(
            &library,
            &StructuralRequest::Delete { chapter: only },
            &book,
        );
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
            prepare(&f.library, &rename, &f.book),
            Ok(StructuralCommand::Metadata(_))
        ));
        let bad = StructuralRequest::Rename {
            chapter: f.ids[0],
            title: Some("bad\ntitle".to_owned()),
        };
        assert!(matches!(
            prepare(&f.library, &bad, &f.book),
            Err(Error::InvalidTitle)
        ));
        let missing = StructuralRequest::Rename {
            chapter: Uuid::new_v4(),
            title: None,
        };
        assert!(matches!(
            prepare(&f.library, &missing, &f.book),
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
            prepare(&f.library, &reorder, &f.book),
            Ok(StructuralCommand::Metadata(_))
        ));
        assert!(matches!(
            prepare(&f.library, &delete, &f.book),
            Ok(StructuralCommand::Delete(_))
        ));
        assert!(matches!(
            prepare(&f.library, &split, &f.book),
            Ok(StructuralCommand::Split(_))
        ));
        assert!(matches!(
            prepare(&f.library, &merge, &f.book),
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
        let AppliedStep::Text { before, after, .. } = &applied[0] else {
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
        assert!(matches!(
            outcome,
            Err(CompositeFailure::Rejected(Error::InvalidLocation))
        ));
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
        assert!(matches!(
            outcome,
            Err(CompositeFailure::Write(Error::ExternalChange))
        ));
        assert_eq!(live, original);
    }
}
