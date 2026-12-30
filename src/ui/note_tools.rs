//! The author's notes: the Notes view and the short notes under the chapter rows
//! (NOT-01, bible 6.7, mockup 14).
//!
//! The Notes view shows one page of notes: that of the caret's chapter, which it
//! follows, or that of the book. A chapter has a page while a module offers one for each,
//! and while it has notes: notes already written are never out of reach (OPT-03). Every note is an editor of its own, whose text
//! goes to the session letter by letter: notes share the Undo history of the
//! manuscript and are saved with it. A note starts with its first letter and
//! goes with its last, so there is nothing to create or delete.

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use adw::prelude::*;
use gettextrs::{gettext, pgettext};
use gtk::gdk;
use stesura_core::editing_session::{NoteOutcome, NotePlace, NoteSlot, NoteSubject};
use stesura_core::manuscript::{ItemLists, Note, NoteRole, NoteTarget};
use uuid::Uuid;

use super::book_editor::BookEditor;
use super::edit_bridge::sanitize_paste;
use super::go_to_place::GoToPlace;
use super::hosts::slots::{order_of, VIEW_ORDER};
use super::hosts::view_host::ViewItem;
use super::hosts::{HostItem, Owner};
use super::note_popover::{Answer, NotePopover};
use super::page_layer::PageLayer;
use super::undo_toast::UndoToast;
use super::{before_input, chapter_label, error_text, style};

/// The id of the view.
const NOTES: &str = "notes";
/// Letters of a note that Go to shows.
const PREVIEW_CHARS: usize = 60;
/// Space between the notes of one page.
const NOTE_SPACE: i32 = 18;

/// The editor of one note, or of the note a page would get.
struct NoteEditor {
    slot: Cell<NoteSlot>,
    text: gtk::TextView,
    /// True while this module writes the text itself.
    loading: Cell<bool>,
}

/// What the page was filled from.
struct Shown {
    items: ItemLists,
    /// The chapter of the page, or `None` for the book.
    page: Option<Uuid>,
}

/// The notes tools of one open book.
pub(super) struct NoteTools {
    editor: Weak<BookEditor>,
    undo_toast: Rc<UndoToast>,
    layer: PageLayer,
    /// Goes from the notes of a chapter to those of the book and back.
    toggle: gtk::Button,
    notes: gtk::Box,
    editors: RefCell<Vec<Rc<NoteEditor>>>,
    shown: RefCell<Option<Shown>>,
    /// The page shown is that of the book, until the caret changes chapter.
    book_page: Cell<bool>,
    /// The caret's chapter when the page was last brought up to date.
    chapter: Cell<Uuid>,
    /// The chapter whose page is on screen. It stays there when its last letter goes,
    /// also without the module, until the author leaves it.
    open_page: Cell<Option<Uuid>>,
    outline: Rc<NotePopover>,
}

fn view_title() -> String {
    gettext("Notes")
}

/// The slot of the notes page of `page`, whether or not it has a note.
fn page_subject(page: Option<Uuid>) -> NoteSubject {
    NoteSubject {
        target: page.map_or(NoteTarget::Book, NoteTarget::Chapter),
        role: NoteRole::Page,
    }
}

/// The slots of a page, in order: its own note first, there or not yet, then the
/// others that belong to it.
fn slots_of(page: Option<Uuid>, notes: &[&Note]) -> Vec<NoteSlot> {
    let subject = page_subject(page);
    let is_own = |note: &&&Note| (note.target, note.role) == (subject.target, subject.role);
    let own = notes.iter().find(is_own).map(|note| note.id);
    let mut slots = vec![NoteSlot { subject, id: own }];
    let others = notes.iter().filter(|note| Some(note.id) != own);
    slots.extend(others.map(|note| NoteSlot {
        subject: NoteSubject {
            target: note.target,
            role: note.role,
        },
        id: Some(note.id),
    }));
    slots
}

impl NoteTools {
    /// Adds the view to the hosts of the book.
    pub(super) fn install(editor: &Rc<BookEditor>, undo_toast: Rc<UndoToast>) -> Rc<Self> {
        let toggle = gtk::Button::builder().halign(gtk::Align::Center).build();
        toggle.add_css_class("flat");
        toggle.set_margin_bottom(NOTE_SPACE);
        let notes = gtk::Box::new(gtk::Orientation::Vertical, NOTE_SPACE);
        notes.set_vexpand(true);
        let layer = PageLayer::new();
        layer.widget().set_widget_name("notes-page");
        layer.content().append(&toggle);
        layer.content().append(&notes);
        let this = Rc::new(Self {
            editor: Rc::downgrade(editor),
            undo_toast,
            layer,
            toggle,
            notes,
            editors: RefCell::new(Vec::new()),
            shown: RefCell::new(None),
            book_page: Cell::new(false),
            chapter: Cell::new(editor.shown_chapter()),
            open_page: Cell::new(None),
            outline: NotePopover::new(editor.page().book_pane.widget(), None),
        });
        this.connect(editor);
        this.refresh();
        this.register(editor);
        this
    }

