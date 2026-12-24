//! Window actions for chapter operations (FR-29, FR-31 to FR-37).
//!
//! Seven actions, `win.rename-chapter`, `win.new-chapter`, `win.move-chapter-up`, `win.move-chapter-down`, `win.split-chapter`, `win.merge-previous` and `win.delete-chapter`,
//! and one entry point, [`ChapterActions::dispatch`], that the BOOK pane (new-chapter row,
//! drag reorder, Move up and Move down entries) calls too, so every route to a
//! structural change runs the same code (FR-33).
//!
//! # Layers
//!
//! The first layer has no GTK. [`Situation`] is the manifest order and the
//! caret; [`resolve`] turns a [`ChapterCommand`] into one session request or says it does
//! not apply (the action is then insensitive); [`perform`] runs it on an
//! [`EditingSession`] as exactly one history step, behind the session's own flush
//! barrier (M6D-15). The second layer is [`ChapterActions`]: the GAction handlers,
//! the rename popover, the delete toast and the rendering of the result.
//!
//! # After the signal
//!
//! An action handler never runs the command itself: it queues it with
//! `glib::idle_add_local_once`, so the command starts after the signal that
//! asked for it has finished emitting (FR-37). The session is borrowed for the
//! one call, the outcome is moved out, the borrow ends, and only then are the
//! buffer and the widgets written (M6D-03).
//!
//! # The delete toast
//!
//! Delete shows an `AdwToast` with Undo and no dialog (bible 6.8). The
//! toast is dismissed by the next change of the session: any other chapter
//! command and any change of the buffer, so its Undo always reverts the
//! delete and never later typing.

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use adw::prelude::*;
use gettextrs::gettext;
use gtk::{gio, glib};
use stesura_core::editing_session::{
    BoundaryKey, BoundaryOutcome, BoundaryRefusal, EditingSession, HistoryStep, SessionError,
    StructuralRequest,
};
use stesura_core::manuscript::Position;
use uuid::Uuid;

use super::book_editor::BookEditor;
use super::edit_actions::StepRenderer;
use super::failure_text;
use super::rename_popover::RenamePopover;

/// Seconds the delete toast stays (bible 6.8, reversible result).
const UNDO_TOAST_SECONDS: u32 = 5;

/// What the author asked for, before it is tied to the book as it is now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum ChapterCommand {
    /// Set the title of `chapter`; `None` makes it untitled.
    Rename {
        chapter: Uuid,
        title: Option<String>,
    },
    /// Insert an empty untitled chapter after the caret's chapter.
    New,
    /// Move the caret's chapter one place up.
    MoveUp,
    /// Move the caret's chapter one place down.
    MoveDown,
    /// Move `chapter` to the zero-based place `destination` (pane drag and menu).
    MoveTo { chapter: Uuid, destination: usize },
    /// Split the caret's chapter at the caret.
    Split,
    /// Merge the caret's chapter into the one before it.
    MergePrevious,
    /// Delete the caret's chapter.
    Delete,
}

/// The part of the book a command is resolved against.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Situation {
    /// Chapter ids in book order. Never empty.
    pub(super) chapters: Vec<Uuid>,
    /// The caret, in the chapter's own scalar offsets.
    pub(super) caret: Position,
    /// Scalars in the caret's chapter: where "New chapter" splits.
    pub(super) caret_chapter_len: usize,
}

/// One session call, ready to run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Resolved {
    /// `EditingSession::execute` with this request.
    Structural(StructuralRequest),
    /// `EditingSession::join_at_boundary` with this key.
    Join(BoundaryKey),
}

/// What running a [`Resolved`] did.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Performed {
    /// One history step was recorded; its report is what the page must follow
    /// and its caret is where the caret goes.
    Done { step: HistoryStep },
    /// The request changed nothing; no history entry exists for it.
    Unchanged,
    /// A merge the core refuses for this reason; nothing changed.
    Refused(BoundaryRefusal),
}

/// Which actions can run now. Rename, New and Split need only an open book.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Sensitivity {
    pub(super) move_up: bool,
    pub(super) move_down: bool,
    pub(super) merge_previous: bool,
    pub(super) delete: bool,
}

