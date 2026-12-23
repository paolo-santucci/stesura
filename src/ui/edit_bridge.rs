//! Buffer signals to session calls (M6D-04 to M6D-07).
//!
//! The editing session is the judge of every buffer edit (OQ-M6-29). The
//! bridge decides each `insert-text` and `delete-range` before GTK applies it:
//! it maps the offsets to logical positions with the registry, asks the session
//! once through [`EditingSession::replace`] and lets [`decide`] turn the
//! answer into one of the actions of the table of spec 5.1.8. An edit the
//! session applies passes through to GTK unchanged and is followed in the
//! registry and the tags by the after-handler. A refused edit is stopped before
//! the buffer changes, so there is nothing to roll back.
//!
//! [`route`] is the pure half: it reads a [`SpanMap`] and asks a [`Judge`], so the
//! table is tested with a recording fake and no display. [`EditBridge`] is the
//! GTK half; the writes it makes itself (the replay of a cross-chapter
//! deletion, a paste, a rebuild of the page) live in `cross_chapter`.
//!
//! # Borrow discipline (M6D-03)
//!
//! Every handler borrows the session or the registry for one call inside a
//! visible block, moves the owned result out and drops the borrow before it
//! writes the buffer or a widget. Buffer writes re-enter the handlers, which
//! return at once while the editor's applying guard is set.

// The window that owns the editor calls [`connect`] in a later task.
#![allow(dead_code)]

mod cross_chapter;
mod decision;

use std::cell::Cell;
use std::ops::Range;
use std::rc::{Rc, Weak};

use gtk::prelude::*;
use stesura_core::editing_session::{
    BoundaryKey, BoundaryRefusal, ChangeReport, EditOutcome, EditSource, SpanMap, TextEdit,
    UserActionEnd,
};
use stesura_core::manuscript::{ChapterLayout, Position};
use stesura_core::Error;

use super::book_editor::BookEditor;
use super::{error_text, failure_text};
use decision::{
    classify_deletion, decide, needs_sanitising, sanitize_paste, BridgeAction, BridgeState,
    Outcome, SignalShape,
};

/// The session's answer to one replacement, for [`route`].
trait Judge {
    /// Records `edit` (or refuses it) and says what happened.
    fn replace(&mut self, edit: TextEdit<'_>) -> Outcome<BoundaryKey, Error>;
}

/// A buffer edit signal reduced to Unicode scalar offsets of the buffer.
#[derive(Clone, Copy, Debug)]
enum Signal<'a> {
    /// `insert-text` of `text` at `at`.
    Insert { at: usize, text: &'a str },
    /// `delete-range` of `start..end`.
    Delete { start: usize, end: usize },
}

/// What [`route`] decided and the shape it classified.
struct Routed {
    action: BridgeAction<BoundaryKey, Error>,
    shape: SignalShape,
}

/// The offsets of the virtual separators, ascending: the end of every chapter
/// but the last.
fn separator_offsets(spans: &SpanMap) -> Vec<usize> {
    let mut offsets: Vec<usize> = spans.chapters().map(|(_, span)| span.end).collect();
    offsets.pop();
    offsets
}

/// Decides one signal: classifies it, asks the judge only when the table calls
/// for the session, and returns the action with the shape.
///
/// The judge is not asked while the bridge is applying, after a refusal in the
/// same user action, or for text that needs sanitising; an offset the spans
/// cannot place is refused with [`Error::InvalidLocation`] without asking.
fn route<J: Judge>(
    state: BridgeState,
    spans: &SpanMap,
    signal: Signal<'_>,
    judge: &mut J,
) -> Routed {
    let (start, end, text) = match signal {
        Signal::Insert { at, text } => (at, at, text),
        Signal::Delete { start, end } => (start, end, ""),
    };
    let located = spans
        .position(start)
        .and_then(|from| spans.position(end).map(|to| (from, to)));
    let shape = match signal {
        Signal::Insert { text, .. } if needs_sanitising(text) => {
            SignalShape::InsertNeedingSanitising
        }
        Signal::Insert { .. } => SignalShape::InsertInChapter,
        Signal::Delete { start, end } => match &located {
            // Only a range that leaves its chapter can cover a separator.
            Ok((from, to)) if from.chapter != to.chapter => {
                classify_deletion(start, end, &separator_offsets(spans))
            }
            _ => SignalShape::DeleteInChapter,
        },
    };

    // The first rows of the table never need the session's answer.
    let first = decide(state, shape, Outcome::<BoundaryKey, Error>::Unchanged);
    if !matches!(first, BridgeAction::Pass) {
        return Routed {
            action: first,
            shape,
        };
    }
    let outcome = match located {
        Ok((from, to)) => judge.replace(TextEdit {
            start: from,
            end: to,
            text,
            source: EditSource::Typing,
        }),
        Err(error) => Outcome::Failed(error),
    };
    Routed {
        action: decide(state, shape, outcome),
        shape,
    }
}

/// The scalar range to retag after an edit that left `edited` in the chapter:
/// `edited` widened to the whole blocks it touches or borders, so a paragraph
/// break or a join retags both paragraphs.
fn paragraph_span(layout: &ChapterLayout, edited: Range<usize>) -> Range<usize> {
    // The blocks are sorted and disjoint, so the touched ones are a run.
    let blocks = &layout.blocks;
    let first = blocks.partition_point(|block| block.range.end < edited.start);
    let last = blocks.partition_point(|block| block.range.start <= edited.end);
    let touched = &blocks[first..last.max(first)];
    let start = touched
        .first()
        .map_or(edited.start, |block| block.range.start.min(edited.start));
    let end = touched
        .last()
        .map_or(edited.end, |block| block.range.end.max(edited.end));
    start..end
}

/// The session behind a [`Judge`: one `replace` call per question, keeping the
/// report of an applied edit for the caller.
struct SessionJudge<'a> {
    editor: &'a BookEditor,
    /// Counts the calls made to the session (a test hook).
    calls: &'a Cell<usize>,
    /// The report and the caret of the last applied edit.
    applied: Option<(ChangeReport, Position)>,
}

