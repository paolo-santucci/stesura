//! The background worker that persists text off the recording thread.
//!
//! This is the only thread the core starts (M5D-01, M5D-14, M5D-15). The
//! session hands the worker a [`FlushJob`] that owns the book, the
//! manuscript snapshot and a [`Library`] handle, and later receives a
//! [`FlushReply`] that gives the book back. Ownership of the book is the
//! mutual exclusion: while a job is out, nobody else can touch the book, so no
//! lock is taken (FR-21).
//!
//! The job channel holds one job and never blocks the recording thread. The
//! reply channel is unbounded but carries at most one reply per job. A failed
//! write is classified from the disk state after it (FR-25); the two kinds that
//! left an intent pending are recovered and the book reloaded on the worker at
//! once (FR-27).
//!
//! # Panics
//!
//! A panic on the worker is neither caught nor hidden: the default hook reports
//! it, the reply channel disconnects (EC-40) and the next receive reports
//! [`StorageFailure::Unrecoverable`] with the book lost. Dropping or shutting
//! down the worker joins the thread; [`FlushWorker::shutdown`] returns the
//! panic payload, and dropping the worker resumes the panic unless the dropping
//! thread is already unwinding.
//!
//! The types that cross the channels are proven [`Send`] at compile time below.
//! The helper is checked by a doctest that must be rejected for a non-[`Send`]
//! type.
//!
//! ```compile_fail
//! fn assert_send<T: Send>() {}
//! assert_send::<std::rc::Rc<()>>();
//! ```

use super::failure::{FlushState, StorageFailure};
use super::{BookSlot, EditingSession};
use crate::calendar::Moment;
use crate::document::CutDate;
use crate::manuscript::Manuscript;
use crate::storage::{Library, OpenedBook, RecoveryOutcome};
use crate::Error;
use std::collections::HashSet;
use std::io;
use std::sync::mpsc::{self, Receiver, RecvError, SyncSender, TryRecvError, TrySendError};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};
use uuid::Uuid;

/// While a job is in flight the host is asked to poll again after this long,
/// because the worker has no way to wake the host when it answers (M5D-02).
const REPLY_POLL_INTERVAL: Duration = Duration::from_millis(50);

const fn assert_send<T: Send>() {}

const _: () = {
    assert_send::<OpenedBook>();
    assert_send::<Manuscript>();
    assert_send::<Library>();
    assert_send::<FlushJob>();
    assert_send::<FlushReply>();
    assert_send::<StorageFailure>();
};

/// Test-only switches that make the worker misbehave on purpose.
#[cfg(test)]
#[derive(Default)]
pub(super) struct FlushHooks {
    /// Arms the journal fault plan on the worker thread: the k-th reach fails.
    pub(super) fail_at: Option<usize>,
    /// The worker waits for one message (or the sender dropping) before it
    /// writes, so a test can observe the job in flight without sleeping.
    pub(super) gate: Option<mpsc::Receiver<()>>,
    /// The worker panics before it writes (EC-40).
    pub(super) panic: bool,
}

/// One flush handed to the worker. It owns everything the write needs.
pub(super) struct FlushJob {
    /// Echoed in the reply so the session can tell which flush answered.
    pub(super) generation: u64,
    /// The library handle the worker writes through.
    pub(super) library: Library,
    /// The session's book. The worker has exclusive use until the reply.
    pub(super) book: OpenedBook,
    /// The text to persist; returned in the reply.
    pub(super) snapshot: Manuscript,
    /// Chapters whose text was typed and needs section identity (MR-08).
    pub(super) identify: HashSet<Uuid>,
    /// The snapshot of the day to take before the write, when it is not known to
    /// be there.
    pub(super) day: Option<Moment>,
    #[cfg(test)]
    pub(super) hooks: FlushHooks,
}

impl FlushJob {
    /// A job with no snapshot to take and no test hooks.
    pub(super) fn new(
        generation: u64,
        library: Library,
        book: OpenedBook,
        snapshot: Manuscript,
        identify: HashSet<Uuid>,
    ) -> Self {
        Self {
            generation,
            library,
            book,
            snapshot,
            identify,
            day: None,
            #[cfg(test)]
            hooks: FlushHooks::default(),
        }
    }
}

