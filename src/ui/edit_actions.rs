//! Window actions for undo, redo and formatting (FR-02, FR-11, FR-42 to FR-44).
//!
//! [EditActions::install] registers nine actions on an action map (the
//! window): `undo` and `redo`, the four marks `bold`, `italic`, `underline` and
//! `strike`, and the three block looks `flush`, `poetry` and `body-paragraph`.
//! Undo and Redo are also bound in the capture phase of the page, from the
//! rows of the shortcut table that name them, so they run before the text
//! view sees the key. The text view's own undo is off (see
//! [ManuscriptView]), so the capture binding only has to be first, not to
//! hide a second history. The accelerators of the other seven actions are
//! application accelerators and belong to the window composition.
//!
//! # Decisions and effects
//!
//! What each action asks of the session is decided by pure functions
//! ([is_enabled], [format_request], [selection_positions], [format_effect]),
//! tested without GTK. The handlers only borrow the session or the registry
//! for one call in a visible block, move the owned result out, drop the borrow
//! and then touch the buffer (M6D-03).
//!
//! # Formatting
//!
//! A format edit never changes the visible text. The handler resolves the
//! selection (or the caret, an empty range) to logical positions through the
//! registry's span map, calls [EditingSession::format] and, when it reports a
//! change, tags the touched ranges again with `buffer_render::retag`. An empty
//! mark range is `Unchanged`: no history entry and a pending Redo stays.
//!
//! **EC-05 limitation (for the checkpoint):** toggling a mark with no selection
//! changes nothing, so text typed afterwards is not marked; the author selects
//! the text and applies the mark.
//!
//! # Undo and Redo
//!
//! The session returns a [HistoryStep]. Writing it to the buffer is the job of
//! the [StepRenderer] the composition passes to [EditActions::install]: it
//! must run `buffer_render::apply` for the step's report, put the caret at
//! `step.caret` and scroll `step.place` into view, and return `false` when the
//! registry and the buffer disagree. On `false` this module runs
//! `BookEditor::verify_full`, which refills the buffer from the session. The
//! renderer is a parameter because `buffer_render::apply` is not nameable
//! outside `buffer_render` (see the report of TASK-35).
//!
//! # Sensitivity
//!
//! Undo and Redo follow `can_undo` and `can_redo`. They are refreshed after
//! every action of this module and on every change of the buffer, which is
//! when the bridge has just recorded a typing edit. The refresh reads the
//! session with `try_borrow` and skips when a call holds it.
//!
//! The module draws nothing: no token, anatomy or motion of the UI canon is
//! used here. The menu entries (bible 6.1) and the tags (`type.body.indent`,
//! `type.poetry.inset`) are built by the window and by `format_tags`.
#![allow(dead_code)] // Wired by the window composition (TASK-39).

use std::ops::Range;
use std::rc::{Rc, Weak};

use gtk::gio;
use gtk::prelude::*;
use stesura_core::editing_session::{
    BlockLook, ChangeReport, EditOutcome, FormatRequest, HistoryStep, SessionError, SpanMap,
};
use stesura_core::manuscript::{Mark, Position};
use stesura_core::Result;

use super::accelerators::{Scope, SHORTCUTS};
use super::book_editor::BookEditor;
use super::buffer_render::{self, RenderTarget};
use super::{error_text, failure_text};

/// Writes one Undo or Redo step into the buffer: the report, the caret and the
/// scroll. Returns `false` when the registry and the buffer disagree, so that
/// the caller refills the buffer from the session.
pub(super) type StepRenderer = Rc<dyn Fn(&HistoryStep) -> bool>;

/// One action of this module.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum EditAction {
    Undo,
    Redo,
    Bold,
    Italic,
    Underline,
    Strike,
    Flush,
    Poetry,
    BodyParagraph,
}

impl EditAction {
    /// Every action, in the order of the shortcut table.
    pub(super) const ALL: [Self; 9] = [
        Self::Undo,
        Self::Redo,
        Self::Bold,
        Self::Italic,
        Self::Underline,
        Self::Strike,
        Self::Flush,
        Self::Poetry,
        Self::BodyParagraph,
    ];