impl Judge for SessionJudge<'_> {
    fn replace(&mut self, edit: TextEdit<'_>) -> Outcome<BoundaryKey, Error> {
        self.calls.set(self.calls.get() + 1);
        // The borrow ends with the block, before anything is written.
        let answer = {
            let mut session = self.editor.session().borrow_mut();
            session.replace(edit)
        };
        match answer {
            Ok(EditOutcome::Applied { caret, report }) => {
                self.applied = Some((report, caret));
                Outcome::Applied
            }
            Ok(EditOutcome::Unchanged) => Outcome::Unchanged,
            Ok(EditOutcome::BoundaryKey(key)) => Outcome::BoundaryKey(key),
            Err(error) => Outcome::Failed(error),
        }
    }
}

/// The connection between one buffer and one [`BookEditor`].
///
/// It holds the editor weakly, so closing the book frees the editor and its
/// buffer; the buffer's handlers hold the bridge.
pub(super) struct EditBridge {
    editor: Weak<BookEditor>,
    /// A signal of the running user action was refused.
    refused: Cell<bool>,
    /// User actions begun at the session and not yet ended; GTK nests them.
    depth: Cell<usize>,
    /// The selection (insert, bound) at the outermost `begin-user-action`.
    selection: Cell<Option<(i32, i32)>>,
    /// The report of the edit the before-handler let through, for the
    /// after-handler.
    pending: Cell<Option<ChangeReport>>,
    /// An idle refresh of the chrome is queued.
    chrome_queued: Cell<bool>,
    /// Session `replace` calls made so far (a test hook).
    session_calls: Cell<usize>,
}

/// Connects the edit signals of `buffer` to `editor`'s session and installs the
/// paste handler of its view (M6D-05 to M6D-07).
///
/// The returned bridge is kept alive by the handlers; the caller may drop it,
/// or keep it to read [`EditBridge::session_calls`].
pub(super) fn connect(editor: &Rc<BookEditor>, buffer: &gtk::TextBuffer) -> Rc<EditBridge> {
    let bridge = Rc::new(EditBridge {
        editor: Rc::downgrade(editor),
        refused: Cell::new(false),
        depth: Cell::new(0),
        selection: Cell::new(None),
        pending: Cell::new(None),
        chrome_queued: Cell::new(false),
        session_calls: Cell::new(0),
    });

    let handler = bridge.clone();
    buffer.connect_begin_user_action(move |_| handler.begin_action());
    let handler = bridge.clone();
    buffer.connect_end_user_action(move |buffer| handler.end_action(buffer));

    let handler = bridge.clone();
    buffer.connect_insert_text(move |buffer, at, text| {
        let at = usize::try_from(at.offset()).unwrap_or(0);
        handler.dispatch(buffer, "insert-text", Signal::Insert { at, text });
    });
    let handler = bridge.clone();
    buffer.connect_delete_range(move |buffer, start, end| {
        let start = usize::try_from(start.offset()).unwrap_or(0);
        let end = usize::try_from(end.offset()).unwrap_or(0);
        handler.dispatch(buffer, "delete-range", Signal::Delete { start, end });
    });

    // After GTK applied an edit the before-handler let through.
    for name in ["insert-text", "delete-range"] {
        let handler = bridge.clone();
        buffer.connect_local(name, true, move |_| {
            handler.after_edit();
            None
        });
    }

    let handler = bridge.clone();
    editor
        .view()
        .set_paste_handler(move |clipboard| match clipboard {
            Ok(text) => handler.paste_selection(&text),
            Err(error) => {
                gtk::glib::g_warning!("stesura", "the clipboard text could not be read: {error}")
            }
        });
    bridge
}

