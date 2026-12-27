//! The import of a library of NEO, from the choice of its folder to the report
//! (IMP-04).
//!
//! The author sees what will come before anything is written, can stop between two
//! books, and reads at the end what arrived and what NEO has that Stesura has not. The
//! files are read and written away from the main thread.

mod progress_dialog;
mod report_dialog;
mod report_text;

use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use adw::prelude::*;
use gettextrs::{gettext, ngettext, pgettext};
use gtk::{gio, glib};
use stesura_core::neo::{Contents, ImportOptions, NeoLibrary};
use stesura_core::Error;

use super::cut_date;
use super::error_text::message;
use super::i18n;
use super::library_folder;
use super::window::Workspace;
use super::writing_day::writing_day_of;
use progress_dialog::ProgressDialog;

const CANCEL: &str = "cancel";
const IMPORT: &str = "import";

/// The worker thread ended without an answer.
fn stopped_working() -> Error {
    Error::Io(std::io::Error::other("the worker stopped"))
}

impl Workspace {
    /// Asks for the folder of the library of NEO.
    pub(super) fn choose_neo_library(self: &Rc<Self>) {
        let Some(window) = self.window.upgrade() else {
            return;
        };
        let weak = Rc::downgrade(self);
        library_folder::choose(
            &window,
            &gettext("Choose the Folder “NEO Library”"),
            &pgettext("button", "_Choose"),
            move |folder| {
                if let Some(state) = weak.upgrade() {
                    state.look_at_neo(folder);
                }
            },
        );
    }

    /// Reads what `folder` holds and asks whether to import it.
    pub(super) fn look_at_neo(self: &Rc<Self>, folder: PathBuf) {
        let state = Rc::clone(self);
        glib::spawn_future_local(async move {
            let library = state.library.clone();
            let found = gio::spawn_blocking(move || {
                let source = NeoLibrary::open(&folder)?;
                let contents = source.contents(&library);
                Ok((source, contents))
            });
            match found.await.unwrap_or_else(|_| Err(stopped_working())) {
                Ok((source, contents)) => state.ask_about_import(source, contents),
                Err(error) => state.explain(&gettext("Nothing to Import"), &message(&error)),
            }
        });
    }

    fn explain(&self, heading: &str, body: &str) {
        let dialog = adw::AlertDialog::new(Some(heading), Some(body));
        dialog.add_response("close", &pgettext("button", "_Close"));
        dialog.present(self.window.upgrade().as_ref());
    }

    fn ask_about_import(self: &Rc<Self>, source: NeoLibrary, contents: Contents) {
        if contents.new_books == 0 {
            let body = if contents.already_here > 0 {
                gettext("Every book of this library is already here.")
            } else {
                gettext("This library has no book that Stesura can open.")
            };
            self.explain(&gettext("Nothing to Import"), &body);
            return;
        }
        let dialog = adw::AlertDialog::new(
            Some(&gettext("Import From NEO?")),
            Some(&question(contents)),
        );
        dialog.add_response(CANCEL, &pgettext("button", "_Cancel"));
        dialog.add_response(IMPORT, &pgettext("button", "_Import"));
        dialog.set_response_appearance(IMPORT, adw::ResponseAppearance::Suggested);
        dialog.set_default_response(Some(IMPORT));
        dialog.set_close_response(CANCEL);
        let (weak, source) = (Rc::downgrade(self), std::cell::Cell::new(Some(source)));
        dialog.connect_response(None, move |_, response| {
            if response != IMPORT {
                return;
            }
            if let (Some(state), Some(source)) = (weak.upgrade(), source.take()) {
                state.import_neo(source);
            }
        });
        dialog.present(self.window.upgrade().as_ref());
    }

    /// Imports the books of `source`, then shows the report.
    fn import_neo(self: &Rc<Self>, source: NeoLibrary) {
        let stop = Arc::new(AtomicBool::new(false));
        let asked = Arc::clone(&stop);
        let progress = ProgressDialog::new(move || asked.store(true, Ordering::Relaxed));
        progress.present(self.window.upgrade().as_ref());
        let show = progress.reporter();
        let library = self.library.clone();
        let (untitled, language) = (pgettext("book", "Untitled"), i18n::book_language());
        let state = Rc::clone(self);
        glib::spawn_future_local(async move {
            let imported = gio::spawn_blocking(move || {
                let options = ImportOptions {
                    untitled: &untitled,
                    language: &language,
                    day_of: cut_date::day_of,
                    writing_day_of,
                };
                library.import_from_neo(&source, &options, &mut |at| {
                    show(at);
                    if stop.load(Ordering::Relaxed) {
                        std::ops::ControlFlow::Break(())
                    } else {
                        std::ops::ControlFlow::Continue(())
                    }
                })
            });
            let result = imported.await.unwrap_or_else(|_| Err(stopped_working()));
            progress.close();
            // The books before a failure are there too.
            state.refresh_library();
            match result {
                Ok(report) => {
                    report_dialog::present(&report, state.window.upgrade().as_ref());
                }
                Err(error) => {
                    let about = gettext(
                        "The books on the shelf are complete. Import again to bring the others.",
                    );
                    let body = format!("{} {about}", message(&error));
                    state.explain(&gettext("The Import Is Not Complete"), &body);
                }
            }
        });
    }
}

/// What the author is asked before the import.
fn question(contents: Contents) -> String {
    let plural = |count: usize| u32::try_from(count).unwrap_or(u32::MAX);
    let mut parts = vec![ngettext(
        "{count} book will be copied to this library.",
        "{count} books will be copied to this library.",
        plural(contents.new_books),
    )
    .replace("{count}", &contents.new_books.to_string())];
    if contents.already_here > 0 {
        parts.push(
            ngettext(
                "{count} book is already here and stays as it is.",
                "{count} books are already here and stay as they are.",
                plural(contents.already_here),
            )
            .replace("{count}", &contents.already_here.to_string()),
        );
    }
    parts.push(gettext(
        "The library of NEO is only read. Quit NEO first, so that its last changes are saved.",
    ));
    parts.join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_question_names_the_books_that_are_here_only_when_there_are_some() {
        let ask = |new_books, already_here| {
            question(Contents {
                new_books,
                already_here,
                others: 0,
            })
        };
        assert!(ask(1, 0).starts_with("1 book will be copied to this library. The"));
        assert!(ask(12, 3).contains("12 books will"));
        assert!(ask(12, 3).contains("3 books are already here"));
    }
}
