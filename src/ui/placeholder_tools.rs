//! Placeholders on the page and in the MARGIN pane (NOT-02, bible 6.3 and 6.7).
//!
//! Shift+Ctrl+X puts a mark at the caret and opens its popover; the same key
//! beside a mark, a click on it and Enter on it open the popover again. Ctrl+J
//! and Shift+Ctrl+J walk the marks of the whole book. The MARGIN section lists
//! those of the caret's chapter.
//!
//! The session is the owner of every mark: a command asks it for one edit, and
//! the page follows the answer through [`step_render`].

use std::cell::RefCell;
use std::rc::{Rc, Weak};

use adw::prelude::*;
use gettextrs::{gettext, pgettext};
use gtk::{gdk, gio, glib, pango};
use stesura_core::editing_session::{EditOutcome, EditingSession};
use stesura_core::manuscript::{Placeholder, PlaceholderId, Position};
use stesura_core::Result;
use uuid::Uuid;

use super::accelerators::SHORTCUTS;
use super::book_editor::BookEditor;
use super::go_to_place::GoToPlace;
use super::hosts::margin_host::MarginSection;
use super::hosts::slots::{order_of, MARGIN_ORDER};
use super::hosts::{HostItem, Owner};
use super::note_popover::{Answer, NotePopover};
use super::undo_toast::UndoToast;
use super::window_actions::WindowActions;
use super::{chapter_label, error_text, page_place, step_render, style};

/// The id of the MARGIN section.
const SECTION: &str = "placeholders";

/// The placeholder tools of one open book.
pub(super) struct PlaceholderTools {
    editor: Weak<BookEditor>,
    undo_toast: Rc<UndoToast>,
    popover: Rc<NotePopover>,
    list: gtk::ListBox,
    /// Shown in place of the list while the chapter has no marks.
    hint: gtk::Label,
    /// The marks the MARGIN section shows.
    shown: RefCell<Vec<Placeholder>>,
    actions: WindowActions,
}

/// The mark in `marks` that starts or ends at `caret`.
fn beside(marks: &[Placeholder], caret: Position) -> Option<&Placeholder> {
    marks.iter().find(|mark| {
        mark.at.chapter == caret.chapter
            && (mark.at.offset == caret.offset || mark.at.offset + 1 == caret.offset)
    })
}

/// The place just after a mark, where a visit leaves the caret.
fn after(mark: &Placeholder) -> Position {
    Position {
        chapter: mark.at.chapter,
        offset: mark.at.offset + 1,
    }
}

/// The mark before the caret, in the coordinates of `view`, moved to the nearest
/// edge while it is out of sight.
///
/// A visit to a mark scrolls the page over several frames, and the blank paper
/// of a new chapter is only measured in the next one, so the mark can still be
/// far below the window when its popover opens. GTK closes at once a popover
/// that points outside its parent, and the words typed next would go to the page.
fn visible_place(view: &gtk::TextView) -> gdk::Rectangle {
    let buffer = view.buffer();
    let mut at = buffer.iter_at_mark(&buffer.get_insert());
    at.backward_char();
    let area = view.iter_location(&at);
    let (x, y) = view.buffer_to_window_coords(gtk::TextWindowType::Widget, area.x(), area.y());
    let (width, height) = (area.width().max(1), area.height().max(1));
    gdk::Rectangle::new(
        x.min(view.width() - width).max(0),
        y.min(view.height() - height).max(0),
        width,
        height,
    )
}