    /// The name on the action map, without the `win.` prefix.
    pub(super) const fn name(self) -> &'static str {
        match self {
            Self::Undo => "undo",
            Self::Redo => "redo",
            Self::Bold => "bold",
            Self::Italic => "italic",
            Self::Underline => "underline",
            Self::Strike => "strike",
            Self::Flush => "flush",
            Self::Poetry => "poetry",
            Self::BodyParagraph => "body-paragraph",
        }
    }

    /// The action whose full name (`win.undo`) is `full`, if it is one of ours.
    pub(super) fn from_full_name(full: &str) -> Option<Self> {
        let name = full.strip_prefix("win.")?;
        Self::ALL.into_iter().find(|action| action.name() == name)
    }
}

/// What the session says about itself, as far as the actions care.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Availability {
    pub(super) can_undo: bool,
    pub(super) can_redo: bool,
    /// The book can no longer be read: only a reopen helps (FR-27).
    pub(super) requires_reopen: bool,
}

/// Whether `action` is offered.
///
/// Undo and Redo follow the history; the formatting actions are always offered,
/// and an empty selection is answered by the session with `Unchanged`. After an
/// unrecoverable failure nothing is offered.
pub(super) fn is_enabled(action: EditAction, availability: Availability) -> bool {
    if availability.requires_reopen {
        return false;
    }
    match action {
        EditAction::Undo => availability.can_undo,
        EditAction::Redo => availability.can_redo,
        _ => true,
    }
}

/// The session request of a formatting action over `start..end`; `None` for
/// Undo and Redo.
pub(super) fn format_request(
    action: EditAction,
    start: Position,
    end: Position,
) -> Option<FormatRequest> {
    let toggle = |mark| Some(FormatRequest::ToggleMark { start, end, mark });
    let set_look = |look| Some(FormatRequest::SetLook { start, end, look });
    match action {
        EditAction::Undo | EditAction::Redo => None,
        EditAction::Bold => toggle(Mark::Strong),
        EditAction::Italic => toggle(Mark::Emphasis),
        EditAction::Underline => toggle(Mark::Underline),
        EditAction::Strike => toggle(Mark::Strike),
        EditAction::Flush => set_look(BlockLook::Flush),
        EditAction::Poetry => set_look(BlockLook::Poetry),
        EditAction::BodyParagraph => set_look(BlockLook::Body),
    }
}

/// The logical positions of the buffer range `from..to` (scalar offsets, in
/// either order). A separator offset belongs to the end of the chapter before it.
///
/// # Errors
/// `Error::InvalidLocation` when an offset is past the end of the book.
pub(super) fn selection_positions(
    spans: &SpanMap,
    from: usize,
    to: usize,
) -> Result<(Position, Position)> {
    let (low, high) = if from <= to { (from, to) } else { (to, from) };
    Ok((spans.position(low)?, spans.position(high)?))
}

/// What the page must do after the session answered a format request.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum FormatEffect {
    /// Nothing changed; no history entry was made.
    Nothing,
    /// The chapters of the report changed their look and must be tagged again.
    Retag(ChangeReport),
}

/// Reads a format outcome. A boundary key cannot come from a format edit and
/// changes nothing.
pub(super) fn format_effect(outcome: EditOutcome) -> FormatEffect {
    match outcome {
        EditOutcome::Applied { report, .. } => FormatEffect::Retag(report),
        EditOutcome::Unchanged | EditOutcome::BoundaryKey(_) => FormatEffect::Nothing,
    }
}

/// The range of a chapter that a change left, in the chapter's scalar offsets.
pub(super) fn retag_range(change: &stesura_core::editing_session::ChapterChange) -> Range<usize> {
    change.old.start..change.old.start + change.new_len
}

/// The installed actions of one book.
pub(super) struct EditActions {
    editor: Weak<BookEditor>,
    actions: Vec<(EditAction, gio::SimpleAction)>,
    /// How many capture-phase shortcuts were added to the page.
    shortcuts: usize,
}

