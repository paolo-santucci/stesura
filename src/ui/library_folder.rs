//! The folder of the library: which one a choice means, how it is opened and how
//! it is called (LIB-06, PKG-04).
//!
//! The sandbox has access to one folder, `Stesura` in the documents of the author. Any
//! other comes from the file chooser of the desktop as a path of the document portal,
//! `/run/user/…/doc/…`, which stays valid at the next start. That mount has three gaps.
//! The library works around two: older portals have no file locks, so the locks go to
//! the cache of the application, and no notice comes for a change made outside (the
//! application asks for it). The third stays: the system trash refuses its folders, so
//! the first folder is used by its own path even when the chooser gives it.

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use gettextrs::gettext;
use gtk::prelude::*;
use gtk::{gio, glib};
use stesura_core::storage::Library;
use stesura_core::Result;

/// The folder made inside a chosen one that already holds other things.
const FOLDER_NAME: &str = "Stesura";
/// The folder of this development build inside the directories of the user.
pub(super) const DEVELOPMENT: &str = "stesura-development";
/// Where the document portal says which folder it stands for.
const HOST_PATH: &str = "xattr::document-portal.host-path";

/// The folder that a choice of the author means.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Chosen {
    /// It is a library already.
    Library(PathBuf),
    /// A new library goes there. The folder is empty or does not exist yet.
    New(PathBuf),
    /// Neither the folder nor its `Stesura` folder can take a library.
    Occupied,
}

/// What `chosen` means: a library in it, or in its `Stesura` folder, is opened; an
/// folder that is empty or not there yet becomes the library; any other gets a
/// `Stesura` folder, so that choosing Documents gives `Documents/Stesura`. Creates nothing.
///
/// # Errors
/// The folder cannot be read.
pub(super) fn meaning_of(chosen: &Path) -> std::io::Result<Chosen> {
    Ok(match look_into(chosen)? {
        Chosen::Library(folder) => Chosen::Library(without_portal(folder)),
        Chosen::New(folder) => Chosen::New(without_portal(folder)),
        Chosen::Occupied => Chosen::Occupied,
    })
}

/// The path of `folder` that needs no portal, if the sandbox has access to it.
fn without_portal(folder: PathBuf) -> PathBuf {
    match host_path(&folder) {
        Some(real) if real == proposed_folder() && real.is_dir() => real,
        _ => folder,
    }
}

fn look_into(chosen: &Path) -> std::io::Result<Chosen> {
    if is_library(chosen) {
        return Ok(Chosen::Library(chosen.to_path_buf()));
    }
    match is_empty(chosen) {
        Ok(true) => return Ok(Chosen::New(chosen.to_path_buf())),
        Err(error) if error.kind() == ErrorKind::NotFound => {
            return Ok(Chosen::New(chosen.to_path_buf()));
        }
        Ok(false) => {}
        Err(error) => return Err(error),
    }
    let inner = chosen.join(FOLDER_NAME);
    if is_library(&inner) {
        return Ok(Chosen::Library(inner));
    }
    match is_empty(&inner) {
        Ok(true) => Ok(Chosen::New(inner)),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(Chosen::New(inner)),
        Ok(false) => Ok(Chosen::Occupied),
        Err(error) if error.kind() == ErrorKind::NotADirectory => Ok(Chosen::Occupied),
        Err(error) => Err(error),
    }
}

fn is_library(folder: &Path) -> bool {
    folder.join("books").is_dir()
}

