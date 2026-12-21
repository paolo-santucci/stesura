//! Window composition, shell actions and application start-up.

use super::editor_view::EditorWidgets;
use super::error_text::message;
use super::feature_actions;
use super::library_view::ShelfWidgets;
use super::smoke::keyboard::{report, Line};
use super::style::{install_style, margin};
use super::APP_ID;
use adw::prelude::*;
use gettextrs::{gettext, pgettext};
use gtk::{gio, glib};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use stesura_core::features::{FeatureRegistry, Platform};
use stesura_core::storage::{Library, LibraryState, OpenedBook};
use uuid::Uuid;

/// The accelerators of the shell actions, which no feature action may reuse.
pub(super) const SHELL_ACCELERATORS: &[&str] = &["<Alt>Left"];

pub(super) struct Workspace {
    pub(super) library: Library,
    pub(super) current: RefCell<Option<OpenedBook>>,
    pub(super) pending: RefCell<Option<glib::SourceId>>,
    pub(super) stack: gtk::Stack,
    pub(super) title: adw::WindowTitle,
    pub(super) recovery_id: Cell<Option<Uuid>>,
    pub(super) shelf: ShelfWidgets,
    pub(super) editor: EditorWidgets,
    registry: FeatureRegistry,
    /// The library settings as read when the window was built; defaults when
    /// `library.toml` could not be read, and then nothing is written over it.
    library_state: LibraryState,
    /// Why the settings could not be read, kept for the session.
    // Read by no surface yet: the error banner arrives with a later milestone.
    #[allow(dead_code)]
    library_state_error: Option<stesura_core::Error>,
}

impl Workspace {
    pub(super) fn shelf(self: &Rc<Self>) {
        if !self.flush() {
            return;
        }
        self.current.borrow_mut().take();
        self.editor.view.buffer().set_text("");
        self.title.set_title("Stesura");
        self.title
            .set_subtitle(&pgettext("window subtitle", "Library"));
        self.refresh_library();
        self.stack.set_visible_child_name("library");
        self.shelf.entry.grab_focus();
    }
}

pub(super) fn build_window(
    app: &adw::Application,
    library: Library,
) -> (adw::ApplicationWindow, Rc<Workspace>) {
    install_style();
    let title = adw::WindowTitle::new("Stesura", &pgettext("window subtitle", "Library"));
    let (shelf, library_page) = ShelfWidgets::build();
    let (editor, manuscript_page) = EditorWidgets::build();
    let stack = page_stack(&library_page, &manuscript_page);
    let window = main_window(app, &title, &stack);
    // A damaged settings file must not stop the books from opening.
    let (library_state, library_state_error) = match library.library_state() {
        Ok(library_state) => (library_state, None),
        Err(error) => {
            eprintln!("{}", message(&error));
            (LibraryState::default(), Some(error))
        }
    };
    let state = Rc::new(Workspace {
        library,
        current: RefCell::new(None),
        pending: RefCell::new(None),
        stack,
        title,
        recovery_id: Cell::new(None),
        shelf,
        editor,
        registry: FeatureRegistry::compiled(),
        library_state,
        library_state_error,
    });
    connect_shelf(&state);
    connect_editor(&state);
    install_library_action(app, &window, &state);
    feature_actions::register(
        &window,
        app,
        &state.registry,
        state.library_state.features(),
        Platform::GnomeDesktop,
    );
    let owner = state.clone();
    window.connect_close_request(move |_| {
        if owner.flush() {
            glib::Propagation::Proceed
        } else {
            owner.editor.retry.grab_focus();
            glib::Propagation::Stop
        }
    });
    state.refresh_library();
    window.present();
    state.shelf.entry.grab_focus();
    (window, state)
}

/// The two pages of the window, showing the library first.
fn page_stack(library_page: &adw::Clamp, manuscript_page: &gtk::Box) -> gtk::Stack {
    let stack = gtk::Stack::new();
    stack.add_named(library_page, Some("library"));
    stack.add_named(manuscript_page, Some("manuscript"));
    stack.set_visible_child_name("library");
    stack.set_vexpand(true);
    stack
}

/// The application window: header bar with the given title above the pages.
fn main_window(
    app: &adw::Application,
    title: &adw::WindowTitle,
    stack: &gtk::Stack,
) -> adw::ApplicationWindow {
    let header = adw::HeaderBar::new();
    header.set_title_widget(Some(title));
    let layout = gtk::Box::new(gtk::Orientation::Vertical, 0);
    layout.append(&header);
    layout.append(stack);
    let window = adw::ApplicationWindow::builder()
        .application(app)
        .title("Stesura")
        .default_width(1000)
        .default_height(760)
        .build();
    window.set_content(Some(&layout));
    window
}

/// Connects the shelf signals. The closures hold the workspace weakly.
fn connect_shelf(state: &Rc<Workspace>) {
    let weak = Rc::downgrade(state);
    state.shelf.create.connect_clicked(move |_| {
        if let Some(state) = weak.upgrade() {
            state.create_book();
        }
    });
    let weak = Rc::downgrade(state);
    state.shelf.confirm_recovery.connect_clicked(move |_| {
        if let Some(state) = weak.upgrade() {
            state.recover_selected();
        }
    });
    let weak = Rc::downgrade(state);
    state.shelf.cancel_recovery.connect_clicked(move |_| {
        if let Some(state) = weak.upgrade() {
            state.cancel_pending_recovery();
        }
    });
    let weak = Rc::downgrade(state);
    state.shelf.entry.connect_activate(move |_| {
        if let Some(state) = weak.upgrade() {
            state.create_book();
        }
    });
}

/// Connects the editor signals. The closures hold the workspace weakly.
fn connect_editor(state: &Rc<Workspace>) {
    let weak = Rc::downgrade(state);
    state.editor.back.connect_clicked(move |_| {
        if let Some(state) = weak.upgrade() {
            state.shelf();
        }
    });
    let weak = Rc::downgrade(state);
    state.editor.retry.connect_clicked(move |_| {
        if let Some(state) = weak.upgrade() {
            state.flush();
        }
    });
    let weak = Rc::downgrade(state);
    state.editor.view.buffer().connect_changed(move |_| {
        if let Some(state) = weak.upgrade() {
            state.schedule();
        }
    });
}

/// Registers `win.library` (back to the shelf) and its accelerator.
fn install_library_action(
    app: &adw::Application,
    window: &adw::ApplicationWindow,
    state: &Rc<Workspace>,
) {
    let action = gio::SimpleAction::new("library", None);
    let weak = Rc::downgrade(state);
    action.connect_activate(move |_, _| {
        if let Some(state) = weak.upgrade() {
            state.shelf();
            report(Line::Action("library"));
        }
    });
    window.add_action(&action);
    app.set_accels_for_action("win.library", SHELL_ACCELERATORS);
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
                let text =
                    gettext("Cannot open library: {reason}").replace("{reason}", &message(&error));
                let label = gtk::Label::new(Some(&text));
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
