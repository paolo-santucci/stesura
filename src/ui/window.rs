//! Window composition, shell actions and application start-up.

use super::error_text::message;
use super::style::{install_style, margin};
use super::{tr, tr_message, APP_ID};
use adw::prelude::*;
use gtk::{gio, glib};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use stesura_core::storage::{Library, OpenedBook};
use uuid::Uuid;

pub(super) struct Workspace {
    pub(super) library: Library,
    pub(super) current: RefCell<Option<OpenedBook>>,
    pub(super) pending: RefCell<Option<glib::SourceId>>,
    pub(super) stack: gtk::Stack,
    pub(super) title: adw::WindowTitle,
    pub(super) list: gtk::Box,
    pub(super) entry: gtk::Entry,
    pub(super) library_status: gtk::Label,
    pub(super) recovery_id: Cell<Option<Uuid>>,
    pub(super) recovery: gtk::Box,
    pub(super) confirm_recovery: gtk::Button,
    pub(super) cancel_recovery: gtk::Button,
    pub(super) editor_status: gtk::Label,
    pub(super) retry: gtk::Button,
    pub(super) editor: gtk::TextView,
}

impl Workspace {
    pub(super) fn shelf(self: &Rc<Self>) {
        if !self.flush() {
            return;
        }
        self.current.borrow_mut().take();
        self.editor.buffer().set_text("");
        self.title.set_title("Stesura");
        self.title.set_subtitle(tr("Library", "Libreria"));
        self.refresh_library();
        self.stack.set_visible_child_name("library");
        self.entry.grab_focus();
    }
}

