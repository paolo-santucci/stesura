//! Window composition and application start-up.
//!
//! The [`Workspace`] keeps the library, the page stack and the open book's
//! [`BookEditor`]. What opening and closing a book does is in
//! [`book_lifecycle`](super::book_lifecycle); the library shelf is in
//! [`library_view`](super::library_view).

use super::backups::Backups;
use super::book_editor::BookEditor;
use super::book_shell::{self, BookShell};
use super::caret_memory::CaretMemory;
use super::error_text::message;
use super::feature_state::FeatureState;
use super::hosts::{BookHosts, Owner};
use super::library_view::ShelfWidgets;
use super::preferences::features_page::{features_page, FeaturesContext};
use super::preferences::general_page::{general_page, GeneralContext};
use super::preferences::page_page::{page_page, PageContext};
use super::preferences::{Preferences, PreferencesPageItem};
use super::smoke::keyboard::{report, Line};
use super::style::margin;
use super::APP_ID;
use adw::prelude::*;
use gettextrs::{gettext, pgettext};
use gtk::{gio, glib};
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::{Rc, Weak};
use stesura_core::page_format::PageFormat;
use stesura_core::storage::Library;
use uuid::Uuid;

/// The window's state: the library, the two pages and the book that is open.
pub(super) struct Workspace {
    pub(super) library: Library,
    /// The open book. The interface keeps the book's id and its editor, never
    /// a book of its own (FR-01).
    pub(super) current: RefCell<Option<Rc<BookEditor>>>,
    /// The actions and controllers the open book installed; `Some` exactly when
    /// `current` is.
    pub(super) shell: RefCell<Option<BookShell>>,
    pub(super) stack: gtk::Stack,
    pub(super) recovery_id: Cell<Option<Uuid>>,
    pub(super) shelf: ShelfWidgets,
    /// Back to the library, packed into the header of each project page.
    pub(super) back: gtk::Button,
    pub(super) app: adw::Application,
    pub(super) window: glib::WeakRef<adw::ApplicationWindow>,
    pub(super) toasts: adw::ToastOverlay,
    /// The caret of every book left during this run (FR-57).
    pub(super) memory: Rc<CaretMemory>,
    /// True from a close request until the wait for a clean session ends: the
    /// pump waits for one caller at a time.
    pub(super) closing: Cell<bool>,
    /// The feature flags as read when the window was built (defaults when
    /// `library.toml` could not be read, and then nothing is written over it)
    /// and the actions registered for them.
    pub(super) features: Rc<FeatureState>,
    /// The size of the pages in use, chosen in Preferences.
    pub(super) page_format: Rc<Cell<PageFormat>>,
    /// The Preferences window.
    pub(super) preferences: Preferences,
    /// The daily backups; `None` for a library that is only tried out.
    backups: RefCell<Option<Rc<Backups>>>,
}

impl Workspace {
    /// Makes the backups of the library with the settings at `settings`, and offers
    /// them in Preferences.
    pub(super) fn make_backups(&self, settings: PathBuf) -> Rc<Backups> {
        let toasts = self.toasts.clone();
        let show_toast = Rc::new(move |toast: &adw::Toast| toasts.add_toast(toast.clone()));
        let backups = Backups::new(self.library.clone(), settings, show_toast);
        self.backups.replace(Some(backups.clone()));
        backups
    }
}

