//! Snapshots of the open book: Take Snapshot, the list beside the Darlings, the
//! reading page and what is restored from it (STO-07 to STO-09, NOT-06, BEN-15).
//!
//! The list is a section of the MARGIN pane that shows while the Darlings view
//! does. Choosing a snapshot puts its page in the place of the Darlings; leaving
//! the view closes it. Files are read and written off the main thread, except for a
//! restore, which is a structural edit like any other.

use std::cell::{Cell, RefCell};
use std::fs;
use std::path::Path;
use std::rc::{Rc, Weak};
use std::sync::Arc;
use std::time::Duration;

use adw::prelude::*;
use gettextrs::{gettext, ngettext, pgettext};
use gtk::{gio, glib};
use stesura_core::calendar::Calendar;
use stesura_core::editing_session::{EditOutcome, FlushState, RestoreScope};
use stesura_core::storage::{Library, Snapshot, SnapshotInfo, SnapshotKind, SnapshotList};
use stesura_core::Error;
use uuid::Uuid;

use super::accelerators::SHORTCUTS;
use super::book_editor::BookEditor;
use super::darling_tools::{DarlingTools, DARLINGS};
use super::hosts::margin_host::MarginSection;
use super::hosts::menu_host::table_entry;
use super::hosts::slots::{order_of, MARGIN_ORDER};
use super::hosts::{HostItem, Owner};
use super::outline_list::word_count;
use super::snapshot_page::{taken, SnapshotPage};
use super::undo_toast::UndoToast;
use super::window_actions::WindowActions;
use super::writing_day::SystemCalendar;
use super::{accelerators, cut_date, error_text, failure_text, step_render, style};

/// The id of the MARGIN section and of the page beside the Darlings.
const SNAPSHOTS: &str = "snapshots";
/// How long Take Snapshot waits for the text to be saved.
const SAVE_BUDGET: Duration = Duration::from_secs(5);
/// Pause between two looks at whether it is.
const SAVE_POLL: Duration = Duration::from_millis(25);

/// The snapshot tools of one open book.
pub(super) struct SnapshotTools {
    editor: Weak<BookEditor>,
    library: Library,
    book: Uuid,
    undo_toast: Rc<UndoToast>,
    /// Writes a title that is still being typed.
    commit_fields: Rc<dyn Fn()>,
    /// The pages of the Darlings view, of which one is ours.
    pages: gtk::Stack,
    page: SnapshotPage,
    section: gtk::Box,
    list: gtk::ListBox,
    /// What the section says while the list cannot say it.
    note: gtk::Label,
    listed: RefCell<Vec<SnapshotInfo>>,
    /// The row opened last, which gets the focus back.
    last_row: Cell<i32>,
    open: RefCell<Option<Rc<Snapshot>>>,
    /// True from Take Snapshot to its end: a second key press adds nothing.
    taking: Cell<bool>,
    copy: gio::SimpleAction,
    actions: WindowActions,
}