/// The worker's answer to one [`FlushJob`].
pub(super) struct FlushReply {
    /// The generation of the job that this answers.
    pub(super) generation: u64,
    /// The book handed home. After a recovered failure it is freshly loaded.
    /// It is the book as the job carried it when nothing on disk changed, and
    /// [`None`] when the reload after recovery failed, because the old book no
    /// longer matches the disk.
    pub(super) book: Option<OpenedBook>,
    /// The snapshot of the job, unchanged.
    pub(super) snapshot: Manuscript,
    /// Whether the text is durable, or how the write failed.
    pub(super) result: Result<(), StorageFailure>,
    /// The day whose snapshot the job was asked to take, and how that went.
    pub(super) day: Option<(CutDate, crate::Result<()>)>,
}

/// Handle to the flush thread: the job sender, the reply receiver and the join
/// handle. Both channel ends live in the handle, so the session owns the
/// worker's whole lifecycle (no detached task).
pub(super) struct FlushWorker {
    jobs: Option<SyncSender<FlushJob>>,
    replies: Receiver<FlushReply>,
    thread: Option<JoinHandle<()>>,
    /// The generation of the job that holds the book, if one does. At most
    /// one job is in flight and none is queued (FR-18).
    pub(super) in_flight: Option<u64>,
    /// The generation of the latest job started; the next job adds one.
    pub(super) last_generation: u64,
    /// Hooks given to the next job the session starts (tests only).
    #[cfg(test)]
    pub(super) next_hooks: FlushHooks,
}

impl FlushWorker {
    /// Starts the worker thread, idle until the first job.
    ///
    /// # Errors
    /// [`Error::Io`] when the OS cannot start a thread.
    pub(super) fn spawn() -> crate::Result<Self> {
        let (job_sender, job_receiver) = mpsc::sync_channel(1);
        let (reply_sender, reply_receiver) = mpsc::channel();
        let thread = thread::Builder::new()
            .name("stesura-flush".into())
            .spawn(move || run(&job_receiver, &reply_sender))?;
        Ok(Self {
            jobs: Some(job_sender),
            replies: reply_receiver,
            thread: Some(thread),
            in_flight: None,
            last_generation: 0,
            #[cfg(test)]
            next_hooks: FlushHooks::default(),
        })
    }

    /// Hands a job to the worker without blocking.
    ///
    /// A job carries the session's only book, so a second job cannot exist
    /// while one is out and the one-slot channel is never full.
    ///
    /// # Errors
    /// [`StorageFailure::Unrecoverable`] when the worker is gone (it panicked)
    /// or was shut down; the job, and the book in it, is dropped.
    pub(super) fn submit(&self, job: FlushJob) -> Result<(), StorageFailure> {
        let Some(jobs) = &self.jobs else {
            return Err(worker_stopped());
        };
        match jobs.try_send(job) {
            Ok(()) => Ok(()),
            Err(TrySendError::Full(_) | TrySendError::Disconnected(_)) => Err(worker_stopped()),
        }
    }

    /// The reply, if the worker has already answered.
    ///
    /// # Errors
    /// [`StorageFailure::Unrecoverable`] when the reply channel disconnected
    /// (EC-40): the worker panicked and the book is lost.
    pub(super) fn try_reply(&self) -> Result<Option<FlushReply>, StorageFailure> {
        match self.replies.try_recv() {
            Ok(reply) => Ok(Some(reply)),
            Err(TryRecvError::Empty) => Ok(None),
            Err(TryRecvError::Disconnected) => Err(worker_stopped()),
        }
    }

    /// Blocks until the worker answers. Use it only where the caller must have
    /// the book back, such as a barrier.
    ///
    /// # Errors
    /// As [`FlushWorker::try_reply`].
    pub(super) fn wait_reply(&self) -> Result<FlushReply, StorageFailure> {
        match self.replies.recv() {
            Ok(reply) => Ok(reply),
            Err(RecvError) => Err(worker_stopped()),
        }
    }

