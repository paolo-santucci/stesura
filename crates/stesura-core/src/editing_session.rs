//! Application-level history of text and structural edits, and the in-memory
//! text they act on.
//!
//! The session owns the live [`Manuscript`]. Recording an edit changes only memory: the
//! manuscript, the history and the change report (FR-01). Persistence is a
//! separate step, [`EditingSession::flush_and_wait`], and structural commands
//! run behind it as a barrier (M5D-11). The storage layer owns transactions and
//! the manuscript owns text semantics.
//!
//! This facade only composes the submodules: [`history`] keeps the grouped
//! entries, [`grouping`] decides what joins a group and [`clock`] is the only
//! reader of the system time. Capabilities that belong to a submodule add their
//! own `impl EditingSession` block there.

use crate::calendar::Moment;
use crate::document::model::{ChapterDocument, PlaceholderId};
use crate::manuscript::{Manuscript, Mark, Position, Projection};
use crate::storage::{BaselineCheck, Library, Manifest, OpenedBook};
use crate::{Error, Result};
use std::collections::HashSet;
use std::sync::Arc;
use std::time::Instant;
use uuid::Uuid;

mod arrange;
mod boundary;
mod carried;
mod change_report;
mod clock;
mod darlings;
mod failure;
mod find_replace;
mod flush_schedule;
mod flush_worker;
mod footnotes;
mod formatting;
mod grouping;
mod history;
mod litrpg;
mod notes;
mod outline;
mod pages;
mod passages;
mod placeholders;
mod projected_group;
mod reconcile;
mod scene_commands;
mod script;
mod snapshots;
mod span_map;
mod structure;
mod typing_help;
mod user_action;
mod verse;
pub use arrange::{Arranged, Card, CardPlace};
pub use boundary::{BoundaryKey, BoundaryOutcome, BoundaryRefusal};
pub use change_report::{ChangeReport, ChapterChange, HistoryStep, NotePlace, NoteSubject, Place};
pub use clock::{Clock, SystemClock};
pub use darlings::DarlingRestore;
pub use failure::{FlushState, SessionError, StorageFailure};
pub use find_replace::Replaced;
pub use formatting::{BlockLook, FormatRequest};
pub use notes::{NoteOutcome, NoteSlot};
pub use outline::SketchOf;
pub use passages::{Passage, PastePlace, Pasting};
pub use projected_group::{ProjectedEdit, ProjectedGroup};
pub use reconcile::{ChapterConflict, Reconcile, Reconciled};
pub use snapshots::RestoreScope;
pub use span_map::{SpanMap, SpanStep};
pub use structure::{CompositeStep, StructuralRequest};
pub use user_action::UserActionEnd;

use flush_schedule::FlushSchedule;
use flush_worker::FlushWorker;
use grouping::{EditIntent, EditShape};
use history::{History, Replay, Step, TextRecord};
use snapshots::DaySnapshot;

/// Where an edit came from. A deletion and a paragraph break are derived from
/// the edit itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditSource {
    /// Typed or committed text, including a deletion key.
    Typing,
    /// Text inserted by a paste.
    Paste,
}

/// A text replacement between two logical positions, in Unicode scalars.
#[derive(Clone, Copy, Debug)]
pub struct TextEdit<'a> {
    /// Start of the replaced range.
    pub start: Position,
    /// End of the replaced range, exclusive.
    pub end: Position,
    /// Prose to insert in place of the range; empty for a deletion.
    pub text: &'a str,
    /// What the user did.
    pub source: EditSource,
}

/// What recording an edit did.
#[must_use]
#[derive(Debug, PartialEq, Eq)]
pub enum EditOutcome {
    /// Recorded in memory: the caret after the edit and what views must redraw.
    Applied {
        /// Logical caret after the edit.
        caret: Position,
        /// The chapters the edit changed.
        report: ChangeReport,
    },
    /// Nothing changed and no history entry was made, so a redo stays
    /// available (EC-03).
    Unchanged,
    /// The deletion covers exactly the virtual separator between two
    /// chapters. Nothing changed; the view decides whether to join them
    /// (OQ-01, FR-11, FR-12).
    BoundaryKey(BoundaryKey),
}

