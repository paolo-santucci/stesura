//! Window actions for chapter operations (FR-29, FR-31 to FR-37).
//!
//! One window action for each command: rename, the kind of the page, a new page of
//! any kind, move, split, merge and delete,
//! and one entry point, [`ChapterActions::dispatch`], that the BOOK pane (new-chapter row,
//! drag reorder, Move Up and Move Down entries) calls too, so every route to a
//! structural change runs the same code (FR-33).
//!
//! # Layers
//!
//! The first layer has no GTK. [`Situation`] is the manifest order and the
//! caret; [`resolve`] turns a [`ChapterCommand`] into one session request or says it does
//! not apply (the action is then insensitive); [`perform`] runs it on an
//! [`EditingSession`] as exactly one history step, behind the session's own flush
//! barrier (M6D-15). The second layer is [`ChapterActions`]: the GAction handlers,
//! the rename popover, the offer of Undo and the rendering of the result.
//!
//! # After the signal
//!
//! An action handler never runs the command itself: it queues it with
//! [`before_input::run`], so the command starts after the signal that asked for
//! it has finished emitting (FR-37), and before the next key. The session is borrowed for the
//! one call, the outcome is moved out, the borrow ends, and only then are the
//! buffer and the widgets written (M6D-03).
//!
//! # The delete toast
//!
//! Delete moves the text of the chapter to the Darlings and shows an `AdwToast`
//! with Undo and no dialog (bible 6.8). The toast ([`UndoToast`]) is dismissed by
//! the next change of the session: any other chapter command and any change of
//! the buffer, so its Undo always reverts the delete and never later typing.

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use adw::prelude::*;
use gettextrs::gettext;
use gtk::gio;
use stesura_core::editing_session::{
    BoundaryKey, BoundaryOutcome, BoundaryRefusal, EditingSession, HistoryStep, SessionError,
    StructuralRequest,
};
use stesura_core::manuscript::Position;
use stesura_core::page_kind::ChapterKind;
use uuid::Uuid;

use super::book_editor::BookEditor;
use super::edit_actions::StepRenderer;
use super::rename_popover::{RenamePopover, RenameWords};
use super::undo_toast::UndoToast;
use super::{before_input, chapter_label, cut_date, failure_text, page_menu};

/// What the author asked for, before it is tied to the book as it is now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum ChapterCommand {
    /// Set the title of `chapter`; `None` makes it untitled.
    Rename {
        chapter: Uuid,
        title: Option<String>,
    },
    /// Add an empty page of this kind; its place follows from the kind.
    Add(ChapterKind),
    /// Make the caret's page one of this kind.
    SetKind(ChapterKind),
    /// Number the chapters from 1 in each Part, or through the whole book.
    NumberByPart(bool),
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
}

/// One session call, ready to run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Resolved {
    /// `EditingSession::execute` with this request.
    Structural(StructuralRequest),
    /// `EditingSession::add_page` for an author on the page `current`.
    Add { kind: ChapterKind, current: Uuid },
    /// `EditingSession::join_at_boundary` with this key.
    Join(BoundaryKey),
    /// `EditingSession::delete_to_darlings` with this chapter.
    Delete(Uuid),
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
    ("new-chapter", ChapterCommand::Add(ChapterKind::Chapter)),
    ("move-chapter-up", ChapterCommand::MoveUp),
    ("move-chapter-down", ChapterCommand::MoveDown),
    ("split-chapter", ChapterCommand::Split),
    ("merge-previous", ChapterCommand::MergePrevious),
    ("delete-chapter", ChapterCommand::Delete),
];