    fn connect(self: &Rc<Self>, editor: &BookEditor) {
        let weak = Rc::downgrade(self);
        self.toggle.connect_clicked(move |_| {
            if let Some(this) = weak.upgrade() {
                this.book_page.set(!this.book_page.get());
                this.open_page.set(None);
                this.refresh();
                // The button goes when the chapter has no page to come back to.
                if !this.toggle.is_visible() {
                    this.focus();
                }
            }
        });
        let weak = Rc::downgrade(self);
        editor.page().hosts.note_pages.connect_offers(move || {
            if let Some(this) = weak.upgrade() {
                this.open_page.set(None);
                this.refresh();
            }
        });
        let weak = Rc::downgrade(self);
        editor.connect_chrome_refreshed(move || {
            if let Some(this) = weak.upgrade() {
                this.refresh();
            }
        });
        // A page shorter than its sheet is a blank paper: a click on it writes.
        let click = gtk::GestureClick::new();
        let weak = Rc::downgrade(self);
        click.connect_released(move |_, _, _, _| {
            if let Some(this) = weak.upgrade() {
                this.focus();
            }
        });
        self.notes.add_controller(click);
    }

    fn register(&self, editor: &BookEditor) {
        let view = ViewItem {
            id: NOTES,
            owner: Owner::Shell,
            order: order_of(VIEW_ORDER, NOTES),
            title: view_title,
            icon: "text-x-generic-symbolic",
            widget: self.layer.widget().clone().upcast(),
            focus: Some(self.layer.sheet().clone().upcast()),
            follows_caret: true,
        };
        editor
            .page()
            .hosts
            .register("view", HostItem::View(view))
            .expect("the notes are registered once per book");
    }

    /// The notes of the whole book, for Go to.
    pub(super) fn places(self: &Rc<Self>) -> Vec<GoToPlace> {
        let Some(editor) = self.editor.upgrade() else {
            return Vec::new();
        };
        let session = editor.session().borrow();
        let manuscript = session.manuscript();
        let roles = manuscript.page_roles();
        let chapters = manuscript.chapters().iter().map(|chapter| chapter.id());
        let chapters = chapters.zip(roles);
        let pages = std::iter::once(None).chain(chapters.map(Some));
        let mut places = Vec::new();
        for page in pages {
            let detail = match page {
                Some((_, role)) => pgettext("a place in the book", "Note · {chapter}")
                    .replace("{chapter}", &chapter_label::name(role)),
                None => gettext("Book note"),
            };
            let page = page.map(|(id, _)| id);
            for note in manuscript.page_notes(page) {
                let weak = Rc::downgrade(self);
                let subject = NoteSubject {
                    target: note.target,
                    role: note.role,
                };
                places.push(GoToPlace {
                    title: preview(&note.text()),
                    detail: detail.clone(),
                    open: Rc::new(move || {
                        if let Some(this) = weak.upgrade() {
                            this.show_page(page);
                            this.place_caret(subject, 0);
                        }
                    }),
                });
            }
        }
        places
    }

    /// Shows the place of a note that Undo or Redo changed.
    pub(super) fn reveal(self: &Rc<Self>, place: &NotePlace) {
        if place.note.role == NoteRole::Outline {
            // Its text is under the chapter row, which the refresh has updated.
            return;
        }
        let page = match place.note.target {
            NoteTarget::Chapter(chapter) => Some(chapter),
            NoteTarget::Book => None,
            // A note on a section or an anchor is on the page that shows it now.
            NoteTarget::Section(_) | NoteTarget::Anchor(_) => {
                self.shown.borrow().as_ref().and_then(|shown| shown.page)
            }
        };
        self.show_page(page);
        self.place_caret(place.note, place.offset);
    }

    /// The page on screen: a chapter, or `None` for the book.
    fn page(&self, editor: &BookEditor) -> Option<Uuid> {
        let chapter = self.chapter.get();
        (!self.book_page.get() && self.has_page(editor, chapter)).then_some(chapter)
    }

