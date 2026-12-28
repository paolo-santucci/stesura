//! The commands that write the footnotes of the open book (NOT-03, NOT-05).
//!
//! `win.footnote` puts a footnote at the caret, or opens the one beside it;
//! `win.edit-footnote` opens a footnote by its number. Both are there only while a
//! module offers a widget to write in.
//!
//! Taking a footnote with words out of the text puts them in the Darlings, whether
//! the author asks for that or deletes the number as any other character; the second
//! works without the module too, so that no build loses words. A selection with more
//! than the number is deleted as text, which Undo gives back.

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use gettextrs::gettext;
use gtk::gio;
use gtk::prelude::*;
use stesura_core::manuscript::{Footnote, Position};

use super::book_editor::BookEditor;
use super::edit_actions::EditAction;
use super::footnote_face::{Answer, FootnoteEditor};
use super::undo_toast::UndoToast;
use super::window_actions::WindowActions;
use super::{before_input, cut_date, error_text, failure_text, page_place, step_render};

/// U+FFFC, which the buffer has in the place of each mark.
const MARK_CHARACTER: &str = "\u{FFFC}";

/// The place of the command in the context menu: after New Placeholder.
const MENU_PLACE: i32 = 1;

/// The footnote commands of one open book.
pub(super) struct FootnoteTools {
    editor: Weak<BookEditor>,
    window: gio::ActionMap,
    menu: gio::Menu,
    undo_toast: Rc<UndoToast>,
    /// The widget of the module, while one offers it.
    face: RefCell<Option<Rc<dyn FootnoteEditor>>>,
    actions: RefCell<WindowActions>,
}

impl FootnoteTools {
    /// Puts the commands on `window` and in `menu`, the entries of the context
    /// menu for what is at the caret, while a module offers what they need.
    ///
    /// Call it before the edit bridge is connected: a deletion that belongs to the
    /// Darlings must not reach the session as one of text. `cutting` is true while a
    /// cut takes its text away, which is then on the clipboard.
    pub(super) fn install(
        editor: &Rc<BookEditor>,
        window: &impl IsA<gio::ActionMap>,
        menu: &gio::Menu,
        undo_toast: Rc<UndoToast>,
        cutting: Rc<Cell<bool>>,
    ) -> Rc<Self> {
        let this = Rc::new(Self {
            editor: Rc::downgrade(editor),
            window: window.clone().upcast(),
            menu: menu.clone(),
            undo_toast,
            face: RefCell::default(),
            actions: RefCell::default(),
        });
        let weak = Rc::downgrade(&this);
        editor
            .view()
            .buffer()
            .connect_delete_range(move |buffer, start, end| {
                let Some(this) = weak.upgrade().filter(|_| !cutting.get()) else {
                    return;
                };
                if this.takes_deletion(start, end) {
                    buffer.stop_signal_emission_by_name("delete-range");
                }
            });
        let weak = Rc::downgrade(&this);
        editor.page().area.connect_scrolled(move || {
            let Some((this, editor)) = weak
                .upgrade()
                .and_then(|this| Some((this.clone(), this.editor.upgrade()?)))
            else {
                return;
            };
            let face = this.face.borrow().clone();
            if let Some(face) = face {
                face.point_to(&page_place::before_caret(&editor));
            }
        });
        let weak = Rc::downgrade(&this);
        editor.page().hosts.footnotes.connect_offers(move || {
            if let Some(this) = weak.upgrade() {
                this.follow_offers();
            }
        });
        this.follow_offers();
        this
    }

    /// Takes the widget of the module, or lets it go with the commands.
    fn follow_offers(self: &Rc<Self>) {
        let Some(editor) = self.editor.upgrade() else {
            return;
        };
        let offer = editor.page().hosts.footnotes.items().into_iter().next();
        // A screenplay has no footnotes.
        let offer = offer.filter(|_| !editor.session().borrow().manuscript().is_screenplay());
        let had = self.face.borrow().is_some();
        if had {
            self.actions.take().remove_from(&self.window);
            self.menu.remove(MENU_PLACE);
        }
        let face = offer.map(|offer| (offer.build)(&editor.page().area));
        let has = face.is_some();
        // The borrow ends before the widget that was there goes.
        let gone = self.face.replace(face);
        drop(gone);
        if has {
            self.actions.replace(self.add_actions(&editor));
            let label = gettext("New Footnote");
            self.menu
                .insert(MENU_PLACE, Some(&label), Some("win.footnote"));
        }
    }

