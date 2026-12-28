//! The pages, the chapters and the names of a bound shelf (BND-02 to BND-04, mockup 68).
//!
//! Every change is written at once. A page opens in the editor, where it is written and
//! can be removed; the order is changed here, with the pointer or with the keys that move
//! a chapter in the BOOK pane.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use adw::prelude::*;
use gettextrs::{gettext, pgettext};
use gtk::{gdk, gio, glib};
use stesura_core::page_kind::{ChapterKind, PageRole};
use stesura_core::storage::{BookState, Chapter, ShelfPlace};
use stesura_core::volume::{self, outline, Arrangement, Entry};
use uuid::Uuid;

use super::binding::{summary, Bound};
use crate::ui::corner_status::words_label;
use crate::ui::error_text::message;
use crate::ui::rename_popover::validate_title;
use crate::ui::window::Workspace;
use crate::ui::{chapter_label, failure_text, page_menu};

const WIDTH: i32 = 660;

/// A line being dragged, by its number. A type of its own, so that nothing else can be
/// dropped among the pages.
#[derive(Clone, Copy, Debug, glib::Boxed)]
#[boxed_type(name = "StesuraDraggedVolumeLine")]
struct DraggedLine(u32);

/// The dialog of one volume, while it is on screen.
pub(in crate::ui) struct VolumeDialog {
    state: std::rc::Weak<Workspace>,
    volume: Uuid,
    dialog: adw::Dialog,
    title: adw::WindowTitle,
    export: gtk::Button,
    name: adw::EntryRow,
    author: adw::EntryRow,
    pages: gtk::ListBox,
    add: adw::ButtonRow,
    /// The lines on screen, as [`outline`] orders them, with the page or book of each.
    lines: RefCell<Vec<Line>>,
    order: RefCell<Arrangement>,
    parts: adw::SwitchRow,
    continuous: adw::SwitchRow,
    /// True while the dialog sets its own switches.
    is_filling: Cell<bool>,
}

struct Line {
    id: Uuid,
    entry: Entry,
    row: adw::ActionRow,
}

impl Workspace {
    /// Shows the pages and the choices of volume `id`; one whose last save was interrupted
    /// is recovered first, as a book is.
    pub(super) fn open_volume(self: &Rc<Self>, id: Uuid) {
        let Some(bound) = self.bound(id) else {
            return;
        };
        if bound.pages.state == BookState::RecoveryPending {
            self.open_book(id);
            return;
        }
        let dialog = VolumeDialog::new(self, id);
        dialog.fill(self, &bound);
        dialog.dialog.present(self.window.upgrade().as_ref());
        self.shelf.volume.replace(Some(dialog));
    }

    /// Opens page `page` of volume `id` in the editor.
    fn open_volume_page(self: &Rc<Self>, id: Uuid, page: Uuid) {
        self.open_book(id);
        let shell = self.shell.borrow();
        let navigation = shell.as_ref().map(|shell| shell.navigation().clone());
        drop(shell);
        if let Some(navigation) = navigation {
            navigation.jump_to_chapter(page);
        }
    }
}