impl SnapshotTools {
    /// Adds the actions to `map`, the entry to the main menu, the section to the
    /// MARGIN pane and the page to the view of `darlings`. From here on the session
    /// takes the snapshot of the day by itself.
    pub(super) fn install(
        editor: &Rc<BookEditor>,
        map: &impl IsA<gio::ActionMap>,
        library: Library,
        darlings: &DarlingTools,
        undo_toast: Rc<UndoToast>,
        commit_fields: Rc<dyn Fn()>,
    ) -> Rc<Self> {
        editor
            .session()
            .borrow_mut()
            .set_calendar(Arc::new(SystemCalendar));
        let this = Rc::new_cyclic(|weak: &Weak<Self>| {
            let mut actions = WindowActions::default();
            let run = |handler: fn(&Rc<Self>)| {
                let weak = weak.clone();
                move || {
                    if let Some(this) = weak.upgrade() {
                        handler(&this);
                    }
                }
            };
            actions.add(map, "take-snapshot", run(Self::take));
            actions.add(map, "snapshots", run(Self::show_list));
            let copy = actions.add(map, "snapshot-to-darlings", run(Self::copy_to_darlings));
            copy.set_enabled(false);
            let list = style::section_list();
            list.update_property(&[gtk::accessible::Property::Label(&section_heading())]);
            let note = gtk::Label::builder().wrap(true).xalign(0.0).build();
            note.add_css_class("dim-label");
            let section = gtk::Box::new(gtk::Orientation::Vertical, 12);
            section.append(&list);
            section.append(&note);
            let button = style::add_row(&accelerators::label_of("win.take-snapshot"));
            button.set_action_name(Some("win.take-snapshot"));
            section.append(&button);
            Self {
                editor: Rc::downgrade(editor),
                library,
                book: editor.session().borrow().manifest().book.id,
                undo_toast,
                commit_fields,
                pages: darlings.pages().clone(),
                page: SnapshotPage::new(),
                section,
                list,
                note,
                listed: RefCell::default(),
                last_row: Cell::new(0),
                open: RefCell::default(),
                taking: Cell::new(false),
                copy,
                actions,
            }
        });
        this.pages.add_named(this.page.widget(), Some(SNAPSHOTS));
        this.register(editor);
        this.connect(editor);
        this.follow_view(editor);
        this
    }

    fn register(&self, editor: &BookEditor) {
        let section = MarginSection {
            id: SNAPSHOTS,
            owner: Owner::Shell,
            order: order_of(MARGIN_ORDER, SNAPSHOTS),
            heading: section_heading,
            widget: self.section.clone().upcast(),
        };
        let entry = table_entry(SHORTCUTS, "win.snapshots", 0, false);
        let hosts = &editor.page().hosts;
        for (slot, item) in [
            ("margin", HostItem::Margin(section)),
            ("main-menu.output", HostItem::Menu(entry)),
        ] {
            hosts
                .register(slot, item)
                .expect("the snapshots are registered once per book");
        }
    }

    /// Connects the list, the page and the views. Every closure holds the tools
    /// weakly.
    fn connect(self: &Rc<Self>, editor: &Rc<BookEditor>) {
        let run = |handler: fn(&Rc<Self>)| {
            let weak = Rc::downgrade(self);
            move || {
                if let Some(this) = weak.upgrade() {
                    handler(&this);
                }
            }
        };
        self.list.connect_row_activated({
            let weak = Rc::downgrade(self);
            move |_, row| {
                if let Some(this) = weak.upgrade() {
                    this.open_row(row.index());
                }
            }
        });
        let controls = &self.page.controls;
        controls.back.connect_clicked({
            let back = run(Self::close_page);
            move |_| back()
        });
        controls.restore_chapter.connect_clicked({
            let restore = run(|this| {
                if let Some(chapter) = this.page.selected_chapter() {
                    this.restore(RestoreScope::Chapter(chapter));
                }
            });
            move |_| restore()
        });
        controls.restore_book.connect_clicked({
            let restore = run(|this| this.restore(RestoreScope::Book));
            move |_| restore()
        });
        controls.delete.connect_clicked({
            let delete = run(Self::delete_open);
            move |_| delete()
        });
        controls.chapters.connect_selected_notify({
            let show = run(Self::show_chapter);
            move |_| show()
        });
        // Esc leaves the page, as it leaves whatever covers another.
        let keys = gtk::EventControllerKey::new();
        let back = run(Self::close_page);
        keys.connect_key_pressed(move |_, key, _, _| {
            if key != gtk::gdk::Key::Escape {
                return glib::Propagation::Proceed;
            }
            back();
            glib::Propagation::Stop
        });
        self.page.widget().add_controller(keys);

        let views = editor.page().hosts.views.stack().clone();
        let follow = run(|this| {
            if let Some(editor) = this.editor.upgrade() {
                this.follow_view(&editor);
            }
        });
        views.connect_visible_child_notify(move |_| follow());
        let refresh = run(|this| {
            if let Some(editor) = this.editor.upgrade() {
                this.page.set_zoom(editor.surface().zoom());
            }
        });
        refresh();
        editor.connect_chrome_refreshed(refresh);
    }