/// The action names and the command each one asks for. Rename is not here: it
/// opens the popover first and runs the command with the typed title.
pub(super) const COMMAND_ACTIONS: [(&str, ChapterCommand); 6] = [
    ("new-chapter", ChapterCommand::New),
    ("move-chapter-up", ChapterCommand::MoveUp),
    ("move-chapter-down", ChapterCommand::MoveDown),
    ("split-chapter", ChapterCommand::Split),
    ("merge-previous", ChapterCommand::MergePrevious),
    ("delete-chapter", ChapterCommand::Delete),
];

/// The name of the rename action.
pub(super) const RENAME_ACTION: &str = "rename-chapter";

/// Ties `command` to the book as it is now, or `None` when it does not apply:
/// a move past either end, a merge of the first chapter, a delete of the only
/// chapter, or a chapter the book does not hold.
#[must_use]
pub(super) fn resolve(situation: &Situation, command: &ChapterCommand) -> Option<Resolved> {
    let current = situation.caret.chapter;
    let index = situation.chapters.iter().position(|id| *id == current)?;
    match command {
        ChapterCommand::Rename { chapter, title } => {
            situation.chapters.contains(chapter).then(|| {
                Resolved::Structural(StructuralRequest::Rename {
                    chapter: *chapter,
                    title: title.clone(),
                })
            })
        }
        ChapterCommand::New => Some(Resolved::Structural(StructuralRequest::Split {
            chapter: current,
            offset: situation.caret_chapter_len,
        })),
        ChapterCommand::MoveUp => {
            let destination = index.checked_sub(1)?;
            Some(Resolved::Structural(StructuralRequest::Reorder {
                chapter: current,
                destination,
            }))
        }
        ChapterCommand::MoveDown => {
            let destination = index + 1;
            (destination < situation.chapters.len()).then_some(Resolved::Structural(
                StructuralRequest::Reorder {
                    chapter: current,
                    destination,
                },
            ))
        }
        ChapterCommand::MoveTo {
            chapter,
            destination,
        } => (situation.chapters.contains(chapter) && *destination < situation.chapters.len())
            .then_some(Resolved::Structural(StructuralRequest::Reorder {
                chapter: *chapter,
                destination: *destination,
            })),
        ChapterCommand::Split => Some(Resolved::Structural(StructuralRequest::Split {
            chapter: current,
            offset: situation.caret.offset,
        })),
        ChapterCommand::MergePrevious => {
            let before = index.checked_sub(1)?;
            Some(Resolved::Join(BoundaryKey {
                retained: situation.chapters[before],
                removed: current,
            }))
        }
        ChapterCommand::Delete => (situation.chapters.len() > 1).then_some(Resolved::Structural(
            StructuralRequest::Delete { chapter: current },
        )),
    }
}

/// Which actions are sensitive in `situation`: the ones whose command resolves.
#[must_use]
pub(super) fn sensitivity(situation: &Situation) -> Sensitivity {
    let applies = |command| resolve(situation, &command).is_some();
    Sensitivity {
        move_up: applies(ChapterCommand::MoveUp),
        move_down: applies(ChapterCommand::MoveDown),
        merge_previous: applies(ChapterCommand::MergePrevious),
        delete: applies(ChapterCommand::Delete),
    }
}

/// Runs `resolved` on `session`: the session closes the open Undo group, flushes
/// and waits (its barrier), applies the command and records one history entry.
///
/// A merge goes through `join_at_boundary`, whose [`BoundaryOutcome`] says
/// whether the chapters were joined or why the core refused (a title, or a
/// marked section), with nothing changed.
///
/// # Errors
/// The [`SessionError`] of the session call: `Rejected` with nothing changed, or
/// `Storage` when the barrier or the write failed.
pub(super) fn perform(
    session: &mut EditingSession,
    resolved: Resolved,
) -> std::result::Result<Performed, SessionError> {
    match resolved {
        Resolved::Structural(request) => match session.execute(request)? {
            Some(step) => Ok(Performed::Done { step }),
            None => Ok(Performed::Unchanged),
        },
        Resolved::Join(key) => match session.join_at_boundary(key)? {
            BoundaryOutcome::Joined(step) => Ok(Performed::Done { step }),
            BoundaryOutcome::Refused(reason) => Ok(Performed::Refused(reason)),
        },
    }
}