impl PlaceholderTools {
    /// Adds the actions to `map` and the section to the MARGIN pane.
    pub(super) fn install(
        editor: &Rc<BookEditor>,
        map: &impl IsA<gio::ActionMap>,
        undo_toast: Rc<UndoToast>,
    ) -> Rc<Self> {
        let this = Rc::new_cyclic(|weak: &Weak<Self>| {
            let list = style::section_list();
            list.update_property(&[gtk::accessible::Property::Label(&heading())]);
            list.connect_row_activated({
                let weak = weak.clone();
                move |_, row| {
                    if let Some(this) = weak.upgrade() {
                        this.visit_row(row.index());
                    }
                }
            });
            Self {
                editor: Rc::downgrade(editor),
                undo_toast,
                popover: NotePopover::new(editor.view(), true),
                list,
                hint: hint(),
                shown: RefCell::new(Vec::new()),
                actions: Self::add_actions(weak, editor, map),
            }
        });
        let body = gtk::Box::new(gtk::Orientation::Vertical, 0);
        body.append(&this.list);
        body.append(&this.hint);
        let section = MarginSection {
            id: SECTION,
            owner: Owner::Shell,
            order: order_of(MARGIN_ORDER, SECTION),
            heading,
            widget: body.upcast(),
        };
        editor
            .page()
            .hosts
            .register("margin", HostItem::Margin(section))
            .expect("the placeholders section is registered once per book");

        let weak = Rc::downgrade(&this);
        editor.connect_chrome_refreshed(move || {
            if let Some(this) = weak.upgrade() {
                this.refresh_section();
            }
        });
        this.follow_page(editor.view().upcast_ref());
        this.fill_section();
        this.refresh_section();
        this
    }

    /// Keeps the open popover at its mark while the page scrolls to it.
    fn follow_page(self: &Rc<Self>, view: &gtk::TextView) {
        let Some(scroll) = view.vadjustment() else {
            return;
        };
        let (popover, view) = (Rc::downgrade(&self.popover), view.downgrade());
        scroll.connect_value_changed(move |_| {
            if let (Some(popover), Some(view)) = (popover.upgrade(), view.upgrade()) {
                popover.point_to(&visible_place(&view));
            }
        });
    }

    fn add_actions(
        weak: &Weak<Self>,
        editor: &BookEditor,
        map: &impl IsA<gio::ActionMap>,
    ) -> WindowActions {
        let run = |handler: fn(&Rc<Self>)| {
            let weak = weak.clone();
            move || {
                if let Some(this) = weak.upgrade() {
                    handler(&this);
                }
            }
        };
        let mut actions = WindowActions::default();
        let insert = actions.add(map, "placeholder", run(Self::insert_or_open));
        actions.add(map, "next-placeholder", run(|this| this.walk(true)));
        actions.add(map, "previous-placeholder", run(|this| this.walk(false)));

        // The target of a mark in the text is its identity.
        let edit = gio::SimpleAction::new("edit-placeholder", Some(glib::VariantTy::STRING));
        let weak = weak.clone();
        edit.connect_activate(move |_, target| {
            let id = target.and_then(|value| Uuid::parse_str(value.str()?).ok());
            if let (Some(this), Some(id)) = (weak.upgrade(), id) {
                this.open(PlaceholderId::from_uuid(id));
            }
        });
        actions.keep(map, edit);

        // The caret is out of sight while another view is shown.
        editor
            .page()
            .hosts
            .views
            .stack()
            .bind_property("visible-child-name", &insert, "enabled")
            .transform_to(|_, name: Option<String>| {
                Some(name.as_deref() == Some(super::hosts::slots::MANUSCRIPT_VIEW))
            })
            .sync_create()
            .build();
        actions
    }

    /// Removes the actions from `map`.
    pub(super) fn uninstall(&self, map: &impl IsA<gio::ActionMap>) {
        self.actions.remove_from(map);
    }

    /// The marks of the whole book, for Go to.
    pub(super) fn places(self: &Rc<Self>) -> Vec<GoToPlace> {
        let Some(editor) = self.editor.upgrade() else {
            return Vec::new();
        };
        let session = editor.session().borrow();
        let chapters = session.manuscript().chapters();
        let number = |id| chapters.iter().position(|chapter| chapter.id() == id);
        let marks = session.manuscript().placeholders().into_iter();
        marks
            .map(|mark| {
                let chapter = chapter_label::numbered(number(mark.at.chapter).unwrap_or(0) + 1);
                let weak = Rc::downgrade(self);
                let id = mark.id;
                GoToPlace {
                    title: title(&mark),
                    detail: pgettext("a place in the book", "Placeholder · {chapter}")
                        .replace("{chapter}", &chapter),
                    open: Rc::new(move || {
                        if let Some(this) = weak.upgrade() {
                            this.visit(id);
                        }
                    }),
                }
            })
            .collect()
    }

