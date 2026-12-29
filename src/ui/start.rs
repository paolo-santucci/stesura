//! What the application opens when it starts: the first start, the library of the last
//! time, or a word about a library that is not there; and the change to another folder
//! (LIB-01, LIB-06).
//!
//! The folder of the library may be on a network disk or in the document portal, so it
//! is opened away from the main thread. A folder that was a library and is missing now
//! is never replaced with an empty one.

mod change;
mod notice;

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use adw::prelude::*;
use gettextrs::gettext;
use gtk::{gio, glib};
use stesura_core::storage::{DeviceSettings, Library, StartSettings};
use stesura_core::{Error, Result};

use super::closing;
use super::error_text::message;
use super::library_folder::{self, Chosen};
use super::welcome::{self, Answers, Welcome};
use super::window::{build_window_with, Workspace};
use notice::Notice;

/// The folders of this computer that a library can be in.
pub(super) struct Places {
    /// Where the books are until a folder is chosen: the author does not see it.
    pub(super) private: PathBuf,
    /// The folder the first start proposes. `None` when the sandbox has no access to
    /// it, because the author took the permission away or has no documents folder.
    pub(super) proposed: Option<PathBuf>,
}

impl Places {
    pub(super) fn of_this_computer() -> Self {
        let in_sandbox = Path::new("/.flatpak-info").exists();
        Self {
            private: library_folder::private_folder(),
            // The sandbox makes the folder where it gives access to it. Without access a
            // folder made there would vanish with the application.
            proposed: Some(library_folder::proposed_folder())
                .filter(|folder| !in_sandbox || folder.is_dir()),
        }
    }
}

/// The application from its start to its last window.
pub(super) struct Start {
    app: adw::Application,
    device: DeviceSettings,
    places: Places,
    /// The only strong owner of the workspace: the signal handlers of its window hold
    /// it weakly, so without this every button would do nothing.
    open: RefCell<Option<Rc<Workspace>>>,
}

/// Connects the `activate` signal: the first activation starts, a later one presents
/// the window that is there. The handler owns the [`Start`].
pub(super) fn install(app: &adw::Application, device: DeviceSettings, places: Places) -> Rc<Start> {
    let start = Rc::new(Start {
        app: app.clone(),
        device,
        places,
        open: RefCell::new(None),
    });
    closing::install(app);
    let kept = Rc::clone(&start);
    app.connect_activate(move |app| match app.active_window() {
        Some(window) => window.present(),
        None => kept.begin(),
    });
    start
}

impl Start {
    fn begin(self: &Rc<Self>) {
        let settings = self.device.start().unwrap_or_else(|error| {
            // Not a first start: the books of the author are somewhere.
            eprintln!("{}", message(&error));
            StartSettings {
                welcomed: true,
                ..StartSettings::default()
            }
        });
        if let Some(folder) = settings.library {
            self.reopen(folder);
        } else if settings.welcomed || self.has_private_books() {
            self.open_private();
        } else {
            let start = Rc::clone(self);
            let proposed = self.places.proposed.clone();
            welcome::present(&self.app, proposed, move |welcome, answers| {
                start.finish_welcome(welcome, answers);
            });
        }
    }

    /// The library that is open, for the smoke test.
    pub(super) fn workspace(&self) -> Option<Rc<Workspace>> {
        self.open.borrow().clone()
    }

    fn has_private_books(&self) -> bool {
        let books = Library::open_existing(&self.places.private).and_then(|books| books.list());
        books.is_ok_and(|books| !books.books.is_empty() || !books.damaged.is_empty())
    }

    fn open_private(self: &Rc<Self>) {
        match library_folder::open_new(&self.places.private) {
            Ok(library) => drop(self.show_library(library)),
            Err(error) => {
                self.tell_not_available(&message(&error), Self::begin);
            }
        }
    }

    /// Opens the library of the last time.
    fn reopen(self: &Rc<Self>, folder: PathBuf) {
        let start = Rc::clone(self);
        let shown = folder.clone();
        self.away_from_here(
            move || {
                let library = library_folder::open_known(&folder)?;
                // Read once: a folder can be there and give nothing.
                library.list()?;
                Ok(library)
            },
            move |opened| match opened {
                Ok(library) => drop(start.show_library(library)),
                Err(_) => {
                    let reason = gettext("The folder {folder} cannot be opened. Connect its disk, or choose the folder again. Your books were not changed.")
                        .replace("{folder}", &library_folder::shown_name(&shown));
                    start.tell_not_available(&reason, move |start| start.reopen(shown.clone()));
                }
            },
        );
    }