pub(super) fn build_window(
    app: &adw::Application,
    library: Library,
) -> (adw::ApplicationWindow, Rc<Workspace>) {
    let (shelf, shelf_page) = ShelfWidgets::build();
    let stack = page_stack(&library_page(&shelf_page));
    let toasts = adw::ToastOverlay::new();
    toasts.set_child(Some(&stack));
    let window = main_window(app, &toasts);
    // A damaged settings file must not stop the books from opening: the state
    // is the default one, the error is printed once and the file is not written.
    let (features, features_error) = FeatureState::new(&library, &window, app);
    if let Some(error) = features_error {
        eprintln!("{}", message(&error));
    }
    // The same for the page settings.
    let page_format = Rc::new(Cell::new(library.page_format().unwrap_or_else(|error| {
        eprintln!("{}", message(&error));
        PageFormat::default()
    })));
    let back = gtk::Button::from_icon_name("go-previous-symbolic");
    back.set_widget_name("library-button");
    back.set_tooltip_text(Some(&gettext("Back to the library")));
    back.update_property(&[gtk::accessible::Property::Label(&gettext(
        "Back to the library",
    ))]);
    let state = Rc::new_cyclic(|weak| Workspace {
        preferences: build_preferences(
            &features,
            features_context(&library, &window, app, &toasts, weak.clone()),
            general_context(&library, &toasts, weak.clone()),
            page_context(&library, &page_format, &toasts, weak.clone()),
        ),
        page_format,
        features,
        library,
        current: RefCell::new(None),
        shell: RefCell::new(None),
        stack,
        recovery_id: Cell::new(None),
        shelf,
        back,
        app: app.clone(),
        window: window.downgrade(),
        toasts,
        memory: Rc::new(CaretMemory::default()),
        backups: RefCell::new(None),
        closing: Cell::new(false),
    });
    connect_shelf(&state);
    connect_back(&state);
    install_library_action(&window, &state);
    book_shell::install_accelerators(app);
    install_preferences_action(&window, &state);
    connect_close_request(&window, &state);
    connect_deactivation(&window, &state);
    state.refresh_library();
    window.present();
    state.shelf.entry.grab_focus();
    (window, state)
}

/// What the Features page needs from the window. The hosts and the toast overlay
/// are looked up when a switch is flipped, and the workspace is held weakly so
/// that the Preferences window it owns does not keep it alive.
fn features_context(
    library: &Library,
    window: &adw::ApplicationWindow,
    app: &adw::Application,
    toasts: &adw::ToastOverlay,
    workspace: Weak<Workspace>,
) -> FeaturesContext {
    let toasts = toasts.clone();
    FeaturesContext {
        library: library.clone(),
        window: window.clone(),
        app: app.clone(),
        hosts: Rc::new(move || {
            let state = workspace.upgrade()?;
            let editor = state.current.borrow().clone()?;
            let hosts: BookHosts = editor.page().hosts.clone();
            Some(hosts)
        }),
        show_toast: Rc::new(move |toast| toasts.add_toast(toast.clone())),
        handler_runs: Rc::new(Cell::new(0)),
    }
}

/// What the General page needs from the window. The open book is looked up when
/// the language changes, and the workspace is held weakly, as in
/// [`features_context`].
fn general_context(
    library: &Library,
    toasts: &adw::ToastOverlay,
    workspace: Weak<Workspace>,
) -> GeneralContext {
    let toasts = toasts.clone();
    let owner = workspace.clone();
    GeneralContext {
        library: library.clone(),
        show_toast: Rc::new(move |toast| toasts.add_toast(toast.clone())),
        language_changed: Rc::new(move || {
            let spelling = workspace.upgrade().and_then(|state| {
                let shell = state.shell.borrow();
                shell.as_ref().map(|shell| shell.spelling().clone())
            });
            if let Some(spelling) = spelling {
                spelling.language_changed();
            }
        }),
        backups: Rc::new(move || owner.upgrade()?.backups.borrow().clone()),
    }
}

/// What the Page page needs from the window. The pages on screen are looked up when
/// their size changes, and the workspace is held weakly, as in
/// [`features_context`].
fn page_context(
    library: &Library,
    format: &Rc<Cell<PageFormat>>,
    toasts: &adw::ToastOverlay,
    workspace: Weak<Workspace>,
) -> PageContext {
    let toasts = toasts.clone();
    PageContext {
        library: library.clone(),
        format: Rc::clone(format),
        show_toast: Rc::new(move |toast| toasts.add_toast(toast.clone())),
        format_changed: Rc::new(move || {
            let editor = workspace
                .upgrade()
                .and_then(|state| state.current.borrow().clone());
            if let Some(editor) = editor {
                editor.page().area.surface().page_format_changed();
            }
        }),
    }
}

