//! What a module may do to the open book (MOD-02).
//!
//! A writing aid with commands of its own asks for them here and never reaches the
//! session, the renderer or another module. Every command goes the way of those of the
//! shell: the session decides, one step of Undo each, and the page follows.

#[cfg(feature = "screenplay")]
mod script;

use std::rc::{Rc, Weak};

use gtk::glib;
use gtk::prelude::*;
use stesura_core::editing_session::{
    BlockLook, EditOutcome, EditingSession, FormatRequest, StructuralRequest,
};
#[cfg(feature = "poetry")]
use stesura_core::manuscript::BlockLayout;
use stesura_core::manuscript::{Alignment, Position};
use stesura_core::Result;

use super::book_editor::BookEditor;
use super::typed_character::{self, TypedCharacter};
use super::undo_toast::UndoToast;
use super::{edit_actions, error_text, failure_text, format_tags, page_place, step_render};

/// The commands of one open book. It holds the book weakly: after the book is closed
/// every command does nothing.
#[derive(Clone)]
pub(super) struct BookCommands {
    editor: Weak<BookEditor>,
    undo_toast: Rc<UndoToast>,
}

impl BookCommands {
    /// `undo_toast` is the one Undo toast of the book.
    pub(super) fn new(editor: &Rc<BookEditor>, undo_toast: Rc<UndoToast>) -> Self {
        Self {
            editor: Rc::downgrade(editor),
            undo_toast,
        }
    }