    /// Removes the actions from `map`.
    pub(super) fn uninstall(&self, map: &impl IsA<gio::ActionMap>) {
        self.actions.remove_from(map);
    }

    /// The section shows beside the Darlings alone, and the page goes with them.
    fn follow_view(self: &Rc<Self>, editor: &BookEditor) {
        let here = editor.page().hosts.views.visible() == DARLINGS;
        self.section.set_visible(here);
        if here {
            self.load_list();
        } else {
            self.close_page();
        }
    }

    /// Saves the book and takes a snapshot of it.
    fn take(self: &Rc<Self>) {
        let Some(editor) = self.editor.upgrade() else {
            return;
        };
        if self.taking.replace(true) {
            return;
        }
        (self.commit_fields)();
        editor.pump().request_flush();
        let weak = Rc::downgrade(self);
        glib::spawn_future_local(async move {
            let saved = wait_saved(&weak).await;
            let Some(this) = weak.upgrade() else {
                return;
            };
            let message = if saved {
                this.take_saved().await
            } else {
                gettext("No snapshot was taken, because the text could not be saved.")
            };
            this.taking.set(false);
            this.say(&message);
        });
    }

    /// Takes a snapshot of the book on disk and returns what to say about it.
    async fn take_saved(self: &Rc<Self>) -> String {
        let Some(moment) = SystemCalendar.now() else {
            return gettext("The snapshot could not be taken.");
        };
        let (library, book) = (self.library.clone(), self.book);
        let taken = gio::spawn_blocking(move || library.take_manual_snapshot(book, moment)).await;
        match taken {
            Ok(Ok(Some(_))) => {
                self.load_list();
                gettext("Snapshot taken")
            }
            Ok(Ok(None)) => gettext("Nothing has changed since the last snapshot"),
            Ok(Err(error)) => error_text::message(&error),
            Err(_) => gettext("The snapshot could not be taken."),
        }
    }

    /// Shows the Darlings view with the list beside it.
    fn show_list(self: &Rc<Self>) {
        let Some(editor) = self.editor.upgrade() else {
            return;
        };
        let page = editor.page();
        page.hosts.views.show(DARLINGS);
        if !page.project.shows_margin() {
            page.project.toggle_margin();
        }
        self.focus_list();
    }

    fn focus_list(&self) {
        let last = self.list.row_at_index(self.last_row.get());
        match last.or_else(|| self.list.row_at_index(0)) {
            Some(row) => row.grab_focus(),
            None => self.section.child_focus(gtk::DirectionType::TabForward),
        };
    }

    /// Reads the snapshots of the book and fills the list with them.
    fn load_list(self: &Rc<Self>) {
        let weak = Rc::downgrade(self);
        let (library, book) = (self.library.clone(), self.book);
        glib::spawn_future_local(async move {
            let read = gio::spawn_blocking(move || library.snapshots(book)).await;
            if let (Some(this), Ok(read)) = (weak.upgrade(), read) {
                this.fill_list(read);
            }
        });
    }

    fn fill_list(&self, read: Result<SnapshotList, Error>) {
        let (snapshots, note) = match read {
            Ok(list) => {
                let note = note_of(&list);
                (list.snapshots, note)
            }
            Err(error) => (Vec::new(), Some(error_text::message(&error))),
        };
        self.note.set_visible(note.is_some());
        self.note.set_label(&note.unwrap_or_default());
        self.list.set_visible(!snapshots.is_empty());
        // The rows with their focus stay when there is nothing new to show.
        if *self.listed.borrow() == snapshots {
            return;
        }
        self.list.remove_all();
        for info in &snapshots {
            let row = adw::ActionRow::builder()
                .title(taken(info))
                .subtitle(described(info))
                .use_markup(false)
                .activatable(true)
                .build();
            self.list.append(&row);
        }
        self.listed.replace(snapshots);
    }