    /// Ends the loop, waits for a running job and joins the thread.
    ///
    /// # Errors
    /// The panic payload of the worker thread, if it panicked.
    // Only the tests end a worker this way; the session stops it through `stop`.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(super) fn shutdown(mut self) -> thread::Result<()> {
        self.stop()
    }

    /// Ends the loop, waits for a running job and joins the thread, keeping
    /// the handle. A second call, and the drop that follows, find nothing left
    /// to join, so a worker panic is reported once, to the caller of the first.
    ///
    /// # Errors
    /// The panic payload of the worker thread, if it panicked.
    pub(super) fn stop(&mut self) -> thread::Result<()> {
        // Dropping the sender ends the worker loop after the job in flight.
        self.jobs = None;
        match self.thread.take() {
            Some(thread) => thread.join(),
            None => Ok(()),
        }
    }
}

impl Drop for FlushWorker {
    /// Joins the thread like [`FlushWorker::shutdown`] and resumes a worker
    /// panic, so it is not hidden, unless this thread is already unwinding.
    fn drop(&mut self) {
        self.jobs = None;
        let Some(thread) = self.thread.take() else {
            return;
        };
        if let Err(payload) = thread.join() {
            if !thread::panicking() {
                std::panic::resume_unwind(payload);
            }
        }
    }
}

/// What the receiver reports when the worker's channel is closed.
fn worker_stopped() -> StorageFailure {
    StorageFailure::Unrecoverable {
        cause: Arc::new(Error::Io(io::Error::other("the flush worker stopped"))),
    }
}

/// The worker loop: one reply per job, until the job sender is dropped or the
/// reply receiver is gone.
fn run(jobs: &Receiver<FlushJob>, replies: &mpsc::Sender<FlushReply>) {
    // Blocks while idle; ends when every sender of the job channel is dropped.
    while let Ok(job) = jobs.recv() {
        if replies.send(flush(job)).is_err() {
            return;
        }
    }
}

/// Runs one job to a reply.
fn flush(job: FlushJob) -> FlushReply {
    let FlushJob {
        generation,
        library,
        mut book,
        snapshot,
        identify,
        day,
        #[cfg(test)]
        mut hooks,
    } = job;
    #[cfg(test)]
    {
        if let Some(gate) = hooks.gate.take() {
            // A dropped gate sender also releases the worker.
            let _ = gate.recv();
        }
        if hooks.panic {
            panic!("simulated flush worker panic");
        }
        if let Some(k) = hooks.fail_at {
            crate::storage::arm_fault(k);
        }
    }
    // The book is still as it was before the first change of the day. A snapshot
    // that fails is reported and never holds back the text.
    let day = day.map(|moment| (moment.day, library.begin_day(&book, moment)));
    let (book, result) = match library.flush_manuscript(&mut book, &snapshot, &identify) {
        Ok(()) => (Some(book), Ok(())),
        Err(error) => {
            let (book, failure) = settle_failure(&library, book, error);
            (book, Err(failure))
        }
    };
    FlushReply {
        generation,
        book,
        snapshot,
        result,
        day,
    }
}

/// Classifies a failed write from the disk after it and, for the two kinds
/// that left an intent pending, replays it and reloads the book (FR-25,
/// FR-27). Returns the book to hand home and the classified failure.
fn settle_failure(
    library: &Library,
    book: OpenedBook,
    error: Error,
) -> (Option<OpenedBook>, StorageFailure) {
    let id = book.manifest.book.id;
    let probe = library
        .pending_progress(id)
        .map(|progress| progress.map(|progress| progress.applied));
    let failure = StorageFailure::classify(error, probe, false);
    if !matches!(
        failure,
        StorageFailure::PartiallyPublished { .. } | StorageFailure::RecoveryRequired { .. }
    ) {
        return (Some(book), failure);
    }
    let outcome = match library.recover_pending(id) {
        Ok(outcome) => outcome,
        Err(error) => {
            let cause = Arc::new(error);
            return (Some(book), StorageFailure::Unrecoverable { cause });
        }
    };
    let fresh = match library.load(id) {
        Ok(fresh) => fresh,
        Err(error) => {
            let cause = Arc::new(error);
            return (None, StorageFailure::Unrecoverable { cause });
        }
    };
    // A diverged destination was kept beside the session text: the file was
    // changed outside Stesura.
    if matches!(outcome, RecoveryOutcome::KeptBoth { .. }) {
        return (Some(fresh), StorageFailure::ExternalChange);
    }
    (Some(fresh), failure.mark_recovered())
}