/// Whether the folder holds nothing but hidden entries, such as `.directory`.
fn is_empty(folder: &Path) -> std::io::Result<bool> {
    for entry in fs::read_dir(folder)? {
        if !entry?.file_name().as_encoded_bytes().starts_with(b".") {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Why an [`Chosen::Occupied`] folder cannot be the library.
pub(super) fn occupied_text() -> String {
    gettext("It holds other files, and so does its folder “Stesura”. Choose an empty folder.")
}

/// Opens the library in `folder`, making it when it is new.
///
/// # Errors
/// Those of [`Library::open`].
pub(super) fn open_new(folder: &Path) -> Result<Library> {
    Library::open(folder).map(with_locks)
}

/// Opens a library that was there before; a missing one is an error, never a new
/// empty library.
///
/// # Errors
/// Those of [`Library::open_existing`].
pub(super) fn open_known(folder: &Path) -> Result<Library> {
    Library::open_existing(folder).map(with_locks)
}

/// The library with the place for its locks on this device.
pub(super) fn with_locks(library: Library) -> Library {
    library.with_local_locks(glib::user_cache_dir().join(DEVELOPMENT).join("locks"))
}

/// Where the books are until a folder is chosen: a place of the application that
/// the author does not see (LIB-06 asks for a visible one as soon as possible).
pub(super) fn private_folder() -> PathBuf {
    glib::user_data_dir().join(DEVELOPMENT).join("library")
}

/// The folder proposed at the first start: `Stesura` in the documents of the author.
pub(super) fn proposed_folder() -> PathBuf {
    documents().join(FOLDER_NAME)
}

/// The documents of the author, in the language of the desktop.
fn documents() -> PathBuf {
    glib::user_special_dir(glib::UserDirectory::Documents)
        .unwrap_or_else(|| glib::home_dir().join("Documents"))
}

/// The real place of a folder that the portal granted; `None` for any other folder,
/// and with an older portal, which does not tell it.
fn host_path(folder: &Path) -> Option<PathBuf> {
    let file = gio::File::for_path(folder);
    let flags = gio::FileQueryInfoFlags::NONE;
    let info = file.query_info(HOST_PATH, flags, gio::Cancellable::NONE);
    let path = info.ok()?.attribute_as_string(HOST_PATH)?;
    Some(PathBuf::from(path.trim_end_matches("\\x00")))
}

/// The folder as the author knows it, with `~` for the home folder. The portal
/// tells the real place of a folder it granted; an older one does not, and then
/// only the name of the folder is known.
pub(super) fn shown_name(folder: &Path) -> String {
    match host_path(folder) {
        Some(real) => abbreviated(&real, &glib::home_dir()),
        None if folder.starts_with(glib::user_runtime_dir()) => folder
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned(),
        None => abbreviated(folder, &glib::home_dir()),
    }
}

fn abbreviated(path: &Path, home: &Path) -> String {
    match path.strip_prefix(home) {
        Ok(rest) => Path::new("~").join(rest).display().to_string(),
        Err(_) => path.display().to_string(),
    }
}

/// Opens the folder chooser of the desktop at Documents and hands the chosen
/// folder to `chosen`. A dismissed chooser does nothing.
pub(super) fn choose(
    parent: &impl IsA<gtk::Window>,
    title: &str,
    accept: &str,
    chosen: impl FnOnce(PathBuf) + 'static,
) {
    let dialog = gtk::FileDialog::builder()
        .title(title)
        .accept_label(accept)
        .modal(true)
        .initial_folder(&gio::File::for_path(documents()))
        .build();
    dialog.select_folder(Some(parent), gio::Cancellable::NONE, move |result| {
        if let Some(folder) = result.ok().and_then(|file| file.path()) {
            chosen(folder);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_library_is_found_in_the_folder_and_in_its_stesura_folder() {
        let root = tempfile::tempdir().unwrap();
        let documents = root.path();
        Library::open(&documents.join("Stesura")).unwrap();

        let library = Chosen::Library(documents.join("Stesura"));
        assert_eq!(meaning_of(&documents.join("Stesura")).unwrap(), library);
        assert_eq!(meaning_of(documents).unwrap(), library);
    }

    #[test]
    fn an_empty_folder_is_used_and_a_full_one_gets_a_stesura_folder() {
        let root = tempfile::tempdir().unwrap();
        let folder = root.path();
        fs::write(folder.join(".directory"), "").unwrap();
        assert_eq!(meaning_of(folder).unwrap(), Chosen::New(folder.into()));

        fs::write(folder.join("letter.odt"), "").unwrap();
        let inner = folder.join("Stesura");
        assert_eq!(meaning_of(folder).unwrap(), Chosen::New(inner.clone()));
        fs::create_dir(&inner).unwrap();
        assert_eq!(meaning_of(folder).unwrap(), Chosen::New(inner.clone()));
        fs::write(inner.join("other"), "").unwrap();
        assert_eq!(meaning_of(folder).unwrap(), Chosen::Occupied);
        assert!(!folder.join("books").exists());
    }

    #[test]
    fn a_file_in_the_place_of_the_stesura_folder_is_refused_and_a_missing_folder_is_new() {
        let root = tempfile::tempdir().unwrap();
        fs::write(root.path().join("Stesura"), "").unwrap();
        assert_eq!(meaning_of(root.path()).unwrap(), Chosen::Occupied);
        let missing = root.path().join("missing");
        assert_eq!(meaning_of(&missing).unwrap(), Chosen::New(missing.clone()));
        assert!(!missing.exists());
    }

    #[test]
    fn the_home_folder_is_a_tilde() {
        let home = Path::new("/home/elisa");
        let shown = |path| abbreviated(Path::new(path), home);
        assert_eq!(
            shown("/home/elisa/Documenti/Stesura"),
            "~/Documenti/Stesura"
        );
        assert_eq!(shown("/media/disco"), "/media/disco");
    }
}