    /// Whether the view has a page for `chapter`.
    fn has_page(&self, editor: &BookEditor, chapter: Uuid) -> bool {
        let is_offered = !editor.page().hosts.note_pages.ids().is_empty();
        let has_notes = || {
            let session = editor.session().borrow();
            !session.manuscript().page_notes(Some(chapter)).is_empty()
        };
        is_offered || self.open_page.get() == Some(chapter) || has_notes()
    }

    /// Shows the notes of a chapter, moving the caret there, or of the book.
    fn show_page(self: &Rc<Self>, page: Option<Uuid>) {
        let Some(editor) = self.editor.upgrade() else {
            return;
        };
        if let Some(chapter) = page.filter(|chapter| *chapter != editor.shown_chapter()) {
            editor.place_in_chapter(chapter);
        }
        self.book_page.set(page.is_none());
        self.open_page.set(page);
        self.refresh();
        editor.page().hosts.views.show(NOTES);
        self.focus();
    }

    fn focus(&self) {
        let first = self.editors.borrow().first().cloned();
        if let Some(first) = first {
            first.text.grab_focus();
        }
    }

    /// Puts the caret at `offset` of the note about `subject`.
    fn place_caret(&self, subject: NoteSubject, offset: usize) {
        let editor = {
            let editors = self.editors.borrow();
            let mut same = editors.iter().filter(|e| e.slot.get().subject == subject);
            same.next().cloned()
        };
        let Some(editor) = editor else {
            return;
        };
        let buffer = editor.text.buffer();
        let offset = i32::try_from(offset).unwrap_or(i32::MAX);
        buffer.place_cursor(&buffer.iter_at_offset(offset));
        editor.text.grab_focus();
    }

    /// Brings the page and its heading up to date.
    fn refresh(self: &Rc<Self>) {
        let Some(editor) = self.editor.upgrade() else {
            return;
        };
        self.layer.set_zoom(editor.zoom().of(NOTES));
        let caret = editor.shown_chapter();
        if self.chapter.replace(caret) != caret {
            self.book_page.set(false);
            // The page asked for stays; the one the caret left does not.
            let open_page = self.open_page.get();
            self.open_page.set(open_page.filter(|open| *open == caret));
        }
        let page = self.page(&editor);
        self.open_page.set(page);
        self.show_heading(&editor, page);

        let (items, slots, texts) = {
            let session = editor.session().borrow();
            let manuscript = session.manuscript();
            let same =
                self.shown.borrow().as_ref().is_some_and(|shown| {
                    shown.page == page && shown.items.shares(manuscript.items())
                });
            if same {
                return;
            }
            let notes = manuscript.page_notes(page);
            let slots = slots_of(page, &notes);
            let text = |slot: &NoteSlot| {
                let note = notes.iter().find(|note| Some(note.id) == slot.id);
                note.map(|note| note.text()).unwrap_or_default()
            };
            let texts: Vec<String> = slots.iter().map(text).collect();
            (manuscript.items().clone(), slots, texts)
        };
        self.shown.replace(Some(Shown { items, page }));

        // The editors stay while the notes are the same, so that the caret and
        // the input method of the one in use are left alone.
        let same_notes = {
            let editors = self.editors.borrow();
            let subjects = editors.iter().map(|editor| editor.slot.get().subject);
            subjects.eq(slots.iter().map(|slot| slot.subject))
        };
        if !same_notes {
            self.build_editors(&slots);
        }
        let editors = self.editors.borrow().clone();
        for ((editor, slot), text) in editors.iter().zip(slots).zip(texts) {
            editor.slot.set(slot);
            editor.load(&text);
        }
    }

    fn show_heading(&self, editor: &BookEditor, page: Option<Uuid>) {
        let session = editor.session().borrow();
        let manifest = session.manifest();
        let caret = self.chapter.get();
        let index = manifest.chapters.iter().position(|c| c.id == caret);
        let title = index.and_then(|index| manifest.chapters[index].title.as_deref());
        let role = page.and_then(|_| session.manuscript().role_of(caret));
        let (place, heading) = match role {
            Some(role) => (
                chapter_label::name(role),
                chapter_label::known_title(role, title).unwrap_or_default(),
            ),
            None => (gettext("Book"), manifest.book.title.clone()),
        };
        let kicker = pgettext("heading of a notes page", "Notes · {place}");
        self.layer
            .set_heading(&kicker.replace("{place}", &place), &heading);
        let other = match page {
            Some(_) => gettext("Show Book Notes"),
            None => gettext("Show Chapter Notes"),
        };
        self.toggle.set_label(&other);
        self.toggle
            .set_visible(page.is_some() || self.has_page(editor, caret));
    }