/// The Preferences window of this build: the General and Page pages, and the Features
/// page when the build offers a feature.
fn build_preferences(
    features: &Rc<FeatureState>,
    context: FeaturesContext,
    general: GeneralContext,
    pages: PageContext,
) -> Preferences {
    let mut preferences = Preferences::new();
    let general = Rc::new(general);
    preferences
        .add_page(PreferencesPageItem::new(
            "general",
            Owner::Shell,
            move || general_page(&general),
        ))
        .expect("the General page is registered once");
    let pages = Rc::new(pages);
    preferences
        .add_page(PreferencesPageItem::new("page", Owner::Shell, move || {
            page_page(&pages)
        }))
        .expect("the Page page is registered once");
    if features_page(features, &context).is_none() {
        return preferences;
    }
    let features = Rc::clone(features);
    let page = PreferencesPageItem::new("features", Owner::Shell, move || {
        features_page(&features, &context).unwrap_or_default()
    });
    preferences
        .add_page(page)
        .expect("the Features page is registered once");
    preferences
}

/// Registers `win.preferences` (the Preferences dialog).
fn install_preferences_action(window: &adw::ApplicationWindow, state: &Rc<Workspace>) {
    let action = gio::SimpleAction::new("preferences", None);
    let weak = Rc::downgrade(state);
    let weak_window = window.downgrade();
    action.connect_activate(move |_, _| {
        let (Some(state), Some(window)) = (weak.upgrade(), weak_window.upgrade()) else {
            return;
        };
        let editor_view = state
            .current
            .borrow()
            .as_ref()
            .map(|editor| editor.page().area.clone().upcast::<gtk::Widget>());
        state.preferences.present(&window, editor_view);
    });
    window.add_action(&action);
}

/// The library page: its own header bar over the shelf.
fn library_page(shelf_page: &adw::Clamp) -> adw::ToolbarView {
    let header = adw::HeaderBar::new();
    header.set_title_widget(Some(&adw::WindowTitle::new(
        "Stesura",
        &pgettext("window subtitle", "Library"),
    )));
    let page = adw::ToolbarView::new();
    page.add_top_bar(&header);
    page.set_content(Some(shelf_page));
    page
}

/// The pages of the window, showing the library first. The manuscript page is
/// added when a book opens and removed when it closes.
fn page_stack(library_page: &adw::ToolbarView) -> gtk::Stack {
    let stack = gtk::Stack::new();
    // The name the launch smoke finds the stack by, so that a second stack in
    // the window can never be mistaken for it.
    stack.set_widget_name("page-stack");
    stack.add_named(library_page, Some("library"));
    stack.set_visible_child_name("library");
    stack.set_vexpand(true);
    stack
}