    /// Says why the library is not there and waits for the author.
    fn tell_not_available(self: &Rc<Self>, reason: &str, again: impl Fn(&Rc<Self>) + 'static) {
        let (first, second) = (Rc::clone(self), Rc::clone(self));
        notice::not_available(
            &self.app,
            reason,
            move || again(&first),
            move |window| second.choose_folder(window),
        );
    }

    /// Runs `work` on a worker thread and `done` with its result on this one. A notice
    /// says that the library is opening when that takes long.
    fn away_from_here<T: Send + 'static>(
        self: &Rc<Self>,
        work: impl FnOnce() -> Result<T> + Send + 'static,
        done: impl FnOnce(Result<T>) + 'static,
    ) {
        // Without a window the application would end.
        let hold = self.app.hold();
        let app = self.app.clone();
        glib::spawn_future_local(async move {
            let opening = Notice::after_a_while(&app);
            let result = gio::spawn_blocking(work).await;
            match result {
                Ok(result) => done(result),
                Err(panic) => std::panic::resume_unwind(panic),
            }
            opening.close();
            drop(hold);
        });
    }

    /// Shows the window of `library` and closes the one before it, if there is one.
    fn show_library(self: &Rc<Self>, library: Library) -> Rc<Workspace> {
        let is_private = library.folder() == self.places.private;
        let (window, workspace) = build_window_with(&self.app, library, self.device.clone());
        let choose = gio::SimpleAction::new("choose-library-folder", None);
        let (weak, weak_window) = (Rc::downgrade(self), window.downgrade());
        choose.connect_activate(move |_, _| {
            if let (Some(start), Some(window)) = (weak.upgrade(), weak_window.upgrade()) {
                start.choose_folder(window.upcast_ref());
            }
        });
        window.add_action(&choose);
        workspace
            .make_backups(self.device.folder().join("backup.toml"))
            .start();
        if is_private {
            workspace.shelf.offer_folder();
        }
        let before = self.open.replace(Some(Rc::clone(&workspace)));
        if let Some(window) = before.and_then(|before| before.window.upgrade()) {
            window.close();
        }
        workspace
    }

    /// Keeps the answers of the first start and shows the library.
    fn finish_welcome(self: &Rc<Self>, welcome: &Rc<Welcome>, answers: Answers) {
        let (device, private) = (self.device.clone(), self.places.private.clone());
        let (start, welcome) = (Rc::clone(self), Rc::clone(welcome));
        self.away_from_here(
            move || keep(&device, &private, &answers),
            move |kept| match kept {
                Ok(library) => {
                    start.show_library(library);
                    welcome.close();
                }
                Err(error) => welcome.fail(&message(&error)),
            },
        );
    }
}

/// Opens the chosen library and writes the answers: those about the books in the
/// library, the others on this computer. The settings of this computer come last, so
/// a first start that fails is asked again.
///
/// # Errors
/// The first folder or file that cannot be read or written.
fn keep(device: &DeviceSettings, private: &Path, answers: &Answers) -> Result<Library> {
    let library = match &answers.folder {
        None => library_folder::open_new(private)?,
        Some(chosen) => open_chosen(chosen)?,
    };
    if answers.author.is_some() {
        library.change_shelves(&[], |shelves| shelves.set_author(answers.author.as_deref()))?;
    }
    if answers.body_font.is_some() || answers.drop_cap.is_some() {
        library.change_page_settings(|page| {
            page.body_font = answers.body_font.unwrap_or(page.body_font);
            page.drop_cap = answers.drop_cap.unwrap_or(page.drop_cap);
        })?;
    }
    let folder = answers.folder.as_ref();
    let folder = folder.map(|_| library.folder().to_path_buf());
    remember(device, folder, |start| {
        start.first_view = answers.first_view;
    })?;
    Ok(library)
}

/// # Errors
/// Those of [`Library::open`], and [`Error::InvalidLocation`] for a folder in use.
fn open_chosen(chosen: &Chosen) -> Result<Library> {
    match chosen {
        Chosen::Library(folder) => library_folder::open_known(folder),
        Chosen::New(folder) => library_folder::open_new(folder),
        Chosen::Occupied => Err(Error::InvalidLocation),
    }
}

/// Writes the folder of the library for the next start.
///
/// # Errors
/// Those of [`DeviceSettings::change_start`].
fn remember(
    device: &DeviceSettings,
    folder: Option<PathBuf>,
    change: impl FnOnce(&mut StartSettings),
) -> Result<()> {
    device.change_start(|start| {
        start.library = folder;
        start.welcomed = true;
        change(start);
    })?;
    Ok(())
}