impl EditActions {
    /// Registers the nine actions on `map`, binds Undo and Redo in the capture
    /// phase of the page and keeps their sensitivity current.
    ///
    /// Installing again for another book replaces the actions of the first.
    pub(super) fn install(
        editor: &Rc<BookEditor>,
        map: &impl IsA<gio::ActionMap>,
        render: StepRenderer,
    ) -> Rc<Self> {
        let shortcuts = bind_capture_shortcuts(editor.view().capture_shortcuts());
        // The handlers need the installed set to refresh it after they ran, so
        // the set is built cyclically and the closures hold a weak reference.
        let installed = Rc::new_cyclic(|set: &Weak<Self>| {
            let mut actions = Vec::with_capacity(EditAction::ALL.len());
            for kind in EditAction::ALL {
                let action = gio::SimpleAction::new(kind.name(), None);
                let set = set.clone();
                let render = render.clone();
                action.connect_activate(move |_, _| {
                    let Some(set) = set.upgrade() else {
                        return;
                    };
                    let Some(editor) = set.editor.upgrade() else {
                        return;
                    };
                    match kind {
                        EditAction::Undo | EditAction::Redo => run_history(&editor, kind, &render),
                        _ => run_format(&editor, kind),
                    }
                    set.refresh_sensitivity();
                });
                map.add_action(&action);
                actions.push((kind, action));
            }
            Self {
                editor: Rc::downgrade(editor),
                actions,
                shortcuts,
            }
        });

        // The bridge records a typing edit before the buffer reports the
        // change, so the session already knows the new history by then.
        let weak = Rc::downgrade(&installed);
        editor.view().buffer().connect_changed(move |_| {
            if let Some(installed) = weak.upgrade() {
                installed.refresh_sensitivity();
            }
        });
        installed.refresh_sensitivity();
        installed
    }

    /// Removes the actions from `map`; the capture shortcuts go with the page.
    pub(super) fn uninstall(&self, map: &impl IsA<gio::ActionMap>) {
        for (kind, _) in &self.actions {
            map.remove_action(kind.name());
        }
    }

    /// How many capture-phase shortcuts were bound.
    pub(super) fn capture_shortcut_count(&self) -> usize {
        self.shortcuts
    }

    /// Sets the enabled state of every action from the session.
    pub(super) fn refresh_sensitivity(&self) {
        let Some(editor) = self.editor.upgrade() else {
            return;
        };
        let Some(availability) = availability_of(&editor) else {
            return;
        };
        for (kind, action) in &self.actions {
            action.set_enabled(is_enabled(*kind, availability));
        }
    }
}

/// Adds the capture-phase shortcuts of the actions that the table scopes to the
/// page and returns how many it added.
///
/// An accelerator string that GTK cannot parse is skipped; the table's test
/// and the GTK test of this module (which counts the result) catch that.
fn bind_capture_shortcuts(controller: &gtk::ShortcutController) -> usize {
    let mut added = 0;
    for entry in SHORTCUTS {
        let on_page = matches!(
            entry.scope,
            Scope::PageCapture | Scope::PageCaptureAndWindow
        );
        if !on_page || EditAction::from_full_name(entry.action).is_none() {
            continue;
        }
        for accelerator in entry.accelerators {
            let Some(trigger) = gtk::ShortcutTrigger::parse_string(accelerator) else {
                continue;
            };
            let target = gtk::NamedAction::new(entry.action);
            controller.add_shortcut(gtk::Shortcut::new(Some(trigger), Some(target)));
            added += 1;
        }
    }
    added
}

/// The session's state, or `None` while a call holds the session.
///
/// The buffer's `changed` signal can fire inside such a call, and a refused
/// borrow there must not panic: the next signal or action refreshes again.
fn availability_of(editor: &BookEditor) -> Option<Availability> {
    let session = editor.session().try_borrow().ok()?;
    Some(Availability {
        can_undo: session.can_undo(),
        can_redo: session.can_redo(),
        requires_reopen: session.requires_reopen(),
    })
}

/// Shows `message` as a toast.
fn say(editor: &BookEditor, message: &str) {
    (editor.page().toast)(message);
}