/// The name of the rename action.
pub(super) const RENAME_ACTION: &str = "rename-chapter";
/// Opens the menu of the kinds for the caret's page.
pub(super) const KIND_ACTION: &str = "page-kind";
/// Checked while the book numbers its chapters from 1 in each Part.
pub(super) const NUMBER_BY_PART_ACTION: &str = "number-by-part";
/// Adds a page; the target is the key of its kind.
const ADD_ACTION: &str = "add-page";
/// The kind of the caret's page; the state and the target are keys of kinds.
const SET_KIND_ACTION: &str = "set-page-kind";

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
        ChapterCommand::Add(kind) => Some(Resolved::Add {
            kind: *kind,
            current,
        }),
        ChapterCommand::SetKind(kind) => Some(Resolved::Structural(StructuralRequest::SetKind {
            chapter: current,
            kind: *kind,
        })),
        ChapterCommand::NumberByPart(by_part) => {
            Some(Resolved::Structural(StructuralRequest::RestartNumbering {
                by_part: *by_part,
            }))
        }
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
        ChapterCommand::Delete => {
            (situation.chapters.len() > 1).then_some(Resolved::Delete(current))
        }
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
        Resolved::Add { kind, current } => match session.add_page(kind, current)? {
            Some(step) => Ok(Performed::Done { step }),
            None => Ok(Performed::Unchanged),
        },
        Resolved::Delete(chapter) => {
            match session.delete_to_darlings(chapter, cut_date::today())? {
                Some(step) => Ok(Performed::Done { step }),
                None => Ok(Performed::Unchanged),
            }
        }
        Resolved::Join(key) => match session.join_at_boundary(key)? {
            BoundaryOutcome::Joined(step) => Ok(Performed::Done { step }),
            BoundaryOutcome::Refused(reason) => Ok(Performed::Refused(reason)),
        },
    }
}

impl Situation {
    /// Reads the manifest order and the caret from the editor. `None` when the session or the registry is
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
        Some(Self { chapters, caret })
    }
}

