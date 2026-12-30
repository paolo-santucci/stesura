//! The Darlings: passages cut from the text and kept (NOT-04, NOT-05).
//!
//! Shift+Ctrl+D, the context menu of the text and a drop on the MARGIN pane move
//! the selection to the Darlings. The Darlings view shows all of them, the newest
//! first, and the MARGIN section those cut from the caret's chapter; each has
//! Restore. A text whose place cannot be told any more asks the author for one,
//! so it is never put back in a guessed place and never lost.

use std::cell::RefCell;
use std::rc::{Rc, Weak};

use adw::prelude::*;
use gettextrs::{gettext, pgettext};
use gtk::{gdk, gio, glib, pango};
use stesura_core::editing_session::{DarlingRestore, EditOutcome};
use stesura_core::manuscript::{Darling, DarlingId, ItemLists, Position};
use stesura_core::page_kind::PageRole;
use uuid::Uuid;

use super::book_editor::BookEditor;
use super::hosts::margin_host::MarginSection;
use super::hosts::menu_host::MenuEntry;
use super::hosts::slots::{order_of, MARGIN_ORDER, VIEW_ORDER};
use super::hosts::view_host::ViewItem;
use super::hosts::{Books, HostItem, Owner};
use super::page_layer::PageLayer;
use super::undo_toast::UndoToast;
use super::window_actions::WindowActions;
use super::{
    before_input, chapter_label, cut_date, error_text, failure_text, page_place, step_render, style,
};

/// The id of the view and of the MARGIN section.
pub(super) const DARLINGS: &str = "darlings";
/// Lines of a Darling that the MARGIN section shows.
const SECTION_LINES: i32 = 4;
/// Space above and below an entry of the view.
const ENTRY_SPACE: i32 = 24;

/// What the lists were filled from, to tell whether they must be filled again.
struct Shown {
    items: ItemLists,
    /// The chapters in order, which number the origins.
    chapters: Vec<(Uuid, PageRole)>,
    /// The chapter of the MARGIN section.
    chapter: Uuid,
}

/// The Darlings tools of one open book.
pub(super) struct DarlingTools {
    editor: Weak<BookEditor>,
    undo_toast: Rc<UndoToast>,
    layer: PageLayer,
    /// The pages of the view: the Darlings, and what a module puts in their place.
    pages: gtk::Stack,
    section: gtk::ListBox,
    shown: RefCell<Option<Shown>>,
    actions: WindowActions,
}

impl DarlingTools {
    /// Adds the action to `map`, the view, the MARGIN section and the entry of
    /// the row menu to the hosts of the book, and the drop to its MARGIN pane.
    pub(super) fn install(
        editor: &Rc<BookEditor>,
        map: &impl IsA<gio::ActionMap>,
        undo_toast: Rc<UndoToast>,
    ) -> Rc<Self> {
        let this = Rc::new_cyclic(|weak: &Weak<Self>| {
            let layer = PageLayer::new();
            layer.widget().set_widget_name("darlings-page");
            layer.set_heading(&view_title(), &gettext("Cut, not lost"));
            // Each page has the size it needs: one that is not shown asks for nothing.
            let pages = gtk::Stack::builder()
                .hhomogeneous(false)
                .vhomogeneous(false)
                .build();
            pages.add_named(layer.widget(), Some(DARLINGS));
            let section = style::section_list();
            section.update_property(&[gtk::accessible::Property::Label(&section_heading())]);
            let mut actions = WindowActions::default();
            let weak = weak.clone();
            let cut = actions.add(map, "move-to-darlings", move || {
                if let Some(this) = weak.upgrade() {
                    this.cut_selection();
                }
            });
            follow_selection(editor, &cut);
            Self {
                editor: Rc::downgrade(editor),
                undo_toast,
                layer,
                pages,
                section,
                shown: RefCell::new(None),
                actions,
            }
        });
        this.register(editor);
        this.accept_drops(editor.page().margin_pane.widget());
        let weak = Rc::downgrade(&this);
        editor.connect_chrome_refreshed(move || {
            if let Some(this) = weak.upgrade() {
                this.refresh();
            }
        });
        this.refresh();
        this
    }