    /// Runs `edit` at the caret and shows its outcome; `false` when it changed nothing.
    /// A refusal is told as a toast.
    #[cfg_attr(
        not(any(feature = "litrpg", feature = "poetry")),
        allow(dead_code, reason = "only modules ask for it")
    )]
    pub(super) fn edit(
        &self,
        edit: impl FnOnce(&mut EditingSession, Position) -> Result<EditOutcome>,
    ) -> bool {
        let Some(editor) = self.editor.upgrade() else {
            return false;
        };
        let Some(caret) = page_place::caret(&editor) else {
            return false;
        };
        // The borrow ends with the statement, before the page is written.
        let outcome = edit(&mut editor.session().borrow_mut(), caret);
        match outcome {
            Ok(outcome) => match step_render::step_of(outcome) {
                Some(step) => {
                    step_render::present_behind(&editor, &step);
                    true
                }
                None => false,
            },
            Err(error) => {
                (editor.page().toast)(&error_text::message(&error));
                false
            }
        }
    }

    /// Gives the paragraphs of the selection, or that of the caret, the look `look`.
    #[cfg_attr(
        not(feature = "litrpg"),
        allow(dead_code, reason = "only the LitRPG boxes ask for it")
    )]
    pub(super) fn set_look(&self, look: BlockLook) {
        if let Some(editor) = self.editor.upgrade() {
            edit_actions::format_selection(&editor, |start, end| {
                Some(FormatRequest::SetLook { start, end, look })
            });
        }
    }

    /// Makes the paragraphs of the selection, or that of the caret, stand as `alignment`.
    #[cfg_attr(
        not(feature = "alignment-fonts"),
        allow(dead_code, reason = "only the alignment module asks for it")
    )]
    pub(super) fn align_paragraphs(&self, alignment: Alignment) {
        if let Some(editor) = self.editor.upgrade() {
            edit_actions::format_selection(&editor, |start, end| {
                Some(FormatRequest::Align {
                    start,
                    end,
                    alignment,
                })
            });
        }
    }

    /// Makes the prose of the whole book stand as `alignment`, and offers Undo in a
    /// toast that says `done`.
    #[cfg_attr(
        not(feature = "alignment-fonts"),
        allow(dead_code, reason = "only the alignment module asks for it")
    )]
    pub(super) fn align_prose(&self, alignment: Alignment, done: &str) {
        let Some(editor) = self.editor.upgrade() else {
            return;
        };
        let Some(caret) = page_place::caret(&editor) else {
            return;
        };
        self.undo_toast.dismiss();
        let request = StructuralRequest::Align { caret, alignment };
        // The borrow ends with the statement, before the page is written.
        let result = editor.session().borrow_mut().execute(request);
        match result {
            Ok(Some(step)) => {
                step_render::present_behind(&editor, &step);
                self.undo_toast.offer(&editor.view().buffer(), done);
            }
            Ok(None) => {}
            Err(error) => {
                (editor.page().toast)(&failure_text::session_error(&error));
                editor.verify_full();
                editor.refresh_chrome();
            }
        }
    }

    /// Where the paragraph of the caret stands; `None` in verse, in a box and at a
    /// scene break.
    #[cfg_attr(
        not(feature = "alignment-fonts"),
        allow(dead_code, reason = "only the alignment module asks for it")
    )]
    pub(super) fn paragraph_alignment(&self) -> Option<Alignment> {
        let editor = self.editor.upgrade()?;
        let buffer = editor.view().buffer();
        let caret = buffer.iter_at_offset(buffer.cursor_position());
        if !(caret.is_end() && caret.starts_line()) {
            return format_tags::alignment_at(&caret);
        }
        // An empty last paragraph has no character that could show it.
        let place = page_place::caret(&editor)?;
        let session = editor.session().try_borrow().ok()?;
        let layout = session.manuscript().chapter_layout(place.chapter).ok()?;
        Some(layout.prose_setting(layout.blocks.last()?)?.alignment)
    }

    /// Where the prose of the book stands; `None` while a call holds the book.
    #[cfg_attr(
        not(feature = "alignment-fonts"),
        allow(dead_code, reason = "only the alignment module asks for it")
    )]
    pub(super) fn prose_alignment(&self) -> Option<Alignment> {
        let editor = self.editor.upgrade()?;
        let session = editor.session().try_borrow().ok()?;
        Some(session.manuscript().alignment())
    }

    /// The line of the caret and its place in its chapter; `None` while a call holds the
    /// book.
    #[cfg(feature = "poetry")]
    pub(super) fn caret_line(&self) -> Option<(BlockLayout, usize)> {
        let editor = self.editor.upgrade()?;
        let place = page_place::caret(&editor)?;
        let session = editor.session().try_borrow().ok()?;
        let layout = session.manuscript().chapter_layout(place.chapter).ok()?;
        // The lines are in order and one separator apart.
        let mut lines = layout.blocks.into_iter();
        let line = lines.find(|line| place.offset <= line.range.end)?;
        Some((line, place.offset))
    }

    /// Whether the caret is in a line of a LitRPG box, as the page shows it now.
    #[cfg_attr(
        not(feature = "litrpg"),
        allow(dead_code, reason = "only the LitRPG boxes ask for it")
    )]
    pub(super) fn is_in_box(&self) -> bool {
        let editor = self.editor.upgrade();
        editor.is_some_and(|editor| {
            let view = editor.view();
            let buffer = view.buffer();
            view.is_in_box(&buffer.iter_at_offset(buffer.cursor_position()))
        })
    }

    /// Where each chapter starts in the text of the page, in order.
    #[cfg_attr(
        not(feature = "vim-keys"),
        allow(dead_code, reason = "only the Vim keys move by chapter")
    )]
    pub(super) fn chapter_starts(&self) -> Vec<usize> {
        let Some(editor) = self.editor.upgrade() else {
            return Vec::new();
        };
        let registry = editor.registry().borrow();
        let spans = registry.tally().spans();
        spans.chapters().map(|(_, span)| span.start).collect()
    }

    /// Whether the Manuscript is the view on screen.
    #[cfg_attr(
        not(any(feature = "alignment-fonts", feature = "litrpg", feature = "poetry")),
        allow(dead_code, reason = "only modules ask for it")
    )]
    pub(super) fn shows_manuscript(&self) -> bool {
        let editor = self.editor.upgrade();
        editor.is_some_and(|editor| editor.shows_manuscript())
    }

    /// Calls `listener` when what the page shows of the book may have changed, for as
    /// long as `owner` lives.
    #[cfg_attr(
        not(any(feature = "alignment-fonts", feature = "litrpg", feature = "poetry")),
        allow(dead_code, reason = "only modules ask for it")
    )]
    pub(super) fn connect_refreshed<T: 'static>(
        &self,
        owner: &Rc<T>,
        listener: impl Fn(&T) + 'static,
    ) {
        let Some(editor) = self.editor.upgrade() else {
            return;
        };
        let listener = Rc::new(listener);
        let follow = |owner: Weak<T>, listener: Rc<dyn Fn(&T)>| {
            move || {
                if let Some(owner) = owner.upgrade() {
                    listener(&owner);
                }
            }
        };
        let weak = Rc::downgrade(owner);
        editor.connect_chrome_refreshed(follow(weak.clone(), listener.clone()));
        editor.connect_caret_moved(follow(weak.clone(), listener.clone()));
        let shown = follow(weak, listener);
        let views = editor.page().hosts.views.stack();
        views.connect_visible_child_name_notify(move |_| {
            // The view on screen is the new one only when the signal has ended.
            glib::idle_add_local_once(shown.clone());
        });
    }

    /// Runs `then` right after the author typed a character that `asks`, for as long as
    /// the answer lives; see [`typed_character::connect`].
    #[cfg_attr(
        not(feature = "litrpg"),
        allow(dead_code, reason = "only the LitRPG boxes ask for it")
    )]
    pub(super) fn connect_typed(
        &self,
        asks: impl Fn(Option<char>, char) -> bool + 'static,
        then: impl Fn(&Self) + 'static,
    ) -> Option<TypedCharacter> {
        let editor = self.editor.upgrade()?;
        let commands = self.clone();
        Some(typed_character::connect(&editor, asks, move |_| {
            then(&commands);
        }))
    }
}