/// The chapter actions of one open book, installed on a window.
///
/// Every closure holds a [`Weak`] of this value or of the editor (M6D-01).
pub(super) struct ChapterActions {
    editor: Weak<BookEditor>,
    /// The Undo toast of the book, shared with the writing tools.
    undo_toast: Rc<UndoToast>,
    /// Writes the step of a command into the page.
    render: StepRenderer,
    /// The chapter the rename popover is open for.
    renaming: Cell<Option<Uuid>>,
    popover: RenamePopover,
    /// "Page Kind…", as it opened the last time.
    kinds: RefCell<Option<gtk::PopoverMenu>>,
    actions: Vec<(&'static str, gio::SimpleAction)>,
}

impl ChapterActions {
    /// Adds the `<name>` actions to `map` (the window, so they are
    /// `win.<name>`) and keeps their sensitivity in step with the caret.
    ///
    /// Accelerators are not set here: `accelerators.rs` owns the table.
    /// `undo_toast` is the one Undo toast of the book. `render`
    /// writes the step a command returns into the page
    /// ([`step_render::render`](super::step_render::render)).
    pub(super) fn install(
        map: &impl IsA<gio::ActionMap>,
        editor: &Rc<BookEditor>,
        undo_toast: Rc<UndoToast>,
        render: StepRenderer,
    ) -> Rc<Self> {
        let this = Rc::new_cyclic(|weak: &Weak<Self>| {
            let words = RenameWords {
                field: gettext("Chapter title"),
                name: gettext("Rename chapter"),
            };
            let popover = RenamePopover::new(&editor.page().area, &words, {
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
                        editor.page().area.grab_focus();
                    }
                }
            });

            let mut actions = Vec::with_capacity(COMMAND_ACTIONS.len() + 5);
            actions.extend(kind_actions(weak));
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
                undo_toast,
                render,
                renaming: Cell::new(None),
                popover,
                kinds: RefCell::default(),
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
        // A click on a chapter head is the same command for that chapter, and
        // leaves the caret where it is (TIT-02).
        editor.connect_head_clicked({
            let weak = Rc::downgrade(&this);
            move |chapter, place| {
                let Some(this) = weak.upgrade() else {
                    return;
                };
                if let Some(editor) = this.editor.upgrade() {
                    this.ask_title(&editor, chapter, Some(&place));
                }
            }
        });
        // Undo changes the kind of a page and leaves the caret where it is.
        editor.connect_chrome_refreshed({
            let weak = Rc::downgrade(&this);
            move || {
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
        self.undo_toast.dismiss();
        for (name, _) in &self.actions {
            map.remove_action(name);
        }
    }

    /// Queues `command` to run after the signal that asked for it has finished
    /// emitting (M6D-15). The BOOK pane's drag and menu entries call this too.
    pub(super) fn dispatch(self: &Rc<Self>, command: ChapterCommand) {
        let this = Rc::clone(self);
        before_input::run(move || this.run(command));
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
        self.undo_toast.dismiss();
        // Read before the call: a deletion takes the title with the page.
        let page = {
            let session = editor.session().borrow();
            let mut pages = session.manuscript().chapters().iter();
            let page = pages.find(|page| page.id() == situation.caret.chapter);
            let role = session.manuscript().role_of(situation.caret.chapter);
            let page = page.zip(role);
            page.map(|(page, role)| (role.kind, chapter_label::list_title(role, page.title())))
        };
        let (result, kept) = {
            let mut session = editor.session().borrow_mut();
            let before = session.manuscript().items().darlings().len();
            let result = perform(&mut session, resolved);
            let kept = session.manuscript().items().darlings().len() > before;
            (result, kept)
        };
        // The borrow is gone: the buffer and the widgets may emit signals now.
        match result {
            Err(error) => Self::show_failure(&editor, &error),
            Ok(Performed::Unchanged) => {}
            Ok(Performed::Refused(reason)) => {
                (editor.page().toast)(&failure_text::boundary_refusal(&reason));
            }
            Ok(Performed::Done { step }) => {
                // These leave the text as it is; the chrome follows the manifest.
                let is_text_same = matches!(
                    command,
                    ChapterCommand::Rename { .. } | ChapterCommand::NumberByPart(_)
                );
                if !is_text_same {
                    self.show_step(&editor, &step);
                }
                editor.pump().rearm();
                editor.refresh_chrome();
                editor.verify_full();
                match command {
                    ChapterCommand::Delete => {
                        if let Some((kind, title)) = page {
                            self.offer_undo(&editor, kind, &title, kept);
                        }
                    }
                    // Their result is in the text, with the caret in it.
                    ChapterCommand::Add(_)
                    | ChapterCommand::Split
                    | ChapterCommand::MergePrevious => {
                        editor.show_manuscript();
                        // The row of the BOOK pane took the focus with the click.
                        editor.surface().text().grab_focus();
                        if let ChapterCommand::Add(kind) = command {
                            if let Some(message) = page_menu::added(kind) {
                                self.undo_toast.offer(&editor.view().buffer(), &message);
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
        self.refresh_sensitivity();
    }

    /// The Undo toast a deletion offers, for the smoke.
    pub(super) fn undo_toast(&self) -> &UndoToast {
        &self.undo_toast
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
        let place = heading_place(&editor, &situation);
        self.ask_title(&editor, situation.caret.chapter, place.as_ref());
    }

    /// Opens the menu of the kinds for the caret's page. A kind that would hide
    /// its text is left out: Contents is generated, so it takes no words, and a
    /// book has one.
    fn begin_kind(&self) {
        let Some(editor) = self.editor.upgrade() else {
            return;
        };
        let Some(situation) = Situation::read(&editor) else {
            return;
        };
        let can_be_contents = {
            let session = editor.session().borrow();
            let manuscript = session.manuscript();
            let own = situation.caret.chapter;
            let mut others = manuscript.chapters().iter().filter(|page| page.id() != own);
            manuscript.chapter_len(own).is_ok_and(|len| len == 0)
                && others.all(|page| page.kind() != ChapterKind::Contents)
        };
        let action = format!("win.{SET_KIND_ACTION}");
        let menu = page_menu::kinds_menu(&action, |kind| {
            kind != ChapterKind::Contents || can_be_contents
        });
        // A new popover each time: one that gets other items keeps a height that does
        // not show them all.
        let popover = kinds_popover(&editor, &menu);
        if let Some(place) = heading_place(&editor, &situation) {
            popover.set_pointing_to(Some(&place));
        }
        popover.popup();
        if let Some(last) = self.kinds.replace(Some(popover)) {
            last.unparent();
        }
    }

    /// Opens the rename popover at `place` with the title `chapter` has now.
    /// Without a place it points where it did the last time.
    fn ask_title(&self, editor: &BookEditor, chapter: Uuid, place: Option<&gtk::gdk::Rectangle>) {
        let title = editor
            .session()
            .borrow()
            .manifest()
            .chapters
            .iter()
            .find(|candidate| candidate.id == chapter)
            .and_then(|candidate| candidate.title.clone());
        self.renaming.set(Some(chapter));
        if let Some(place) = place {
            self.popover.popover().set_pointing_to(Some(place));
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
        let (kind, by_part) = {
            let Ok(session) = editor.session().try_borrow() else {
                return;
            };
            let Some(role) = session.manuscript().role_of(situation.caret.chapter) else {
                return;
            };
            (role.kind, session.manifest().book.restart_numbering_by_part)
        };
        for (name, action) in &self.actions {
            let enabled = match *name {
                // A screenplay is one page, and no other can stand beside it.
                _ if kind == ChapterKind::Screenplay => false,
                "move-chapter-up" => can.move_up,
                "move-chapter-down" => can.move_down,
                "merge-previous" => can.merge_previous,
                "delete-chapter" => can.delete,
                // The choice is about the Parts, so it is offered on one of them.
                NUMBER_BY_PART_ACTION => kind == ChapterKind::Part,
                _ => true,
            };
            match *name {
                SET_KIND_ACTION => action.set_state(&kind.key().to_variant()),
                NUMBER_BY_PART_ACTION => action.set_state(&by_part.to_variant()),
                _ => {}
            }
            action.set_enabled(enabled);
        }
    }

    /// Offers Undo for the deletion of a page: with `kept` its text is in the
    /// Darlings, and the toast says so.
    fn offer_undo(&self, editor: &BookEditor, kind: ChapterKind, title: &str, kept: bool) {
        let message = if kept {
            gettext("“{title}” moved to Darlings").replace("{title}", title)
        } else if kind.tells_story() {
            gettext("Chapter deleted")
        } else {
            gettext("Page deleted")
        };
        self.undo_toast.offer(&editor.view().buffer(), &message);
    }
}

/// Where a popover about the caret's page points: at its heading, or `None`
/// while that is out of sight.
fn heading_place(editor: &BookEditor, situation: &Situation) -> Option<gtk::gdk::Rectangle> {
    // The heading is on the sheet, so the text must be on screen.
    editor.show_manuscript();
    let mut pages = situation.chapters.iter();
    let index = pages.position(|id| *id == situation.caret.chapter)?;
    let heading = editor.surface().heading_area(index)?;
    Some(editor.page().area.within(&heading))
}

/// The popover of "Page Kind…", which gives the focus back to the page.
fn kinds_popover(editor: &Rc<BookEditor>, menu: &gio::Menu) -> gtk::PopoverMenu {
    let area = &editor.page().area;
    let popover = gtk::PopoverMenu::from_model(Some(menu));
    popover.set_parent(area);
    popover.set_widget_name("page-kinds");
    popover.update_property(&[gtk::accessible::Property::Label(&gettext("Page Kind"))]);
    area.connect_destroy({
        let popover = popover.downgrade();
        move |_| {
            if let Some(popover) = popover.upgrade() {
                popover.unparent();
            }
        }
    });
    let editor = Rc::downgrade(editor);
    popover.connect_closed(move |_| {
        if let Some(editor) = editor.upgrade() {
            editor.page().area.grab_focus();
        }
    });
    popover
}

/// The actions about the kind of a page, which take a target or have a state.
fn kind_actions(weak: &Weak<ChapterActions>) -> [(&'static str, gio::SimpleAction); 4] {
    let key = gtk::glib::VariantTy::STRING;
    let open = gio::SimpleAction::new(KIND_ACTION, None);
    open.connect_activate({
        let weak = weak.clone();
        move |_, _| {
            // The menu that ran the action closes first, and its popover gives the
            // focus back.
            let weak = weak.clone();
            before_input::run(move || {
                if let Some(this) = weak.upgrade() {
                    this.begin_kind();
                }
            });
        }
    });
    let add = gio::SimpleAction::new(ADD_ACTION, Some(key));
    add.connect_activate({
        let weak = weak.clone();
        move |_, target| {
            if let (Some(this), Some(kind)) = (weak.upgrade(), page_menu::kind_of(target)) {
                this.dispatch(ChapterCommand::Add(kind));
            }
        }
    });
    let initial = ChapterKind::default().key().to_variant();
    let set = gio::SimpleAction::new_stateful(SET_KIND_ACTION, Some(key), &initial);
    set.connect_activate({
        let weak = weak.clone();
        move |_, target| {
            if let (Some(this), Some(kind)) = (weak.upgrade(), page_menu::kind_of(target)) {
                this.dispatch(ChapterCommand::SetKind(kind));
            }
        }
    });
    let by_part = gio::SimpleAction::new_stateful(NUMBER_BY_PART_ACTION, None, &false.to_variant());
    by_part.connect_activate({
        let weak = weak.clone();
        move |action, _| {
            let is_on = action.state().and_then(|state| state.get::<bool>());
            if let (Some(this), Some(is_on)) = (weak.upgrade(), is_on) {
                this.dispatch(ChapterCommand::NumberByPart(!is_on));
            }
        }
    });
    [
        (KIND_ACTION, open),
        (ADD_ACTION, add),
        (SET_KIND_ACTION, set),
        (NUMBER_BY_PART_ACTION, by_part),
    ]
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
    fn a_new_chapter_goes_after_the_current_one() {
        let mut rig = rig(&[A, B, C]);
        let (before_order, before_text) = (order(&rig), text(&rig));
        run(&mut rig, 1, 1, ChapterCommand::Add(ChapterKind::Chapter));
        assert_eq!(text(&rig), "alfa\nxyzw\n\ngamma");
        assert_eq!(order(&rig).len(), 4);
        assert_one_undo(&mut rig, &before_order, &before_text);
    }

    #[test]
    fn the_kind_of_a_page_changes_in_one_step_and_keeps_its_text() {
        let mut rig = rig(&[A, B, C]);
        let (before_order, before_text) = (order(&rig), text(&rig));
        run(
            &mut rig,
            0,
            0,
            ChapterCommand::SetKind(ChapterKind::Dedication),
        );
        let kinds = |rig: &Rig| -> Vec<ChapterKind> {
            let pages = rig.session.manuscript().chapters().iter();
            pages.map(|page| page.kind()).collect()
        };
        assert_eq!(kinds(&rig)[0], ChapterKind::Dedication);
        assert_eq!(text(&rig), before_text);
        assert_one_undo(&mut rig, &before_order, &before_text);
        assert_eq!(kinds(&rig)[0], ChapterKind::Chapter);
    }

    #[test]
    fn a_dedication_is_added_at_the_front_with_the_caret_on_it() {
        let mut rig = rig(&[A, B]);
        let (before_order, before_text) = (order(&rig), text(&rig));
        let added = ChapterCommand::Add(ChapterKind::Dedication);
        let Performed::Done { step } = run(&mut rig, 1, 2, added) else {
            panic!("adding a page is one history step");
        };
        assert_eq!(order(&rig)[0], step.caret.chapter);
        assert_eq!(text(&rig), "\nalfa\nxyzw");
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
    fn delete_keeps_the_words_of_the_chapter_in_the_darlings() {
        let mut rig = rig(&[A, B, C]);
        run(&mut rig, 1, 0, ChapterCommand::Delete);
        let darlings = |rig: &Rig| -> Vec<String> {
            let items = rig.session.manuscript().items();
            items.darlings().iter().map(|d| d.reading_text()).collect()
        };
        assert_eq!(darlings(&rig).len(), 1);
        rig.session.undo().unwrap();
        assert!(darlings(&rig).is_empty(), "Undo takes the Darling back too");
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
        assert!(resolve(&single, &ChapterCommand::Add(ChapterKind::Part)).is_some());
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
        let others = [RENAME_ACTION, KIND_ACTION, NUMBER_BY_PART_ACTION];
        let commands = COMMAND_ACTIONS.iter().map(|(name, _)| *name);
        for name in others.into_iter().chain(commands) {
            assert!(in_table(name).is_some(), "{name} has no table entry");
        }
        for name in ["move-chapter-up", "move-chapter-down"] {
            assert_eq!(in_table(name).unwrap().scope, Scope::BookPane);
        }
    }
}