/// The application window around the toast overlay.
fn main_window(app: &adw::Application, content: &adw::ToastOverlay) -> adw::ApplicationWindow {
    let window = adw::ApplicationWindow::builder()
        .application(app)
        .title("Stesura")
        .default_width(1000)
        .default_height(760)
        .build();
    window.set_content(Some(content));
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

/// Connects the Back to Library button. The closure holds the workspace weakly.
fn connect_back(state: &Rc<Workspace>) {
    let weak = Rc::downgrade(state);
    state.back.connect_clicked(move |_| {
        if let Some(state) = weak.upgrade() {
            state.return_to_library();
        }
    });
}

/// Registers `win.library` (back to the shelf). Its accelerator comes from the
/// shortcut table, through [`book_shell::install_accelerators`].
fn install_library_action(window: &adw::ApplicationWindow, state: &Rc<Workspace>) {
    let action = gio::SimpleAction::new("library", None);
    let weak = Rc::downgrade(state);
    action.connect_activate(move |_, _| {
        if let Some(state) = weak.upgrade() {
            state.return_to_library();
            report(Line::Action("library"));
        }
    });
    window.add_action(&action);
}

/// A close request leaves the window open until the open book's text is
/// durable, or the author chose to discard it (FR-68). With no book open, or
/// once the book is gone, the request proceeds.
///
/// Text that is already durable ends the book before `close_book` returns, still
/// inside this signal. GTK ignores a `close()` made there, so that case must be
/// answered with `Proceed`; `close()` serves the waits that end later.
fn connect_close_request(window: &adw::ApplicationWindow, state: &Rc<Workspace>) {
    let weak = Rc::downgrade(state);
    window.connect_close_request(move |_| {
        let Some(state) = weak.upgrade() else {
            return glib::Propagation::Proceed;
        };
        if state.current.borrow().is_none() {
            return glib::Propagation::Proceed;
        }
        if state.closing.get() {
            return glib::Propagation::Stop;
        }
        state.close_book(|state| {
            if let Some(window) = state.window.upgrade() {
                window.close();
            }
        });
        if state.current.borrow().is_none() {
            return glib::Propagation::Proceed;
        }
        glib::Propagation::Stop
    });
}

/// Losing the focus asks for a flush that does not block (M6D-16).
fn connect_deactivation(window: &adw::ApplicationWindow, state: &Rc<Workspace>) {
    let weak = Rc::downgrade(state);
    window.connect_is_active_notify(move |window| {
        if window.is_active() {
            return;
        }
        let Some(state) = weak.upgrade() else {
            return;
        };
        let editor = state.current.borrow().clone();
        if let Some(editor) = editor {
            editor.pump().request_flush();
        }
    });
}

/// The folder of this development build inside the directories of the user.
const DEVELOPMENT: &str = "stesura-development";

/// Runs the application on the library at `library_root`, or on the default
/// development library when it is `None`.
///
/// The default lives apart from any future stable application data.
pub fn run(library_root: Option<PathBuf>) -> Result<(), Box<dyn std::error::Error>> {
    // A library named on the command line is there to try something out: it gets no
    // backups, and does not touch the settings of the real ones.
    let backups = library_root.is_none().then(|| {
        glib::user_config_dir()
            .join(DEVELOPMENT)
            .join("backup.toml")
    });
    let root =
        library_root.unwrap_or_else(|| glib::user_data_dir().join(DEVELOPMENT).join("library"));
    let app = adw::Application::builder().application_id(APP_ID).build();
    install_activation(&app, root, backups);
    app.run_with_args(&["stesura"]);
    Ok(())
}

/// Connects the application's `activate` signal: the first activation opens the
/// library at `root` and builds the window, a later one presents it. With
/// `backup_settings`, the file of their settings, the backups are made too.
///
/// Every signal handler of the window holds the [`Workspace`] weakly, so the
/// handler installed here is its only strong owner. It keeps the workspace in
/// `kept`, which the closure owns for as long as the application lives. Dropping
/// the workspace after start-up would leave every button of the window doing
/// nothing, without a message.
pub(super) fn install_activation(
    app: &adw::Application,
    root: PathBuf,
    backup_settings: Option<PathBuf>,
) {
    let kept: RefCell<Option<Rc<Workspace>>> = RefCell::new(None);
    app.connect_activate(move |app| {
        if let Some(window) = app.active_window() {
            window.present();
            return;
        }
        match Library::open(&root) {
            Ok(library) => {
                let (_window, workspace) = build_window(app, library);
                if let Some(settings) = &backup_settings {
                    workspace.make_backups(settings.clone()).start();
                }
                *kept.borrow_mut() = Some(workspace);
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
}
