//! What every export has in common, whether the book is open or on the shelf: the file
//! chooser, the memory of the last export, the cover, the writing and the toast.

use std::path::{Path, PathBuf};

use gettextrs::{gettext, pgettext};
use gtk::prelude::*;
use gtk::{gio, glib, gsk};
use stesura_core::export::{CancelFlag, Destination, DocumentFormat, ExportError, Typst};
use stesura_core::storage::{DeviceSettings, LastExport, Library};
use uuid::Uuid;

use super::cover::CoverText;
use super::error_text;
use super::export_format::ExportFormat;
use super::export_job::Place;
use super::exported_cover::ExportedCover;
use super::output_tools::Printable;

/// The cover in an EPUB, 2:3 as on the shelf and large enough for the stores.
const COVER_WIDTH: i32 = 1600;
const COVER_HEIGHT: i32 = 2400;

/// The last export of this device. A file that cannot be read must not stop the
/// author: the error is printed.
pub(super) fn remembered(device: &DeviceSettings) -> LastExport {
    device.last_export().unwrap_or_else(|error| {
        eprintln!("{}", error_text::message(&error));
        LastExport::default()
    })
}

/// Keeps the folder of `path`, and the `format` of an export that has one, for the next
/// export. A failure is printed: the next export proposes what this one did, and the file
/// is written anyway.
pub(super) fn remember(device: &DeviceSettings, format: Option<&str>, place: &Place, path: &Path) {
    let folder = match place {
        Place::File { .. } => path.parent().map(Path::to_path_buf),
        Place::Folder => Some(path.to_path_buf()),
        // Not a place of the author's.
        Place::Fixed(_) => return,
    };
    let format = format.map(str::to_owned);
    let kept = device.keep_last_export(&LastExport {
        format: format.or_else(|| remembered(device).format),
        folder,
    });
    if let Err(error) = kept {
        eprintln!("{}", error_text::message(&error));
    }
}

/// Asks where in `place` the files go. `chosen` gets the path, or why there is none; it is
/// not called when the author cancels, and at once for a fixed place. The chooser itself
/// asks before it hands over the name of a file that exists.
pub(super) fn choose(
    window: &adw::ApplicationWindow,
    title: &str,
    place: &Place,
    device: &DeviceSettings,
    chosen: impl FnOnce(Result<PathBuf, String>) + 'static,
) {
    let chooser = gtk::FileDialog::builder()
        .title(title)
        .accept_label(gettext("Export"))
        .modal(true)
        .build();
    // A folder that is gone leaves the choice to the desktop.
    if let Some(folder) = remembered(device).folder.filter(|folder| folder.is_dir()) {
        chooser.set_initial_folder(Some(&gio::File::for_path(folder)));
    }
    let answered = move |file: Result<gio::File, glib::Error>| match file {
        Ok(file) => chosen(file.path().ok_or_else(|| {
            // A place that is not a folder of this computer.
            gettext("Choose a folder on this computer.")
        })),
        Err(error) if error.matches(gtk::DialogError::Dismissed) => {}
        Err(error) if error.matches(gtk::DialogError::Cancelled) => {}
        Err(_) => chosen(Err(gettext("The file chooser could not open."))),
    };
    match place {
        Place::File {
            name,
            kind,
            media_type,
            extension,
        } => {
            let filter = gtk::FileFilter::new();
            filter.set_name(Some(kind));
            filter.add_mime_type(media_type);
            filter.add_suffix(extension);
            chooser.set_initial_name(Some(name));
            chooser.set_default_filter(Some(&filter));
            chooser.save(Some(window), None::<&gio::Cancellable>, answered);
        }
        Place::Folder => {
            chooser.select_folder(Some(window), None::<&gio::Cancellable>, answered);
        }
        Place::Fixed(path) => answered(Ok(gio::File::for_path(path))),
    }
}

/// The cover with `text` of the book `source`, for the one format that has it.
pub(super) fn cover(
    text: CoverText,
    source: (&Library, Uuid),
    format: ExportFormat,
    renderer: Option<&gsk::Renderer>,
) -> Option<ExportedCover> {
    if format != ExportFormat::Document(DocumentFormat::Epub) {
        return None;
    }
    ExportedCover::draw(text, source, renderer?, (COVER_WIDTH, COVER_HEIGHT))
}

/// Writes `text` to `destination`. Takes as long as the book is, so it runs away from
/// the main thread.
///
/// # Errors
/// Those of the format; [`ExportError::Start`] for the pages without a compiler, and for a
/// format that is not for this kind of text.
pub(super) fn write(
    text: &Printable,
    cover: Option<ExportedCover>,
    format: ExportFormat,
    typst: Option<&Typst>,
    destination: &Destination,
    cancel: &CancelFlag,
) -> Result<(), ExportError> {
    match (format, typst, text) {
        (ExportFormat::Pdf, Some(typst), _) => typst
            .export_pdf(&text.composition(), destination, cancel)
            .map(|_| ()),
        (ExportFormat::Document(document), _, Printable::Book(book)) => {
            let cover = cover.map(ExportedCover::into_file);
            document
                .export(book, cover.as_deref(), destination, cancel)
                .map(|_| ())
        }
        (ExportFormat::Script(own), _, Printable::Script(script)) => {
            own.export(script, destination, cancel).map(|_| ())
        }
        // The pages are only offered where there is a compiler, and a format only for the
        // kind of text that it is for.
        (ExportFormat::Pdf, None, _)
        | (ExportFormat::Document(_) | ExportFormat::Script(_), ..) => {
            Err(ExportError::Start(std::io::ErrorKind::NotFound.into()))
        }
    }
}

/// The toast that names the new file and opens it.
pub(super) fn exported(
    path: PathBuf,
    window: &glib::WeakRef<adw::ApplicationWindow>,
) -> adw::Toast {
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let toast = plain_toast(&gettext("“{file}” exported").replace("{file}", &name));
    toast.set_button_label(Some(&pgettext("export result", "Open")));
    let window = window.clone();
    toast.connect_button_clicked(move |_| {
        let launcher = gtk::FileLauncher::new(Some(&gio::File::for_path(&path)));
        // Without an application for it the system says so itself.
        launcher.launch(window.upgrade().as_ref(), None::<&gio::Cancellable>, |_| {});
    });
    toast
}

/// The toast for more files than one, which shows them in their folder.
pub(super) fn exported_to_folder(
    message: &str,
    file: PathBuf,
    window: &glib::WeakRef<adw::ApplicationWindow>,
) -> adw::Toast {
    let toast = plain_toast(message);
    toast.set_button_label(Some(&pgettext("export result", "Show in Folder")));
    let window = window.clone();
    toast.connect_button_clicked(move |_| {
        let launcher = gtk::FileLauncher::new(Some(&gio::File::for_path(&file)));
        let window = window.upgrade();
        launcher.open_containing_folder(window.as_ref(), None::<&gio::Cancellable>, |_| {});
    });
    toast
}

/// The toast after Cancel.
pub(super) fn cancelled() -> adw::Toast {
    plain_toast(&gettext("Export cancelled. No file was written"))
}

pub(super) fn plain_toast(title: &str) -> adw::Toast {
    adw::Toast::builder().title(title).use_markup(false).build()
}
