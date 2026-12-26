//! Opening and closing the book of the workspace (FR-01, FR-57, FR-68, FR-71).
//!
//! Opening hands the book's id to a new [`BookEditor`], installs what the book
//! needs on the window ([`BookShell`](super::book_shell::BookShell)) and shows
//! its page. Closing, whether for the library or for the window, first waits
//! for the flush pump to report a clean session (at most
//! [`CLOSE_BUDGET`]) while the page stays responsive. Only a durable text lets
//! the book go; otherwise the window stays open and the author chooses between
//! 'Cancel' and 'Close Without Saving' in an `AdwAlertDialog`
//! ([`close_guard`](super::close_guard)).

use std::cell::Cell;
use std::rc::Rc;

use gtk::glib;
use gtk::prelude::*;
use stesura_core::page_kind::ChapterKind;
use stesura_core::Result;
use uuid::Uuid;

use super::accelerators::SHORTCUTS;
use super::book_editor::BookEditor;
use super::book_page;
use super::book_pane::Callbacks;
use super::book_shell::BookShell;
use super::chapter_actions::{ChapterActions, ChapterCommand};
use super::close_guard::{self, CloseDecision};
use super::flush_pump::CLOSE_BUDGET;
use super::hosts::menu_host::table_entry;
use super::hosts::{BookHosts, HostItem};
use super::window::Workspace;

/// What runs once the open book has gone.
type Next = Box<dyn FnOnce(&Rc<Workspace>)>;

impl Workspace {
    /// Opens book `id` in the continuous editor and shows it (FR-71).
    ///
    /// The shelf has already dealt with a pending save, so a session that cannot
    /// open reports its error and nothing is installed or shown.
    ///
    /// # Errors
    /// Those of [`BookEditor::open`]: the book cannot be read or has an interrupted save.
    pub(super) fn enter_book(self: &Rc<Self>, id: Uuid) -> Result<()> {
        let Some(window) = self.window.upgrade() else {
            return Ok(());
        };
        let overlay = self.toasts.downgrade();
        let toast_text: Rc<dyn Fn(&str)> = Rc::new(move |message| {
            if let Some(overlay) = overlay.upgrade() {
                overlay.add_toast(
                    adw::Toast::builder()
                        .title(message)
                        .use_markup(false)
                        .build(),
                );
            }
        });
        let overlay = self.toasts.downgrade();
        let show_toast: Rc<dyn Fn(&adw::Toast)> = Rc::new(move |toast| {
            if let Some(overlay) = overlay.upgrade() {
                overlay.add_toast(toast.clone());
            }
        });
        let weak = Rc::downgrade(self);
        let (page, heads) = book_page::build(
            self.page_callbacks(),
            move |action| {
                if let Some(state) = weak.upgrade() {
                    state.banner_action(action);
                }
            },
            toast_text,
        );
        let editor = BookEditor::open(self.library.clone(), id, page, heads)?;

        let title = editor.session().borrow().manifest().book.title.clone();
        editor.page().project.set_book_title(&title);
        self.contribute_to_hosts(&editor.page().hosts);
        let shell = BookShell::install(
            &editor,
            &window,
            &self.app,
            self.library.clone(),
            Rc::clone(&self.page_format),
            self.memory.clone(),
            show_toast,
        );
        editor.page().project.header_start().prepend(&self.back);
        self.stack
            .add_named(editor.page().project.widget(), Some("manuscript"));
        self.stack.set_visible_child_name("manuscript");
        shell.navigation().restore_remembered();
        editor.page().area.grab_focus();
        *self.shell.borrow_mut() = Some(shell);
        *self.current.borrow_mut() = Some(editor);
        Ok(())
    }

    /// Fills the hosts of a book that has just opened: the enabled modules install
    /// their contributions, and the Preferences entry joins the `app` section of
    /// the main menu (FR-18, FR-21).
    ///
    /// A fault never stops the book from opening: a module that fails is removed
    /// again and logged by [`FeatureState::contribute`], and a refused Preferences
    /// entry is logged here. The entry belongs to the shell and is never a field of
    /// the page, so closing the book takes it down with the hosts.
    fn contribute_to_hosts(&self, hosts: &BookHosts) {
        // The fault is already logged by the call; the book opens without that module.
        let _ = self.features.contribute(hosts);
        let entry = table_entry(SHORTCUTS, "win.preferences", 0, false);
        if let Err(fault) = hosts.register("main-menu.app", HostItem::Menu(entry)) {
            glib::g_warning!(
                "stesura",
                "the Preferences entry could not join the main menu: {fault:?}"
            );
        }
    }

    /// The window's Back to Library: ends the open book once its text is
    /// durable, then shows the shelf. A second request during the wait is ignored.
    pub(super) fn return_to_library(self: &Rc<Self>) {
        if self.closing.get() {
            return;
        }
        self.close_book(|state| state.show_shelf());
    }