/// The session side of the flush: the debounce pump, the barrier and the
/// fold-back of a reply (M5D-01, M5D-02, M5D-06).
impl EditingSession {
    /// Drains a finished reply, folds it back and starts a flush that is due.
    /// It never blocks: a job still running is left alone (FR-17). The failure
    /// of a flush is reported in the returned state, not as an error.
    ///
    /// Only one job is ever out, so edits made meanwhile mark the text dirty
    /// and one further flush follows with the latest text (FR-18).
    pub fn poll(&mut self) -> &FlushState {
        if self.worker.in_flight.is_some() {
            match self.worker.try_reply() {
                Ok(Some(reply)) => self.receive_reply(reply),
                Ok(None) => {}
                Err(failure) => self.lose_book(failure),
            }
        }
        let idle = self.worker.in_flight.is_none();
        // A failed flush retries on the schedule's retry deadline; after an
        // external change or an unrecoverable failure the schedule is
        // suspended and has no deadline (M5D-08).
        let flushable = matches!(self.state, FlushState::Dirty | FlushState::Failed(_));
        let due = flushable && self.schedule.is_due(self.clock.now());
        if idle && due && matches!(self.book, BookSlot::Home(_)) {
            self.start_flush();
        }
        &self.state
    }

    /// Makes a pending flush due now and starts it, without blocking (FR-16,
    /// FR-63). It is for focus loss, the close request and "Try again".
    ///
    /// It does nothing for a clean session, while a job is in flight (the
    /// reply is collected by [`poll`](Self::poll)), and after an external
    /// change or an unrecoverable failure: those wait for the author and are
    /// never retried automatically (M5D-08, FR-67). The returned state is the
    /// one [`poll`](Self::poll) reports.
    pub fn request_flush(&mut self) -> &FlushState {
        if self.worker.in_flight.is_none() {
            self.schedule.make_due(self.clock.now());
            return self.poll();
        }
        &self.state
    }

    /// When the host must call [`poll`](Self::poll) next: the instant the
    /// debounce policy makes a flush due (after a retryable failure, the retry
    /// instant), or a short interval while a job is in flight, so its reply is
    /// collected. `None` when the text is clean or a failure waits for the
    /// author: after an external change or an unrecoverable failure there is no
    /// automatic retry (M5D-08).
    #[must_use]
    pub fn next_flush_deadline(&self) -> Option<Instant> {
        if self.worker.in_flight.is_some() {
            return self.clock.now().checked_add(REPLY_POLL_INTERVAL);
        }
        if !matches!(self.state, FlushState::Dirty | FlushState::Failed(_)) {
            return None;
        }
        self.schedule.due_at()
    }

    /// Make every earlier edit durable, then return (FR-20). It blocks on the
    /// job in flight, if any, and then flushes the edits made meanwhile. It does
    /// not close the open group. A clean session returns at once without
    /// touching the disk or the worker.
    ///
    /// Only chapters whose text came from a recorded edit are given section
    /// identity (M5D-06). After the write, every chapter of the live text and
    /// of every history state that is the allocation the save replaced is
    /// replaced by the chapter the save left in the book, so Undo and Redo
    /// write the identifiers the edit persisted (FR-22).
    ///
    /// # Errors
    /// The classified [`StorageFailure`]; the state becomes
    /// [`FlushState::Failed`] with the same value. The prose and the history are
    /// untouched (FR-24).
    pub fn flush_and_wait(&mut self) -> Result<(), StorageFailure> {
        if self.worker.in_flight.is_some() {
            match self.worker.wait_reply() {
                Ok(reply) => self.receive_reply(reply),
                Err(failure) => self.lose_book(failure),
            }
            if let FlushState::Failed(failure) = &self.state {
                return Err(failure.clone());
            }
        }
        // Dirty: a job for the edits made while the last one ran. Failed: an
        // explicit retry. Each round ends in Clean or Failed, because nothing
        // can record an edit while this call holds the session.
        while !matches!(self.state, FlushState::Clean) {
            self.start_flush();
            if self.worker.in_flight.is_some() {
                match self.worker.wait_reply() {
                    Ok(reply) => self.receive_reply(reply),
                    Err(failure) => self.lose_book(failure),
                }
            }
            if let FlushState::Failed(failure) = &self.state {
                return Err(failure.clone());
            }
        }
        Ok(())
    }