impl Situation {
    /// Reads the manifest order, the caret and the length of the caret's
    /// chapter from the editor. `None` when the session or the registry is
    /// borrowed (a signal arrived in the middle of a call) or cannot place the
    /// caret; the caller then keeps what it showed.
    fn read(editor: &BookEditor) -> Option<Self> {
        let offset = usize::try_from(editor.view().buffer().cursor_position()).unwrap_or(0);
        let chapters: Vec<Uuid> = editor
            .session()
            .try_borrow()
            .ok()?
            .manifest()
            .chapters
            .iter()
            .map(|chapter| chapter.id)
            .collect();
        let registry = editor.registry().try_borrow().ok()?;
        let spans = registry.tally().spans();
        let caret = spans.position(offset).ok()?;
        let caret_chapter_len = spans.span(caret.chapter)?.len();
        Some(Self {
            chapters,
            caret,
            caret_chapter_len,
        })
    }
}

/// The toast of a delete and what ends it.
struct PendingToast {
    toast: adw::Toast,
    /// The buffer whose next change dismisses the toast.
    buffer: gtk::TextBuffer,
    changed: glib::SignalHandlerId,
}

/// The chapter actions of one open book, installed on a window.
///
/// Every closure holds a [`Weak`] of this value or of the editor (M6D-01).
pub(super) struct ChapterActions {
    editor: Weak<BookEditor>,
    /// Shows a toast in the window's overlay.
    show_toast: Rc<dyn Fn(&adw::Toast)>,
    /// Writes the step of a command into the page.
    render: StepRenderer,
    pending: RefCell<Option<PendingToast>>,
    /// The chapter the rename popover is open for.
    renaming: Cell<Option<Uuid>>,
    popover: RenamePopover,
    actions: Vec<(&'static str, gio::SimpleAction)>,
}

impl ChapterActions {
    /// Adds the seven `<name>` actions to `map` (the window, so they are
    /// `win.<name>`) and keeps their sensitivity in step with the caret.
    ///
    /// Accelerators are not set here: `accelerators.rs` owns the table.
    /// `show_toast` presents a toast in the window's `AdwToastOverlay`. `render`
    /// writes the step a command returns into the page
    /// ([`step_render::render`](super::step_render::render)).
    pub(super) fn install(
        map: &impl IsA<gio::ActionMap>,
        editor: &Rc<BookEditor>,
        show_toast: Rc<dyn Fn(&adw::Toast)>,
        render: StepRenderer,
    ) -> Rc<Self> {
        let this = Rc::new_cyclic(|weak: &Weak<Self>| {
            let popover = RenamePopover::new(editor.view(), {
                let weak = weak.clone();
                move |title| {
                    if let Some(this) = weak.upgrade() {
                        this.rename_confirmed(title);
                    }
                }
            });
            popover.popover().connect_closed({
                let editor = Rc::downgrade(editor);
                move |_| {
                    if let Some(editor) = editor.upgrade() {
                        editor.view().grab_focus();
                    }
                }
            });

            let mut actions = Vec::with_capacity(COMMAND_ACTIONS.len() + 1);
            let rename = gio::SimpleAction::new(RENAME_ACTION, None);
            rename.connect_activate({
                let weak = weak.clone();
                move |_, _| {
                    if let Some(this) = weak.upgrade() {
                        this.begin_rename();
                    }
                }
            });
            actions.push((RENAME_ACTION, rename));
            for (name, command) in COMMAND_ACTIONS {
                let action = gio::SimpleAction::new(name, None);
                action.connect_activate({
                    let weak = weak.clone();
                    move |_, _| {
                        if let Some(this) = weak.upgrade() {
                            this.dispatch(command.clone());
                        }
                    }
                });
                actions.push((name, action));
            }
            Self {
                editor: Rc::downgrade(editor),
                show_toast,
                render,
                pending: RefCell::new(None),
                renaming: Cell::new(None),
                popover,
                actions,
            }
        });
        for (_, action) in &this.actions {
            map.add_action(action);
        }
        editor
            .view()
            .buffer()
            .connect_notify_local(Some("cursor-position"), {
                let weak = Rc::downgrade(&this);
                move |_, _| {
                    if let Some(this) = weak.upgrade() {
                        this.refresh_sensitivity();
                    }
                }
            });
        this.refresh_sensitivity();
        this
    }

    /// Removes the actions from `map` (the book was closed).
    pub(super) fn uninstall(&self, map: &impl IsA<gio::ActionMap>) {
        self.dismiss_toast();
        for (name, _) in &self.actions {
            map.remove_action(name);
        }
    }