impl VolumeDialog {
    fn new(state: &Rc<Workspace>, volume: Uuid) -> Rc<Self> {
        let title = adw::WindowTitle::new("", "");
        let export = gtk::Button::with_label(&gettext("Export…"));
        let header = adw::HeaderBar::builder().title_widget(&title).build();
        header.pack_start(&export);

        let name = adw::EntryRow::builder()
            .title(pgettext("book", "Title"))
            .build();
        let author = adw::EntryRow::builder()
            .title(pgettext("book", "Author"))
            .build();
        let about = adw::PreferencesGroup::new();
        about.add(&name);
        about.add(&author);

        let pages = gtk::ListBox::builder()
            .selection_mode(gtk::SelectionMode::None)
            .build();
        pages.add_css_class("boxed-list");
        pages.set_widget_name("volume-pages");
        let named = gettext("Pages");
        pages.update_property(&[gtk::accessible::Property::Label(&named)]);
        let add = adw::ButtonRow::builder()
            .title(gettext("Add Page"))
            .start_icon_name("list-add-symbolic")
            .build();
        let own = adw::PreferencesGroup::builder().title(named).build();
        own.add(&pages);

        let parts = adw::SwitchRow::builder()
            .title(gettext("Each Book Is a Part"))
            .subtitle(gettext("Its title has a page of its own"))
            .build();
        let continuous = adw::SwitchRow::builder()
            .title(gettext("Number Chapters Through the Whole Book"))
            .subtitle(gettext("Otherwise each book starts again from 1"))
            .build();
        let chapters = adw::PreferencesGroup::builder()
            .title(gettext("Chapters"))
            .build();
        chapters.add(&parts);
        chapters.add(&continuous);
        let unbind = adw::ButtonRow::builder().title(gettext("Unbind")).build();
        let last = adw::PreferencesGroup::new();
        last.add(&unbind);

        let page = adw::PreferencesPage::new();
        for group in [&about, &own, &chapters, &last] {
            page.add(group);
        }
        let view = adw::ToolbarView::new();
        view.add_top_bar(&header);
        view.set_content(Some(&page));
        let dialog = adw::Dialog::builder()
            .content_width(WIDTH)
            .content_height(770)
            .child(&view)
            .build();
        dialog.set_widget_name("volume-dialog");
        let this = Rc::new(Self {
            state: Rc::downgrade(state),
            volume,
            dialog,
            title,
            export,
            name,
            author,
            pages,
            add,
            lines: RefCell::default(),
            order: RefCell::new(Arrangement::of(0, 0, 0)),
            parts,
            continuous,
            is_filling: Cell::new(false),
        });
        this.connect(&unbind);
        this
    }

    fn connect(self: &Rc<Self>, unbind: &adw::ButtonRow) {
        self.export.connect_clicked(self.run(|this, state| {
            // One dialog at a time: the choice of the format takes this place.
            this.dialog.close();
            state.export_volume(this.volume);
        }));
        unbind.connect_activated(self.run(|this, state| {
            this.dialog.close();
            state.unbind(this.volume);
        }));
        for entry in [&self.name, &self.author] {
            entry.connect_entry_activated(self.run(|this, state| this.keep_names(state)));
            // Leaving the field is enough: there is nothing to confirm in this dialog.
            let focus = gtk::EventControllerFocus::new();
            focus.connect_leave(self.run(|this, state| this.keep_names(state)));
            entry.add_controller(focus);
        }
        self.name.connect_changed(|name| {
            if matches!(validate_title(&name.text()), Ok(Some(_))) {
                name.remove_css_class("error");
            } else {
                name.add_css_class("error");
            }
        });
        for switch in [&self.parts, &self.continuous] {
            switch.connect_active_notify(self.run(|this, state| this.keep_numbering(state)));
        }
        self.add
            .connect_activated(self.run(|this, _| this.offer_kinds()));
        let action = gio::SimpleAction::new("add-page", Some(glib::VariantTy::STRING));
        let weak = Rc::downgrade(self);
        action.connect_activate(move |_, target| {
            let this = weak.upgrade();
            let state = this.as_ref().and_then(|this| this.state.upgrade());
            if let (Some(this), Some(state), Some(kind)) = (this, state, page_menu::kind_of(target))
            {
                this.add_page(&state, kind);
            }
        });
        let group = gio::SimpleActionGroup::new();
        group.add_action(&action);
        self.dialog.insert_action_group("volume", Some(&group));
        self.dialog.connect_closed(self.run(|this, state| {
            this.keep_names(state);
            let is_own = |open: &Rc<Self>| Rc::ptr_eq(open, this);
            if state.shelf.volume.borrow().as_ref().is_some_and(is_own) {
                state.shelf.volume.take();
            }
        }));
    }

