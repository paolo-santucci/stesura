//! Window composition and application start-up.
//!
//! The [`Workspace`] keeps the library, the page stack and the open book's
//! [`BookEditor`]. What opening and closing a book does is in
//! [`book_lifecycle`](super::book_lifecycle); the library shelf is in
//! [`bookshelf`](super::bookshelf).

use super::app_actions;
use super::backups::Backups;
use super::book_editor::BookEditor;
use super::book_shell::{self, BookShell};
use super::book_watch;
use super::bookshelf::{self, Bookshelf};
use super::brighter;
use super::caret_memory::CaretMemory;
use super::closing;
use super::error_text::message;
use super::feature_modules::on_shelf;
use super::feature_state::FeatureState;
use super::fonts;
use super::hosts::{BookHosts, Owner};
use super::interface_size;
use super::key_caps::KeyGroup;
use super::layout_memory::LayoutMemory;
use super::look_store::{self, LookStore};
use super::preferences::features_page::{features_page, FeaturesContext};
use super::preferences::general_page::{general_page, GeneralContext};
use super::preferences::page_page::{page_page, PageContext};
use super::preferences::shortcuts_page::shortcuts_page;
use super::preferences::{Preferences, PreferencesPageItem};
use super::rename_notice;
use super::shortcuts_dialog::ShortcutGroup;
use super::smoke::keyboard::{report, Line};
use super::start::{self, Places};
use super::style::margin;
use super::APP_ID;
use adw::prelude::*;
use gettextrs::gettext;
use gtk::{gio, glib};
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::{Rc, Weak};
use stesura_core::storage::{DeviceSettings, Library};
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
    pub(super) shelf: Bookshelf,
    /// The settings of this computer.
    pub(super) device: DeviceSettings,
    /// Back to the library, packed into the header of each project page.
    pub(super) back: gtk::Button,
    pub(super) app: adw::Application,
    pub(super) window: glib::WeakRef<adw::ApplicationWindow>,
    pub(super) toasts: adw::ToastOverlay,
    /// The caret of every book left during this run (FR-57).
    pub(super) memory: Rc<CaretMemory>,
    /// The panes, the page layout and the zoom of the last book on this computer.
    pub(super) layout: LayoutMemory,
    /// True from a close request until the wait for a clean session ends: the
    /// pump waits for one caller at a time.
    pub(super) closing: Cell<bool>,
    /// The feature flags as read when the window was built (defaults when
    /// `library.toml` could not be read, and then nothing is written over it)
    /// and the actions registered for them.
    pub(super) features: Rc<FeatureState>,
    /// Where the settings of the page are kept.
    pub(super) looks: LookStore,
    /// The Preferences window.
    pub(super) preferences: Preferences,
    /// The daily backups; `None` for a library that is only tried out.
    backups: RefCell<Option<Rc<Backups>>>,
}

impl Workspace {
    /// The library that holds `id`: that of the books, or that of the pages of the bound
    /// shelves (BND-02). What opens, saves or recovers a book asks it.
    pub(super) fn library_of(&self, id: Uuid) -> Library {
        let pages = self.library.volume_pages();
        let is_volume = !self.library.book_folder(id).is_dir() && pages.book_folder(id).is_dir();
        if is_volume {
            pages
        } else {
            self.library.clone()
        }
    }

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
    build_window_with(app, library, look_store::device_settings())
}

/// [`build_window`] with the settings of this computer in `device`, which a scenario
/// keeps in a folder of its own.
pub(super) fn build_window_with(
    app: &adw::Application,
    library: Library,
    device: DeviceSettings,
) -> (adw::ApplicationWindow, Rc<Workspace>) {
    // Before the first widget with text of the page.
    fonts::register();
    let looks = LookStore::load(library.clone(), device.clone());
    let shelf = Bookshelf::new(library.folder(), &rename_notice::banner(&device));
    let stack = page_stack(shelf.page());
    let toasts = adw::ToastOverlay::new();
    toasts.set_child(Some(&stack));
    let window = main_window(app, &toasts);
    // A damaged settings file must not stop the books from opening: the state
    // is the default one, the error is printed once and the file is not written.
    let (features, features_error) = FeatureState::new(&library, &looks, &window, app);
    if let Some(error) = features_error {
        eprintln!("{}", message(&error));
    }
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
            general_context(
                &library,
                (&looks, &device),
                &toasts,
                &features,
                weak.clone(),
            ),
            page_context(&looks, &toasts, &features),
            shortcuts_source(&window, weak.clone()),
        ),
        looks: looks.clone(),
        features,
        library,
        current: RefCell::new(None),
        shell: RefCell::new(None),
        stack,
        recovery_id: Cell::new(None),
        shelf,
        device: device.clone(),
        back,
        app: app.clone(),
        window: window.downgrade(),
        toasts,
        memory: Rc::new(CaretMemory::default()),
        backups: RefCell::new(None),
        layout: LayoutMemory::new(device),
        closing: Cell::new(false),
    });
    bookshelf::connect(&state, &window);
    book_watch::install(&state, &window);
    connect_back(&state);
    install_library_action(&window, &state);
    app_actions::install(&window, &state, &looks);
    brighter::follow(&window);
    interface_size::follow(&window);
    book_shell::install_accelerators(app);
    install_preferences_action(&window, &state);
    connect_close_request(&window, &state);
    connect_deactivation(&window, &state);
    state.refresh_library();
    window.present();
    state.shelf.focus_book(None);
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
    let shown = workspace.clone();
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
        // The shelf shows the goals of the books only while the module is on. An open
        // book hides the shelf, which is read again when it comes back.
        changed: Rc::new(move || {
            let on_shelf = shown.upgrade();
            if let Some(state) = on_shelf.filter(|state| state.current.borrow().is_none()) {
                state.refresh_library();
            }
        }),
        handler_runs: Rc::new(Cell::new(0)),
    }
}