    /// Moves the book and a snapshot of the live text to the worker. If the
    /// book is not at home or the worker is gone, no job runs and the state
    /// becomes [`FlushState::Failed`].
    fn start_flush(&mut self) {
        let book = match std::mem::replace(&mut self.book, BookSlot::Away) {
            BookSlot::Home(book) => *book,
            other => {
                self.book = other;
                if !matches!(self.state, FlushState::Failed(_)) {
                    self.fail(book_unavailable());
                }
                return;
            }
        };
        self.worker.last_generation += 1;
        let generation = self.worker.last_generation;
        let job = FlushJob::new(
            generation,
            self.library.clone(),
            book,
            self.live.clone(),
            self.identify.clone(),
        );
        let job = FlushJob {
            day: self.day.due(),
            ..job
        };
        #[cfg(test)]
        let job = FlushJob {
            hooks: std::mem::take(&mut self.worker.next_hooks),
            ..job
        };
        if let Err(failure) = self.worker.submit(job) {
            // The job, and the book in it, is gone with the worker.
            self.book = BookSlot::Lost;
            self.fail(failure);
            return;
        }
        self.worker.in_flight = Some(generation);
        // Edits from here on open a new first-unflushed window (FR-18).
        self.schedule.clear();
    }

    /// The worker is gone: the book it held is lost.
    pub(super) fn lose_book(&mut self, failure: StorageFailure) {
        self.worker.in_flight = None;
        self.book = BookSlot::Lost;
        self.fail(failure);
    }

    /// Takes the book back from a reply and, on success, folds the identifiers
    /// of the saved chapters into the live text and every history state
    /// (FR-22). On failure the book comes home and the prose stays as it is
    /// (FR-24); the retry policy is not decided here.
    pub(super) fn receive_reply(&mut self, reply: FlushReply) {
        let expected = self.worker.in_flight.take();
        if expected != Some(reply.generation) {
            // Another flush than the one this session waits for: its book and
            // text cannot be trusted, so nothing of it is applied.
            self.book = BookSlot::Lost;
            self.fail(StorageFailure::Unrecoverable {
                cause: Arc::new(Error::Io(io::Error::other(
                    "the flush reply is of another generation",
                ))),
            });
            return;
        }
        let FlushReply {
            book,
            snapshot,
            result,
            day,
            ..
        } = reply;
        if let Some((day, result)) = day {
            self.day.settle(day, result);
        }
        if let Err(failure) = result {
            match book {
                Some(book) => {
                    self.manifest = book.manifest.clone();
                    self.book = BookSlot::Home(Box::new(book));
                }
                None => self.book = BookSlot::Lost,
            }
            self.fail(failure);
            return;
        }
        let Some(book) = book else {
            self.book = BookSlot::Lost;
            self.fail(book_unavailable());
            return;
        };
        // The write is durable: if the book cannot be read back as a
        // manuscript, the session no longer matches the disk.
        let persisted = Manuscript::from_book(&book);
        self.book = BookSlot::Home(Box::new(book));
        let persisted = match persisted {
            Ok(persisted) => persisted,
            Err(error) => {
                self.fail(StorageFailure::Unrecoverable {
                    cause: Arc::new(error),
                });
                return;
            }
        };
        // The chapters nobody edited since the snapshot are written: their
        // identity is settled. A chapter edited meanwhile is another
        // allocation and keeps its place in `identify` (EC-44).
        let written: HashSet<Uuid> = snapshot
            .chapters()
            .iter()
            .zip(self.live.chapters())
            .filter(|(sent, live)| Arc::ptr_eq(sent, live))
            .map(|(sent, _)| sent.id())
            .collect();
        self.identify.retain(|chapter| !written.contains(chapter));
        // Every state of the history takes over what the save added, and the live
        // text where it is still what was sent.
        self.history.adopt_saved(&snapshot, &persisted);
        self.live.adopt_saved(&snapshot, &persisted);
        // A durable flush ends any suspension: the cause is gone (FR-28).
        self.schedule.resume();
        self.state = if self.schedule.is_dirty() {
            FlushState::Dirty
        } else {
            FlushState::Clean
        };
    }
}