    fn add_actions(self: &Rc<Self>, editor: &BookEditor) -> WindowActions {
        let mut actions = WindowActions::default();
        let weak = Rc::downgrade(self);
        let insert = actions.add(&self.window, "footnote", move || {
            if let Some(this) = weak.upgrade() {
                this.insert_or_open();
            }
        });
        let edit = gio::SimpleAction::new("edit-footnote", Some(gtk::glib::VariantTy::UINT32));
        let weak = Rc::downgrade(self);
        edit.connect_activate(move |_, target| {
            let number = target.and_then(|value| value.get::<u32>());
            let number = number.and_then(|number| usize::try_from(number).ok());
            if let (Some(this), Some(number)) = (weak.upgrade(), number) {
                this.open(|footnote| footnote.number == number, false);
            }
        });
        actions.keep(&self.window, edit);
        // The caret is out of sight while another view is shown.
        let views = editor.page().hosts.views.stack();
        views
            .bind_property("visible-child-name", &insert, "enabled")
            .transform_to(|_, name: Option<String>| {
                Some(name.as_deref() == Some(super::hosts::slots::MANUSCRIPT_VIEW))
            })
            .sync_create()
            .build();
        actions
    }

    /// Removes the actions from the window.
    pub(super) fn uninstall(&self) {
        self.actions.take().remove_from(&self.window);
    }

    /// Offers `action` to a footnote that is being written.
    pub(super) fn take(&self, action: EditAction) -> bool {
        let face = self.face.borrow().clone();
        face.is_some_and(|face| face.take(action))
    }

    /// The widget of the module, for the smoke.
    pub(super) fn face(&self) -> Option<Rc<dyn FootnoteEditor>> {
        self.face.borrow().clone()
    }

    /// Opens the footnote beside the caret, or makes one there: at the end of the
    /// selection, so that no text is replaced.
    fn insert_or_open(self: &Rc<Self>) {
        let Some(editor) = self.editor.upgrade() else {
            return;
        };
        let selected = page_place::selection(&editor);
        let Some(caret) = selected
            .map(|(_, end)| end)
            .or_else(|| page_place::caret(&editor))
        else {
            return;
        };
        if selected.is_none() && self.open(|footnote| is_beside(footnote.at, caret), false) {
            return;
        }
        self.undo_toast.dismiss();
        let inserted = editor.session().borrow_mut().insert_footnote(caret);
        match inserted {
            Ok(outcome) => {
                step_render::present_edit(&editor, outcome);
                self.open(|footnote| footnote.at == caret, true);
            }
            Err(error) => (editor.page().toast)(&error_text::message(&error)),
        }
    }

    /// Goes to the first footnote that is `wanted` and opens it; `false` when there is
    /// none. A `fresh` one was made for this.
    fn open(self: &Rc<Self>, wanted: impl Fn(&Footnote) -> bool, fresh: bool) -> bool {
        let (Some(editor), Some(face)) = (self.editor.upgrade(), self.face()) else {
            return false;
        };
        let found = {
            let session = editor.session().borrow();
            session.manuscript().footnotes().into_iter().find(wanted)
        };
        let Some(footnote) = found else {
            return false;
        };
        page_place::go_to(&editor, after(footnote.at));
        let place = page_place::before_caret(&editor);
        let weak = Rc::downgrade(self);
        let Footnote { number, at, words } = footnote;
        let had_words = !words.is_blank();
        let done = move |answer| {
            if let Some(this) = weak.upgrade() {
                this.answered(at, answer, had_words, fresh);
            }
        };
        face.open(&place, number, &words, Box::new(done));
        true
    }