    /// Queues `command` to run after the signal that asked for it has finished
    /// emitting (M6D-15). The BOOK pane's drag and menu entries call this too.
    pub(super) fn dispatch(self: &Rc<Self>, command: ChapterCommand) {
        let this = Rc::clone(self);
        glib::idle_add_local_once(move || this.run(command));
    }

    /// Runs `command` now: one session call behind the flush barrier, then the
    /// buffer, registry, panes, heads and caret follow its result.
    ///
    /// A command that does not apply does nothing. A rejected one shows the
    /// wording of its error as a toast; a storage failure leaves the banner to
    /// say so. Any command ends the delete toast first, because it is a change
    /// of the session.
    pub(super) fn run(self: &Rc<Self>, command: ChapterCommand) {
        let Some(editor) = self.editor.upgrade() else {
            return;
        };
        let Some(situation) = Situation::read(&editor) else {
            return;
        };
        let Some(resolved) = resolve(&situation, &command) else {
            return;
        };
        self.dismiss_toast();
        let result = {
            let mut session = editor.session().borrow_mut();
            perform(&mut session, resolved)
        };
        // The borrow is gone: the buffer and the widgets may emit signals now.
        match result {
            Err(error) => Self::show_failure(&editor, &error),
            Ok(Performed::Unchanged) => {}
            Ok(Performed::Refused(reason)) => {
                (editor.page().toast)(&failure_text::boundary_refusal(&reason));
            }
            Ok(Performed::Done { step }) => {
                // A rename leaves the text as it is; the chrome follows the manifest.
                if !matches!(command, ChapterCommand::Rename { .. }) {
                    self.show_step(&editor, &step);
                }
                editor.pump().rearm();
                editor.refresh_chrome();
                editor.verify_full();
                if command == ChapterCommand::Delete {
                    self.show_delete_toast(&editor);
                }
            }
        }
        self.refresh_sensitivity();
    }

    /// Whether the delete toast is waiting for the author.
    pub(super) fn has_undo_toast(&self) -> bool {
        self.pending.borrow().is_some()
    }

    /// Queues the Undo of the delete toast, after its button's signal.
    fn dispatch_undo_delete(self: &Rc<Self>) {
        let this = Rc::clone(self);
        glib::idle_add_local_once(move || this.undo_delete());
    }

    /// Reverts the last history entry, which the toast rule keeps the delete.
    pub(super) fn undo_delete(self: &Rc<Self>) {
        self.dismiss_toast();
        let Some(editor) = self.editor.upgrade() else {
            return;
        };
        let result = {
            let mut session = editor.session().borrow_mut();
            session.undo()
        };
        match result {
            Ok(Some(step)) => {
                self.show_step(&editor, &step);
                editor.pump().rearm();
                editor.refresh_chrome();
                editor.verify_full();
            }
            Ok(None) => {}
            Err(error) => Self::show_failure(&editor, &error),
        }
        self.refresh_sensitivity();
    }

    /// Shows a failed session call: a rejection as a toast, a storage failure
    /// through the banner that `refresh_chrome` redraws. The page is compared
    /// with the session either way, because a failed write can have moved the text.
    fn show_failure(editor: &BookEditor, error: &SessionError) {
        if matches!(error, SessionError::Rejected(_)) {
            (editor.page().toast)(&failure_text::session_error(error));
        }
        editor.verify_full();
        editor.refresh_chrome();
        editor.pump().rearm();
    }

    /// Writes `step` into the page through the renderer. A renderer that finds the
    /// registry and the buffer apart returns `false`, and the page is then
    /// refilled from the session by `verify_full`.
    fn show_step(&self, editor: &Rc<BookEditor>, step: &HistoryStep) {
        if !(self.render)(step) {
            editor.verify_full();
        }
    }

    /// Opens the rename popover for the caret's chapter (F2).
    fn begin_rename(&self) {
        let Some(editor) = self.editor.upgrade() else {
            return;
        };
        let Some(situation) = Situation::read(&editor) else {
            return;
        };
        let chapter = situation.caret.chapter;
        let title = editor
            .session()
            .borrow()
            .manifest()
            .chapters
            .iter()
            .find(|candidate| candidate.id == chapter)
            .and_then(|candidate| candidate.title.clone());
        self.renaming.set(Some(chapter));
        let index = situation.chapters.iter().position(|id| *id == chapter);
        let sheet = index.and_then(|index| editor.view().sheet_rect_of(index));
        if let Some(sheet) = sheet {
            // The popover points at the top of the sheet, where the head is.
            let (x, y) = editor.view().buffer_to_window_coords(
                gtk::TextWindowType::Widget,
                sheet.x as i32,
                sheet.top as i32,
            );
            self.popover
                .popover()
                .set_pointing_to(Some(&gtk::gdk::Rectangle::new(x, y, sheet.width as i32, 1)));
        }
        self.popover.present(title.as_deref());
    }

