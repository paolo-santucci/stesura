//! Another folder for the library (LIB-06). No book ever moves by itself: the author
//! says whether the new folder gets a copy, and the old one stays as it is.

use std::path::{Path, PathBuf};
use std::rc::Rc;

use adw::prelude::*;
use gettextrs::{gettext, ngettext, pgettext};
use gtk::{gio, glib};
use stesura_core::storage::{CopiedBooks, Library};

use super::{open_chosen, remember, Start};
use crate::ui::error_text::message;
use crate::ui::library_folder::{self, Chosen};

const CANCEL: &str = "cancel";
const WITHOUT: &str = "without";
const COPY: &str = "copy";

fn is_same(one: &Path, other: &Path) -> bool {
    matches!((one.canonicalize(), other.canonicalize()), (Ok(one), Ok(other)) if one == other)
}

/// Shows `heading` and `body` with a button to close them.
fn explain(parent: &gtk::Window, heading: &str, body: &str) {
    let dialog = adw::AlertDialog::new(Some(heading), Some(body));
    dialog.add_response("close", &pgettext("button", "_Close"));
    dialog.present(Some(parent));
}

impl Start {
    /// Lets the author choose the folder of the library.
    pub(super) fn choose_folder(self: &Rc<Self>, parent: &gtk::Window) {
        let (start, window) = (Rc::clone(self), parent.clone());
        library_folder::choose(
            parent,
            &gettext("Choose the Folder of Your Library"),
            &pgettext("button", "_Choose"),
            move |folder| start.use_chosen(&window, folder),
        );
    }

    /// Uses the library that `folder` means, after a question when there are books that
    /// would stay behind.
    pub(in crate::ui) fn use_chosen(self: &Rc<Self>, parent: &gtk::Window, folder: PathBuf) {
        let (start, window) = (Rc::clone(self), parent.clone());
        glib::spawn_future_local(async move {
            let meaning = gio::spawn_blocking(move || library_folder::meaning_of(&folder)).await;
            let chosen = match meaning {
                Ok(Ok(Chosen::Occupied)) => {
                    explain(
                        &window,
                        &gettext("This Folder Is in Use"),
                        &library_folder::occupied_text(),
                    );
                    return;
                }
                Ok(Ok(chosen)) => chosen,
                _ => {
                    explain(
                        &window,
                        &gettext("The Folder Cannot Be Read"),
                        &gettext("Choose another folder."),
                    );
                    return;
                }
            };
            let old = start.workspace().map(|workspace| workspace.library.clone());
            let same = matches!((&old, &chosen), (Some(old), Chosen::Library(folder)) if is_same(folder, old.folder()));
            if same {
                return;
            }
            let has_books = |library: &Library| library.list().is_ok_and(|l| !l.books.is_empty());
            if old.as_ref().is_some_and(has_books) {
                start.ask_about_books(&window, chosen);
            } else {
                start.change_to(&window, chosen, false);
            }
        });
    }

    fn ask_about_books(self: &Rc<Self>, parent: &gtk::Window, chosen: Chosen) {
        let dialog = adw::AlertDialog::new(
            Some(&gettext("Copy Your Books to the New Folder?")),
            Some(&gettext(
                "The books you have now stay in their folder in any case. Without a copy the new folder does not have them.",
            )),
        );
        dialog.add_response(CANCEL, &pgettext("button", "_Cancel"));
        dialog.add_response(WITHOUT, &pgettext("button", "_Do Not Copy"));
        dialog.add_response(COPY, &pgettext("button", "C_opy Books"));
        dialog.set_response_appearance(COPY, adw::ResponseAppearance::Suggested);
        dialog.set_default_response(Some(COPY));
        dialog.set_close_response(CANCEL);
        let (start, window) = (Rc::clone(self), parent.clone());
        dialog.connect_response(None, move |_, response| {
            if response != CANCEL {
                start.change_to(&window, chosen.clone(), response == COPY);
            }
        });
        dialog.present(Some(parent));
    }

    /// Ends the open book, then shows the library in `chosen`, with a copy of the books
    /// when `copy` says so. After a failure the old library is still there.
    pub(in crate::ui) fn change_to(
        self: &Rc<Self>,
        parent: &gtk::Window,
        chosen: Chosen,
        copy: bool,
    ) {
        let Some(workspace) = self.workspace() else {
            self.replace_library(parent, chosen, None);
            return;
        };
        if workspace.closing.get() {
            return;
        }
        let (start, window) = (Rc::clone(self), parent.clone());
        workspace.close_book(move |workspace| {
            workspace.finish_deletions();
            let source = copy.then(|| workspace.library.clone());
            start.replace_library(&window, chosen, source);
        });
    }

    fn replace_library(
        self: &Rc<Self>,
        parent: &gtk::Window,
        chosen: Chosen,
        source: Option<Library>,
    ) {
        parent.set_sensitive(false);
        let (start, window, device) = (Rc::clone(self), parent.clone(), self.device.clone());
        self.away_from_here(
            move || {
                let library = open_chosen(&chosen)?;
                let copied = match source {
                    Some(source) => library.copy_books_from(&source)?,
                    None => CopiedBooks::default(),
                };
                remember(&device, Some(library.folder().to_path_buf()), |_| {})?;
                Ok((library, copied.skipped.len()))
            },
            move |opened| match opened {
                Ok((library, left_out)) => {
                    let workspace = start.show_library(library);
                    // The notice about a missing library is not the window of one.
                    window.destroy();
                    if left_out > 0 {
                        let text = ngettext(
                            "{count} book was not copied: it was here already or cannot be read",
                            "{count} books were not copied: they were here already or cannot be read",
                            u32::try_from(left_out).unwrap_or(u32::MAX),
                        );
                        workspace.tell(&text.replace("{count}", &left_out.to_string()));
                    }
                }
                Err(error) => {
                    window.set_sensitive(true);
                    if let Some(workspace) = start.workspace() {
                        workspace.show_shelf(None);
                    }
                    explain(
                        &window,
                        &gettext("The Library Was Not Changed"),
                        &message(&error),
                    );
                }
            },
        );
    }
}
