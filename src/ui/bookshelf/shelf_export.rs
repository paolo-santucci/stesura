//! Export… from the shelf: a book that is not open, or a bound shelf as one text
//! (LIB-04, BND-03; mockups 65 and 68).
//!
//! The text is read from the disk away from the main thread. One export runs at a time;
//! a toast with Cancel says so, and another says how it ended.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use adw::prelude::*;
use gettextrs::{gettext, pgettext};
use gtk::{gio, glib};
use stesura_core::export::{CancelFlag, Destination, ExportError, Publication, Typst};
use stesura_core::manuscript::Manuscript;
use stesura_core::page_kind::PageRole;
use stesura_core::page_style::PageSettings;
use stesura_core::storage::{BookCovers, Library, Manifest, Volume};
use stesura_core::volume::{bind, BoundBook};
use stesura_core::Error;
use uuid::Uuid;

use crate::ui::book_export::action_title;
use crate::ui::cover::CoverText;
use crate::ui::export_dialog::{Choice, Offers};
use crate::ui::export_format::{FormatItem, DOCUMENTS, PDF};
use crate::ui::export_job::Place;
use crate::ui::feature_modules;
use crate::ui::output_tools::{Printable, Scope};
use crate::ui::window::Workspace;
use crate::ui::{error_text, export_dialog, export_file, look, output_text, script_export};

/// What is exported from the shelf.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::ui) enum Source {
    Book(Uuid),
    /// A bound shelf, with its books in their order.
    Volume(Volume, Vec<Uuid>),
}

impl Source {
    fn id(&self) -> Uuid {
        match self {
            Self::Book(id) => *id,
            Self::Volume(volume, _) => volume.id,
        }
    }
}

/// The export that runs, if any.
#[derive(Default)]
pub(super) struct ShelfExport {
    /// The toast that says so while one runs.
    running: RefCell<Option<adw::Toast>>,
}

impl Workspace {
    /// Asks for the format of `source`, and goes on to the file.
    pub(super) fn export_from_shelf(self: &Rc<Self>, source: Source) {
        if self.shelf.export.running.borrow().is_some() {
            self.tell(&gettext("Another export is still running"));
            return;
        }
        let Some(cover) = self.cover_text(source.id()) else {
            return;
        };
        let has_pages = Typst::find().is_some();
        let formats = if cover.is_script {
            script_export::formats(has_pages)
        } else {
            let pdf = has_pages.then_some(PDF).into_iter();
            let added = feature_modules::export_formats(|id| self.features.enabled(id));
            pdf.chain(DOCUMENTS).chain(added).collect()
        };
        let last = export_file::remembered(&self.device).format;
        let weak = Rc::downgrade(self);
        let title = action_title(Scope::Book, cover.is_script);
        let offers = Offers {
            formats: &formats,
            last: last.as_deref(),
            // They take their text from the open book.
            pages: None,
        };
        let subject = cover.title.clone();
        let dialog = export_dialog::build(&title, &subject, offers, move |choice| {
            if let (Some(state), Choice::Format(format)) = (weak.upgrade(), choice) {
                state.choose_file_from_shelf(source.clone(), cover.clone(), format);
            }
        });
        if let Some(dialog) = dialog {
            dialog.present(self.window.upgrade().as_ref());
        }
    }

    /// The title, author and cover of the book or volume `id` on the shelf.
    fn cover_text(&self, id: Uuid) -> Option<CoverText> {
        let shown = self.shelf.shown.borrow();
        let manifest = shown.as_ref()?.manifest(id)?;
        Some(CoverText::of_book(manifest, &BookCovers::default()))
    }

    fn choose_file_from_shelf(
        self: &Rc<Self>,
        source: Source,
        cover: CoverText,
        format: FormatItem,
    ) {
        let Some(window) = self.window.upgrade() else {
            return;
        };
        let name = output_text::file_name(&cover.title, format.format.extension());
        let place = Place::of_format(name, format);
        let weak = Rc::downgrade(self);
        let title = action_title(Scope::Book, cover.is_script);
        export_file::choose(&window, &title, &place, &self.device, move |chosen| {
            let Some(state) = weak.upgrade() else {
                return;
            };
            match chosen {
                Ok(path) => state.write_from_shelf(source, cover, format, path),
                Err(reason) => state.export_failed(&cover.title, reason),
            }
        });
    }

    /// Writes `source` as it is on disk to `path`, which the author has just chosen. Does
    /// nothing while another export runs.
    pub(in crate::ui) fn write_from_shelf(
        self: &Rc<Self>,
        source: Source,
        cover: CoverText,
        format: FormatItem,
        path: PathBuf,
    ) {
        if self.shelf.export.running.borrow().is_some() {
            return;
        }
        let name = output_text::file_name(&cover.title, format.format.extension());
        let place = Place::of_format(name, format);
        export_file::remember(&self.device, Some(format.id), &place, &path);
        let title = cover.title.clone();
        let renderer = self
            .window
            .upgrade()
            .and_then(|window| window.native()?.renderer());
        // The pages of a volume are kept apart from the books.
        let own = match &source {
            Source::Book(_) => self.library.clone(),
            Source::Volume(..) => self.library.volume_pages(),
        };
        let from = (&own, source.id());
        let picture = export_file::cover(cover, from, format.format, renderer.as_ref());
        let cancel = CancelFlag::default();
        let toast = export_file::plain_toast(&gettext("Exporting…"));
        toast.set_timeout(0);
        toast.set_button_label(Some(&pgettext("export progress", "Cancel")));
        let asked = cancel.clone();
        toast.connect_button_clicked(move |_| asked.cancel());
        self.toasts.add_toast(toast.clone());
        self.shelf.export.running.replace(Some(toast));

        let library = self.library.clone();
        let settings = look::current().library;
        let destination = Destination::chosen(path.clone());
        let run = gio::spawn_blocking(move || {
            let text = read(&library, &source, settings).map_err(Failure::Reading)?;
            let (format, typst) = (format.format, Typst::find());
            export_file::write(
                &text,
                picture,
                format,
                typst.as_ref(),
                &destination,
                &cancel,
            )
            .map_err(Failure::Writing)
        });
        // Keeps the process until the file is written, also when the window closes.
        let hold = self.app.hold();
        let weak = Rc::downgrade(self);
        glib::spawn_future_local(async move {
            let result = run
                .await
                .unwrap_or_else(|_| Err(Failure::Writing(ExportError::Compiler(String::new()))));
            drop(hold);
            if let Some(state) = weak.upgrade() {
                state.export_ended(&title, result, path);
            }
        });
    }