    fn register(&self, editor: &BookEditor) {
        let view = ViewItem {
            id: DARLINGS,
            owner: Owner::Shell,
            order: order_of(VIEW_ORDER, DARLINGS),
            title: view_title,
            icon: "starred-symbolic",
            widget: self.pages.clone().upcast(),
            focus: Some(self.layer.sheet().clone().upcast()),
            follows_caret: false,
        };
        let section = MarginSection {
            id: DARLINGS,
            owner: Owner::Shell,
            order: order_of(MARGIN_ORDER, DARLINGS),
            heading: section_heading,
            widget: self.section.clone().upcast(),
        };
        // Deleting a chapter is what moves it to the Darlings, so the entry is the
        // same command under the name of its result (mockup 08).
        let entry = MenuEntry {
            id: DARLINGS,
            owner: Owner::Shell,
            order: 0,
            label: || gettext("Move to Darlings"),
            action: "win.delete-chapter",
            target: None,
            accelerator: None,
            hide_when_disabled: true,
            books: Books::Any,
        };
        let hosts = &editor.page().hosts;
        for (slot, item) in [
            ("view", HostItem::View(view)),
            ("margin", HostItem::Margin(section)),
            ("row-menu.darlings", HostItem::Menu(entry)),
        ] {
            hosts
                .register(slot, item)
                .expect("the Darlings are registered once per book");
        }
    }

    /// Lets the author drop the selection on the MARGIN `pane`.
    ///
    /// The drop is taken as a copy: for a move the text view would delete the
    /// selection itself, as a second edit.
    fn accept_drops(self: &Rc<Self>, pane: &gtk::Widget) {
        let target = gtk::DropTarget::new(glib::Type::STRING, gdk::DragAction::COPY);
        let weak = Rc::downgrade(self);
        target.connect_drop(move |_, value, _, _| {
            let Some(this) = weak.upgrade() else {
                return false;
            };
            // A text from another window is not one the book can cut.
            if this.selected_text() != value.get::<String>().ok() {
                return false;
            }
            before_input::run(move || this.cut_selection());
            true
        });
        pane.add_controller(target);
    }

    /// The selected text as a drag carries it.
    fn selected_text(&self) -> Option<String> {
        let buffer = self.editor.upgrade()?.view().buffer();
        let (start, end) = buffer.selection_bounds()?;
        Some(buffer.text(&start, &end, true).into())
    }

    /// The pages of the view. A module that reads beside the Darlings adds its own,
    /// and shows [`DARLINGS`] again when it is done.
    pub(super) fn pages(&self) -> &gtk::Stack {
        &self.pages
    }

    /// Removes the action from `map`.
    pub(super) fn uninstall(&self, map: &impl IsA<gio::ActionMap>) {
        self.actions.remove_from(map);
    }

    /// Moves the selection to the Darlings.
    fn cut_selection(&self) {
        let Some(editor) = self.editor.upgrade() else {
            return;
        };
        let Some((start, end)) = page_place::selection(&editor) else {
            return;
        };
        self.undo_toast.dismiss();
        let result = {
            let mut session = editor.session().borrow_mut();
            session.cut_to_darlings(start, end, cut_date::today())
        };
        match result {
            Ok(EditOutcome::Unchanged) => {
                (editor.page().toast)(&gettext("The selection has no words"));
            }
            Ok(outcome) => {
                if step_render::present_edit(&editor, outcome) {
                    let buffer = editor.view().buffer();
                    self.undo_toast
                        .offer(&buffer, &gettext("Moved to Darlings"));
                }
            }
            Err(error) => (editor.page().toast)(&error_text::message(&error)),
        }
    }

    /// Puts Darling `id` back: where it was, or at `place`.
    fn restore(self: &Rc<Self>, id: DarlingId, place: Option<Position>) {
        let Some(editor) = self.editor.upgrade() else {
            return;
        };
        self.undo_toast.dismiss();
        let result = {
            let mut session = editor.session().borrow_mut();
            session.restore_darling(id, place)
        };
        match result {
            Ok(DarlingRestore::Restored(step)) => {
                step_render::present(&editor, &step);
                editor.page().area.grab_focus();
            }
            Ok(DarlingRestore::NeedsPlace) => self.ask_place(&editor, id),
            Err(error) => {
                (editor.page().toast)(&failure_text::session_error(&error));
                editor.refresh_chrome();
            }
        }
    }

