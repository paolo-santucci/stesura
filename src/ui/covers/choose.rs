//! A picture of the author as the cover: chosen in the file chooser or dropped on the
//! book (COV-02).

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use gettextrs::{gettext, pgettext};
use gtk::prelude::*;
use gtk::{gio, glib};
use stesura_core::cover::PictureKind;
use stesura_core::storage::{CoverChoice, MAX_PICTURE_BYTES};
use stesura_core::Error;
use uuid::Uuid;

use super::added;
use crate::ui::cover::Art;
use crate::ui::error_text::message;
use crate::ui::window::Workspace;

/// The ends of the names of the files that are offered.
fn suffixes() -> impl Iterator<Item = &'static str> {
    PictureKind::ALL
        .into_iter()
        .map(PictureKind::extension)
        .chain(["jpeg"])
}

/// Whether the file at `path` is called as a picture. What it is, its bytes say later.
pub(super) fn is_picture(path: &Path) -> bool {
    let extension = path.extension().and_then(|extension| extension.to_str());
    extension.is_some_and(|own| suffixes().any(|known| own.eq_ignore_ascii_case(known)))
}

/// Asks for a picture for the cover of book `id`.
pub(super) fn choose(state: &Rc<Workspace>, id: Uuid) {
    let filter = gtk::FileFilter::new();
    filter.set_name(Some(&gettext("PNG, JPEG and WebP Pictures")));
    for suffix in suffixes() {
        filter.add_suffix(suffix);
    }
    let filters = gio::ListStore::new::<gtk::FileFilter>();
    filters.append(&filter);
    let dialog = gtk::FileDialog::builder()
        .title(gettext("Choose a Cover"))
        .accept_label(pgettext("button", "_Choose"))
        .modal(true)
        .filters(&filters)
        .default_filter(&filter)
        .build();
    let weak = Rc::downgrade(state);
    let window = state.window.upgrade();
    dialog.open(window.as_ref(), gio::Cancellable::NONE, move |result| {
        let path = result.ok().and_then(|file| file.path());
        if let (Some(state), Some(path)) = (weak.upgrade(), path) {
            take(&state, id, path);
        }
    });
}

/// Makes the picture at `path` the cover of book `id`. The library keeps a copy of the
/// file as it is.
pub(super) fn take(state: &Rc<Workspace>, id: Uuid, path: PathBuf) {
    let Some(title) = state.shelf.title_of(id) else {
        return;
    };
    let state = Rc::clone(state);
    glib::spawn_future_local(async move {
        let read = gio::spawn_blocking(move || read(&path)).await;
        match read.unwrap_or(Err(Error::InvalidPicture)) {
            Ok(picture) => {
                let title = gettext("New cover for “{title}”").replace("{title}", &title);
                added::add(&state, id, CoverChoice::Picture, picture, &title).await;
            }
            Err(error) => state.tell(&message(&error)),
        }
    });
}

/// The bytes of the picture at `path`, which can be shown.
fn read(path: &Path) -> Result<Vec<u8>, Error> {
    let mut bytes = Vec::new();
    // One byte more than the most tells that there are too many.
    let most = MAX_PICTURE_BYTES as u64 + 1;
    fs::File::open(path)?.take(most).read_to_end(&mut bytes)?;
    let is_shown = bytes.len() <= MAX_PICTURE_BYTES
        && PictureKind::of(&bytes).is_some()
        && Art::of_picture(bytes.clone()).is_some();
    is_shown.then_some(bytes).ok_or(Error::InvalidPicture)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_is_told_from_a_manuscript_by_its_name() {
        for name in ["a.png", "a.JPG", "a.jpeg", "b.c.webp"] {
            assert!(is_picture(Path::new(name)), "{name}");
        }
        for name in ["a.docx", "png", "a.svg", ""] {
            assert!(!is_picture(Path::new(name)), "{name}");
        }
    }

    #[test]
    fn a_file_that_only_looks_like_a_picture_is_refused() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("a.png");
        for bytes in [&b"text"[..], b"\x89PNG\r\n\x1a\nbroken"] {
            fs::write(&path, bytes).unwrap();
            assert!(matches!(read(&path), Err(Error::InvalidPicture)));
        }
        fs::remove_file(&path).unwrap();
        assert!(matches!(read(&path), Err(Error::Io(_))));
    }
}