/// Runs Undo or Redo: asks the session, renders the step and checks the page.
fn run_history(editor: &Rc<BookEditor>, kind: EditAction, render: &StepRenderer) {
    // The borrow ends with this block; the buffer is written after it.
    let result = {
        let mut session = editor.session().borrow_mut();
        if kind == EditAction::Undo {
            session.undo()
        } else {
            session.redo()
        }
    };
    match result {
        Ok(Some(step)) => {
            editor.pump().rearm();
            if render(&step) {
                editor.verify_edit(&step.report);
            } else {
                editor.verify_full();
            }
            editor.refresh_chrome();
        }
        Ok(None) => {}
        Err(error @ (SessionError::Rejected(_) | SessionError::Storage(_))) => {
            say(editor, &failure_text::session_error(&error));
        }
    }
}

/// Runs a mark or a look over the selection, or the caret when nothing is selected.
fn run_format(editor: &Rc<BookEditor>, kind: EditAction) {
    let buffer = editor.view().buffer();
    let (from, to) = match buffer.selection_bounds() {
        Some((start, end)) => (start.offset(), end.offset()),
        None => (buffer.cursor_position(), buffer.cursor_position()),
    };
    let from = usize::try_from(from).unwrap_or(0);
    let to = usize::try_from(to).unwrap_or(0);

    let positions = {
        let registry = editor.registry().borrow();
        selection_positions(registry.tally().spans(), from, to)
    };
    let (start, end) = match positions {
        Ok(positions) => positions,
        Err(error) => {
            say(editor, &error_text::message(&error));
            return;
        }
    };
    let Some(request) = format_request(kind, start, end) else {
        return;
    };

    let outcome = editor.session().borrow_mut().format(request);
    match outcome.map(format_effect) {
        Ok(FormatEffect::Nothing) => {}
        Ok(FormatEffect::Retag(report)) => {
            editor.pump().rearm();
            retag_report(editor, &report);
            editor.refresh_chrome();
        }
        Err(error) => say(editor, &error_text::message(&error)),
    }
}

