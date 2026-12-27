//! The sketches of the open book on its page (OUT-08): which ones stand there and
//! how the author closes one.
//!
//! The book says which ([`Manuscript::page_sketches`]): those the author wrote
//! before the text and has not closed. Closing one is a step of the Undo history
//! and leaves the sketch in the Structure view and in the MARGIN pane.
//!
//! [`Manuscript::page_sketches`]: stesura_core::manuscript::Manuscript::page_sketches
//!
//! The layouts of a module draw the sketches on their own pages and close them
//! through [`SketchPage::close`].

use std::cell::Cell;
use std::rc::{Rc, Weak};

use gtk::gio;
use gtk::prelude::*;
use stesura_core::editing_session::SessionError;
use stesura_core::manuscript::{PageSketch, Position, SectionId};

use super::book_editor::BookEditor;
use super::page_stand_in::{stand_ins, NoteKey, NoteLook};
use super::sketch_notes::{PageNote, SketchNotes};
use super::undo_toast::UndoToast;
use super::window_actions::WindowActions;
use super::{chapter_label, page_place, structure_writes};

/// The sketches on the page of one open book.
pub(super) struct SketchPage {
    editor: Weak<BookEditor>,
    undo_toast: Rc<UndoToast>,
    notes: SketchNotes,
    /// The section of the caret, while its sketch is on the page.
    at_caret: Cell<Option<SectionId>>,
    dismiss: gio::SimpleAction,
    actions: WindowActions,
}

impl SketchPage {
    /// Puts the sketches on the page and adds the action that closes one to `map`.
    pub(super) fn install(
        editor: &Rc<BookEditor>,
        map: &impl IsA<gio::ActionMap>,
        undo_toast: Rc<UndoToast>,
    ) -> Rc<Self> {
        let this = Rc::new_cyclic(|weak: &Weak<Self>| {
            let of_button = weak.clone();
            let notes = SketchNotes::new(editor.view(), move |section| {
                if let Some(this) = of_button.upgrade() {
                    this.close(section);
                }
            });
            let mut actions = WindowActions::default();
            let of_action = weak.clone();
            let dismiss = actions.add(map, "dismiss-sketch", move || {
                let Some(this) = of_action.upgrade() else {
                    return;
                };
                if let Some(section) = this.at_caret.get() {
                    this.close(section);
                }
            });
            Self {
                editor: Rc::downgrade(editor),
                undo_toast,
                notes,
                at_caret: Cell::new(None),
                dismiss,
                actions,
            }
        });
        let on = |weak: Weak<Self>, run: fn(&Self)| {
            move || {
                if let Some(this) = weak.upgrade() {
                    run(&this);
                }
            }
        };
        editor.connect_chrome_refreshed(on(Rc::downgrade(&this), |this| {
            this.refresh();
        }));
        editor.connect_caret_moved(on(Rc::downgrade(&this), Self::follow_caret));
        let view = editor.view();
        view.connect_layout_changed(on(Rc::downgrade(&this), |this| this.notes.place()));
        let weak = Rc::downgrade(&this);
        view.connect_preedit_changed(move |view, preedit| {
            if let Some(this) = weak.upgrade() {
                let caret = view.buffer().cursor_position();
                this.notes.set_composing(caret, !preedit.is_empty());
            }
        });
        let follow_view = on(Rc::downgrade(&this), Self::follow_caret);
        let views = editor.page().hosts.views.stack();
        views.connect_visible_child_name_notify(move |_| follow_view());
        this.refresh();
        this
    }

    pub(super) fn uninstall(&self, map: &impl IsA<gio::ActionMap>) {
        self.actions.remove_from(map);
    }

    /// Reads the sketches of the book and shows those that changed.
    fn refresh(&self) {
        let Some(editor) = self.editor.upgrade() else {
            return;
        };
        let notes = notes_of(&editor);
        if notes != self.notes.notes() {
            self.notes.show(notes);
            self.notes.place();
        }
        self.follow_caret();
    }

    /// Offers to close the sketch of the section the author is in.
    fn follow_caret(&self) {
        let Some(editor) = self.editor.upgrade() else {
            return;
        };
        let section = section_at_caret(&editor).filter(|section| {
            let notes = self.notes.notes();
            notes
                .iter()
                .any(|note| note.key == NoteKey::Section(*section))
        });
        self.at_caret.set(section);
        self.dismiss
            .set_enabled(section.is_some() && editor.shows_manuscript());
    }

    /// Takes the sketch of `section` off the page, as one step that Undo reverts.
    pub(super) fn close(&self, section: SectionId) {
        let Some(editor) = self.editor.upgrade() else {
            return;
        };
        self.undo_toast.dismiss();
        let result = editor.session().borrow_mut().dismiss_sketch(section);
        match result {
            Ok(()) => {
                editor.pump().rearm();
                editor.refresh_chrome();
            }
            Err(error) => structure_writes::show_failure(&editor, &SessionError::Rejected(error)),
        }
    }

    /// Each sketch on the page as its text, its area and its button, for the smoke.
    pub(super) fn shown(&self) -> Vec<(String, gtk::Box, gtk::Button)> {
        self.notes.shown()
    }
}

/// The section of the caret, if it has an identity: one with a sketch has.
fn section_at_caret(editor: &BookEditor) -> Option<SectionId> {
    let caret = page_place::caret(editor)?;
    let session = editor.session().borrow();
    let chapter = session.manuscript().outline_of(caret.chapter)?;
    chapter.section_at(caret.offset)?.id
}

/// The sketches that stand on the page and the words in the place of an empty one,
/// with their places in the buffer. A place the registry does not know, in the
/// middle of an edit, leaves its sketch out.
fn notes_of(editor: &BookEditor) -> Vec<PageNote> {
    let session = editor.session().borrow();
    let manuscript = session.manuscript();
    let sketches = manuscript.page_sketches();
    let registry = editor.registry().borrow();
    let spans = registry.tally().spans();
    let chapters = manuscript.chapters();
    let note = |sketch: PageSketch| {
        let mut ids = chapters.iter().map(|chapter| chapter.id());
        let chapter = ids.position(|id| id == sketch.chapter)?;
        let end = spans.offset(Position {
            chapter: sketch.chapter,
            offset: sketch.end,
        });
        let outline = manuscript.outline_of(sketch.chapter)?;
        let (role, index) = (outline.role, outline.section_at(sketch.start)?.ordinal);
        Some(PageNote {
            key: NoteKey::Section(sketch.section),
            look: NoteLook::Sketch,
            chapter,
            end: i32::try_from(end.ok()?).ok()?,
            is_blank: sketch.is_blank,
            ends_chapter: manuscript.chapter_len(sketch.chapter).ok()? == sketch.end,
            text: sketch.text,
            name: chapter_label::sketch_name(&chapter_label::section_name(role, index)),
        })
    };
    let mut notes: Vec<PageNote> = sketches.into_iter().filter_map(note).collect();
    notes.extend(stand_ins(manuscript).into_iter().filter_map(|own| {
        let chapter = chapters.iter().position(|page| page.id() == own.page)?;
        let place = spans.span(own.page)?;
        Some(PageNote {
            key: NoteKey::Page(own.page),
            look: own.look,
            chapter,
            end: i32::try_from(place.start).ok()?,
            is_blank: true,
            ends_chapter: true,
            text: own.text,
            name: own.name,
        })
    }));
    // In reading order.
    notes.sort_by_key(|note| note.end);
    notes
}