    /// The popover of the marks, for the smoke.
    pub(super) fn popover(&self) -> &NotePopover {
        &self.popover
    }

    /// Opens the mark beside the caret, or makes one there: at the end of the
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
        let near = {
            let session = editor.session().borrow();
            let marks = session.manuscript().chapter_placeholders(caret.chapter);
            beside(&marks, caret).map(|mark| mark.id)
        };
        if let (Some(id), None) = (near, selected) {
            self.open(id);
            return;
        }
        self.undo_toast.dismiss();
        let inserted = {
            let mut session = editor.session().borrow_mut();
            session.insert_placeholder(caret, "")
        };
        match inserted {
            Ok((id, outcome)) => {
                step_render::present_edit(&editor, outcome);
                self.open(id);
            }
            Err(error) => (editor.page().toast)(&error_text::message(&error)),
        }
    }

    /// The mark `id` as the book has it now.
    fn find(editor: &BookEditor, id: PlaceholderId) -> Option<Placeholder> {
        let session = editor.session().borrow();
        let mut marks = session.manuscript().placeholders().into_iter();
        marks.find(|mark| mark.id == id)
    }

    /// Goes to mark `id` and opens its popover.
    fn open(self: &Rc<Self>, id: PlaceholderId) {
        let Some(editor) = self.editor.upgrade() else {
            return;
        };
        let Some(mark) = Self::find(&editor, id) else {
            return;
        };
        page_place::go_to(&editor, after(&mark));
        let place = visible_place(editor.view().upcast_ref());
        let weak = Rc::downgrade(self);
        self.popover
            .open(&place, &gettext("Placeholder note"), &mark.reminder, {
                move |answer| {
                    if let Some(this) = weak.upgrade() {
                        this.answered(id, answer);
                    }
                }
            });
    }

    /// The popover closed: writes what the author left in it.
    fn answered(&self, id: PlaceholderId, answer: Answer) {
        let Some(editor) = self.editor.upgrade() else {
            return;
        };
        match answer {
            Answer::Text(text) => {
                self.edit(&editor, |session| session.set_reminder(id, &text));
            }
            Answer::Resolve => {
                if self.edit(&editor, |session| session.resolve_placeholder(id)) {
                    let buffer = editor.view().buffer();
                    self.undo_toast
                        .offer(&buffer, &gettext("Placeholder resolved"));
                }
            }
        }
        editor.page().hosts.views.focus_visible();
    }

    /// Runs one edit of the session and shows it; `false` when nothing changed.
    fn edit(
        &self,
        editor: &Rc<BookEditor>,
        edit: impl FnOnce(&mut EditingSession) -> Result<EditOutcome>,
    ) -> bool {
        self.undo_toast.dismiss();
        let result = {
            let mut session = editor.session().borrow_mut();
            edit(&mut session)
        };
        match result {
            Ok(outcome) => step_render::present_edit(editor, outcome),
            Err(error) => {
                (editor.page().toast)(&error_text::message(&error));
                false
            }
        }
    }

    /// Goes to the next mark of the book, or the one before.
    fn walk(self: &Rc<Self>, forward: bool) {
        let Some(editor) = self.editor.upgrade() else {
            return;
        };
        let Some(caret) = page_place::caret(&editor) else {
            return;
        };
        let mark = {
            let session = editor.session().borrow();
            let manuscript = session.manuscript();
            if forward {
                manuscript.placeholder_after(caret)
            } else {
                manuscript.placeholder_before(caret)
            }
        };
        match mark {
            Some(mark) => page_place::go_to(&editor, after(&mark)),
            None => (editor.page().toast)(&gettext("No open placeholders")),
        }
    }

    /// Puts the caret after mark `id`.
    fn visit(&self, id: PlaceholderId) {
        let Some(editor) = self.editor.upgrade() else {
            return;
        };
        if let Some(mark) = Self::find(&editor, id) {
            page_place::go_to(&editor, after(&mark));
        }
    }

    fn visit_row(&self, index: i32) {
        let id = usize::try_from(index)
            .ok()
            .and_then(|index| self.shown.borrow().get(index).map(|mark| mark.id));
        if let Some(id) = id {
            self.visit(id);
        }
    }

    /// Brings the MARGIN section up to date with the caret's chapter.
    fn refresh_section(&self) {
        let Some(editor) = self.editor.upgrade() else {
            return;
        };
        let marks = {
            let session = editor.session().borrow();
            let manuscript = session.manuscript();
            manuscript.chapter_placeholders(editor.shown_chapter())
        };
        // The offsets change with every letter typed before a mark; the rows
        // show only the words, and ask for the place when they are activated.
        let same = {
            let shown = self.shown.borrow();
            let key = |mark: &Placeholder| (mark.id, mark.reminder.clone());
            shown.iter().map(key).eq(marks.iter().map(key))
        };
        if same {
            return;
        }
        self.shown.replace(marks);
        self.fill_section();
    }

    fn fill_section(&self) {
        self.list.remove_all();
        let marks = self.shown.borrow().clone();
        self.list.set_visible(!marks.is_empty());
        self.hint.set_visible(marks.is_empty());
        for mark in &marks {
            self.list.append(&row(mark));
        }
    }
}