impl EditBridge {
    /// How many times a handler asked the session to replace text.
    pub(super) fn session_calls(&self) -> usize {
        self.session_calls.get()
    }

    /// Shows `message` as a toast.
    fn say(editor: &BookEditor, message: &str) {
        (editor.page().toast)(message);
    }

    /// The before-handler of `insert-text` and `delete-range`.
    fn dispatch(self: &Rc<Self>, buffer: &gtk::TextBuffer, name: &str, signal: Signal<'_>) {
        let Some(editor) = self.editor.upgrade() else {
            return;
        };
        self.pending.set(None);
        let state = BridgeState {
            applying: editor.applying().get(),
            refused: self.refused.get(),
        };
        let mut judge = SessionJudge {
            editor: &editor,
            calls: &self.session_calls,
            applied: None,
        };
        // The registry is read for this one routing; no write happens inside.
        let routed = {
            let registry = editor.registry().borrow();
            route(state, registry.tally().spans(), signal, &mut judge)
        };
        let applied = judge.applied.take();

        match routed.action {
            BridgeAction::Return => {}
            BridgeAction::Pass => self.pending.set(applied.map(|(report, _)| report)),
            BridgeAction::Stop => buffer.stop_signal_emission_by_name(name),
            BridgeAction::StopWithToast(error) => {
                buffer.stop_signal_emission_by_name(name);
                self.refuse(&editor, &error);
            }
            BridgeAction::StopReplayAsPaste => {
                buffer.stop_signal_emission_by_name(name);
                if let Signal::Insert { at, text } = signal {
                    self.queue_paste(&editor, at, text);
                }
            }
            BridgeAction::StopQueueJoin(key) => {
                buffer.stop_signal_emission_by_name(name);
                let bridge = self.clone();
                gtk::glib::idle_add_local_once(move || bridge.join(key));
            }
            BridgeAction::StopReplayPerChapter => {
                // Stop first: the replay below emits the same signal again.
                buffer.stop_signal_emission_by_name(name);
                let Some((report, caret)) = applied else {
                    return;
                };
                cross_chapter::replay(&editor, &report, "");
                cross_chapter::place_caret(&editor, caret);
                self.queue_chrome();
            }
        }
    }

    /// Tells the author an edit was refused and, inside a user action, stops
    /// the rest of that action (spec 5.1.8).
    fn refuse(self: &Rc<Self>, editor: &Rc<BookEditor>, error: &Error) {
        Self::say(editor, &error_text::message(error));
        if self.depth.get() > 0 {
            let mut state = BridgeState {
                applying: false,
                refused: false,
            };
            state.refuse();
            self.refused.set(state.refused);
        }
        if matches!(error, Error::InvalidLocation) {
            // The registry and the buffer disagree: rebuild from the session.
            let editor = editor.clone();
            gtk::glib::idle_add_local_once(move || {
                editor.stats().note_refill();
                cross_chapter::rebuild(&editor);
            });
        }
    }

    /// The after-handler: follows an applied edit in the registry and the tags.
    fn after_edit(self: &Rc<Self>) {
        let Some(report) = self.pending.take() else {
            return;
        };
        let Some(editor) = self.editor.upgrade() else {
            return;
        };
        cross_chapter::follow(&editor, &report);
        self.queue_chrome();
    }

    /// Refreshes panes, heads and status once on idle, however many edits
    /// came before it (FR-53).
    fn queue_chrome(self: &Rc<Self>) {
        if self.chrome_queued.replace(true) {
            return;
        }
        let bridge = self.clone();
        gtk::glib::idle_add_local_once(move || {
            bridge.chrome_queued.set(false);
            if let Some(editor) = bridge.editor.upgrade() {
                editor.refresh_chrome();
            }
        });
    }

    /// `begin-user-action`: the session starts folding.
    fn begin_action(self: &Rc<Self>) {
        let Some(editor) = self.editor.upgrade() else {
            return;
        };
        if editor.applying().get() {
            return;
        }
        if self.depth.get() == 0 {
            let buffer = editor.view().buffer();
            let insert = buffer.iter_at_mark(&buffer.get_insert()).offset();
            let bound = buffer.iter_at_mark(&buffer.selection_bound()).offset();
            self.selection.set(Some((insert, bound)));
        }
        self.depth.set(self.depth.get() + 1);
        editor.session().borrow_mut().begin_user_action();
    }

