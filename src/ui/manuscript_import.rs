//! The import of a manuscript as a new book: a Word, text or Markdown file (IMP-01,
//! mockups 48 to 51).
//!
//! The author sees the pages found and what needs a look before anything is written.
//! The file is read, and the book written, away from the main thread.

pub(super) mod preview_dialog;
mod preview_text;
pub(super) mod refusal;
mod script;

use std::path::{Path, PathBuf};
use std::rc::Rc;

use adw::prelude::*;
use gettextrs::{gettext, pgettext};
use gtk::{gio, glib};
use stesura_core::import::{FoundManuscript, ImportError, EXTENSIONS, SCRIPT_EXTENSIONS};
use stesura_core::manuscript::Manuscript;
use stesura_core::Error;
use uuid::Uuid;

use super::error_text::message;
use super::i18n;
use super::window::Workspace;
use preview_dialog::Signature;

/// Word documents of before 2007. They are in the chooser, so that the author learns
/// what to do with one instead of missing it.
const OLD_WORD: &str = "doc";

/// The worker thread ended without an answer.
fn stopped_working() -> std::io::Error {
    std::io::Error::other("the worker stopped")
}

/// The files that a chooser offers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kinds {
    Prose,
    ProseAndScripts,
}

/// Opens the file chooser of the desktop on the files that can be imported and hands
/// the chosen one to `chosen`. A dismissed chooser does nothing.
pub(super) fn choose_file(
    parent: &impl IsA<gtk::Window>,
    title: &str,
    kinds: Kinds,
    chosen: impl FnOnce(PathBuf) + 'static,
) {
    let filter = gtk::FileFilter::new();
    let (name, scripts) = match kinds {
        Kinds::Prose => (gettext("Word, Text and Markdown Files"), &[][..]),
        Kinds::ProseAndScripts => (
            gettext("Word, Text, Markdown and Screenplay Files"),
            &SCRIPT_EXTENSIONS[..],
        ),
    };
    filter.set_name(Some(&name));
    for extension in EXTENSIONS.iter().chain([&OLD_WORD]).chain(scripts) {
        filter.add_suffix(extension);
    }
    let filters = gio::ListStore::new::<gtk::FileFilter>();
    filters.append(&filter);
    let dialog = gtk::FileDialog::builder()
        .title(title)
        .accept_label(pgettext("button", "_Open"))
        .modal(true)
        .filters(&filters)
        .default_filter(&filter)
        .build();
    dialog.open(Some(parent), gio::Cancellable::NONE, move |result| {
        if let Some(path) = result.ok().and_then(|file| file.path()) {
            chosen(path);
        }
    });
}

/// Reads the file at `path` away from the main thread, and gives its name too.
pub(super) async fn read(path: PathBuf) -> (String, Result<FoundManuscript, ImportError>) {
    let file = file_name(&path);
    let read = gio::spawn_blocking(move || FoundManuscript::read(&path)).await;
    let found = read.unwrap_or_else(|_| Err(ImportError::Io(stopped_working())));
    (file, found)
}

/// The name of the file at `path`, as the author knows it.
fn file_name(path: &Path) -> String {
    let name = path.file_name().unwrap_or_default();
    name.to_string_lossy().into_owned()
}

impl Workspace {
    /// Asks for the file of a manuscript, to make a book of it.
    pub(super) fn choose_manuscript(self: &Rc<Self>) {
        let Some(window) = self.window.upgrade() else {
            return;
        };
        let weak = Rc::downgrade(self);
        let kinds = if self.has_screenplays() {
            Kinds::ProseAndScripts
        } else {
            Kinds::Prose
        };
        choose_file(&window, &gettext("Import Manuscript"), kinds, move |path| {
            if let Some(state) = weak.upgrade() {
                state.look_at_manuscript(path, None);
            }
        });
    }

    /// Reads the file at `path` and shows what a book made of it has. The book goes on
    /// `shelf`, or on the first one.
    pub(super) fn look_at_manuscript(self: &Rc<Self>, path: PathBuf, shelf: Option<Uuid>) {
        if script::is_script(&path) {
            self.look_at_script(path, shelf);
            return;
        }
        let state = Rc::clone(self);
        glib::spawn_future_local(async move {
            let (file, found) = read(path).await;
            match found {
                Ok(found) => state.ask_about_manuscript(&file, &found, shelf),
                Err(error) => {
                    refusal::dialog(&file, &error).present(state.window.upgrade().as_ref())
                }
            }
        });
    }

    fn ask_about_manuscript(
        self: &Rc<Self>,
        file: &str,
        found: &FoundManuscript,
        shelf: Option<Uuid>,
    ) {
        let shelves = self.library.shelves().ok();
        let of_library = shelves.and_then(|shelves| shelves.author().map(str::to_owned));
        let signature = Signature {
            title: preview_text::proposed_title(&found.title),
            author: found.author.clone().or(of_library).unwrap_or_default(),
        };
        let (weak, window) = (Rc::downgrade(self), self.window.upgrade());
        let pages = found.pages.clone();
        let import = move |signature| {
            if let Some(state) = weak.upgrade() {
                state.import_manuscript(pages.clone(), signature, shelf);
            }
        };
        preview_dialog::present_book(file, found, &signature, window.as_ref(), import);
    }

    /// Makes a book of `pages` and opens it.
    fn import_manuscript(
        self: &Rc<Self>,
        pages: Manuscript,
        signature: Signature,
        shelf: Option<Uuid>,
    ) {
        let library = self.library.clone();
        let language = i18n::book_language();
        let state = Rc::clone(self);
        glib::spawn_future_local(async move {
            let made = gio::spawn_blocking(move || {
                let author = Some(signature.author.trim()).filter(|author| !author.is_empty());
                library.create_with_pages(&pages, signature.title.trim(), author, &language)
            });
            match made
                .await
                .unwrap_or_else(|_| Err(Error::Io(stopped_working())))
            {
                Ok(id) => state.show_imported(id, shelf),
                Err(error) => {
                    state.explain(
                        &gettext("The Manuscript Was Not Imported"),
                        &message(&error),
                    );
                }
            }
        });
    }

    fn show_imported(self: &Rc<Self>, id: Uuid, shelf: Option<Uuid>) {
        self.put_first(id, shelf);
        self.refresh_library();
        // Another book was opened while this one was being written.
        if self.current.borrow().is_none() {
            self.open_book(id);
        }
    }
}