    fn export_ended(self: &Rc<Self>, title: &str, result: Result<(), Failure>, path: PathBuf) {
        if let Some(toast) = self.shelf.export.running.take() {
            toast.dismiss();
        }
        match result {
            Ok(()) => self
                .toasts
                .add_toast(export_file::exported(path, &self.window)),
            Err(Failure::Writing(ExportError::Cancelled)) => {
                self.toasts.add_toast(export_file::cancelled());
            }
            Err(Failure::Writing(error)) => {
                self.export_failed(title, output_text::failure(&error));
            }
            Err(Failure::Reading(reason)) => self.export_failed(title, reason),
        }
    }

    /// Says that `title` has no file; the reason is behind a button.
    fn export_failed(self: &Rc<Self>, title: &str, reason: String) {
        let heading = pgettext("toast", "“{title}” was not exported").replace("{title}", title);
        let toast = export_file::plain_toast(&heading);
        toast.set_button_label(Some(&pgettext("save banner action", "Show Details")));
        // The author may be looking away while a long book is exported.
        toast.set_timeout(0);
        let weak = Rc::downgrade(self);
        toast.connect_button_clicked(move |_| {
            if let Some(state) = weak.upgrade() {
                state.explain(&heading, &reason);
            }
        });
        self.toasts.add_toast(toast);
    }

    /// Whether an export from the shelf runs, for the smoke.
    pub(in crate::ui) fn is_exporting_from_shelf(&self) -> bool {
        self.shelf.export.running.borrow().is_some()
    }
}

/// Why there is no file.
enum Failure {
    /// The text could not be read from the library, in words for the author.
    Reading(String),
    Writing(ExportError),
}

/// The text of `source` as it is on disk.
fn read(library: &Library, source: &Source, settings: PageSettings) -> Result<Printable, String> {
    let (id, text, names, manifest) = match source {
        Source::Book(id) => {
            let book = library.load(*id).map_err(|e| error_text::message(&e))?;
            let text = Manuscript::from_book(&book).map_err(|e| error_text::message(&e))?;
            if let Some(script) = script_export::publication(&text, &book.manifest) {
                return Ok(Printable::Script(script));
            }
            let titles = book.manifest.chapters.iter().map(|page| page.title.clone());
            let names = text.page_roles().into_iter().zip(titles).collect();
            (*id, text, names, book.manifest)
        }
        Source::Volume(volume, books) => read_volume(library, volume, books)?,
    };
    let (roles, titles): (Vec<_>, Vec<_>) = names.into_iter().unzip();
    Ok(Printable::Book(Publication {
        id,
        title: manifest.book.title,
        author: manifest.book.author,
        language: manifest.book.language,
        headings: output_text::headings(&roles, &titles),
        manuscript: text,
        settings,
        has_title_page: true,
    }))
}

type Text = (Uuid, Manuscript, Vec<(PageRole, Option<String>)>, Manifest);

/// One text of `volume` and its `books`. A book that cannot be read stops it: a volume
/// without one of its books would look complete.
fn read_volume(library: &Library, volume: &Volume, books: &[Uuid]) -> Result<Text, String> {
    let said = |error: Error| error_text::message(&error);
    let mut bound = Vec::with_capacity(books.len());
    for id in books {
        let book = library.load(*id).and_then(|book| {
            Ok(BoundBook {
                title: book.manifest.book.title.clone(),
                manuscript: Manuscript::from_book(&book)?,
            })
        });
        bound.push(book.map_err(|error| {
            let title = title_of(library, *id);
            gettext("“{title}” could not be read. {reason}")
                .replace("{title}", &title)
                .replace("{reason}", &said(error))
        })?);
    }
    let pages = library.volume_pages().load(volume.id).map_err(said)?;
    let own = Manuscript::from_book(&pages).map_err(said)?;
    let kinds: Vec<_> = own.chapters().iter().map(|p| (p.id(), p.kind())).collect();
    let text = bind(&own, volume.books.index(&kinds), &bound, volume.numbering).map_err(said)?;
    Ok((volume.id, text.manuscript, text.names, pages.manifest))
}

/// The title of a book that cannot be loaded, when at least its manifest is there.
fn title_of(library: &Library, id: Uuid) -> String {
    let listing = library.list().ok();
    let books = listing.map(|listing| listing.books).unwrap_or_default();
    let book = books.into_iter().find(|book| book.manifest.book.id == id);
    book.map_or_else(|| id.to_string(), |book| book.manifest.book.title)
}