    /// A handler that needs the dialog and the workspace, and does nothing without them.
    fn run<W>(self: &Rc<Self>, run: fn(&Rc<Self>, &Rc<Workspace>)) -> impl Fn(&W) + 'static {
        let weak = Rc::downgrade(self);
        move |_| {
            let this = weak.upgrade();
            let state = this.as_ref().and_then(|this| this.state.upgrade());
            if let (Some(this), Some(state)) = (this, state) {
                run(&this, &state);
            }
        }
    }

    /// Shows what is on disk now; the dialog closes when its volume is gone.
    fn show_again(self: &Rc<Self>, state: &Rc<Workspace>) {
        state.refresh_library();
        match state.bound(self.volume) {
            Some(bound) => self.fill(state, &bound),
            None => {
                self.dialog.close();
            }
        }
    }

    fn fill(self: &Rc<Self>, state: &Rc<Workspace>, bound: &Bound) {
        let manifest = &bound.pages.manifest;
        let books = state.books_of(&bound.volume);
        self.dialog.set_title(&manifest.book.title);
        self.title.set_title(&manifest.book.title);
        self.title.set_subtitle(&summary(books.len(), None));
        let count = books.len();
        let words = &state.shelf.words;
        words.follow(&self.title, &books, move |title, words| {
            title.set_subtitle(&summary(count, Some(words)));
        });
        self.export.set_visible(!books.is_empty());
        let author = manifest.book.author.as_deref().unwrap_or_default();
        for (entry, text) in [
            (&self.name, manifest.book.title.as_str()),
            (&self.author, author),
        ] {
            if entry.text() != text {
                entry.set_text(text);
            }
        }
        self.is_filling.set(true);
        self.parts.set_active(bound.volume.numbering.parts);
        self.continuous
            .set_active(bound.volume.numbering.continuous);
        self.is_filling.set(false);
        self.fill_pages(state, bound, &books);
    }

    fn fill_pages(self: &Rc<Self>, state: &Rc<Workspace>, bound: &Bound, books: &[Uuid]) {
        let own = &bound.pages.manifest.chapters;
        let kinds: Vec<_> = own.iter().map(|page| (page.id, page.kind)).collect();
        let before = bound.volume.books.index(&kinds);
        self.order
            .replace(Arrangement::of(own.len(), before, books.len()));
        self.pages.remove_all();
        let mut lines = Vec::new();
        let mut parts = 0;
        for entry in outline(own.len(), before, books.len()) {
            let (id, row) = match entry {
                Entry::Page(page) => {
                    let page = &own[page];
                    parts += usize::from(page.kind == ChapterKind::Part);
                    (page.id, page_row(page, parts))
                }
                Entry::Book(book) => {
                    let id = books[book];
                    parts += usize::from(bound.volume.numbering.parts);
                    let part = bound.volume.numbering.parts.then_some(parts);
                    let details = state.shelf.details_of(id);
                    let title = details.map(|details| details.title).unwrap_or_default();
                    (id, book_row(state, id, &title, part))
                }
            };
            self.connect_line(&row, lines.len(), id, entry);
            self.pages.append(&row);
            lines.push(Line { id, entry, row });
        }
        self.pages.append(&self.add);
        self.lines.replace(lines);
    }

    /// Lets line `index` be opened, dragged, dropped on and moved with the keys.
    fn connect_line(self: &Rc<Self>, row: &adw::ActionRow, index: usize, id: Uuid, entry: Entry) {
        let weak = Rc::downgrade(self);
        row.connect_activated(move |_| {
            let Some(this) = weak.upgrade() else { return };
            let Some(state) = this.state.upgrade() else {
                return;
            };
            this.dialog.close();
            match entry {
                Entry::Page(_) => state.open_volume_page(this.volume, id),
                Entry::Book(_) => state.open_book(id),
            }
        });
        let line = DraggedLine(u32::try_from(index).unwrap_or(u32::MAX));
        let source = gtk::DragSource::builder()
            .actions(gdk::DragAction::MOVE)
            .content(&gdk::ContentProvider::for_value(&line.to_value()))
            .build();
        let dragged = row.downgrade();
        source.connect_drag_begin(move |source, _| {
            if let Some(row) = dragged.upgrade() {
                source.set_icon(Some(&gtk::WidgetPaintable::new(Some(&row))), 0, 0);
            }
        });
        row.add_controller(source);
        let target = gtk::DropTarget::new(DraggedLine::static_type(), gdk::DragAction::MOVE);
        let (weak, over) = (Rc::downgrade(self), row.downgrade());
        target.connect_drop(move |_, value, _, y| {
            let (Some(this), Some(row), Ok(DraggedLine(from))) =
                (weak.upgrade(), over.upgrade(), value.get())
            else {
                return false;
            };
            let below = y * 2.0 > f64::from(row.height());
            let from = usize::try_from(from).unwrap_or(usize::MAX);
            let next = this.order.borrow().moved(from, index + usize::from(below));
            // After the drop: the rows it ends on are built again.
            glib::idle_add_local_once(move || this.arrange(from, next));
            true
        });
        row.add_controller(target);
        let keys = gtk::ShortcutController::new();
        for (key, forward) in [
            ("<Primary><Shift>Up", false),
            ("<Primary><Shift>Down", true),
        ] {
            let weak = Rc::downgrade(self);
            keys.add_shortcut(gtk::Shortcut::new(
                gtk::ShortcutTrigger::parse_string(key),
                Some(gtk::CallbackAction::new(move |_, _| {
                    if let Some(this) = weak.upgrade() {
                        let next = this.order.borrow().stepped(index, forward);
                        if let Some(next) = next {
                            this.arrange(index, next);
                        }
                    }
                    glib::Propagation::Stop
                })),
            ));
        }
        row.add_controller(keys);
    }

    /// Writes the order `next`, in which line `from` has moved, and keeps the focus on it.
    fn arrange(self: &Rc<Self>, from: usize, next: Arrangement) {
        let Some(state) = self.state.upgrade() else {
            return;
        };
        let before = self.order.borrow().clone();
        let moved = {
            let lines = self.lines.borrow();
            lines.get(from).map(|line| (line.id, line.entry))
        };
        let (Some((id, entry)), Some(bound)) = (moved, state.bound(self.volume)) else {
            return;
        };
        if next == before {
            return;
        }
        match entry {
            Entry::Page(page) => {
                let to = next.pages.iter().position(|own| *own == page);
                let written = volume::move_page(
                    &state.library,
                    &bound.volume,
                    id,
                    to.unwrap_or(page),
                    next.before,
                );
                if let Err(error) = written {
                    state.tell(&failure_text::session_error(&error));
                }
            }
            Entry::Book(book) => {
                let books = state.books_of(&bound.volume);
                let at = next.books.iter().position(|own| *own == book);
                let after = at.and_then(|at| next.books.get(at + 1));
                let place = after.and_then(|after| books.get(*after));
                let place = place.map_or(ShelfPlace::End, |book| ShelfPlace::Before(*book));
                let shelf = bound.volume.shelf;
                state.change_shelves(|shelves| shelves.place(id, shelf, place));
            }
        }
        self.show_again(&state);
        self.focus_line(id);
    }

    fn focus_line(&self, id: Uuid) {
        if let Some(line) = self.lines.borrow().iter().find(|line| line.id == id) {
            line.row.grab_focus();
        }
    }

    /// The kinds of page a volume can have, under Add Page. The chapters are those of the
    /// books, and so are the Parts.
    fn offer_kinds(&self) {
        let has_contents = {
            let state = self.state.upgrade();
            let bound = state.and_then(|state| state.bound(self.volume));
            bound.is_some_and(|bound| {
                let mut pages = bound.pages.manifest.chapters.iter();
                pages.any(|page| page.kind == ChapterKind::Contents)
            })
        };
        let menu = page_menu::kinds_menu("volume.add-page", |kind| match kind {
            ChapterKind::Chapter | ChapterKind::Part => false,
            ChapterKind::Contents => !has_contents,
            _ => true,
        });
        let popover = gtk::PopoverMenu::from_model(Some(&menu));
        popover.set_parent(&self.add);
        popover.connect_closed(|popover| {
            let popover = popover.clone();
            glib::idle_add_local_once(move || popover.unparent());
        });
        popover.popup();
    }

    fn add_page(self: &Rc<Self>, state: &Rc<Workspace>, kind: ChapterKind) {
        let Some(bound) = state.bound(self.volume) else {
            return;
        };
        let added = volume::add_page(&state.library, &bound.volume, kind);
        self.show_again(state);
        match added {
            Ok(page) => self.focus_line(page),
            Err(error) => state.tell(&failure_text::session_error(&error)),
        }
    }

    /// Writes the title and the author when they changed. A title that a book cannot have
    /// goes back to the one it had.
    fn keep_names(self: &Rc<Self>, state: &Rc<Workspace>) {
        let Some(bound) = state.bound(self.volume) else {
            return;
        };
        let book = &bound.pages.manifest.book;
        let title = match validate_title(&self.name.text()) {
            Ok(Some(title)) => title,
            _ => {
                self.name.set_text(&book.title);
                book.title.clone()
            }
        };
        let author = Some(self.author.text().trim().to_owned()).filter(|name| !name.is_empty());
        if title == book.title && author == book.author {
            return;
        }
        let pages = state.library.volume_pages();
        let written = pages.change_book_details(self.volume, |details| {
            details.title = title;
            details.author = author;
        });
        self.show_again(state);
        if let Err(error) = written {
            state.tell(&message(&error));
        }
    }

    fn keep_numbering(self: &Rc<Self>, state: &Rc<Workspace>) {
        if self.is_filling.get() {
            return;
        }
        let (parts, continuous) = (self.parts.is_active(), self.continuous.is_active());
        let written = state.library.change_volume(self.volume, |volume| {
            volume.numbering.parts = parts;
            volume.numbering.continuous = continuous;
        });
        self.show_again(state);
        if let Err(error) = written {
            state.tell(&message(&error));
        }
    }
}