    /// Asks where Darling `id` goes when its place cannot be told: at the caret,
    /// or at the end of its chapter while the book still has it.
    fn ask_place(self: &Rc<Self>, editor: &Rc<BookEditor>, id: DarlingId) {
        const CANCEL: &str = "cancel";
        const CARET: &str = "caret";
        const CHAPTER: &str = "chapter";
        let chapter_end = {
            let session = editor.session().borrow();
            let manuscript = session.manuscript();
            let mut darlings = manuscript.items().darlings().iter();
            let origin = darlings
                .find(|darling| darling.id == id)
                .and_then(|darling| darling.origin.as_ref());
            origin.and_then(|origin| {
                let offset = manuscript.chapter_len(origin.chapter).ok()?;
                let chapter = origin.chapter;
                Some(Position { chapter, offset })
            })
        };
        let caret = page_place::caret(editor);
        let dialog = adw::AlertDialog::new(
            Some(&gettext("Choose Where to Restore")),
            Some(&gettext(
                "The text around this Darling has changed, so its place cannot be found.",
            )),
        );
        dialog.add_response(CANCEL, &pgettext("dialog response", "Cancel"));
        if chapter_end.is_some() {
            dialog.add_response(CHAPTER, &gettext("At the End of Its Chapter"));
        }
        dialog.add_response(CARET, &gettext("At the Cursor"));
        dialog.set_response_appearance(CARET, adw::ResponseAppearance::Suggested);
        dialog.set_default_response(Some(CARET));
        dialog.set_close_response(CANCEL);
        let weak = Rc::downgrade(self);
        dialog.connect_response(None, move |_, response| {
            let place = match response {
                CARET => caret,
                CHAPTER => chapter_end,
                _ => None,
            };
            if let (Some(this), Some(place)) = (weak.upgrade(), place) {
                this.restore(id, Some(place));
            }
        });
        dialog.present(Some(self.layer.widget()));
    }

    /// Fills the view and the section again when the Darlings, the chapters or
    /// the caret's chapter changed.
    fn refresh(self: &Rc<Self>) {
        let Some(editor) = self.editor.upgrade() else {
            return;
        };
        self.layer.set_zoom(editor.zoom().of(DARLINGS));
        let now = {
            let session = editor.session().borrow();
            let manuscript = session.manuscript();
            let pages = manuscript.chapters().iter().map(|page| page.id());
            Shown {
                items: manuscript.items().clone(),
                chapters: pages.zip(manuscript.page_roles()).collect(),
                chapter: editor.shown_chapter(),
            }
        };
        let same = self.shown.borrow().as_ref().is_some_and(|shown| {
            shown.items.shares(&now.items)
                && shown.chapters == now.chapters
                && shown.chapter == now.chapter
        });
        if same {
            return;
        }
        self.fill_view(&now);
        self.fill_section(&now);
        self.shown.replace(Some(now));
    }

    fn fill_view(self: &Rc<Self>, shown: &Shown) {
        let content = self.layer.content();
        while let Some(child) = content.first_child() {
            content.remove(&child);
        }
        let darlings = shown.items.darlings();
        if darlings.is_empty() {
            content.append(&empty_line());
        }
        let today = cut_date::today();
        for (index, darling) in darlings.iter().rev().enumerate() {
            if index > 0 {
                content.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
            }
            let place = origin(darling, &shown.chapters);
            let when = darling.cut.map(|date| {
                gettext("cut {date}").replace("{date}", &cut_date::in_words(date, today))
            });
            let line: Vec<String> = place.into_iter().chain(when).collect();
            content.append(&self.entry(darling, &line.join(" · ")));
        }
    }

    /// One Darling in the view: its origin and Restore, then its text.
    fn entry(self: &Rc<Self>, darling: &Darling, origin: &str) -> gtk::Box {
        let from = gtk::Label::builder()
            .label(origin)
            .xalign(0.0)
            .hexpand(true)
            .wrap(true)
            .build();
        for class in ["caption", "page-muted"] {
            from.add_css_class(class);
        }
        let head = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        head.append(&from);
        let restore = self.restore_button(darling, origin);
        restore.add_css_class("page-action");
        head.append(&restore);
        let text = gtk::Label::builder()
            .label(darling.reading_text())
            .xalign(0.0)
            .wrap(true)
            .wrap_mode(pango::WrapMode::WordChar)
            .selectable(true)
            .build();
        text.add_css_class("page-text");
        let entry = gtk::Box::new(gtk::Orientation::Vertical, 6);
        entry.set_margin_top(ENTRY_SPACE);
        entry.set_margin_bottom(ENTRY_SPACE);
        entry.append(&head);
        entry.append(&text);
        entry
    }

    fn restore_button(self: &Rc<Self>, darling: &Darling, origin: &str) -> gtk::Button {
        let button = gtk::Button::with_label(&gettext("Restore"));
        button.add_css_class("flat");
        button.set_valign(gtk::Align::Center);
        // The name alone does not say which of the texts comes back.
        button.update_property(&[gtk::accessible::Property::Description(origin)]);
        let (weak, id) = (Rc::downgrade(self), darling.id);
        button.connect_clicked(move |_| {
            let weak = weak.clone();
            // The click ends first: restoring removes the button.
            before_input::run(move || {
                if let Some(this) = weak.upgrade() {
                    this.restore(id, None);
                }
            });
        });
        button
    }

