//! What every export has in common, whether the book is open or on the shelf: the file
//! chooser, the memory of the last export, the cover, the writing and the toast.

use std::path::{Path, PathBuf};

use gettextrs::{gettext, pgettext};
use gtk::prelude::*;
use gtk::{gdk, gio, glib, gsk};
use stesura_core::export::{
    CancelFlag, Composition, Destination, DocumentFormat, ExportError, Publication, Typst,
};
use stesura_core::storage::{DeviceSettings, LastExport};

use super::cover::{Cover, CoverText};
use super::error_text;
use super::export_format::{ExportFormat, FormatItem};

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

/// Keeps the format and the folder for the next export. A failure is printed: the
/// next export proposes what this one did, and the file is written anyway.
pub(super) fn remember(device: &DeviceSettings, format: FormatItem, path: &Path) {
    let kept = device.keep_last_export(&LastExport {
        format: Some(format.id.to_owned()),
        folder: path.parent().map(Path::to_path_buf),
    });
    if let Err(error) = kept {
        eprintln!("{}", error_text::message(&error));
    }
}

/// Asks where to put a file of `format`, called `name` until the author changes it.
/// `chosen` gets the path, or why there is none; it is not called when the author
/// cancels. The chooser itself asks before it hands over the name of a file that exists.
pub(super) fn choose(
    window: &adw::ApplicationWindow,
    title: &str,
    name: &str,
    format: FormatItem,
    device: &DeviceSettings,
    chosen: impl FnOnce(Result<PathBuf, String>) + 'static,
) {
    let filter = gtk::FileFilter::new();
    filter.set_name(Some(&(format.title)()));
    filter.add_mime_type(format.format.media_type());
    filter.add_suffix(format.format.extension());
    let chooser = gtk::FileDialog::builder()
        .title(title)
        .accept_label(gettext("Export"))
        .initial_name(name)
        .default_filter(&filter)
        .modal(true)
        .build();
    // A folder that is gone leaves the choice to the desktop.
    if let Some(folder) = remembered(device).folder.filter(|folder| folder.is_dir()) {
        chooser.set_initial_folder(Some(&gio::File::for_path(folder)));
    }
    chooser.save(Some(window), None::<&gio::Cancellable>, move |file| {
        match file {
            Ok(file) => chosen(file.path().ok_or_else(|| {
                // A place that is not a folder of this computer.
                gettext("Choose a folder on this computer.")
            })),
            Err(error) if error.matches(gtk::DialogError::Dismissed) => {}
            Err(error) if error.matches(gtk::DialogError::Cancelled) => {}
            Err(_) => chosen(Err(gettext("The file chooser could not open."))),
        }
    });
}

/// The cover of the shelf called `text`, for the one format that has it.
pub(super) fn cover(
    text: CoverText,
    format: ExportFormat,
    renderer: Option<&gsk::Renderer>,
) -> Option<gdk::MemoryTexture> {
    if format != ExportFormat::Document(DocumentFormat::Epub) {
        return None;
    }
    Cover::new(text).picture(renderer?, COVER_WIDTH, COVER_HEIGHT)
}

/// Writes `text` to `destination`. Takes as long as the book is, so it runs away from
/// the main thread.
///
/// # Errors
/// Those of the format; without a compiler [`ExportError::Start`] for the pages.
pub(super) fn write(
    text: &Publication,
    cover: Option<&gdk::MemoryTexture>,
    format: ExportFormat,
    typst: Option<&Typst>,
    destination: &Destination,
    cancel: &CancelFlag,
) -> Result<(), ExportError> {
    match (format, typst) {
        (ExportFormat::Pdf, Some(typst)) => typst
            .export_pdf(&Composition::new(text), destination, cancel)
            .map(|_| ()),
        // Only offered where there is a compiler.
        (ExportFormat::Pdf, None) => Err(ExportError::Start(std::io::ErrorKind::NotFound.into())),
        (ExportFormat::Document(document), _) => {
            let cover = cover.map(gdk::prelude::TextureExt::save_to_png_bytes);
            document
                .export(text, cover.as_deref(), destination, cancel)
                .map(|_| ())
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

/// The toast after Cancel.
pub(super) fn cancelled() -> adw::Toast {
    plain_toast(&gettext("Export cancelled. No file was written"))
}

pub(super) fn plain_toast(title: &str) -> adw::Toast {
    adw::Toast::builder().title(title).use_markup(false).build()
}