    /// Shows the shelf with its rows up to date and the focus on its entry.
    pub(super) fn show_shelf(self: &Rc<Self>) {
        self.refresh_library();
        self.stack.set_visible_child_name("library");
        self.shelf.entry.grab_focus();
    }

    /// Ends the open book, then runs `next`; with no book open it runs at once.
    ///
    /// The book goes only when its text is durable: the flush pump is asked to
    /// reach `Clean` within [`CLOSE_BUDGET`], the editor is closed, and then the
    /// page is taken down. A failed or timed-out wait, or a close that the
    /// session refuses, keeps the book and the window open and asks the author
    /// (FR-68); only 'Close Without Saving' drops the editor and runs `next`.
    pub(super) fn close_book(self: &Rc<Self>, next: impl FnOnce(&Rc<Workspace>) + 'static) {
        let open = self.current.borrow().clone();
        let Some(editor) = open else {
            next(self);
            return;
        };
        // The position is remembered before the page goes, whatever the answer,
        // and a title that is still being typed goes to the book first.
        let tools = self
            .shell
            .borrow()
            .as_ref()
            .map(|shell| (shell.structure().clone(), shell.navigation().clone()));
        if let Some((structure, navigation)) = tools {
            structure.commit_fields();
            navigation.leave_book();
        }
        self.closing.set(true);
        let weak = Rc::downgrade(self);
        let pump = editor.pump().clone();
        pump.wait_clean(CLOSE_BUDGET, move |outcome| {
            let Some(state) = weak.upgrade() else {
                return;
            };
            state.closing.set(false);
            let durable = match close_guard::decide(&outcome) {
                CloseDecision::Proceed => editor.clone().close().is_ok(),
                CloseDecision::AskDiscard => false,
            };
            if durable {
                state.drop_book();
                next(&state);
                return;
            }
            state.ask_discard(Box::new(next));
        });
    }

    /// Asks whether to close with text that is not saved. Cancel leaves
    /// everything as it is; 'Close Without Saving' drops the book and runs `next`.
    fn ask_discard(self: &Rc<Self>, next: Next) {
        let Some(window) = self.window.upgrade() else {
            return;
        };
        let waiting = Cell::new(Some(next));
        let weak = Rc::downgrade(self);
        close_guard::present_discard_dialog(&window, move || {
            let Some(state) = weak.upgrade() else {
                return;
            };
            state.drop_book();
            if let Some(next) = waiting.take() {
                next(&state);
            }
        });
    }

    /// Takes the open book down without flushing: its actions leave the window,
    /// its page leaves the stack and the editor drops with its session.
    fn drop_book(&self) {
        let editor = self.current.borrow_mut().take();
        let shell = self.shell.borrow_mut().take();
        if let (Some(shell), Some(window)) = (&shell, self.window.upgrade()) {
            shell.uninstall(&window, &self.app);
        }
        if let Some(editor) = &editor {
            editor.page().project.header_start().remove(&self.back);
            self.stack.remove(editor.page().project.widget());
        }
    }

    /// The chapter actions of the open book, if one is open.
    fn chapter_actions(&self) -> Option<Rc<ChapterActions>> {
        self.shell
            .borrow()
            .as_ref()
            .map(|shell| shell.chapter_actions().clone())
    }

    /// What the BOOK pane asks of the workspace. The closures hold it weakly.
    fn page_callbacks(self: &Rc<Self>) -> Callbacks {
        let on_activate = Rc::downgrade(self);
        let on_move = Rc::downgrade(self);
        let on_note = Rc::downgrade(self);
        let on_new_chapter = Rc::downgrade(self);
        Callbacks {
            on_activate: Box::new(move |chapter| {
                let navigation = on_activate.upgrade().and_then(|state| {
                    state
                        .shell
                        .borrow()
                        .as_ref()
                        .map(|shell| shell.navigation().clone())
                });
                if let Some(navigation) = navigation {
                    navigation.jump_to_chapter(chapter);
                }
            }),
            on_move: Box::new(move |chapter, destination| {
                let actions = on_move.upgrade().and_then(|state| state.chapter_actions());
                if let Some(actions) = actions {
                    actions.dispatch(ChapterCommand::MoveTo {
                        chapter,
                        destination,
                    });
                }
            }),
            on_note: Box::new(move |chapter, place| {
                let notes = on_note.upgrade().and_then(|state| {
                    let shell = state.shell.borrow();
                    shell.as_ref().map(|shell| shell.notes().clone())
                });
                if let Some(notes) = notes {
                    notes.edit_outline(chapter, place);
                }
            }),
            on_new_chapter: Box::new(move || {
                let actions = on_new_chapter
                    .upgrade()
                    .and_then(|state| state.chapter_actions());
                if let Some(actions) = actions {
                    actions.dispatch(ChapterCommand::Add(ChapterKind::Chapter));
                }
            }),
        }
    }
}