    /// The popover closed with a valid title: renames the chapter it was open for.
    fn rename_confirmed(self: &Rc<Self>, title: Option<String>) {
        let Some(chapter) = self.renaming.take() else {
            return;
        };
        self.dispatch(ChapterCommand::Rename { chapter, title });
    }

    /// Sets each action's enabled state from the caret.
    fn refresh_sensitivity(&self) {
        let Some(editor) = self.editor.upgrade() else {
            return;
        };
        let Some(situation) = Situation::read(&editor) else {
            return;
        };
        let can = sensitivity(&situation);
        for (name, action) in &self.actions {
            let enabled = match *name {
                "move-chapter-up" => can.move_up,
                "move-chapter-down" => can.move_down,
                "merge-previous" => can.merge_previous,
                "delete-chapter" => can.delete,
                _ => true,
            };
            action.set_enabled(enabled);
        }
    }

    /// Shows the toast with Undo (bible 6.8) and watches the buffer: its next
    /// change dismisses the toast.
    fn show_delete_toast(self: &Rc<Self>, editor: &BookEditor) {
        let toast = adw::Toast::builder()
            .title(gettext("Chapter deleted"))
            .button_label(gettext("Undo"))
            .timeout(UNDO_TOAST_SECONDS)
            .build();
        toast.connect_button_clicked({
            let weak = Rc::downgrade(self);
            move |_| {
                if let Some(this) = weak.upgrade() {
                    this.dispatch_undo_delete();
                }
            }
        });
        toast.connect_dismissed({
            let weak = Rc::downgrade(self);
            move |_| {
                if let Some(this) = weak.upgrade() {
                    this.dismiss_toast();
                }
            }
        });
        (self.show_toast)(&toast);
        let buffer = editor.view().buffer();
        let changed = buffer.connect_changed({
            let weak = Rc::downgrade(self);
            move |_| {
                if let Some(this) = weak.upgrade() {
                    this.dismiss_toast();
                }
            }
        });
        *self.pending.borrow_mut() = Some(PendingToast {
            toast,
            buffer,
            changed,
        });
    }