    /// The widget closed: writes what the author left in it. The caret is after the
    /// number, where the sentence goes on.
    fn answered(&self, at: Position, answer: Answer, had_words: bool, fresh: bool) {
        let Some(editor) = self.editor.upgrade() else {
            return;
        };
        self.undo_toast.dismiss();
        match answer {
            Answer::Words(words) if !words.is_blank() => {
                let result = editor.session().borrow_mut().set_footnote(at, &words);
                match result {
                    Ok(outcome) => {
                        step_render::present_edit(&editor, outcome);
                    }
                    Err(error) => (editor.page().toast)(&error_text::message(&error)),
                }
            }
            // Nothing was written: the book is as it was before the command.
            _ if fresh && !had_words => {
                let undone = editor.session().borrow_mut().undo();
                match undone {
                    Ok(Some(step)) => step_render::present(&editor, &step),
                    Ok(None) => {}
                    Err(error) => (editor.page().toast)(&failure_text::session_error(&error)),
                }
            }
            _ => self.remove(&editor, at),
        }
        editor.page().hosts.views.focus_visible();
    }

    /// Takes the footnote at `at` out of the text, with its words in the Darlings.
    fn remove(&self, editor: &Rc<BookEditor>, at: Position) {
        self.undo_toast.dismiss();
        let (had_words, result) = {
            let mut session = editor.session().borrow_mut();
            let footnote = session.manuscript().footnote_at(at);
            let had_words = footnote.is_some_and(|own| !own.words.is_blank());
            (had_words, session.remove_footnote(at, cut_date::today()))
        };
        match result {
            Ok(outcome) => {
                if step_render::present_edit(editor, outcome) && had_words {
                    self.undo_toast.offer(
                        &editor.view().buffer(),
                        &gettext("Footnote removed: its words are in Darlings"),
                    );
                }
            }
            Err(error) => (editor.page().toast)(&error_text::message(&error)),
        }
    }

    /// Whether the deletion from `start` to `end` is that of one footnote with words,
    /// which this then does in place of the buffer, once its signal ended.
    fn takes_deletion(self: &Rc<Self>, start: &gtk::TextIter, end: &gtk::TextIter) -> bool {
        let Some(editor) = self.editor.upgrade() else {
            return false;
        };
        let is_one_mark = end.offset() - start.offset() == 1
            && start.buffer().slice(start, end, true) == MARK_CHARACTER;
        if editor.applying().get() || !is_one_mark {
            return false;
        }
        let (Some(at), Some(anchor)) = (
            page_place::position(&editor, start.offset()),
            start.child_anchor(),
        ) else {
            return false;
        };
        let has_words = {
            let session = editor.session().borrow();
            let footnote = session.manuscript().footnote_at(at);
            footnote.is_some_and(|own| !own.words.is_blank())
        };
        if !has_words {
            return false;
        }
        let this = self.clone();
        before_input::run(move || {
            // Letters typed over a selected number are in the text by now: the mark
            // knows where it is.
            if anchor.is_deleted() {
                return;
            }
            let offset = editor
                .view()
                .buffer()
                .iter_at_child_anchor(&anchor)
                .offset();
            if let Some(at) = page_place::position(&editor, offset) {
                this.remove(&editor, at);
            }
        });
        true
    }
}

/// The place after the footnote at `at`.
fn after(at: Position) -> Position {
    Position {
        offset: at.offset + 1,
        ..at
    }
}

/// Whether the footnote at `at` starts or ends at `caret`.
fn is_beside(at: Position, caret: Position) -> bool {
    caret == at || caret == after(at)
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    #[test]
    fn a_footnote_is_beside_the_caret_on_either_side_and_in_its_chapter() {
        let place = |chapter, offset| Position {
            chapter: Uuid::from_u128(chapter),
            offset,
        };
        let at = place(1, 4);
        assert!(is_beside(at, place(1, 4)));
        assert!(is_beside(at, place(1, 5)));
        assert!(!is_beside(at, place(1, 3)));
        assert!(!is_beside(at, place(1, 6)));
        assert!(!is_beside(at, place(2, 4)));
    }
}