/// What the General page needs from the window. The open book is looked up when
/// the language changes, and the workspace is held weakly, as in
/// [`features_context`].
fn general_context(
    library: &Library,
    (looks, device): (&LookStore, &DeviceSettings),
    toasts: &adw::ToastOverlay,
    #[cfg_attr(
        not(feature = "read-aloud"),
        allow(unused_variables, reason = "only a module has groups on this page")
    )]
    features: &Rc<FeatureState>,
    workspace: Weak<Workspace>,
) -> GeneralContext {
    let toasts = toasts.clone();
    let owner = workspace.clone();
    let with_features = workspace.clone();
    GeneralContext {
        library: library.clone(),
        looks: looks.clone(),
        device: device.clone(),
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
        #[cfg(feature = "read-aloud")]
        reads_aloud: {
            let features = Rc::clone(features);
            Rc::new(move || features.enabled("read-aloud"))
        },
        feature_groups: Rc::new(move || {
            let Some(state) = with_features.upgrade() else {
                return Vec::new();
            };
            let groups = on_shelf(&state).map(|module| (module.preferences)(&state));
            groups.collect()
        }),
    }
}

/// What the Page page needs from the window.
fn page_context(
    store: &LookStore,
    toasts: &adw::ToastOverlay,
    features: &Rc<FeatureState>,
) -> PageContext {
    let (toasts, features) = (toasts.clone(), Rc::clone(features));
    PageContext {
        store: store.clone(),
        show_toast: Rc::new(move |toast| toasts.add_toast(toast.clone())),
        has_focus_mode: {
            let features = Rc::clone(&features);
            Rc::new(move || features.enabled("focus-mode"))
        },
        has_other_fonts: Rc::new(move || features.enabled("alignment-fonts")),
    }
}

/// What the Shortcuts page lists: read each time the page is built, because the keys
/// follow the open book and the features that are on. Both are held weakly.
fn shortcuts_source(
    window: &adw::ApplicationWindow,
    workspace: Weak<Workspace>,
) -> impl Fn() -> (Vec<ShortcutGroup>, Vec<KeyGroup>) + 'static {
    let window = window.downgrade();
    move || {
        let (Some(workspace), Some(window)) = (workspace.upgrade(), window.upgrade()) else {
            return (Vec::new(), Vec::new());
        };
        app_actions::offered_shortcuts(&workspace, &window)
    }
}

/// The Preferences window of this build: the General, Page and Shortcuts pages, and the Features
/// page when the build offers a feature.
fn build_preferences(
    features: &Rc<FeatureState>,
    context: FeaturesContext,
    general: GeneralContext,
    pages: PageContext,
    shortcuts: impl Fn() -> (Vec<ShortcutGroup>, Vec<KeyGroup>) + 'static,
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
    preferences
        .add_page(PreferencesPageItem::new(
            "shortcuts",
            Owner::Shell,
            move || {
                let (groups, keys) = shortcuts();
                shortcuts_page(&groups, &keys)
            },
        ))
        .expect("the Shortcuts page is registered once");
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
            state.finish_deletions();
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
            state.finish_deletions();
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

/// Runs the application on a new library at `library_root`, or as the author left it
/// when it is `None` ([`start`](super::start)).
pub fn run(library_root: Option<PathBuf>) -> Result<(), Box<dyn std::error::Error>> {
    let app = adw::Application::builder().application_id(APP_ID).build();
    match library_root {
        Some(root) => install_activation(&app, root),
        None => drop(start::install(
            &app,
            look_store::device_settings(),
            Places::of_this_computer(),
        )),
    }
    app.run_with_args(&["stesura"]);
    Ok(())
}

/// Connects the application's `activate` signal: the first activation opens the
/// library at `root` and builds the window, a later one presents it. The library is
/// there to try something out, so it gets no backups.
///
/// Every signal handler of the window holds the [`Workspace`] weakly, so the
/// handler installed here is its only strong owner. It keeps the workspace in
/// `kept`, which the closure owns for as long as the application lives. Dropping
/// the workspace after start-up would leave every button of the window doing
/// nothing, without a message.
pub(super) fn install_activation(app: &adw::Application, root: PathBuf) {
    closing::install(app);
    let kept: RefCell<Option<Rc<Workspace>>> = RefCell::new(None);
    app.connect_activate(move |app| {
        if let Some(window) = app.active_window() {
            window.present();
            return;
        }
        match Library::open(&root) {
            Ok(library) => {
                let (_window, workspace) = build_window(app, library);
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