    /// `end-user-action`: the outermost end commits the fold, or abandons the
    /// action when a signal of it was refused.
    fn end_action(self: &Rc<Self>, buffer: &gtk::TextBuffer) {
        let Some(editor) = self.editor.upgrade() else {
            return;
        };
        if editor.applying().get() || self.depth.get() == 0 {
            return;
        }
        let depth = self.depth.get() - 1;
        self.depth.set(depth);
        let outermost = depth == 0;
        let refused = outermost && self.refused.get();
        let end = if refused {
            UserActionEnd::Abandon
        } else {
            UserActionEnd::Commit
        };
        // The borrow ends with the block.
        let ended = {
            let mut session = editor.session().borrow_mut();
            session.end_user_action(end)
        };
        if !outermost {
            if let Err(error) = ended {
                Self::say(&editor, &error_text::message(&error));
            }
            return;
        }
        self.refused.set(false);
        match ended {
            Ok(None) => {}
            Ok(Some(_undoing)) => {
                // The buffer is ahead of the session by the edits that were
                // passed through before the refusal: show the session again.
                cross_chapter::rebuild(&editor);
            }
            Err(error) => Self::say(&editor, &error_text::message(&error)),
        }
        if refused {
            self.restore_selection(buffer);
        }
        editor.pump().rearm();
    }

    /// Puts the selection of the start of the action back.
    fn restore_selection(&self, buffer: &gtk::TextBuffer) {
        let Some((insert, bound)) = self.selection.take() else {
            return;
        };
        let limit = buffer.char_count();
        buffer.select_range(
            &buffer.iter_at_offset(insert.min(limit)),
            &buffer.iter_at_offset(bound.min(limit)),
        );
    }

    /// Replays text that needed sanitising after the emission that carried it
    /// (M6D-07), with source Paste. The text is dropped, with a message, when
    /// the buffer changed in between.
    fn queue_paste(self: &Rc<Self>, editor: &Rc<BookEditor>, at: usize, text: &str) {
        let clean = sanitize_paste(text).into_owned();
        let size = editor.view().buffer().char_count();
        let bridge = self.clone();
        gtk::glib::idle_add_local_once(move || {
            let Some(editor) = bridge.editor.upgrade() else {
                return;
            };
            if editor.view().buffer().char_count() != size {
                editor.stats().note_dropped_edit();
                Self::say(&editor, &error_text::message(&Error::StaleProjection));
                return;
            }
            bridge.paste_range(&editor, at..at, &clean);
        });
    }

    /// Pastes clipboard text over the selection, or at the caret.
    fn paste_selection(self: &Rc<Self>, text: &str) {
        let Some(editor) = self.editor.upgrade() else {
            return;
        };
        let buffer = editor.view().buffer();
        let (start, end) = match buffer.selection_bounds() {
            Some((start, end)) => (start.offset(), end.offset()),
            None => (buffer.cursor_position(), buffer.cursor_position()),
        };
        let start = usize::try_from(start).unwrap_or(0);
        let end = usize::try_from(end).unwrap_or(0);
        let clean = sanitize_paste(text);
        self.paste_range(&editor, start..end, &clean);
    }

    /// One session-first replacement of `range` (buffer scalars) by `text`,
    /// source Paste; the buffer is written only when the session applied it.
    fn paste_range(self: &Rc<Self>, editor: &Rc<BookEditor>, range: Range<usize>, text: &str) {
        if editor.applying().get() || text.is_empty() {
            return;
        }
        let located = {
            let registry = editor.registry().borrow();
            let spans = registry.tally().spans();
            spans
                .position(range.start)
                .and_then(|from| spans.position(range.end).map(|to| (from, to)))
        };
        let (start, end) = match located {
            Ok(places) => places,
            Err(error) => return self.refuse(editor, &error),
        };
        let mut judge = SessionJudge {
            editor,
            calls: &self.session_calls,
            applied: None,
        };
        let outcome = judge.replace(TextEdit {
            start,
            end,
            text,
            source: EditSource::Paste,
        });
        match (outcome, judge.applied.take()) {
            (Outcome::Applied, Some((report, caret))) => {
                cross_chapter::replay(editor, &report, text);
                cross_chapter::place_caret(editor, caret);
                self.queue_chrome();
            }
            (Outcome::Failed(error), _) => self.refuse(editor, &error),
            // Nothing changed, or a join key that typed text never gets.
            _ => {}
        }
    }