    /// Reads the snapshot of row `row` and shows it.
    fn open_row(self: &Rc<Self>, row: i32) {
        let index = usize::try_from(row).ok();
        let id = index.and_then(|index| self.listed.borrow().get(index).map(|i| i.id.clone()));
        let Some(id) = id else {
            return;
        };
        self.last_row.set(row);
        let weak = Rc::downgrade(self);
        let (library, book) = (self.library.clone(), self.book);
        glib::spawn_future_local(async move {
            let read = gio::spawn_blocking(move || library.read_snapshot(book, &id)).await;
            let Some(this) = weak.upgrade() else {
                return;
            };
            match read {
                Ok(Ok(snapshot)) => this.show_page(Rc::new(snapshot)),
                Ok(Err(error)) => this.say(&error_text::message(&error)),
                Err(_) => this.say(&error_text::message(&Error::InvalidSnapshot)),
            }
        });
    }

    fn show_page(self: &Rc<Self>, snapshot: Rc<Snapshot>) {
        let Some(editor) = self.editor.upgrade() else {
            return;
        };
        // The author may have gone elsewhere while it was read.
        if editor.page().hosts.views.visible() != DARLINGS {
            return;
        }
        // The chapter on screen stays while the author goes through the snapshots.
        let chapter = self
            .open
            .borrow()
            .as_ref()
            .and_then(|_| self.page.selected_chapter())
            .unwrap_or_else(|| editor.shown_chapter());
        self.open.replace(None);
        self.page.list_chapters(&snapshot, chapter);
        self.open.replace(Some(snapshot));
        self.show_chapter();
        self.pages.set_visible_child_name(SNAPSHOTS);
        let project = &editor.page().project;
        // A pane that lies over the page would hide what was asked for.
        if project.observed().margin_collapsed && project.shows_margin() {
            project.toggle_margin();
        }
        self.page.grab_focus();
    }

    /// Shows the chapter selected in the list of the page.
    fn show_chapter(self: &Rc<Self>) {
        let open = self.open.borrow().clone();
        let (Some(editor), Some(snapshot)) = (self.editor.upgrade(), open) else {
            return;
        };
        self.page
            .show(&snapshot, editor.session().borrow().manuscript());
        self.copy.set_enabled(false);
        let copy = self.copy.downgrade();
        self.page
            .text()
            .buffer()
            .connect_has_selection_notify(move |buffer| {
                if let Some(copy) = copy.upgrade() {
                    copy.set_enabled(buffer.has_selection());
                }
            });
    }

    /// Puts the Darlings back in the place of the page.
    fn close_page(self: &Rc<Self>) {
        if self.open.take().is_none() {
            return;
        }
        self.copy.set_enabled(false);
        self.pages.set_visible_child_name(DARLINGS);
        let editor = self.editor.upgrade();
        if editor.is_some_and(|editor| editor.page().hosts.views.visible() == DARLINGS) {
            self.focus_list();
        }
    }