/// The heading of the MARGIN section.
fn heading() -> String {
    gettext("Placeholders")
}

/// What the section shows while the chapter has no marks: how to make one.
fn hint() -> gtk::Label {
    let keys = SHORTCUTS
        .iter()
        .find(|entry| entry.action == "win.placeholder")
        .and_then(|entry| gtk::accelerator_parse(*entry.accelerators.first()?))
        .map(|(key, modifiers)| gtk::accelerator_get_label(key, modifiers))
        .unwrap_or_default();
    let words = gettext("{keys} leaves a reminder at the caret").replace("{keys}", &keys);
    let hint = gtk::Label::builder()
        .label(words)
        .xalign(0.0)
        .wrap(true)
        .build();
    hint.add_css_class("dim-label");
    hint
}

/// The reminder, or what the mark is when it has none.
fn title(mark: &Placeholder) -> String {
    if mark.reminder.is_empty() {
        gettext("Placeholder")
    } else {
        mark.reminder.clone()
    }
}

/// The row of one mark: its state, then its reminder.
fn row(mark: &Placeholder) -> gtk::ListBoxRow {
    let state = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    state.append(&gtk::Image::from_icon_name("emoji-flags-symbolic"));
    let open = gtk::Label::new(Some(&pgettext("state of a placeholder", "Open")));
    open.add_css_class("caption-heading");
    state.append(&open);
    state.add_css_class("warning");
    let words = gtk::Label::builder()
        .label(title(mark))
        .xalign(0.0)
        .wrap(true)
        .wrap_mode(pango::WrapMode::WordChar)
        .build();
    let item = style::section_item();
    item.append(&state);
    item.append(&words);
    let row = gtk::ListBoxRow::builder().child(&item).build();
    row.update_property(&[gtk::accessible::Property::Label(
        &gettext("Placeholder: {note}").replace("{note}", &mark.reminder),
    )]);
    row
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mark(offset: usize) -> Placeholder {
        Placeholder {
            id: PlaceholderId::new(),
            at: Position {
                chapter: Uuid::from_u128(1),
                offset,
            },
            reminder: "x".into(),
        }
    }

    #[test]
    fn a_mark_is_beside_the_caret_on_either_side_and_in_its_chapter() {
        let marks = [mark(4)];
        let caret = |chapter, offset| Position {
            chapter: Uuid::from_u128(chapter),
            offset,
        };
        assert!(beside(&marks, caret(1, 4)).is_some());
        assert!(beside(&marks, caret(1, 5)).is_some());
        assert!(beside(&marks, caret(1, 3)).is_none());
        assert!(beside(&marks, caret(1, 6)).is_none());
        assert!(beside(&marks, caret(2, 4)).is_none());
    }
}