    /// Ends the delete toast, if one is waiting. Safe to call from the
    /// toast's own `dismissed` signal: the state is taken first.
    fn dismiss_toast(&self) {
        let pending = self.pending.borrow_mut().take();
        if let Some(pending) = pending {
            pending.buffer.disconnect(pending.changed);
            pending.toast.dismiss();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use stesura_core::storage::Library;

    /// A session on a book with one chapter per entry of `chapters`: its title and prose.
    struct Rig {
        _root: tempfile::TempDir,
        session: EditingSession,
        ids: Vec<Uuid>,
    }

    fn rig(chapters: &[(Option<&str>, &str)]) -> Rig {
        let root = tempfile::tempdir().unwrap();
        let library = Library::open(root.path()).unwrap();
        let mut book = library.create("Book", "en-US").unwrap();
        let first = book.manifest.chapters[0].id;
        library
            .save_chapter(&mut book, first, chapters[0].1)
            .unwrap();
        for (title, prose) in &chapters[1..] {
            library.append_chapter(&mut book, *title, prose).unwrap();
        }
        let id = book.manifest.book.id;
        let ids = book.manifest.chapters.iter().map(|c| c.id).collect();
        let session = EditingSession::open(library, id).unwrap();
        Rig {
            _root: root,
            session,
            ids,
        }
    }

    fn order(rig: &Rig) -> Vec<Uuid> {
        rig.session
            .manifest()
            .chapters
            .iter()
            .map(|c| c.id)
            .collect()
    }

    fn text(rig: &Rig) -> String {
        rig.session.manuscript().project().text
    }

    /// The situation with the caret `offset` scalars into chapter `index`.
    fn situation(rig: &Rig, index: usize, offset: usize) -> Situation {
        let chapter = rig.ids[index];
        Situation {
            chapters: order(rig),
            caret: Position { chapter, offset },
            caret_chapter_len: rig.session.manuscript().chapter_len(chapter).unwrap(),
        }
    }

    fn run(rig: &mut Rig, index: usize, offset: usize, command: ChapterCommand) -> Performed {
        let resolved = resolve(&situation(rig, index, offset), &command).expect("it applies");
        perform(&mut rig.session, resolved).expect("the session accepts it")
    }

    /// Asserts that exactly one Undo reverts the command and no more.
    fn assert_one_undo(rig: &mut Rig, before_order: &[Uuid], before_text: &str) {
        assert!(rig.session.can_undo(), "the command is a history entry");
        assert!(rig.session.undo().unwrap().is_some());
        assert!(!rig.session.can_undo(), "it was exactly one entry");
        assert_eq!(order(rig), before_order);
        assert_eq!(text(rig), before_text);
    }

    const A: (Option<&str>, &str) = (None, "alfa");
    const B: (Option<&str>, &str) = (None, "xyzw");
    const C: (Option<&str>, &str) = (None, "gamma");

    #[test]
    fn move_down_swaps_the_chapter_with_the_next_and_one_undo_reverts_it() {
        let mut rig = rig(&[A, B, C]);
        let (before_order, before_text) = (order(&rig), text(&rig));
        let performed = run(&mut rig, 0, 0, ChapterCommand::MoveDown);
        assert!(matches!(performed, Performed::Done { .. }));
        let [a, b, c] = [rig.ids[0], rig.ids[1], rig.ids[2]];
        assert_eq!(order(&rig), [b, a, c]);
        assert_one_undo(&mut rig, &before_order, &before_text);
    }

    #[test]
    fn move_up_and_move_to_reorder_in_one_step() {
        let mut rig = rig(&[A, B, C]);
        let (before_order, before_text) = (order(&rig), text(&rig));
        run(&mut rig, 2, 0, ChapterCommand::MoveUp);
        let [a, b, c] = [rig.ids[0], rig.ids[1], rig.ids[2]];
        assert_eq!(order(&rig), [a, c, b]);
        assert_one_undo(&mut rig, &before_order, &before_text);

        run(
            &mut rig,
            0,
            0,
            ChapterCommand::MoveTo {
                chapter: a,
                destination: 2,
            },
        );
        assert_eq!(order(&rig), [b, c, a]);
        assert_one_undo(&mut rig, &before_order, &before_text);
    }

    #[test]
    fn split_at_the_caret_makes_an_untitled_chapter_of_the_rest() {
        let mut rig = rig(&[A, B, C]);
        let (before_order, before_text) = (order(&rig), text(&rig));
        let performed = run(&mut rig, 1, 3, ChapterCommand::Split);
        let chapters = order(&rig);
        assert_eq!(chapters.len(), 4);
        assert_eq!(text(&rig), "alfa\nxyz\nw\ngamma");
        let new = chapters[2];
        let Performed::Done { step } = performed else {
            panic!("a split is one history step");
        };
        assert_eq!(
            step.caret,
            Position {
                chapter: new,
                offset: 0
            }
        );
        assert!(rig.session.manifest().chapters[2].title.is_none());
        assert_one_undo(&mut rig, &before_order, &before_text);
    }

    #[test]
    fn new_chapter_splits_at_the_end_of_the_current_one() {
        let mut rig = rig(&[A, B, C]);
        let (before_order, before_text) = (order(&rig), text(&rig));
        run(&mut rig, 1, 1, ChapterCommand::New);
        assert_eq!(text(&rig), "alfa\nxyzw\n\ngamma");
        assert_eq!(order(&rig).len(), 4);
        assert_one_undo(&mut rig, &before_order, &before_text);
    }

    #[test]
    fn merge_previous_joins_an_untitled_chapter_into_the_one_before() {
        let mut rig = rig(&[A, B]);
        let (before_order, before_text) = (order(&rig), text(&rig));
        let performed = run(&mut rig, 1, 0, ChapterCommand::MergePrevious);
        assert_eq!(order(&rig), [rig.ids[0]]);
        // The merged chapter holds both texts as two paragraphs.
        assert_eq!(text(&rig), "alfa\nxyzw");
        let Performed::Done { step } = performed else {
            panic!("a merge of an untitled chapter is one history step");
        };
        assert_eq!(
            step.caret,
            Position {
                chapter: rig.ids[0],
                offset: 4
            }
        );
        assert_one_undo(&mut rig, &before_order, &before_text);
    }

    #[test]
    fn merge_previous_refuses_a_titled_chapter_and_changes_nothing() {
        let mut rig = rig(&[A, (Some("Arrival"), "xyzw")]);
        let (before_order, before_text) = (order(&rig), text(&rig));
        let performed = run(&mut rig, 1, 0, ChapterCommand::MergePrevious);
        assert_eq!(
            performed,
            Performed::Refused(BoundaryRefusal::TitledChapter)
        );
        assert_eq!(order(&rig), before_order);
        assert_eq!(text(&rig), before_text);
        assert!(!rig.session.can_undo(), "a refusal records nothing");
    }

    #[test]
    fn delete_removes_the_chapter_and_one_undo_restores_it() {
        let mut rig = rig(&[A, B, C]);
        let (before_order, before_text) = (order(&rig), text(&rig));
        run(&mut rig, 1, 0, ChapterCommand::Delete);
        assert_eq!(text(&rig), "alfa\ngamma");
        assert_one_undo(&mut rig, &before_order, &before_text);
    }

    #[test]
    fn rename_is_one_step_and_the_same_title_is_no_step() {
        let mut rig = rig(&[A, B]);
        let chapter = rig.ids[1];
        let same = run(
            &mut rig,
            1,
            0,
            ChapterCommand::Rename {
                chapter,
                title: None,
            },
        );
        assert_eq!(same, Performed::Unchanged);
        assert!(!rig.session.can_undo());

        let (before_order, before_text) = (order(&rig), text(&rig));
        run(
            &mut rig,
            1,
            0,
            ChapterCommand::Rename {
                chapter,
                title: Some("The Crossing".to_string()),
            },
        );
        assert_eq!(
            rig.session.manifest().chapters[1].title.as_deref(),
            Some("The Crossing")
        );
        assert_one_undo(&mut rig, &before_order, &before_text);
        assert!(rig.session.manifest().chapters[1].title.is_none());
    }

    #[test]
    fn commands_that_cannot_apply_do_not_resolve() {
        let one = rig(&[A]);
        let single = situation(&one, 0, 0);
        assert!(resolve(&single, &ChapterCommand::Delete).is_none());
        assert!(resolve(&single, &ChapterCommand::MoveUp).is_none());
        assert!(resolve(&single, &ChapterCommand::MoveDown).is_none());
        assert!(resolve(&single, &ChapterCommand::MergePrevious).is_none());
        assert!(resolve(&single, &ChapterCommand::New).is_some());
        assert!(resolve(&single, &ChapterCommand::Split).is_some());

        let three = rig(&[A, B, C]);
        let unknown = ChapterCommand::MoveTo {
            chapter: Uuid::from_u128(9),
            destination: 0,
        };
        assert!(resolve(&situation(&three, 0, 0), &unknown).is_none());
        let past_the_end = ChapterCommand::MoveTo {
            chapter: three.ids[0],
            destination: 3,
        };
        assert!(resolve(&situation(&three, 0, 0), &past_the_end).is_none());
    }

    #[test]
    fn sensitivity_follows_the_position_of_the_caret_chapter() {
        let rig = rig(&[A, B, C]);
        let first = sensitivity(&situation(&rig, 0, 0));
        assert_eq!(
            first,
            Sensitivity {
                move_up: false,
                move_down: true,
                merge_previous: false,
                delete: true
            }
        );
        let middle = sensitivity(&situation(&rig, 1, 0));
        assert!(middle.move_up && middle.move_down && middle.merge_previous && middle.delete);
        let last = sensitivity(&situation(&rig, 2, 0));
        assert!(last.move_up && !last.move_down && last.merge_previous);

        let one = self::rig(&[A]);
        assert!(!sensitivity(&situation(&one, 0, 0)).delete);
    }

    #[test]
    fn every_action_is_in_the_shortcut_table_and_moves_are_pane_scoped() {
        use crate::ui::accelerators::{Scope, SHORTCUTS};
        let in_table = |name: &str| {
            SHORTCUTS
                .iter()
                .find(|entry| entry.action == format!("win.{name}"))
        };
        for name in std::iter::once(RENAME_ACTION).chain(COMMAND_ACTIONS.iter().map(|(n, _)| *n)) {
            assert!(in_table(name).is_some(), "{name} has no table entry");
        }
        for name in ["move-chapter-up", "move-chapter-down"] {
            assert_eq!(in_table(name).unwrap().scope, Scope::BookPane);
        }
    }
}