    fn fill_section(self: &Rc<Self>, shown: &Shown) {
        self.section.remove_all();
        let from_here = |darling: &&Darling| {
            let origin = darling.origin.as_ref();
            origin.is_some_and(|origin| origin.chapter == shown.chapter)
        };
        let darlings: Vec<&Darling> = shown.items.darlings().iter().filter(from_here).collect();
        self.section.set_visible(!darlings.is_empty());
        for darling in darlings.into_iter().rev() {
            let italic = pango::AttrList::new();
            italic.insert(pango::AttrInt::new_style(pango::Style::Italic));
            let words = darling.reading_text().replace('\n', " ");
            let text = gtk::Label::builder()
                .label(&words)
                .attributes(&italic)
                .xalign(0.0)
                .hexpand(true)
                .wrap(true)
                .wrap_mode(pango::WrapMode::WordChar)
                .lines(SECTION_LINES)
                .ellipsize(pango::EllipsizeMode::End)
                .build();
            let restore = self.restore_button(darling, &words);
            restore.set_valign(gtk::Align::Start);
            restore.add_css_class("accent");
            let line = gtk::Box::new(gtk::Orientation::Horizontal, 12);
            line.append(&text);
            line.append(&restore);
            let item = style::section_item();
            item.append(&line);
            let row = gtk::ListBoxRow::builder()
                .child(&item)
                .activatable(false)
                .focusable(false)
                .build();
            self.section.append(&row);
        }
    }
}

/// Keeps `cut` enabled while the Manuscript shows a selection.
fn follow_selection(editor: &Rc<BookEditor>, cut: &gio::SimpleAction) {
    let update = {
        let (editor, cut) = (Rc::downgrade(editor), cut.downgrade());
        move || {
            if let (Some(editor), Some(cut)) = (editor.upgrade(), cut.upgrade()) {
                let selected = editor.view().buffer().has_selection();
                cut.set_enabled(selected && editor.shows_manuscript());
            }
        }
    };
    update();
    let views = editor.page().hosts.views.stack().clone();
    views.connect_visible_child_notify({
        let update = update.clone();
        move |_| update()
    });
    editor
        .view()
        .buffer()
        .connect_has_selection_notify(move |_| update());
}

fn view_title() -> String {
    gettext("Darlings")
}

fn section_heading() -> String {
    gettext("Darlings from this chapter")
}

/// What the view says while there is no Darling.
fn empty_line() -> gtk::Label {
    let label = gtk::Label::builder()
        .label(gettext(
            "Text you move to Darlings and chapters you delete wait here.",
        ))
        .wrap(true)
        .justify(gtk::Justification::Center)
        .margin_top(ENTRY_SPACE)
        .build();
    label.add_css_class("page-muted");
    label
}

/// Where a Darling came from: the number its chapter has now, while the book
/// holds it, and the title it had when the text was cut. A chapter that left the book
/// without a title has neither.
fn origin(darling: &Darling, chapters: &[(Uuid, PageRole)]) -> Option<String> {
    let origin = darling.origin.as_ref()?;
    let place = chapters.iter().find(|(id, _)| *id == origin.chapter);
    let number = place.map(|(_, role)| chapter_label::name(*role));
    let title = origin.title.clone();
    let parts: Vec<String> = number.into_iter().chain(title).collect();
    if parts.is_empty() {
        return Some(gettext("Deleted chapter"));
    }
    Some(parts.join(" · "))
}

#[cfg(test)]
mod tests {
    use super::*;
    use stesura_core::editing_session::EditingSession;
    use stesura_core::storage::Library;

    #[test]
    fn the_origin_names_the_chapter_as_it_is_now_and_the_title_it_had() {
        let root = tempfile::tempdir().unwrap();
        let library = Library::open(root.path()).unwrap();
        let mut book = library.create("Book", "it-IT").unwrap();
        let first = book.manifest.chapters[0].id;
        library.save_chapter(&mut book, first, "alfa beta").unwrap();
        let mut session = EditingSession::open(library, book.manifest.book.id).unwrap();
        let at = |offset| Position {
            chapter: first,
            offset,
        };
        let _ = session.cut_to_darlings(at(0), at(4), None).unwrap();
        let role = session.manuscript().role_of(first).unwrap();
        let mut darling = session.manuscript().items().darlings()[0].clone();
        assert_eq!(origin(&darling, &[(first, role)]).unwrap(), "Chapter 1");
        darling.origin.as_mut().unwrap().title = Some("Harbor".to_owned());
        assert_eq!(
            origin(&darling, &[(first, role)]).unwrap(),
            "Chapter 1 · Harbor"
        );
        assert_eq!(origin(&darling, &[]).unwrap(), "Harbor");
        darling.origin.as_mut().unwrap().title = None;
        assert_eq!(origin(&darling, &[]).unwrap(), "Deleted chapter");
        darling.origin = None;
        assert_eq!(origin(&darling, &[(first, role)]), None);
    }
}