    /// Restores what `scope` says of the open snapshot, with Undo.
    fn restore(self: &Rc<Self>, scope: RestoreScope) {
        let open = self.open.borrow().clone();
        let (Some(editor), Some(snapshot)) = (self.editor.upgrade(), open) else {
            return;
        };
        (self.commit_fields)();
        self.undo_toast.dismiss();
        let result = {
            let mut session = editor.session().borrow_mut();
            session.restore_snapshot(&snapshot, scope, cut_date::today())
        };
        match result {
            Ok(Some(step)) => {
                step_render::present(&editor, &step);
                editor.page().area.grab_focus();
                let message = match scope {
                    RestoreScope::Chapter(_) => gettext("Chapter restored"),
                    RestoreScope::Book => gettext("Book restored"),
                };
                self.undo_toast.offer(&editor.view().buffer(), &message);
            }
            Ok(None) => self.say(&match scope {
                RestoreScope::Chapter(_) => gettext("The chapter is the same as in the snapshot"),
                RestoreScope::Book => gettext("The book is the same as in the snapshot"),
            }),
            Err(error) => {
                self.say(&failure_text::session_error(&error));
                editor.refresh_chrome();
            }
        }
    }

    /// Copies the selected passage to the Darlings; the text of the book stays.
    fn copy_to_darlings(self: &Rc<Self>) {
        let open = self.open.borrow().clone();
        let (Some(editor), Some(snapshot)) = (self.editor.upgrade(), open) else {
            return;
        };
        let chapter = self.page.selected_chapter();
        let chapter = chapter.and_then(|chapter| snapshot.chapter(chapter));
        let (Some(chapter), Some(range)) = (chapter, self.page.selection()) else {
            return;
        };
        self.undo_toast.dismiss();
        let result = {
            let mut session = editor.session().borrow_mut();
            session.keep_in_darlings(&chapter, range, cut_date::today())
        };
        match result {
            Ok(EditOutcome::Applied { .. }) => {
                editor.pump().rearm();
                editor.refresh_chrome();
                self.undo_toast
                    .offer(&editor.view().buffer(), &gettext("Copied to Darlings"));
            }
            Ok(_) => self.say(&gettext("The selection has no words")),
            Err(error) => self.say(&error_text::message(&error)),
        }
    }

    /// Deletes the open snapshot: to the trash of the system, or for good if the
    /// author agrees where there is none.
    fn delete_open(self: &Rc<Self>) {
        let id = self
            .open
            .borrow()
            .as_ref()
            .map(|open| open.info().id.clone());
        let Some(id) = id else {
            return;
        };
        self.close_page();
        let weak = Rc::downgrade(self);
        let (library, book) = (self.library.clone(), self.book);
        glib::spawn_future_local(async move {
            let trash = |folder: &Path| {
                gio::File::for_path(folder)
                    .trash(gio::Cancellable::NONE)
                    .map_err(std::io::Error::other)
            };
            let (from, wanted) = (library.clone(), id.clone());
            let trashed =
                gio::spawn_blocking(move || from.delete_snapshot(book, &wanted, trash)).await;
            let Some(this) = weak.upgrade() else {
                return;
            };
            if let Ok(Ok(())) = trashed {
                this.load_list();
                this.say(&gettext("Snapshot moved to the trash"));
                return;
            }
            // A folder granted by the document portal has no trash, for one.
            if !this.agrees_to_lose().await {
                return;
            }
            let for_good =
                move || library.delete_snapshot(book, &id, |folder| fs::remove_dir_all(folder));
            let deleted = gio::spawn_blocking(for_good).await;
            this.load_list();
            this.say(&match deleted {
                Ok(Ok(())) => gettext("Snapshot deleted"),
                Ok(Err(error)) => error_text::message(&error),
                Err(_) => gettext("The snapshot could not be deleted."),
            });
        });
    }

    /// Asks whether a snapshot that cannot go to the trash is to be deleted for good.
    async fn agrees_to_lose(&self) -> bool {
        const DELETE: &str = "delete";
        const CANCEL: &str = "cancel";
        let dialog = adw::AlertDialog::new(
            Some(&gettext("Delete Snapshot Permanently?")),
            Some(&gettext(
                "It cannot be moved to the trash. The book stays as it is.",
            )),
        );
        dialog.add_response(CANCEL, &pgettext("dialog response", "Cancel"));
        dialog.add_response(DELETE, &gettext("Delete"));
        dialog.set_response_appearance(DELETE, adw::ResponseAppearance::Destructive);
        dialog.set_default_response(Some(CANCEL));
        dialog.set_close_response(CANCEL);
        dialog.choose_future(Some(&self.pages)).await == DELETE
    }