/// Where the session's book is. The book travels with a flush job, so it is
/// not always at home (M5D-01).
enum BookSlot {
    /// The session holds the book and can read or write it. Boxed so that the
    /// slot stays small while the book is away or lost.
    Home(Box<OpenedBook>),
    /// A flush job holds the book.
    Away,
    /// The book could not be read back after a failure.
    Lost,
}

/// Which way a history entry is replayed.
#[derive(Clone, Copy)]
enum Direction {
    Undo,
    Redo,
}

/// Where the previous single-scalar deletion left the caret. A Backspace run
/// moves the caret down by one each time; a Delete run leaves it in place, so
/// this tells the two apart when the next deletion arrives.
#[derive(Clone, Copy)]
struct DeletionRun {
    caret: Position,
}

/// A session with exclusive ownership of the in-memory book text and one
/// ordered history of grouped edits (FR-02, FR-09).
///
/// Edits, Undo and Redo of text change memory only. A storage failure never
/// poisons the session: the prose and the history stay intact and the session
/// keeps accepting edits (FR-24). The session owns its [`Library`] handle, so it
/// borrows nothing from its creator. A caller that keeps a clone can still
/// write to the same books; the next flush of a book changed that way reports
/// an external change.
pub struct EditingSession {
    library: Library,
    book: BookSlot,
    /// The authoritative text, including edits not yet on disk.
    live: Manuscript,
    /// Chapter IDs, order and titles as the session last read them.
    manifest: Manifest,
    history: History,
    /// Chapters whose current text came from a recorded edit and need section
    /// identity on the next flush (M5D-06).
    identify: HashSet<Uuid>,
    schedule: FlushSchedule,
    state: FlushState,
    worker: FlushWorker,
    clock: Arc<dyn Clock>,
    /// The instant of opening: history times are measured from here.
    origin: Instant,
    deletion_run: Option<DeletionRun>,
    /// The placeholder inserted by the latest history entry, whose first
    /// reminder belongs to that entry.
    fresh_placeholder: Option<PlaceholderId>,
    /// The place of the footnote inserted by the latest history entry, for the same
    /// reason.
    fresh_footnote: Option<Position>,
    /// The snapshot before the first change of a writing day.
    day: DaySnapshot,
    /// Where the words of an emphasis typed in Markdown end, and its marks, until the
    /// next edit: what is typed there does not take them.
    emphasis_end: Option<(Position, &'static [Mark])>,
    /// The line in capitals last taken for a name in a screenplay.
    taken_name: Option<script::TakenName>,
    /// See [`EditingSession::carried_words`].
    carried: i64,
}

impl EditingSession {
    /// Load a fresh book without history, reading the system clock. Pending
    /// recovery prevents opening.
    ///
    /// # Errors
    /// Those of [`Library::load`], including [`Error::RecoveryRequired`], and
    /// [`Error::Io`] when the flush worker thread cannot be started.
    pub fn open(library: Library, id: Uuid) -> Result<Self> {
        Self::open_with_clock(library, id, Arc::new(SystemClock))
    }

    /// As [`EditingSession::open`] with an injected clock, so grouping and
    /// debounce tests advance time explicitly (M5D-03).
    ///
    /// # Errors
    /// As [`EditingSession::open`].
    pub fn open_with_clock(library: Library, id: Uuid, clock: Arc<dyn Clock>) -> Result<Self> {
        let book = library.load(id)?;
        let live = Manuscript::from_book(&book)?;
        let manifest = book.manifest.clone();
        let worker = FlushWorker::spawn()?;
        let origin = clock.now();
        Ok(Self {
            library,
            book: BookSlot::Home(Box::new(book)),
            live,
            manifest,
            history: History::default(),
            identify: HashSet::new(),
            schedule: FlushSchedule::new(),
            state: FlushState::Clean,
            worker,
            clock,
            origin,
            deletion_run: None,
            fresh_placeholder: None,
            fresh_footnote: None,
            day: DaySnapshot::default(),
            emphasis_end: None,
            taken_name: None,
            carried: 0,
        })
    }