    fn build_editors(self: &Rc<Self>, slots: &[NoteSlot]) {
        while let Some(child) = self.notes.first_child() {
            self.notes.remove(&child);
        }
        let mut editors = Vec::with_capacity(slots.len());
        for (index, slot) in slots.iter().enumerate() {
            if index > 0 {
                let rule = gtk::Separator::new(gtk::Orientation::Horizontal);
                self.notes.append(&rule);
            }
            let editor = NoteEditor::new(*slot);
            let weak = Rc::downgrade(self);
            let source = Rc::downgrade(&editor);
            editor.text.buffer().connect_changed(move |_| {
                if let (Some(this), Some(source)) = (weak.upgrade(), source.upgrade()) {
                    this.note_changed(&source);
                }
            });
            // The first note has the empty paper as its own.
            let (text, prompt) = (&editor.text, prompt_for(&editor.text));
            let field = gtk::Overlay::builder().child(text).build();
            field.add_overlay(&prompt);
            self.notes.append(&field);
            editors.push(editor);
        }
        self.editors.replace(editors);
    }

    /// The author changed the text of a note.
    fn note_changed(&self, source: &Rc<NoteEditor>) {
        if source.loading.get() {
            return;
        }
        let Some(editor) = self.editor.upgrade() else {
            return;
        };
        self.undo_toast.dismiss();
        let typed = style::buffer_text(&source.text.buffer());
        let text = sanitize_paste(&typed);
        let mut slot = source.slot.get();
        let result = {
            let mut session = editor.session().borrow_mut();
            session.write_note(slot, &text)
        };
        match result {
            Ok(NoteOutcome::Written(id)) => {
                slot.id = id;
                source.slot.set(slot);
                editor.pump().rearm();
                editor.queue_chrome();
            }
            Ok(NoteOutcome::Unchanged) => {}
            Err(error) => {
                (editor.page().toast)(&error_text::message(&error));
                self.restore_text(source.clone());
            }
        }
    }

    /// Shows the text the session has for a note, after it refused an edit. On
    /// an idle: the buffer is still emitting the change.
    fn restore_text(&self, source: Rc<NoteEditor>) {
        let weak = self.editor.clone();
        before_input::run(move || {
            let Some(editor) = weak.upgrade() else {
                return;
            };
            let kept = {
                let session = editor.session().borrow();
                let mut notes = session.manuscript().items().notes().iter();
                let note = notes.find(|note| Some(note.id) == source.slot.get().id);
                note.map(Note::text).unwrap_or_default()
            };
            source.load(&kept);
        });
    }

    /// Opens the short note of `chapter` at `anchor`, a widget of the BOOK pane.
    pub(super) fn edit_outline(self: &Rc<Self>, chapter: Uuid, anchor: &gtk::Widget) {
        let Some(editor) = self.editor.upgrade() else {
            return;
        };
        let Some(place) = anchor.compute_bounds(editor.page().book_pane.widget()) else {
            return;
        };
        let place = gdk::Rectangle::new(
            place.x() as i32,
            place.y() as i32,
            place.width() as i32,
            place.height() as i32,
        );
        let text = {
            let session = editor.session().borrow();
            let note = session.manuscript().outline_note(chapter);
            note.map(Note::text).unwrap_or_default()
        };
        let weak = Rc::downgrade(self);
        let anchor = anchor.downgrade();
        self.outline
            .open(&place, &gettext("Sketch"), &text, move |answer| {
                if let (Some(this), Answer::Text(text)) = (weak.upgrade(), answer) {
                    this.write_outline(chapter, &text);
                }
                if let Some(anchor) = anchor.upgrade() {
                    anchor.grab_focus();
                }
            });
    }

    fn write_outline(&self, chapter: Uuid, text: &str) {
        let Some(editor) = self.editor.upgrade() else {
            return;
        };
        let subject = NoteSubject {
            target: NoteTarget::Chapter(chapter),
            role: NoteRole::Outline,
        };
        let result = {
            let mut session = editor.session().borrow_mut();
            let id = session.manuscript().outline_note(chapter).map(|n| n.id);
            session.write_note(
                NoteSlot { subject, id },
                sanitize_paste(text.trim()).as_ref(),
            )
        };
        match result {
            Ok(NoteOutcome::Written(_)) => {
                self.undo_toast.dismiss();
                editor.pump().rearm();
                editor.refresh_chrome();
            }
            Ok(NoteOutcome::Unchanged) => {}
            Err(error) => (editor.page().toast)(&error_text::message(&error)),
        }
    }