pub(super) fn build_window(
    app: &adw::Application,
    library: Library,
) -> (adw::ApplicationWindow, Rc<Workspace>) {
    install_style();
    let title = adw::WindowTitle::new("Stesura", tr("Library", "Libreria"));
    let header = adw::HeaderBar::new();
    header.set_title_widget(Some(&title));

    let list = gtk::Box::new(gtk::Orientation::Vertical, 6);
    let entry = gtk::Entry::new();
    entry.set_placeholder_text(Some(tr("Book title", "Titolo del libro")));
    entry.update_property(&[gtk::accessible::Property::Label(tr(
        "Book title",
        "Titolo del libro",
    ))]);
    let create = gtk::Button::with_mnemonic(tr("_New book", "_Nuovo libro"));
    create.add_css_class("suggested-action");
    let library_status = gtk::Label::new(None);
    library_status.set_wrap(true);
    let recovery = gtk::Box::new(gtk::Orientation::Vertical, 6);
    let explanation = gtk::Label::new(Some(tr(
        "Finish the recorded save? Recovery stops if conflicting changes are detected. You can cancel without changing the book.",
        "Completare il salvataggio registrato? Il recupero si interrompe se rileva modifiche in conflitto. Puoi annullare senza modificare il libro.",
    )));
    explanation.set_wrap(true);
    explanation.set_xalign(0.0);
    recovery.append(&explanation);
    let recovery_actions = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    recovery_actions.set_halign(gtk::Align::End);
    let cancel_recovery = gtk::Button::with_mnemonic(tr("_Cancel", "_Annulla"));
    let confirm_recovery = gtk::Button::with_mnemonic(tr("_Recover save", "_Recupera salvataggio"));
    recovery_actions.append(&cancel_recovery);
    recovery_actions.append(&confirm_recovery);
    recovery.append(&recovery_actions);
    recovery.set_visible(false);
    let shelf = gtk::Box::new(gtk::Orientation::Vertical, 12);
    margin(&shelf, 24);
    let shelf_heading = gtk::Label::new(Some(tr("Your books", "I tuoi libri")));
    shelf_heading.add_css_class("title-1");
    shelf.append(&shelf_heading);
    shelf.append(&entry);
    shelf.append(&create);
    shelf.append(&library_status);
    shelf.append(&recovery);
    shelf.append(&list);
    let library_scroll = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .child(&shelf)
        .build();
    let library_page = adw::Clamp::builder()
        .maximum_size(560)
        .child(&library_scroll)
        .build();

    let buffer = gtk::TextBuffer::new(None::<&gtk::TextTagTable>);
    buffer.set_enable_undo(true);
    let editor = gtk::TextView::builder()
        .buffer(&buffer)
        .wrap_mode(gtk::WrapMode::WordChar)
        .left_margin(44)
        .right_margin(44)
        .top_margin(36)
        .bottom_margin(36)
        .pixels_below_lines(10)
        .accepts_tab(false)
        .vexpand(true)
        .build();
    editor.add_css_class("manuscript");
    editor.update_property(&[gtk::accessible::Property::Label(tr(
        "Manuscript",
        "Manoscritto",
    ))]);
    let editor_scroll = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vexpand(true)
        .child(&editor)
        .build();
    let clamp = adw::Clamp::builder()
        .maximum_size(720)
        .child(&editor_scroll)
        .vexpand(true)
        .build();
    let editor_status = gtk::Label::new(None);
    editor_status.set_wrap(true);
    editor_status.set_hexpand(true);
    editor_status.set_xalign(1.0);
    let retry = gtk::Button::with_label(tr("Retry save", "Riprova salvataggio"));
    retry.set_visible(false);
    let back = gtk::Button::with_mnemonic(tr("_Library", "_Libreria"));
    let footer = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    margin(&footer, 6);
    footer.append(&back);
    footer.append(&retry);
    footer.append(&editor_status);
    let manuscript = gtk::Box::new(gtk::Orientation::Vertical, 0);
    manuscript.append(&clamp);
    manuscript.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
    manuscript.append(&footer);
    let stack = gtk::Stack::new();
    stack.add_named(&library_page, Some("library"));
    stack.add_named(&manuscript, Some("manuscript"));
    stack.set_visible_child_name("library");
    stack.set_vexpand(true);
    let layout = gtk::Box::new(gtk::Orientation::Vertical, 0);
    layout.append(&header);
    layout.append(&stack);
    let window = adw::ApplicationWindow::builder()
        .application(app)
        .title("Stesura")
        .default_width(1000)
        .default_height(760)
        .build();
    window.set_content(Some(&layout));

    let state = Rc::new(Workspace {
        library,
        current: RefCell::new(None),
        pending: RefCell::new(None),
        stack,
        title,
        list,
        entry,
        library_status,
        recovery_id: Cell::new(None),
        recovery,
        confirm_recovery,
        cancel_recovery,
        editor_status,
        retry,
        editor,
    });
    let weak = Rc::downgrade(&state);
    create.connect_clicked(move |_| {
        if let Some(state) = weak.upgrade() {
            state.create_book();
        }
    });
    let weak = Rc::downgrade(&state);
    state.confirm_recovery.connect_clicked(move |_| {
        if let Some(state) = weak.upgrade() {
            state.recover_selected();
        }
    });
    let weak = Rc::downgrade(&state);
    state.cancel_recovery.connect_clicked(move |_| {
        if let Some(state) = weak.upgrade() {
            state.cancel_pending_recovery();
        }
    });
    let weak = Rc::downgrade(&state);
    state.entry.connect_activate(move |_| {
        if let Some(state) = weak.upgrade() {
            state.create_book();
        }
    });
    let weak = Rc::downgrade(&state);
    back.connect_clicked(move |_| {
        if let Some(state) = weak.upgrade() {
            state.shelf();
        }
    });
    let weak = Rc::downgrade(&state);
    state.retry.connect_clicked(move |_| {
        if let Some(state) = weak.upgrade() {
            state.flush();
        }
    });
    let weak = Rc::downgrade(&state);
    buffer.connect_changed(move |_| {
        if let Some(state) = weak.upgrade() {
            state.schedule();
        }
    });

    let action = gio::SimpleAction::new("library", None);
    let weak = Rc::downgrade(&state);
    action.connect_activate(move |_, _| {
        if let Some(state) = weak.upgrade() {
            state.shelf();
        }
    });
    window.add_action(&action);
    app.set_accels_for_action("win.library", &["<Alt>Left"]);
    let owner = state.clone();
    window.connect_close_request(move |_| {
        if owner.flush() {
            glib::Propagation::Proceed
        } else {
            owner.retry.grab_focus();
            glib::Propagation::Stop
        }
    });
    state.refresh_library();
    window.present();
    state.entry.grab_focus();
    (window, state)
}

pub fn run() -> Result<(), Box<dyn std::error::Error>> {
    // Separate development data from any future stable application data.
    let root = glib::user_data_dir()
        .join("stesura-development")
        .join("library");
    let app = adw::Application::builder().application_id(APP_ID).build();
    app.connect_activate(move |app| {
        if let Some(window) = app.active_window() {
            window.present();
            return;
        }
        match Library::open(&root) {
            Ok(library) => {
                build_window(app, library);
            }
            Err(error) => {
                let label = gtk::Label::new(Some(&format!(
                    "{}: {}",
                    tr("Cannot open library", "Impossibile aprire la libreria"),
                    tr_message(message(&error)),
                )));
                label.set_wrap(true);
                margin(&label, 24);
                let window = adw::ApplicationWindow::builder()
                    .application(app)
                    .title("Stesura")
                    .default_width(480)
                    .default_height(200)
                    .build();
                window.set_content(Some(&label));
                window.present();
            }
        }
    });
    app.run_with_args(&["stesura"]);
    Ok(())
}