/// A line that can be dragged.
fn line_row(title: &str) -> adw::ActionRow {
    let row = adw::ActionRow::builder()
        .use_markup(false)
        .title(title)
        .activatable(true)
        .build();
    let handle = gtk::Image::from_icon_name("list-drag-handle-symbolic");
    handle.add_css_class("dim-label");
    row.add_prefix(&handle);
    let how = gettext("Shift+Ctrl+Up and Shift+Ctrl+Down move it");
    row.upcast_ref::<gtk::Widget>()
        .update_property(&[gtk::accessible::Property::Description(&how)]);
    row
}

/// The row of a page, by its title or else by its kind; `parts` counts the Parts so far.
fn page_row(page: &Chapter, parts: usize) -> adw::ActionRow {
    let role = PageRole {
        kind: page.kind,
        number: (page.kind == ChapterKind::Part).then_some(parts),
        is_alone: false,
    };
    line_row(&chapter_label::list_title(role, page.title.as_deref()))
}

/// The row of a book, with its Part and its words.
fn book_row(state: &Workspace, id: Uuid, title: &str, part: Option<usize>) -> adw::ActionRow {
    let row = line_row(title);
    if let Some(number) = part {
        row.set_subtitle(&chapter_label::name(PageRole {
            kind: ChapterKind::Part,
            number: Some(number),
            is_alone: false,
        }));
    }
    let words = gtk::Label::new(None);
    words.add_css_class("dim-label");
    row.add_suffix(&words);
    let counts = &state.shelf.words;
    counts.follow(&words, &[id], |label, words| {
        label.set_label(&words_label(words))
    });
    row
}