    /// The popover of the short notes, for the smoke.
    pub(super) fn outline_popover(&self) -> &NotePopover {
        &self.outline
    }

    /// The text of each note on the page, for the smoke.
    pub(super) fn note_views(&self) -> Vec<gtk::TextView> {
        let editors = self.editors.borrow();
        editors.iter().map(|editor| editor.text.clone()).collect()
    }
}

impl NoteEditor {
    fn new(slot: NoteSlot) -> Rc<Self> {
        let text = gtk::TextView::builder()
            .wrap_mode(gtk::WrapMode::WordChar)
            .accepts_tab(false)
            .build();
        text.add_css_class("page-text");
        // The editing session owns the history, as for the manuscript.
        text.buffer().set_enable_undo(false);
        text.update_property(&[gtk::accessible::Property::Label(&view_title())]);
        Rc::new(Self {
            slot: Cell::new(slot),
            text,
            loading: Cell::new(false),
        })
    }

    /// Shows `text`, with the caret where it was as far as that is possible.
    fn load(&self, text: &str) {
        let buffer = self.text.buffer();
        if style::buffer_text(&buffer) == text {
            return;
        }
        let caret = buffer.cursor_position();
        self.loading.set(true);
        buffer.set_text(text);
        self.loading.set(false);
        buffer.place_cursor(&buffer.iter_at_offset(caret));
    }
}

/// The words over an empty note.
fn prompt_for(text: &gtk::TextView) -> gtk::Label {
    let prompt = gtk::Label::builder()
        .label(gettext("Write a note…"))
        .halign(gtk::Align::Start)
        .valign(gtk::Align::Start)
        .can_target(false)
        .build();
    for class in ["page-text", "page-muted"] {
        prompt.add_css_class(class);
    }
    let weak = prompt.downgrade();
    let show = move |buffer: &gtk::TextBuffer| {
        if let Some(prompt) = weak.upgrade() {
            prompt.set_visible(buffer.char_count() == 0);
        }
    };
    let buffer = text.buffer();
    show(&buffer);
    buffer.connect_changed(show);
    prompt
}

/// The first words of a note, on one line.
fn preview(text: &str) -> String {
    let words = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if words.chars().count() <= PREVIEW_CHARS {
        return words;
    }
    let start: String = words.chars().take(PREVIEW_CHARS - 1).collect();
    format!("{}…", start.trim_end())
}

#[cfg(test)]
mod tests {
    use super::*;
    use stesura_core::editing_session::EditingSession;
    use stesura_core::storage::Library;

    fn session() -> (tempfile::TempDir, EditingSession, Uuid) {
        let root = tempfile::tempdir().unwrap();
        let library = Library::open(root.path()).unwrap();
        let book = library.create("Book", "it-IT").unwrap();
        let chapter = book.manifest.chapters[0].id;
        let session = EditingSession::open(library, book.manifest.book.id).unwrap();
        (root, session, chapter)
    }

    fn write(session: &mut EditingSession, target: NoteTarget, role: NoteRole, text: &str) {
        let subject = NoteSubject { target, role };
        let slot = NoteSlot { subject, id: None };
        let _ = session.write_note(slot, text).unwrap();
    }

    #[test]
    fn a_page_always_has_the_slot_of_its_own_note_first() {
        let (_root, mut session, chapter) = session();
        let page = Some(chapter);
        assert_eq!(
            slots_of(page, &session.manuscript().page_notes(page)),
            [NoteSlot {
                subject: page_subject(page),
                id: None
            }]
        );
        write(
            &mut session,
            NoteTarget::Chapter(chapter),
            NoteRole::Page,
            "Tide",
        );
        let notes = session.manuscript().page_notes(page);
        let slots = slots_of(page, &notes);
        assert_eq!(slots.len(), 1);
        assert_eq!(slots[0].id, Some(notes[0].id));
        // The page of the book has its own, and the short note is not on a page.
        write(
            &mut session,
            NoteTarget::Chapter(chapter),
            NoteRole::Outline,
            "Marta",
        );
        write(&mut session, NoteTarget::Book, NoteRole::Page, "Theme");
        let of = |page| slots_of(page, &session.manuscript().page_notes(page)).len();
        assert_eq!((of(None), of(page)), (1, 1));
    }

    #[test]
    fn a_preview_is_one_short_line() {
        assert_eq!(preview("a\n  b"), "a b");
        let long = preview(&"tide ".repeat(40));
        assert!(long.ends_with('…') && long.chars().count() <= PREVIEW_CHARS);
    }
}