/// The failure when no book is at home to flush.
fn book_unavailable() -> StorageFailure {
    StorageFailure::Unrecoverable {
        cause: Arc::new(Error::InvalidBook),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manuscript::Position;
    use std::collections::BTreeMap;
    use std::fs;
    use std::path::{Path, PathBuf};

    /// A fresh library with one loaded book holding a chapter per entry.
    fn book_with(prose: &[&str]) -> (tempfile::TempDir, Library, OpenedBook) {
        let root = tempfile::tempdir().unwrap();
        let library = Library::open(root.path()).unwrap();
        let mut book = library.create("Book", "it-IT").unwrap();
        let first = book.manifest.chapters[0].id;
        library.save_chapter(&mut book, first, prose[0]).unwrap();
        for text in &prose[1..] {
            library.append_chapter(&mut book, None, text).unwrap();
        }
        let book = library.load(book.manifest.book.id).unwrap();
        (root, library, book)
    }

    /// Every file below the books directory with its bytes.
    fn files(root: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
        let mut files = BTreeMap::new();
        let mut pending = vec![root.join("books")];
        // Walk the whole tree: chapters, manifests and journals.
        while let Some(directory) = pending.pop() {
            for entry in fs::read_dir(directory).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    pending.push(path);
                } else {
                    files.insert(path.clone(), fs::read(path).unwrap());
                }
            }
        }
        files
    }

    fn chapter_file(root: &Path, chapter: Uuid) -> PathBuf {
        let name = format!("{chapter}.md");
        files(root)
            .into_keys()
            .find(|path| path.file_name().is_some_and(|found| *found == *name))
            .unwrap()
    }

    /// The manuscript of book with "X" typed at the start of each chapter in
    /// `chapters`.
    fn typed_in(book: &OpenedBook, chapters: &[Uuid]) -> Manuscript {
        let mut manuscript = Manuscript::from_book(book).unwrap();
        for &chapter in chapters {
            let at = Position { chapter, offset: 0 };
            manuscript.replace(at, at, "X").unwrap();
        }
        manuscript
    }

    fn chapter_ids(book: &OpenedBook) -> Vec<Uuid> {
        book.manifest.chapters.iter().map(|c| c.id).collect()
    }

    fn job(library: &Library, book: OpenedBook, snapshot: Manuscript, ids: &[Uuid]) -> FlushJob {
        let identify = ids.iter().copied().collect();
        FlushJob::new(7, library.clone(), book, snapshot, identify)
    }

    #[test]
    fn a_job_flushes_the_edited_chapter_only_and_returns_the_book() {
        let (root, library, book) = book_with(&["one", "two", "three"]);
        let ids = chapter_ids(&book);
        let snapshot = typed_in(&book, &ids[1..2]);
        let before = files(root.path());
        let worker = FlushWorker::spawn().unwrap();

        worker
            .submit(job(&library, book, snapshot, &ids[1..2]))
            .unwrap();
        let reply = worker.wait_reply().unwrap();

        assert_eq!(reply.generation, 7);
        assert!(reply.result.is_ok());
        let book = reply.book.unwrap();
        assert_eq!(book.chapter_prose(ids[1]).unwrap(), "Xtwo");
        let after = files(root.path());
        let changed: Vec<_> = after
            .iter()
            .filter(|(path, bytes)| before.get(*path) != Some(*bytes))
            .map(|(path, _)| path.clone())
            .collect();
        assert_eq!(changed, vec![chapter_file(root.path(), ids[1])]);
        worker.shutdown().unwrap();
    }

    #[test]
    fn a_gated_job_is_in_flight_until_the_gate_opens() {
        let (_root, library, book) = book_with(&["one", "two"]);
        let ids = chapter_ids(&book);
        let snapshot = typed_in(&book, &ids[..1]);
        let (open_gate, gate) = mpsc::channel();
        let mut gated = job(&library, book, snapshot, &ids[..1]);
        gated.hooks.gate = Some(gate);
        let worker = FlushWorker::spawn().unwrap();

        worker.submit(gated).unwrap();
        assert!(worker.try_reply().unwrap().is_none());
        open_gate.send(()).unwrap();
        let reply = worker.wait_reply().unwrap();

        assert!(reply.result.is_ok());
        worker.shutdown().unwrap();
    }

    #[test]
    fn a_failure_after_the_first_file_is_recovered_on_the_worker() {
        let (root, library, book) = book_with(&["one", "two"]);
        let ids = chapter_ids(&book);
        let snapshot = typed_in(&book, &ids);
        let mut failing = job(&library, book, snapshot, &ids);
        // Reaches: 1 intent staged, 2 first write staged, 3 first published.
        failing.hooks.fail_at = Some(3);
        let worker = FlushWorker::spawn().unwrap();

        worker.submit(failing).unwrap();
        let reply = worker.wait_reply().unwrap();

        let failure = reply.result.unwrap_err();
        assert!(
            matches!(
                failure,
                StorageFailure::PartiallyPublished { recovered: true }
            ),
            "{failure:?}"
        );
        let book = reply.book.unwrap();
        assert_eq!(book.chapter_prose(ids[0]).unwrap(), "Xone");
        assert_eq!(book.chapter_prose(ids[1]).unwrap(), "Xtwo");
        for (chapter, text) in [(ids[0], "Xone"), (ids[1], "Xtwo")] {
            let on_disk = fs::read_to_string(chapter_file(root.path(), chapter)).unwrap();
            assert_eq!(on_disk, text);
        }
        assert!(!library.has_pending_save(book.manifest.book.id).unwrap());
        worker.shutdown().unwrap();
    }

    #[test]
    fn an_external_change_is_reported_and_the_book_comes_back_unchanged() {
        let (root, library, book) = book_with(&["one", "two", "three"]);
        let ids = chapter_ids(&book);
        let snapshot = typed_in(&book, &ids[..1]);
        fs::write(chapter_file(root.path(), ids[2]), "changed outside").unwrap();
        let before = files(root.path());
        let worker = FlushWorker::spawn().unwrap();

        worker
            .submit(job(&library, book, snapshot, &ids[..1]))
            .unwrap();
        let reply = worker.wait_reply().unwrap();

        let failure = reply.result.unwrap_err();
        assert!(
            matches!(failure, StorageFailure::ExternalChange),
            "{failure:?}"
        );
        let book = reply.book.unwrap();
        assert_eq!(book.chapter_prose(ids[0]).unwrap(), "one");
        assert_eq!(files(root.path()), before);
        worker.shutdown().unwrap();
    }

    #[test]
    fn a_worker_panic_surfaces_as_unrecoverable_and_is_not_hidden() {
        let (_root, library, book) = book_with(&["one"]);
        let ids = chapter_ids(&book);
        let snapshot = typed_in(&book, &ids);
        let mut panicking = job(&library, book, snapshot, &ids);
        panicking.hooks.panic = true;
        let worker = FlushWorker::spawn().unwrap();

        worker.submit(panicking).unwrap();
        let failure = worker.wait_reply().err().unwrap();
        assert!(matches!(failure, StorageFailure::Unrecoverable { .. }));
        assert!(failure.requires_reopen());
        assert!(matches!(
            worker.try_reply(),
            Err(StorageFailure::Unrecoverable { .. })
        ));
        let (_other_root, other_library, other_book) = book_with(&["one"]);
        let other_ids = chapter_ids(&other_book);
        let other_snapshot = typed_in(&other_book, &other_ids);
        let again = job(&other_library, other_book, other_snapshot, &other_ids);
        assert!(matches!(
            worker.submit(again),
            Err(StorageFailure::Unrecoverable { .. })
        ));
        assert!(worker.shutdown().is_err());
    }

    #[test]
    fn shutting_down_an_idle_worker_joins_the_thread() {
        let worker = FlushWorker::spawn().unwrap();
        assert!(worker.shutdown().is_ok());
    }

    #[test]
    fn dropping_an_idle_worker_joins_the_thread() {
        let worker = FlushWorker::spawn().unwrap();
        drop(worker);
    }
}