/// Tags the chapters of `report` again from the session's layouts. The text did
/// not change, so only tags are written. A chapter the registry cannot place,
/// or a layout the session cannot give, ends in a full check of the page.
fn retag_report(editor: &Rc<BookEditor>, report: &ChangeReport) {
    let mut layouts = Vec::with_capacity(report.chapters.len());
    let mut unreadable = false;
    {
        let session = editor.session().borrow();
        for change in &report.chapters {
            match session.manuscript().chapter_layout(change.chapter) {
                Ok(layout) => layouts.push((layout, retag_range(change))),
                Err(_) => {
                    unreadable = true;
                    break;
                }
            }
        }
    }
    let target = RenderTarget {
        view: editor.view().upcast_ref::<gtk::TextView>(),
        applying: editor.applying(),
        registry: editor.registry(),
    };
    let mut placed = !unreadable;
    for (layout, range) in &layouts {
        if !buffer_render::retag(&target, layout, range.clone()) {
            placed = false;
            break;
        }
    }
    if placed {
        editor.verify_edit(report);
    } else {
        editor.verify_full();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::accelerators::SHORTCUTS;
    use crate::ui::chapter_registry::ChapterTally;
    use stesura_core::editing_session::{EditSource, EditingSession, StructuralRequest, TextEdit};
    use stesura_core::manuscript::{MarkRun, MarkSet};
    use stesura_core::storage::Library;
    use uuid::Uuid;

    struct Book {
        _root: tempfile::TempDir,
        library: Library,
        id: Uuid,
        chapters: Vec<Uuid>,
    }

    /// A book with one chapter per entry of `texts`.
    fn book(texts: &[&str]) -> Book {
        let root = tempfile::tempdir().unwrap();
        let library = Library::open(root.path()).unwrap();
        let mut opened = library.create("Book", "it-IT").unwrap();
        let first = opened.manifest.chapters[0].id;
        library.save_chapter(&mut opened, first, texts[0]).unwrap();
        for text in &texts[1..] {
            library.append_chapter(&mut opened, None, text).unwrap();
        }
        Book {
            chapters: opened.manifest.chapters.iter().map(|c| c.id).collect(),
            id: opened.manifest.book.id,
            library,
            _root: root,
        }
    }

    fn type_at(session: &mut EditingSession, at: Position, text: &str) {
        let outcome = session
            .replace(TextEdit {
                start: at,
                end: at,
                text,
                source: EditSource::Typing,
            })
            .expect("the edit applies");
        assert!(matches!(outcome, EditOutcome::Applied { .. }));
    }

    fn marks_of(session: &EditingSession, chapter: Uuid) -> Vec<MarkRun> {
        session.manuscript().chapter_layout(chapter).unwrap().marks
    }

    fn available(can_undo: bool, can_redo: bool) -> Availability {
        Availability {
            can_undo,
            can_redo,
            requires_reopen: false,
        }
    }

    #[test]
    fn the_nine_actions_have_distinct_names_that_round_trip() {
        let mut names: Vec<&str> = EditAction::ALL.iter().map(|a| a.name()).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), 9);
        for action in EditAction::ALL {
            let full = format!("win.{}", action.name());
            assert_eq!(EditAction::from_full_name(&full), Some(action));
        }
        assert_eq!(EditAction::from_full_name("win.go-to"), None);
        assert_eq!(EditAction::from_full_name("undo"), None);
    }

    #[test]
    fn every_action_is_a_row_of_the_shortcut_table() {
        for action in EditAction::ALL {
            let full = format!("win.{}", action.name());
            assert!(
                SHORTCUTS.iter().any(|entry| entry.action == full),
                "{full} is missing from the shortcut table"
            );
        }
    }

    #[test]
    fn only_undo_and_redo_are_bound_on_the_page() {
        let on_page: Vec<EditAction> = SHORTCUTS
            .iter()
            .filter(|entry| {
                matches!(
                    entry.scope,
                    Scope::PageCapture | Scope::PageCaptureAndWindow
                )
            })
            .filter_map(|entry| EditAction::from_full_name(entry.action))
            .collect();
        assert_eq!(on_page, vec![EditAction::Undo, EditAction::Redo]);
    }

    #[test]
    fn undo_and_redo_are_insensitive_on_a_fresh_book() {
        let fresh = available(false, false);
        assert!(!is_enabled(EditAction::Undo, fresh));
        assert!(!is_enabled(EditAction::Redo, fresh));
        for action in &EditAction::ALL[2..] {
            assert!(is_enabled(*action, fresh), "{action:?} is always offered");
        }
    }

    #[test]
    fn undo_and_redo_follow_the_history() {
        assert!(is_enabled(EditAction::Undo, available(true, false)));
        assert!(!is_enabled(EditAction::Redo, available(true, false)));
        assert!(!is_enabled(EditAction::Undo, available(false, true)));
        assert!(is_enabled(EditAction::Redo, available(false, true)));
    }

    #[test]
    fn nothing_is_offered_once_a_reopen_is_required() {
        let broken = Availability {
            can_undo: true,
            can_redo: true,
            requires_reopen: true,
        };
        for action in EditAction::ALL {
            assert!(!is_enabled(action, broken), "{action:?}");
        }
    }

    #[test]
    fn each_formatting_action_names_its_request() {
        let at = Position {
            chapter: Uuid::nil(),
            offset: 0,
        };
        let end = Position {
            chapter: Uuid::nil(),
            offset: 2,
        };
        let mark_of = |action| match format_request(action, at, end) {
            Some(FormatRequest::ToggleMark {
                mark,
                start,
                end: e,
            }) => {
                assert_eq!((start, e), (at, end));
                Some(mark)
            }
            _ => None,
        };
        let look_of = |action| match format_request(action, at, end) {
            Some(FormatRequest::SetLook { look, .. }) => Some(look),
            _ => None,
        };
        assert_eq!(mark_of(EditAction::Bold), Some(Mark::Strong));
        assert_eq!(mark_of(EditAction::Italic), Some(Mark::Emphasis));
        assert_eq!(mark_of(EditAction::Underline), Some(Mark::Underline));
        assert_eq!(mark_of(EditAction::Strike), Some(Mark::Strike));
        assert_eq!(look_of(EditAction::Flush), Some(BlockLook::Flush));
        assert_eq!(look_of(EditAction::Poetry), Some(BlockLook::Poetry));
        assert_eq!(look_of(EditAction::BodyParagraph), Some(BlockLook::Body));
        assert!(format_request(EditAction::Undo, at, end).is_none());
        assert!(format_request(EditAction::Redo, at, end).is_none());
    }

    #[test]
    fn a_selection_resolves_to_positions_in_either_order() {
        let book = book(&["uno due", "tre"]);
        let session = EditingSession::open(book.library.clone(), book.id).unwrap();
        let tally = ChapterTally::from_manuscript(session.manuscript());
        let (first, second) = (book.chapters[0], book.chapters[1]);
        let forward = selection_positions(tally.spans(), 2, 9).unwrap();
        let backward = selection_positions(tally.spans(), 9, 2).unwrap();
        assert_eq!(forward, backward);
        assert_eq!(
            forward.0,
            Position {
                chapter: first,
                offset: 2
            }
        );
        // Offset 9 is the second scalar of "tre": the separator sits at 7.
        assert_eq!(
            forward.1,
            Position {
                chapter: second,
                offset: 1
            }
        );
        // The separator belongs to the end of the chapter before it.
        let (at_separator, _) = selection_positions(tally.spans(), 7, 7).unwrap();
        assert_eq!(
            at_separator,
            Position {
                chapter: first,
                offset: 7
            }
        );
        assert!(selection_positions(tally.spans(), 0, 99).is_err());
    }

    #[test]
    fn format_outcomes_become_effects() {
        assert_eq!(format_effect(EditOutcome::Unchanged), FormatEffect::Nothing);
        let report = ChangeReport::default();
        let applied = EditOutcome::Applied {
            caret: Position {
                chapter: Uuid::nil(),
                offset: 0,
            },
            report: report.clone(),
        };
        assert_eq!(format_effect(applied), FormatEffect::Retag(report));
    }

    #[test]
    fn the_retag_range_is_what_the_change_left() {
        let change = stesura_core::editing_session::ChapterChange {
            chapter: Uuid::nil(),
            old: 3..5,
            new_len: 4,
        };
        assert_eq!(retag_range(&change), 3..7);
    }

    /// S5 without GTK: select "ab", bold; no selection, nothing; Undo removes it.
    #[test]
    fn bold_marks_the_selection_and_one_undo_removes_it() {
        let book = book(&[""]);
        let chapter = book.chapters[0];
        let mut session = EditingSession::open(book.library.clone(), book.id).unwrap();
        assert!(!session.can_undo());
        type_at(&mut session, Position { chapter, offset: 0 }, "ab");
        session.close_group();
        let tally = ChapterTally::from_manuscript(session.manuscript());

        // No selection: Unchanged, and the typing entry is still the latest.
        let (caret, _) = selection_positions(tally.spans(), 1, 1).unwrap();
        let request = format_request(EditAction::Bold, caret, caret).unwrap();
        let outcome = session.format(request).unwrap();
        assert_eq!(format_effect(outcome), FormatEffect::Nothing);
        assert!(marks_of(&session, chapter).is_empty());

        let (start, end) = selection_positions(tally.spans(), 0, 2).unwrap();
        let request = format_request(EditAction::Bold, start, end).unwrap();
        let outcome = session.format(request).unwrap();
        let FormatEffect::Retag(report) = format_effect(outcome) else {
            panic!("a marked selection must retag");
        };
        assert_eq!(report.chapters.len(), 1);
        assert_eq!(retag_range(&report.chapters[0]), 0..2);
        assert_eq!(
            marks_of(&session, chapter),
            vec![MarkRun {
                range: 0..2,
                marks: MarkSet::of(&[Mark::Strong]),
            }]
        );
        assert_eq!(session.manuscript().project().text, "ab");

        // One Undo removes the mark and leaves the text; the next removes the text.
        session.undo().unwrap().expect("the mark is undoable");
        assert!(marks_of(&session, chapter).is_empty());
        assert_eq!(session.manuscript().project().text, "ab");
        session.undo().unwrap().expect("the typing is undoable");
        assert_eq!(session.manuscript().project().text, "");
        assert!(!session.can_undo());
    }

    #[test]
    fn a_mark_survives_close_and_reopen() {
        let book = book(&["ab"]);
        let chapter = book.chapters[0];
        let mut session = EditingSession::open(book.library.clone(), book.id).unwrap();
        let tally = ChapterTally::from_manuscript(session.manuscript());
        let (start, end) = selection_positions(tally.spans(), 0, 2).unwrap();
        let request = format_request(EditAction::Italic, start, end).unwrap();
        assert!(matches!(
            session.format(request).unwrap(),
            EditOutcome::Applied { .. }
        ));
        assert!(session.close().is_ok(), "the book closes");

        let reopened = EditingSession::open(book.library.clone(), book.id).unwrap();
        assert_eq!(
            marks_of(&reopened, chapter),
            vec![MarkRun {
                range: 0..2,
                marks: MarkSet::of(&[Mark::Emphasis]),
            }]
        );
    }

    #[test]
    fn fifty_text_and_structure_actions_undo_in_reverse_order() {
        let book = book(&[""]);
        let chapter = book.chapters[0];
        let mut session = EditingSession::open(book.library.clone(), book.id).unwrap();
        let state = |session: &EditingSession| {
            (
                session.manuscript().project().text,
                session.manifest().chapters[0].title.clone(),
            )
        };
        let mut before = Vec::new();
        for n in 0..50 {
            before.push(state(&session));
            if n % 2 == 0 {
                let len = session.manuscript().chapter_len(chapter).unwrap();
                type_at(
                    &mut session,
                    Position {
                        chapter,
                        offset: len,
                    },
                    "x",
                );
                session.close_group();
            } else {
                let title = Some(format!("T{n}"));
                let step = session
                    .execute(StructuralRequest::Rename { chapter, title })
                    .expect("the rename applies");
                assert!(step.is_some());
            }
        }
        for expected in before.iter().rev() {
            assert!(session.can_undo());
            session.undo().unwrap().expect("a step to undo");
            assert_eq!(&state(&session), expected);
        }
        assert!(!session.can_undo());
    }

    // ---- The GTK half --------------------------------------------------------

    use crate::ui::book_editor::Page;
    use crate::ui::book_pane::{BookPane, Callbacks};
    use crate::ui::chapter_heads::ChapterHeads;
    use crate::ui::format_tags::{build_tag_table, TagMetrics, BOLD};
    use crate::ui::manuscript_view::ManuscriptView;
    use crate::ui::margin_pane::MarginPane;
    use crate::ui::page_theme::PageTheme;
    use crate::ui::project_window::ProjectPage;
    use crate::ui::save_banner::SaveBanner;
    use std::cell::Cell;

    struct Rig {
        page: Page,
        heads: ChapterHeads,
    }

    fn rig() -> Rig {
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
        let page = Page {
            project,
            view,
            book_pane,
            margin_pane,
            banner,
            toast: Rc::new(|_| {}),
        };
        Rig { page, heads }
    }

    fn buffer_text(editor: &BookEditor) -> String {
        let buffer = editor.view().buffer();
        buffer
            .slice(&buffer.start_iter(), &buffer.end_iter(), true)
            .to_string()
    }

    fn session_text(editor: &BookEditor) -> String {
        editor.session().borrow().manuscript().project().text
    }

    /// Types `text` at the end of the only chapter through the session, then
    /// brings the buffer up to date the way the bridge would.
    fn type_through_session(editor: &BookEditor, actions: &EditActions, chapter: Uuid, text: &str) {
        {
            let mut session = editor.session().borrow_mut();
            let len = session.manuscript().chapter_len(chapter).unwrap();
            type_at(
                &mut session,
                Position {
                    chapter,
                    offset: len,
                },
                text,
            );
            session.close_group();
        }
        assert!(!editor.verify_full(), "the stand-in refills the buffer");
        actions.refresh_sensitivity();
    }

    /// The GTK half in one test function (GTK starts on one thread only); run it
    /// alone under a display: `xvfb-run -a dbus-run-session -- cargo test --locked
    /// -p stesura ui::edit_actions -- --ignored`. The renderer is a recording
    /// stand-in that reports a mismatch, so every step also exercises the
    /// refill path; the real renderer is wired with `buffer_render::apply`.
    #[test]
    #[ignore = "initialises GTK on its own thread; run alone under xvfb-run with --ignored"]
    fn the_actions_undo_redo_and_format_through_the_window_map() {
        if adw::init().is_err() {
            eprintln!("no display: the GTK half of the edit actions test is skipped");
            return;
        }
        let fixture = book(&[""]);
        let chapter = fixture.chapters[0];
        let page = rig();
        let editor = BookEditor::open(fixture.library.clone(), fixture.id, page.page, page.heads)
            .expect("the book opens");

        let rendered = Rc::new(Cell::new(0usize));
        let counter = rendered.clone();
        let render: StepRenderer = Rc::new(move |_| {
            counter.set(counter.get() + 1);
            false
        });
        let group = gio::SimpleActionGroup::new();
        let actions = EditActions::install(&editor, &group, render);

        // The capture binding: Ctrl+Z and Shift+Ctrl+Z on the page.
        assert_eq!(actions.capture_shortcut_count(), 2);
        assert_eq!(editor.view().capture_shortcuts().n_items(), 2);
        // A fresh book: Undo and Redo are insensitive, the formats are not.
        assert!(!group.is_action_enabled("undo"));
        assert!(!group.is_action_enabled("redo"));
        assert!(group.is_action_enabled("bold"));

        // S2: type "ab", Undo empties both, Redo restores both.
        type_through_session(&editor, &actions, chapter, "ab");
        assert!(group.is_action_enabled("undo"));
        group.activate_action("undo", None);
        assert_eq!(session_text(&editor), "");
        assert_eq!(buffer_text(&editor), "");
        assert_eq!(rendered.get(), 1);
        assert!(!group.is_action_enabled("undo"));
        assert!(group.is_action_enabled("redo"));
        group.activate_action("redo", None);
        assert_eq!(session_text(&editor), "ab");
        assert_eq!(buffer_text(&editor), "ab");
        assert!(!group.is_action_enabled("redo"));

        // S5: Ctrl+B with no selection leaves the history unchanged.
        let buffer = editor.view().buffer();
        buffer.place_cursor(&buffer.iter_at_offset(1));
        group.activate_action("bold", None);
        assert!(editor
            .session()
            .borrow()
            .manuscript()
            .chapter_layout(chapter)
            .unwrap()
            .marks
            .is_empty());
        // Select "ab" and bold it: one mark, same text, tagged in the buffer.
        buffer.select_range(&buffer.iter_at_offset(0), &buffer.iter_at_offset(2));
        group.activate_action("bold", None);
        assert_eq!(
            marks_of(&editor.session().borrow(), chapter),
            vec![MarkRun {
                range: 0..2,
                marks: MarkSet::of(&[Mark::Strong]),
            }]
        );
        assert_eq!(buffer_text(&editor), "ab");
        let bold = buffer
            .tag_table()
            .lookup(BOLD)
            .expect("the bold tag exists");
        assert!(buffer.iter_at_offset(0).has_tag(&bold));
        assert!(buffer.iter_at_offset(1).has_tag(&bold));
        assert!(!buffer.iter_at_offset(2).has_tag(&bold));
        // Three refills so far: the stand-in typing, and the Undo and the Redo,
        // whose stand-in renderer reports a mismatch. Bold added none.
        assert_eq!(editor.stats().snapshot().refills, 3);

        // One Undo removes the mark (the empty-selection press made no entry).
        group.activate_action("undo", None);
        assert!(marks_of(&editor.session().borrow(), chapter).is_empty());
        assert_eq!(buffer_text(&editor), "ab");
        group.activate_action("redo", None);
        assert_eq!(marks_of(&editor.session().borrow(), chapter).len(), 1);

        // Close and reopen shows the mark.
        let Ok(()) = editor.close() else {
            panic!("a clean editor must close");
        };
        let reopened = EditingSession::open(fixture.library.clone(), fixture.id).unwrap();
        assert_eq!(marks_of(&reopened, chapter).len(), 1);
    }
}