    /// The live in-memory text, including edits that are not on disk yet.
    /// It is always readable, also after a storage failure (FR-24).
    #[must_use]
    pub fn manuscript(&self) -> &Manuscript {
        &self.live
    }

    /// Chapter IDs, order and titles as the session last read them from its
    /// book.
    #[must_use]
    pub fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    /// Record a text replacement in memory. It never calls storage (FR-01).
    ///
    /// # Errors
    /// [`Error::InvalidLocation`], [`Error::UnsupportedText`] and
    /// [`Error::ProtectedContent`] for a selection that would split or remove an unknown
    /// inline or block. On error nothing changes and the open group stays open.
    /// Never a storage error.
    pub fn replace(&mut self, edit: TextEdit<'_>) -> Result<EditOutcome> {
        self.record_edit(edit.start, edit.end, edit.text, edit.source)
    }

    /// Record a buffer edit using Unicode scalar offsets in a known
    /// projection. Both text and chapter spans must still match, even if a
    /// reorder left the visible text unchanged (M5D-17).
    ///
    /// # Errors
    /// As [`EditingSession::replace`], and [`Error::StaleProjection`].
    pub fn replace_projected(
        &mut self,
        expected: &Projection,
        start: usize,
        end: usize,
        text: &str,
        source: EditSource,
    ) -> Result<EditOutcome> {
        if &self.live.project() != expected {
            return Err(Error::StaleProjection);
        }
        let start = expected.position(start)?;
        let end = expected.position(end)?;
        self.record_edit(start, end, text, source)
    }