    fn say(&self, message: &str) {
        if let Some(editor) = self.editor.upgrade() {
            (editor.page().toast)(message);
        }
    }

    /// The page and the rows, for the smoke.
    pub(super) fn parts(&self) -> (&SnapshotPage, &gtk::ListBox) {
        (&self.page, &self.list)
    }
}

/// Waits until the text of the book is saved, or until it is late: then the last
/// text saved is a moment old, and good enough. `false` when a save failed or the
/// book is gone.
async fn wait_saved(tools: &Weak<SnapshotTools>) -> bool {
    let start = std::time::Instant::now();
    loop {
        let Some(editor) = tools.upgrade().and_then(|tools| tools.editor.upgrade()) else {
            return false;
        };
        let state = editor.session().borrow().flush_state().clone();
        drop(editor);
        match state {
            FlushState::Clean => return true,
            FlushState::Failed(_) => return false,
            FlushState::Dirty if start.elapsed() >= SAVE_BUDGET => return true,
            FlushState::Dirty => glib::timeout_future(SAVE_POLL).await,
        }
    }
}

fn section_heading() -> String {
    gettext("Snapshots")
}

/// The second line of a row: who took the snapshot and how long the book was.
fn described(info: &SnapshotInfo) -> String {
    let kind = match info.kind {
        SnapshotKind::Manual => gettext("Taken by you"),
        SnapshotKind::Daily => gettext("Start of the day"),
        SnapshotKind::BeforeRestore => gettext("Before a restore"),
    };
    format!("{kind} · {}", word_count(info.words))
}

/// What the section adds to `list`: how to begin, or what could not be read.
fn note_of(list: &SnapshotList) -> Option<String> {
    if list.unreadable > 0 {
        let count = u32::try_from(list.unreadable).unwrap_or(u32::MAX);
        return Some(
            ngettext(
                "{count} snapshot is damaged and is not listed.",
                "{count} snapshots are damaged and are not listed.",
                count,
            )
            .replace("{count}", &list.unreadable.to_string()),
        );
    }
    list.snapshots
        .is_empty()
        .then(|| gettext("Stesura takes one before the first change of each day."))
}

#[cfg(test)]
mod tests {
    use super::*;
    use stesura_core::calendar::Moment;
    use stesura_core::manuscript::CutDate;

    fn list() -> (tempfile::TempDir, SnapshotList) {
        let root = tempfile::tempdir().unwrap();
        let library = Library::open(root.path()).unwrap();
        let book = library.create("Book", "it-IT").unwrap().manifest.book.id;
        let moment = Moment {
            seconds: 0,
            day: CutDate::new(1970, 1, 1).unwrap(),
        };
        library.take_manual_snapshot(book, moment).unwrap().unwrap();
        (root, library.snapshots(book).unwrap())
    }

    #[test]
    fn a_row_says_when_why_and_how_long() {
        let (_root, list) = list();
        let mut info = list.snapshots[0].clone();
        assert!(taken(&info).contains("1970"), "{}", taken(&info));
        assert_eq!(described(&info), "Taken by you · 0 words");
        info.kind = SnapshotKind::Daily;
        info.words = 1;
        assert_eq!(described(&info), "Start of the day · 1 word");
    }

    #[test]
    fn the_note_tells_how_to_begin_and_what_is_damaged() {
        let (_root, mut list) = list();
        assert_eq!(note_of(&list), None);
        list.unreadable = 2;
        assert!(note_of(&list).unwrap().starts_with("2 snapshots are"));
        list.unreadable = 0;
        list.snapshots.clear();
        assert!(note_of(&list).unwrap().contains("first change"));
    }
}
