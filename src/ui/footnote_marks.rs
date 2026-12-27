//! The footnotes of the open book on its continuous page (NOT-03): the number in
//! the text and the list under the last line of each chapter.
//!
//! They are content, so they show whether or not the module that writes them is on.
//! A number is a control for `win.edit-footnote`; without the module the window has
//! no such action, and the control does nothing.
//!
//! The renderer puts a mark without a number in the text, because it knows one
//! chapter and the numbers go through the book. Each refresh of the chrome gives
//! every mark its number before the page is drawn again.

use std::cell::RefCell;
use std::rc::{Rc, Weak};

use gettextrs::gettext;
use gtk::prelude::*;
use stesura_core::manuscript::{Footnote, FootnoteIndex};

use super::book_editor::BookEditor;
use super::footnote_list::{ChapterNotes, FootnoteList};

/// The action that opens a footnote by its number.
pub(super) const EDIT_ACTION: &str = "win.edit-footnote";

/// The target of [`EDIT_ACTION`] for footnote `number`.
pub(super) fn target(number: usize) -> gtk::glib::Variant {
    u32::try_from(number).unwrap_or(u32::MAX).to_variant()
}

/// The mark of a footnote in the text, still without a number. A click or Enter opens it.
pub(super) fn mark() -> gtk::Button {
    let mark = gtk::Button::builder()
        .label("")
        .can_shrink(false)
        .action_name(EDIT_ACTION)
        .action_target(&target(0))
        .build();
    mark.add_css_class("page-footnote");
    mark
}

/// The footnotes on the page of one open book.
pub(super) struct FootnoteMarks {
    editor: Weak<BookEditor>,
    index: RefCell<FootnoteIndex>,
    list: FootnoteList,
}

impl FootnoteMarks {
    /// Shows the footnotes and keeps them up to date.
    pub(super) fn install(editor: &Rc<BookEditor>) -> Rc<Self> {
        let this = Rc::new(Self {
            editor: Rc::downgrade(editor),
            index: RefCell::default(),
            list: FootnoteList::new(editor.view()),
        });
        let weak = Rc::downgrade(&this);
        editor.connect_chrome_refreshed(move || {
            if let Some(this) = weak.upgrade() {
                this.refresh();
            }
        });
        let weak = Rc::downgrade(&this);
        editor.view().connect_layout_changed(move || {
            if let Some(this) = weak.upgrade() {
                this.list.place();
            }
        });
        this.refresh();
        this
    }

    fn refresh(&self) {
        let Some(editor) = self.editor.upgrade() else {
            return;
        };
        let (footnotes, chapters) = {
            let session = editor.session().borrow();
            let manuscript = session.manuscript();
            let mut index = self.index.borrow_mut();
            index.follow(manuscript);
            let footnotes = index.footnotes();
            let mut rest = footnotes.iter().cloned().peekable();
            let mut chapters = Vec::new();
            for (place, chapter) in manuscript.chapters().iter().enumerate() {
                let mut own = Vec::new();
                while let Some(footnote) = rest.next_if(|next| next.at.chapter == chapter.id()) {
                    own.push((footnote.number, footnote.words));
                }
                if !own.is_empty() {
                    chapters.push(ChapterNotes {
                        chapter: place,
                        notes: own,
                    });
                }
            }
            (footnotes, chapters)
        };
        for footnote in &footnotes {
            number(&editor, footnote);
        }
        self.list.show(chapters);
    }

    /// The list under the chapters, for the smoke.
    pub(super) fn list(&self) -> &FootnoteList {
        &self.list
    }
}

/// Writes the number of `footnote` on its mark. A place the registry does not know,
/// in the middle of an edit, waits for the refresh that ends it.
fn number(editor: &BookEditor, footnote: &Footnote) {
    let offset = {
        let registry = editor.registry().borrow();
        registry.tally().spans().offset(footnote.at)
    };
    let Some(offset) = offset.ok().and_then(|offset| i32::try_from(offset).ok()) else {
        return;
    };
    let anchor = editor.view().buffer().iter_at_offset(offset).child_anchor();
    let widgets = anchor.map(|anchor| anchor.widgets()).unwrap_or_default();
    for mark in widgets
        .iter()
        .filter_map(|own| own.downcast_ref::<gtk::Button>())
    {
        let label = footnote.number.to_string();
        // A label that is set again starts a new layout of the text.
        if mark.label().as_deref() == Some(label.as_str()) {
            continue;
        }
        mark.set_label(&label);
        mark.set_action_target_value(Some(&target(footnote.number)));
        let name = gettext("Footnote {number}").replace("{number}", &label);
        mark.update_property(&[gtk::accessible::Property::Label(&name)]);
    }
}