    /// Record a batch of projected replacements as one closed group. Each
    /// range addresses the logical projection after the preceding
    /// replacements, including the preserved virtual chapter separators. An
    /// empty or net no-op batch is [`EditOutcome::Unchanged`] and keeps redo.
    ///
    /// # Errors
    /// As [`EditingSession::replace_projected`]; a rejected edit leaves nothing
    /// applied.
    pub fn replace_projected_batch(
        &mut self,
        expected: &Projection,
        edits: &[ProjectedEdit<'_>],
        source: EditSource,
    ) -> Result<EditOutcome> {
        let mut group = self.begin_projected_group(expected)?;
        for edit in edits {
            group.replace(edit)?;
        }
        self.commit_projected_group(group, source)
    }

    /// Begin a temporary user action without touching the text or the
    /// history. The caller can preview replacements and drop the group on
    /// cancel.
    ///
    /// # Errors
    /// [`Error::StaleProjection`] when the projection is not the current one.
    pub fn begin_projected_group(&self, expected: &Projection) -> Result<ProjectedGroup> {
        if &self.live.project() != expected {
            return Err(Error::StaleProjection);
        }
        Ok(ProjectedGroup::new(
            self.manifest.book.id,
            self.live.clone(),
        ))
    }

    /// Record a validated group in memory as one closed history entry. It
    /// closes the open typing group first (FR-05).
    ///
    /// `_source` is accepted for symmetry with the other edit calls; a staged
    /// group is always a group of its own, whatever produced it.
    ///
    /// # Errors
    /// [`Error::StaleProjection`] for an invalid, foreign or outdated group;
    /// nothing is recorded.
    pub fn commit_projected_group(
        &mut self,
        group: ProjectedGroup,
        _source: EditSource,
    ) -> Result<EditOutcome> {
        let (after, caret, changes) = group.into_candidate(self.manifest.book.id, &self.live)?;
        let Some(caret) = caret.filter(|_| after != self.live) else {
            return Ok(EditOutcome::Unchanged);
        };
        let caret_before = changes.first().map_or(caret, |change| Position {
            chapter: change.chapter,
            offset: change.old.start,
        });
        let report = ChangeReport {
            chapters: changes.clone(),
            structure_changed: false,
        };
        self.identify
            .extend(changes.iter().map(|change| change.chapter));
        let before = std::mem::replace(&mut self.live, after.clone());
        let at = self.clock.now().saturating_duration_since(self.origin);
        self.history.record_group(
            vec![Step::Text { before, after }],
            caret_before,
            caret,
            changes,
            at,
        );
        self.deletion_run = None;
        self.mark_dirty();
        Ok(EditOutcome::Applied { caret, report })
    }

    /// Close the open group, so the next edit starts a new Undo step (a view
    /// change, FR-05). Idempotent.
    pub fn close_group(&mut self) {
        self.history.close_group();
        self.deletion_run = None;
    }

    /// Apply one replacement to the live text and record it in the history.
    ///
    /// A deletion of exactly one separator is not applied: it is reported as
    /// a boundary key (FR-14). A replacement that changes nothing records
    /// nothing, so redo stays available (EC-03).
    fn record_edit(
        &mut self,
        start: Position,
        end: Position,
        text: &str,
        source: EditSource,
    ) -> Result<EditOutcome> {
        // Typing over exactly a separator is not a key press for a join: only
        // a deletion asks (EC-26).
        if text.is_empty() {
            if let Some(key) = boundary::decide(&self.live, &self.manifest, start, end) {
                return Ok(EditOutcome::BoundaryKey(key));
            }
        }
        let before = self.live.clone();
        let outcome = self.live.replace(start, end, text)?;
        if outcome.changes.is_empty() {
            return Ok(EditOutcome::Unchanged);
        }
        if let Some((at, marks)) = self.emphasis_end.take() {
            if source == EditSource::Typing && (start, end) == (at, at) {
                typing_help::unmark(&mut self.live, at, text, marks);
            }
        }
        // A selection across chapters also removes the separators it covers.
        let removed = outcome
            .changes
            .iter()
            .map(|change| change.old.len())
            .sum::<usize>()
            + usize::from(start.chapter != end.chapter);
        let intent = self.edit_intent(source, start, text, removed);
        let shape = EditShape {
            intent,
            start,
            at: self.clock.now().saturating_duration_since(self.origin),
            replacement: text,
            deleted_scalars: removed,
            selection_non_empty: start != end,
        };
        // A Backspace leaves the caret where the key was pressed, at the end
        // of the removed range.
        let caret_before = if intent == EditIntent::Backspace {
            end
        } else {
            start
        };
        let report = ChangeReport::from_replace(&outcome);
        self.identify
            .extend(outcome.changes.iter().map(|change| change.chapter));
        self.deletion_run =
            matches!(intent, EditIntent::Backspace | EditIntent::Delete).then_some(DeletionRun {
                caret: outcome.caret,
            });
        self.history.record_text(
            &shape,
            TextRecord {
                before,
                after: self.live.clone(),
                caret_before,
                caret_after: outcome.caret,
                changes: outcome.changes,
                note: None,
            },
        );
        self.mark_dirty();
        Ok(EditOutcome::Applied {
            caret: outcome.caret,
            report,
        })
    }

    /// What the user did, from the edit alone. A one-scalar deletion is a
    /// Delete when the caret has not moved since the previous deletion, and a
    /// Backspace otherwise.
    fn edit_intent(
        &self,
        source: EditSource,
        start: Position,
        text: &str,
        removed: usize,
    ) -> EditIntent {
        if source == EditSource::Paste {
            return EditIntent::Paste;
        }
        if !text.is_empty() || removed != 1 {
            return EditIntent::Typing;
        }
        match self.deletion_run {
            Some(run) if run.caret == start => EditIntent::Delete,
            _ => EditIntent::Backspace,
        }
    }

    /// Notes that the live text is ahead of the disk. What was inserted before this
    /// edit is no longer the latest entry, so nothing completes it.
    fn mark_dirty(&mut self) {
        self.fresh_placeholder = None;
        self.fresh_footnote = None;
        self.schedule.note_edit(self.clock.now());
        if matches!(self.state, FlushState::Clean) {
            self.state = FlushState::Dirty;
        }
    }

    /// Revert the latest group, closing the open group first. Returns what
    /// the view needs to show it, or `None` when there is nothing to undo.
    ///
    /// A text-only entry is reverted in memory and never touches storage. An
    /// entry with a structural step first flushes and waits, then writes
    /// through the book.
    ///
    /// # Errors
    /// [`SessionError::Storage`] for an entry with a structural step when the
    /// barrier or the write fails; the cursor does not move.
    pub fn undo(&mut self) -> std::result::Result<Option<HistoryStep>, SessionError> {
        self.replay(Direction::Undo)
    }

    /// Reapply the next group, symmetric to [`EditingSession::undo`].
    ///
    /// # Errors
    /// As [`EditingSession::undo`].
    pub fn redo(&mut self) -> std::result::Result<Option<HistoryStep>, SessionError> {
        self.replay(Direction::Redo)
    }

    /// Whether Undo can be offered. An open group is undoable, and a storage
    /// failure does not change that (FR-24).
    #[must_use]
    pub fn can_undo(&self) -> bool {
        self.history.can_undo()
    }

    /// Whether Redo can be offered.
    #[must_use]
    pub fn can_redo(&self) -> bool {
        self.history.can_redo()
    }

    /// Whether the book can no longer be read, so only a recovery or a reopen
    /// helps (FR-27). True only after an unrecoverable failure.
    #[must_use]
    pub fn requires_reopen(&self) -> bool {
        matches!(&self.state, FlushState::Failed(failure) if failure.requires_reopen())
    }

    /// A comparison of the book with the disk, to run on another thread (STO-04).
    /// `None` while text waits to be saved or a save is under way: the save finds
    /// an outside change itself.
    #[must_use]
    pub fn disk_check(&self) -> Option<BaselineCheck> {
        match (&self.book, &self.state) {
            (BookSlot::Home(book), FlushState::Clean) => Some(book.disk_check(&self.library)),
            _ => None,
        }
    }

    /// The state of the text against the disk (FR-29).
    #[must_use]
    pub fn flush_state(&self) -> &FlushState {
        &self.state
    }

    fn replay(
        &mut self,
        direction: Direction,
    ) -> std::result::Result<Option<HistoryStep>, SessionError> {
        self.deletion_run = None;
        let Some(structural) = self.next_entry_is_structural(direction) else {
            return Ok(None);
        };
        if structural {
            self.barrier()?;
        }
        let replay = match direction {
            Direction::Undo => self.history.undo(),
            Direction::Redo => self.history.redo(),
        };
        let Some(Replay {
            steps,
            caret,
            place,
            report,
            note,
            carried,
        }) = replay
        else {
            return Ok(None);
        };
        if !structural {
            // Only memory changes. Whatever the entry sets is written as it is:
            // identity comes from recorded edits only (M5D-06).
            self.carried += carried;
            match direction {
                Direction::Undo => {
                    for step in steps.iter().rev() {
                        if let Step::Text { before, .. } = step {
                            self.live = before.clone();
                        }
                    }
                }
                Direction::Redo => {
                    for step in steps {
                        if let Step::Text { after, .. } = step {
                            self.live = after.clone();
                        }
                    }
                }
            }
            for change in &report.chapters {
                self.identify.remove(&change.chapter);
            }
            self.mark_dirty();
            if let Some(note) = note {
                return Ok(Some(self.note_step(note, caret.offset)));
            }
            return Ok(Some(step_of(caret, place, report)));
        }
        let BookSlot::Home(book) = &mut self.book else {
            self.step_cursor_back(direction);
            return Err(SessionError::Storage(StorageFailure::Unrecoverable {
                cause: Arc::new(Error::InvalidBook),
            }));
        };
        let applied = apply_steps(&self.library, book, steps, direction);
        // The book is the durable truth whatever happened: rebuild the text
        // from it. The barrier made the disk equal to the text before the
        // replay, so a clean rebuild leaves nothing to flush.
        let rebuilt = Manuscript::from_book(book);
        let manifest = book.manifest.clone();
        if let Err(error) = applied {
            self.step_cursor_back(direction);
            let failure = classify_failure(&self.library, manifest.book.id, error);
            if let Ok(live) = rebuilt {
                self.take_over(live);
                self.manifest = manifest;
            }
            return Err(SessionError::Storage(failure));
        }
        let live = match rebuilt {
            Ok(live) => live,
            Err(error) => {
                let failure = StorageFailure::Unrecoverable {
                    cause: Arc::new(error),
                };
                self.state = FlushState::Failed(failure.clone());
                return Err(SessionError::Storage(failure));
            }
        };
        self.take_over(live);
        self.manifest = manifest;
        self.identify.clear();
        self.schedule.clear();
        self.state = FlushState::Clean;
        // The caret chapter may be gone after the replay (a restored or
        // removed chapter): fall back to the start of the book.
        let caret = if self.live.chapters().iter().any(|c| c.id() == caret.chapter) {
            caret
        } else {
            Position {
                chapter: self.live.chapters()[0].id(),
                offset: 0,
            }
        };
        Ok(Some(step_of(caret, place, report)))
    }

    /// Whether the entry that `direction` would replay holds a structural
    /// step, or `None` when there is no such entry. The history shows an entry
    /// only while its cursor moves, and the barrier needs `&mut self` while the
    /// steps are borrowed, so the cursor is put back before returning.
    fn next_entry_is_structural(&mut self, direction: Direction) -> Option<bool> {
        let structural = match direction {
            Direction::Undo => self.history.undo().map(|r| has_structure(r.steps))?,
            Direction::Redo => self.history.redo().map(|r| has_structure(r.steps))?,
        };
        self.step_cursor_back(direction);
        Some(structural)
    }

    /// Undoes the cursor move of a `direction` replay that did not happen.
    fn step_cursor_back(&mut self, direction: Direction) {
        match direction {
            Direction::Undo => self.history.redo(),
            Direction::Redo => self.history.undo(),
        };
    }
}

/// Whether any step of an entry is a structural command.
fn has_structure(steps: &[Step]) -> bool {
    steps.iter().any(|step| matches!(step, Step::Structure(_)))
}

/// The step a view receives. A structural entry that changed no chapter text
/// has no changed range, so the place is the caret itself.
fn step_of(caret: Position, place: Option<Place>, report: ChangeReport) -> HistoryStep {
    let place = place.unwrap_or(Place {
        chapter: caret.chapter,
        range: caret.offset..caret.offset,
    });
    HistoryStep {
        caret,
        place,
        report,
        note: None,
    }
}

/// Writes the steps of one entry through the book: Undo reverts them last to
/// first, Redo applies them first to last. If a step fails, the steps already
/// written are written back in the opposite direction; a failed write back
/// is reported instead, and the rest stay as they are.
fn apply_steps(
    library: &Library,
    book: &mut OpenedBook,
    steps: &[Step],
    direction: Direction,
) -> Result<()> {
    let count = steps.len();
    for done in 0..count {
        let step = match direction {
            Direction::Undo => &steps[count - 1 - done],
            Direction::Redo => &steps[done],
        };
        if let Err(error) = write_step(library, book, step, direction) {
            // Walk back over the steps already written.
            for written in (0..done).rev() {
                let step = match direction {
                    Direction::Undo => &steps[count - 1 - written],
                    Direction::Redo => &steps[written],
                };
                let opposite = match direction {
                    Direction::Undo => Direction::Redo,
                    Direction::Redo => Direction::Undo,
                };
                write_step(library, book, step, opposite)?;
            }
            return Err(error);
        }
    }
    Ok(())
}

/// Writes one step through the book in the given direction.
fn write_step(
    library: &Library,
    book: &mut OpenedBook,
    step: &Step,
    direction: Direction,
) -> Result<()> {
    match (step, direction) {
        (Step::Text { before, .. }, Direction::Undo) => library.restore_manuscript(book, before),
        (Step::Text { after, .. }, Direction::Redo) => library.restore_manuscript(book, after),
        (Step::Structure(command), Direction::Undo) => command.revert(library, book),
        (Step::Structure(command), Direction::Redo) => command.apply(library, book),
    }
}

/// Classifies a failed structural write by what it left pending on disk.
fn classify_failure(library: &Library, book: Uuid, error: Error) -> StorageFailure {
    let probe = library
        .pending_progress(book)
        .map(|progress| progress.map(|progress| progress.applied));
    StorageFailure::classify(error, probe, false)
}

#[cfg(test)]
mod outline_tests;
#[cfg(test)]
mod scene_tests;
#[cfg(test)]
mod script_tests;
#[cfg(test)]
mod section_identity_tests;
#[cfg(test)]
mod tests;