    /// Joins two chapters after the emission that asked for it (FR-11, FR-12).
    ///
    /// The join runs behind the session's flush barrier, so it blocks for the
    /// length of one flush. A refusal changes nothing and is shown as a toast
    /// and announced.
    fn join(self: &Rc<Self>, key: BoundaryKey) {
        let Some(editor) = self.editor.upgrade() else {
            return;
        };
        // Read before the call: where the caret goes and what a refusal means.
        let (chapters_before, join_point, absorbed_titled) = {
            let session = editor.session().borrow();
            let manifest = session.manifest();
            let absorbed = manifest.chapters.iter().find(|c| c.id == key.removed);
            (
                manifest.chapters.len(),
                session.manuscript().chapter_len(key.retained),
                absorbed.is_some_and(|chapter| chapter.title.is_some()),
            )
        };
        let result = {
            let mut session = editor.session().borrow_mut();
            session.join_at_boundary(key)
        };
        let chapters_after = editor.session().borrow().manifest().chapters.len();

        match result {
            Err(error) => {
                Self::say(&editor, &failure_text::session_error(&error));
                editor.refresh_chrome();
            }
            Ok(_) if chapters_after < chapters_before => {
                if cross_chapter::rebuild(&editor) {
                    if let Ok(offset) = join_point {
                        let caret = Position {
                            chapter: key.retained,
                            offset,
                        };
                        cross_chapter::place_caret(&editor, caret);
                    }
                }
            }
            Ok(_) => {
                // The outcome type is private to the core, so the reason is
                // read from the same rule it applies: a title refuses first.
                let reason = if absorbed_titled {
                    BoundaryRefusal::TitledChapter
                } else {
                    BoundaryRefusal::MarkedSection
                };
                let message = failure_text::boundary_refusal(&reason);
                Self::say(&editor, &message);
                editor.page().project.announce(&message);
            }
        }
        editor.pump().rearm();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::collections::VecDeque;
    use stesura_core::editing_session::EditingSession;
    use stesura_core::storage::Library;
    use uuid::Uuid;

    /// The span map of a book with one chapter per entry of `prose`.
    struct Rig {
        _root: tempfile::TempDir,
        spans: SpanMap,
        chapters: Vec<Uuid>,
    }

    fn rig(prose: &[&str]) -> Rig {
        let root = tempfile::tempdir().unwrap();
        let library = Library::open(root.path()).unwrap();
        let mut book = library.create("Book", "it-IT").unwrap();
        let first = book.manifest.chapters[0].id;
        library.save_chapter(&mut book, first, prose[0]).unwrap();
        for text in &prose[1..] {
            library.append_chapter(&mut book, None, text).unwrap();
        }
        let chapters = book.manifest.chapters.iter().map(|c| c.id).collect();
        let session = EditingSession::open(library, book.manifest.book.id).unwrap();
        Rig {
            _root: root,
            spans: SpanMap::from_manuscript(session.manuscript()),
            chapters,
        }
    }

    /// A judge that records each edit it is asked about and answers from a script.
    #[derive(Default)]
    struct Recording {
        calls: Vec<(Position, Position, String)>,
        answers: VecDeque<Outcome<BoundaryKey, Error>>,
    }

    impl Recording {
        fn answering(answer: Outcome<BoundaryKey, Error>) -> Self {
            Self {
                calls: Vec::new(),
                answers: VecDeque::from([answer]),
            }
        }
    }

    impl Judge for Recording {
        fn replace(&mut self, edit: TextEdit<'_>) -> Outcome<BoundaryKey, Error> {
            self.calls
                .push((edit.start, edit.end, edit.text.to_owned()));
            self.answers.pop_front().expect("an answer was scripted")
        }
    }

    fn live() -> BridgeState {
        BridgeState::default()
    }

    fn at(chapter: Uuid, offset: usize) -> Position {
        Position { chapter, offset }
    }

    // Chapters "ab", "" and "cd": offsets 0..=2, separator 2, chapter 2 at 3,
    // separator 3, chapter 3 at 4..=6.
    fn three() -> Rig {
        rig(&["ab", "", "cd"])
    }

    #[test]
    fn typing_inside_a_chapter_asks_the_session_once_and_passes() {
        let rig = three();
        let mut judge = Recording::answering(Outcome::Applied);
        let routed = route(
            live(),
            &rig.spans,
            Signal::Insert { at: 5, text: "x" },
            &mut judge,
        );
        assert_eq!(routed.shape, SignalShape::InsertInChapter);
        assert!(matches!(routed.action, BridgeAction::Pass));
        assert_eq!(
            judge.calls,
            vec![(
                at(rig.chapters[2], 1),
                at(rig.chapters[2], 1),
                "x".to_owned()
            )]
        );
    }

    #[test]
    fn an_unchanged_edit_passes_to_gtk() {
        let rig = three();
        let mut judge = Recording::answering(Outcome::Unchanged);
        let routed = route(
            live(),
            &rig.spans,
            Signal::Delete { start: 0, end: 1 },
            &mut judge,
        );
        assert_eq!(routed.shape, SignalShape::DeleteInChapter);
        assert!(matches!(routed.action, BridgeAction::Pass));
    }

    #[test]
    fn a_refused_edit_is_stopped_with_its_error() {
        let rig = three();
        let mut judge = Recording::answering(Outcome::Failed(Error::ProtectedContent));
        let routed = route(
            live(),
            &rig.spans,
            Signal::Delete { start: 0, end: 1 },
            &mut judge,
        );
        assert!(matches!(
            routed.action,
            BridgeAction::StopWithToast(Error::ProtectedContent)
        ));
    }

    #[test]
    fn a_deletion_of_exactly_a_separator_queues_the_join() {
        let rig = three();
        let key = BoundaryKey {
            retained: rig.chapters[0],
            removed: rig.chapters[1],
        };
        let mut judge = Recording::answering(Outcome::BoundaryKey(key));
        let routed = route(
            live(),
            &rig.spans,
            Signal::Delete { start: 2, end: 3 },
            &mut judge,
        );
        assert_eq!(routed.shape, SignalShape::DeleteExactSeparator);
        assert!(matches!(routed.action, BridgeAction::StopQueueJoin(k) if k == key));
        assert_eq!(
            judge.calls,
            vec![(
                at(rig.chapters[0], 2),
                at(rig.chapters[1], 0),
                String::new()
            )]
        );
    }

    #[test]
    fn a_deletion_across_chapters_is_replayed_per_chapter() {
        let rig = three();
        let mut judge = Recording::answering(Outcome::Applied);
        let routed = route(
            live(),
            &rig.spans,
            Signal::Delete { start: 1, end: 5 },
            &mut judge,
        );
        assert_eq!(routed.shape, SignalShape::DeleteAcrossChapters);
        assert!(matches!(routed.action, BridgeAction::StopReplayPerChapter));
        assert_eq!(
            judge.calls,
            vec![(
                at(rig.chapters[0], 1),
                at(rig.chapters[2], 1),
                String::new()
            )]
        );
    }

    #[test]
    fn text_needing_sanitising_is_stopped_for_a_session_first_paste() {
        let rig = three();
        let mut judge = Recording::default();
        let routed = route(
            live(),
            &rig.spans,
            Signal::Insert {
                at: 0,
                text: "a\r\nb",
            },
            &mut judge,
        );
        assert_eq!(routed.shape, SignalShape::InsertNeedingSanitising);
        assert!(matches!(routed.action, BridgeAction::StopReplayAsPaste));
        assert!(judge.calls.is_empty());
    }

    #[test]
    fn nothing_reaches_the_session_while_applying() {
        let rig = three();
        let mut judge = Recording::default();
        let state = BridgeState {
            applying: true,
            refused: false,
        };
        let signals = [
            Signal::Insert { at: 0, text: "x" },
            Signal::Insert { at: 0, text: "\r" },
            Signal::Delete { start: 0, end: 1 },
            Signal::Delete { start: 2, end: 3 },
            Signal::Delete { start: 1, end: 5 },
        ];
        for signal in signals {
            let routed = route(state, &rig.spans, signal, &mut judge);
            assert!(matches!(routed.action, BridgeAction::Return));
        }
        assert!(judge.calls.is_empty(), "no session call during an apply");
    }

    #[test]
    fn after_a_refusal_the_rest_of_the_action_is_stopped_unasked() {
        let rig = three();
        let mut judge = Recording::default();
        let state = BridgeState {
            applying: false,
            refused: true,
        };
        let routed = route(
            state,
            &rig.spans,
            Signal::Insert { at: 0, text: "x" },
            &mut judge,
        );
        assert!(matches!(routed.action, BridgeAction::Stop));
        assert!(judge.calls.is_empty());
    }

    #[test]
    fn an_offset_the_registry_cannot_place_is_refused_without_asking() {
        let rig = three();
        let mut judge = Recording::default();
        let routed = route(
            live(),
            &rig.spans,
            Signal::Insert { at: 99, text: "x" },
            &mut judge,
        );
        assert!(matches!(
            routed.action,
            BridgeAction::StopWithToast(Error::InvalidLocation)
        ));
        assert!(judge.calls.is_empty());
    }

    #[test]
    fn a_retag_span_widens_to_the_whole_paragraphs_it_touches() {
        use stesura_core::manuscript::{BlockKind, BlockLayout, ParagraphStyle};
        let block = |range: std::ops::Range<usize>| BlockLayout {
            range,
            kind: BlockKind::Paragraph(ParagraphStyle::Body),
            opens_section: false,
        };
        let layout = ChapterLayout {
            chapter: Uuid::nil(),
            title: None,
            text: "aaaa\nbbbb\ncccc".to_owned(),
            blocks: vec![block(0..4), block(5..9), block(10..14)],
            marks: Vec::new(),
            kept_inlines: Vec::new(),
            atoms: Vec::new(),
        };
        assert_eq!(paragraph_span(&layout, 6..7), 5..9);
        // An edit that ends a paragraph and starts the next touches both.
        assert_eq!(paragraph_span(&layout, 4..6), 0..9);
        assert_eq!(paragraph_span(&layout, 0..0), 0..4);
    }

    // ---- The GTK half, through real buffer signals -------------------------

    use crate::ui::book_editor::Page;
    use crate::ui::book_pane::{BookPane, Callbacks};
    use crate::ui::chapter_heads::ChapterHeads;
    use crate::ui::format_tags::{build_tag_table, TagMetrics};
    use crate::ui::manuscript_view::ManuscriptView;
    use crate::ui::margin_pane::MarginPane;
    use crate::ui::page_theme::PageTheme;
    use crate::ui::project_window::ProjectPage;
    use crate::ui::save_banner::SaveBanner;
    use stesura_core::editing_session::StructuralRequest;

    struct Harness {
        page: Page,
        heads: ChapterHeads,
        toasts: Rc<Cell<usize>>,
    }

    fn harness() -> Harness {
        let theme = PageTheme::paper();
        let view = ManuscriptView::new();
        let table = build_tag_table(&theme, TagMetrics::new(17.0, 1.0));
        view.set_buffer(Some(&gtk::TextBuffer::new(Some(&table))));
        let banner = SaveBanner::new(|_| {});
        let book_pane = BookPane::new(Callbacks {
            on_activate: Box::new(|_| {}),
            on_move: Box::new(|_, _| {}),
            on_new_chapter: Box::new(|| {}),
        });
        let margin_pane = MarginPane::new();
        let project = ProjectPage::new("Book", &book_pane, &margin_pane, &banner, &view);
        let heads = ChapterHeads::new(view.upcast_ref::<gtk::TextView>(), &theme);
        let toasts = Rc::new(Cell::new(0));
        let counter = toasts.clone();
        let page = Page {
            project,
            view,
            book_pane,
            margin_pane,
            banner,
            toast: Rc::new(move |_| counter.set(counter.get() + 1)),
        };
        Harness {
            page,
            heads,
            toasts,
        }
    }

    struct Opened {
        _root: tempfile::TempDir,
        editor: Rc<BookEditor>,
        bridge: Rc<EditBridge>,
        toasts: Rc<Cell<usize>>,
        chapters: Vec<Uuid>,
    }

    /// Three chapters "ab", "" and "cd"; the buffer holds "ab\n\ncd".
    fn opened() -> Opened {
        let root = tempfile::tempdir().unwrap();
        let library = Library::open(root.path()).unwrap();
        let mut book = library.create("Book", "it-IT").unwrap();
        let first = book.manifest.chapters[0].id;
        library.save_chapter(&mut book, first, "ab").unwrap();
        library.append_chapter(&mut book, None, "").unwrap();
        library.append_chapter(&mut book, None, "cd").unwrap();
        let chapters = book.manifest.chapters.iter().map(|c| c.id).collect();
        let rig = harness();
        let toasts = rig.toasts.clone();
        let editor = BookEditor::open(library, book.manifest.book.id, rig.page, rig.heads)
            .expect("the book opens");
        let bridge = connect(&editor, &editor.view().buffer());
        Opened {
            _root: root,
            editor,
            bridge,
            toasts,
            chapters,
        }
    }

    fn buffer_text(editor: &BookEditor) -> String {
        let buffer = editor.view().buffer();
        buffer
            .slice(&buffer.start_iter(), &buffer.end_iter(), true)
            .to_string()
    }

    fn projection(editor: &BookEditor) -> String {
        editor.session().borrow().manuscript().project().text
    }

    /// Typing as the view does it: one user action around the edit.
    fn type_at(editor: &BookEditor, offset: i32, text: &str) {
        let buffer = editor.view().buffer();
        buffer.begin_user_action();
        let mut at = buffer.iter_at_offset(offset);
        buffer.insert(&mut at, text);
        buffer.end_user_action();
    }

    fn delete_range(editor: &BookEditor, start: i32, end: i32) {
        let buffer = editor.view().buffer();
        buffer.begin_user_action();
        let mut from = buffer.iter_at_offset(start);
        let mut to = buffer.iter_at_offset(end);
        buffer.delete(&mut from, &mut to);
        buffer.end_user_action();
    }

    /// Runs the idle callbacks the bridge queued.
    fn drain_idle() {
        let context = gtk::glib::MainContext::default();
        while context.iteration(false) {}
    }

    fn chapter_count(editor: &BookEditor) -> usize {
        editor.session().borrow().manifest().chapters.len()
    }

    fn undo(editor: &BookEditor) -> bool {
        let step = editor.session().borrow_mut().undo().expect("undo");
        step.is_some()
    }

    /// One test function: GTK may be initialised on one thread only, so it is
    /// ignored in the shared run and runs alone under xvfb-run:
    /// `cargo test --locked -p stesura ui::edit_bridge -- --ignored`.
    #[test]
    #[ignore = "initialises GTK on its own thread; run alone under xvfb-run with --ignored"]
    fn the_bridge_follows_real_buffer_signals() {
        if adw::init().is_err() {
            eprintln!("no display: the GTK half of the edit bridge test is skipped");
            return;
        }

        // Typing in chapter 3 at offset 1 is one history entry and the texts agree.
        let book = opened();
        type_at(&book.editor, 5, "a");
        drain_idle();
        assert_eq!(buffer_text(&book.editor), "ab\n\nca".to_owned() + "d");
        assert_eq!(buffer_text(&book.editor), projection(&book.editor));
        assert_eq!(book.bridge.session_calls(), 1);
        assert!(undo(&book.editor));
        assert!(!undo(&book.editor), "typing made exactly one entry");

        // Edits made by the renderer itself never reach the session.
        let book = opened();
        let before = book.bridge.session_calls();
        let buffer = book.editor.view().buffer();
        book.editor.applying().set(true);
        let mut at = buffer.iter_at_offset(0);
        buffer.insert(&mut at, "zz");
        let mut from = buffer.iter_at_offset(0);
        let mut to = buffer.iter_at_offset(2);
        buffer.delete(&mut from, &mut to);
        book.editor.applying().set(false);
        assert_eq!(book.bridge.session_calls(), before);
        assert_eq!(buffer_text(&book.editor), projection(&book.editor));

        // Select all and delete across three chapters: three empty chapters.
        let book = opened();
        delete_range(&book.editor, 0, 6);
        drain_idle();
        assert_eq!(chapter_count(&book.editor), 3);
        assert_eq!(buffer_text(&book.editor), "\n\n");
        assert_eq!(buffer_text(&book.editor), projection(&book.editor));
        assert_eq!(book.editor.stats().snapshot().refills, 0);
        assert!(undo(&book.editor));
        assert_eq!(projection(&book.editor), "ab\n\ncd");
        assert!(!undo(&book.editor));

        // Backspace at the start of an untitled chapter joins it, in one entry.
        let book = opened();
        delete_range(&book.editor, 2, 3);
        drain_idle();
        assert_eq!(chapter_count(&book.editor), 2);
        assert_eq!(buffer_text(&book.editor), projection(&book.editor));
        assert!(undo(&book.editor));
        assert_eq!(chapter_count(&book.editor), 3);
        assert!(!undo(&book.editor));

        // In a titled chapter the join is refused and nothing changes.
        let book = opened();
        let outcome = book
            .editor
            .session()
            .borrow_mut()
            .execute(StructuralRequest::Rename {
                chapter: book.chapters[1],
                title: Some("Titolo".to_owned()),
            });
        assert!(outcome.is_ok());
        let refused_before = book.toasts.get();
        delete_range(&book.editor, 2, 3);
        drain_idle();
        assert_eq!(chapter_count(&book.editor), 3);
        assert_eq!(buffer_text(&book.editor), "ab\n\ncd");
        assert_eq!(book.toasts.get(), refused_before + 1);

        // A paste with CRLF is sanitised and goes through the session first.
        let book = opened();
        let buffer = book.editor.view().buffer();
        buffer.place_cursor(&buffer.iter_at_offset(1));
        book.bridge.paste_selection("x\r\ny\u{0}");
        assert_eq!(buffer_text(&book.editor), "ax\nyb\n\ncd");
        assert_eq!(buffer_text(&book.editor), projection(&book.editor));
        // The same text arriving as a bare insert is replayed after the emission.
        type_at(&book.editor, 0, "p\rq");
        drain_idle();
        assert_eq!(buffer_text(&book.editor), "p\nqax\nyb\n\ncd");
        assert_eq!(buffer_text(&book.editor), projection(&book.editor));
        assert_eq!(book.editor.stats().snapshot().refills, 0);
    }
}
