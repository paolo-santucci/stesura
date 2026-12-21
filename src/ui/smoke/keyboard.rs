//! The `--keyboard-smoke` mode: the real window on a synthetic library, with a
//! line-oriented report of the effect of each key, read by
//! `tests/keyboard_smoke.py` (spec 5.3).
//!
//! The report channel is installed only by [`run`]. In every other mode
//! [`report`] does nothing.

use super::failure::write_text_intent;
use crate::ui::window::{build_window, Workspace};
use adw::prelude::*;
use gtk::{gio, glib};
use std::cell::RefCell;
use std::fmt;
use std::fs::{self, File};
use std::io::Write;
use std::path::Path;
use std::rc::Rc;
use stesura_core::features::FeatureRegistry;
use stesura_core::storage::Library;

/// The widget names a `focus` line may carry.
const FOCUS_NAMES: &[&str] = &[
    "title-entry",
    "new-book",
    "book-row",
    "recovery-row",
    "recover",
    "cancel-recovery",
    "editor",
    "retry",
    "library-button",
];

thread_local! {
    /// The open report file. Only the GTK main thread writes it.
    static SINK: RefCell<Option<File>> = const { RefCell::new(None) };
}

/// The save and recovery states a `status` line can name.
#[derive(Clone, Copy, Debug)]
pub(in crate::ui) enum Status {
    Unsaved,
    Saved,
    NotSaved,
    RecoveryRequired,
    Recovered,
    RecoveryPostponed,
}

/// One report line. No value is translated, so the report does not depend on
/// the locale.
#[derive(Clone, Copy, Debug)]
pub(in crate::ui) enum Line<'a> {
    Ready,
    Focus(&'a str),
    FocusVisible(bool),
    Page(&'a str),
    Books(usize),
    Status(Status),
    Action(&'a str),
}

impl fmt::Display for Line<'_> {
    /// `<kind> <value>` and a newline; `ready` has no value.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self::Ready => f.write_str("ready\n"),
            Self::Focus(name) => writeln!(f, "focus {name}"),
            Self::FocusVisible(visible) => writeln!(f, "focus-visible {visible}"),
            Self::Page(name) => writeln!(f, "page {name}"),
            Self::Books(count) => writeln!(f, "books {count}"),
            Self::Status(status) => {
                let value = match status {
                    Status::Unsaved => "unsaved",
                    Status::Saved => "saved",
                    Status::NotSaved => "not-saved",
                    Status::RecoveryRequired => "recovery-required",
                    Status::Recovered => "recovered",
                    Status::RecoveryPostponed => "recovery-postponed",
                };
                writeln!(f, "status {value}")
            }
            Self::Action(name) => writeln!(f, "action {name}"),
        }
    }
}

/// Appends `line` to the report with one write and a flush. Does nothing outside
/// the keyboard smoke. A failed write is told on stderr; the script then times
/// out on the missing line.
pub(in crate::ui) fn report(line: Line<'_>) {
    SINK.with_borrow_mut(|sink| {
        let Some(file) = sink else {
            return;
        };
        let text = line.to_string();
        if let Err(error) = file.write_all(text.as_bytes()).and_then(|()| file.flush()) {
            eprintln!("{error}");
        }
    });
}

/// Seeds a synthetic library in `library_dir`, shows the real window and writes
/// the report to `report_file` until the window is closed.
///
/// # Errors
/// `library_dir` or `report_file` already exists, so that no real library or
/// file is ever touched, or the library cannot be seeded or opened.
pub fn run(library_dir: &Path, report_file: &Path) -> Result<(), Box<dyn std::error::Error>> {
    // Fails on anything already there, before a byte is written.
    fs::create_dir(library_dir)?;
    let library = Library::open(library_dir)?;
    seed(&library, library_dir)?;
    let file = File::options()
        .write(true)
        .create_new(true)
        .open(report_file)?;
    SINK.set(Some(file));
    let app = adw::Application::builder()
        .application_id("io.github.paolo_santucci.Stesura.KeyboardSmoke")
        .flags(gio::ApplicationFlags::NON_UNIQUE)
        .build();
    app.connect_activate(move |app| {
        let (window, state) = build_window(app, library.clone());
        observe(&window, &state);
        glib::idle_add_local_once(|| report(Line::Ready));
    });
    app.run_with_args(&["stesura"]);
    Ok(())
}

/// One healthy book and one with an interrupted save. Every compiled-in feature
/// is enabled, so that the keys of its actions can be driven.
fn seed(library: &Library, root: &Path) -> Result<(), Box<dyn std::error::Error>> {
    library.create("Healthy", "it-IT")?;
    let book = library.create("Interrupted", "it-IT")?;
    let directory = root.join("books").join(book.manifest.book.id.to_string());
    let chapter = &book.manifest.chapters[0];
    let before = fs::read_to_string(directory.join(&chapter.file))?;
    write_text_intent(&directory, chapter.id, &before, "Recuperato.\n")?;
    enable_features(library)?;
    Ok(())
}

/// Writes `library.toml` only when the build has a feature to enable.
fn enable_features(library: &Library) -> Result<(), Box<dyn std::error::Error>> {
    let registry = FeatureRegistry::compiled();
    if registry.descriptors().is_empty() {
        return Ok(());
    }
    let mut state = library.library_state()?;
    // Every compiled-in ID is known to the registry that lists it.
    for feature in registry.descriptors() {
        state.features_mut().set(&registry, feature.id, true)?;
    }
    library.save_library_state(&mut state)?;
    Ok(())
}

/// Connects the signals that report focus, page and button effects.
fn observe(window: &adw::ApplicationWindow, state: &Rc<Workspace>) {
    // The window may already hold the focus given while it was built.
    report_focus(window.upcast_ref());
    window.connect_notify_local(Some("focus-widget"), |window, _| {
        report_focus(window.upcast_ref());
    });
    // GTK turns the focus ring on when the key is released, which is after the
    // focus has moved.
    window.connect_focus_visible_notify(|window| {
        if let Some(focused) = gtk::prelude::GtkWindowExt::focus(window) {
            report(Line::FocusVisible(shows_focus(&focused)));
        }
    });
    state.stack.connect_visible_child_name_notify(|stack| {
        if let Some(name) = stack.visible_child_name() {
            report(Line::Page(&name));
        }
    });
    let buttons = [
        &state.shelf.create,
        &state.shelf.cancel_recovery,
        &state.shelf.confirm_recovery,
        &state.editor.back,
    ];
    // The buttons reached by a mnemonic report that they ran.
    for button in buttons {
        button.connect_clicked(|button| report(Line::Action(&button.widget_name())));
    }
}

fn shows_focus(widget: &gtk::Widget) -> bool {
    widget
        .state_flags()
        .contains(gtk::StateFlags::FOCUS_VISIBLE)
}

/// Reports the focused control, and its focus ring when it already shows.
fn report_focus(window: &gtk::Window) {
    let Some(focused) = gtk::prelude::GtkWindowExt::focus(window) else {
        return;
    };
    // The focus may sit on an inner widget, such as the text of an entry: walk
    // up to the first control that has one of the reported names.
    let name = std::iter::successors(Some(focused.clone()), |widget| widget.parent())
        .map(|widget| widget.widget_name())
        .find(|name| FOCUS_NAMES.contains(&name.as_str()));
    // A widget outside the list still moved the focus, which the script counts.
    report(Line::Focus(name.as_deref().unwrap_or("other")));
    // A ring still off is reported by the `focus-visible` notification.
    if shows_focus(&focused) {
        report(Line::FocusVisible(true));
    }
}

#[cfg(test)]
mod tests {
    use super::{run, Line, Status};
    use std::fs;
    use std::io;

    #[test]
    fn every_line_is_one_ascii_kind_and_value() {
        for (line, expected) in [
            (Line::Ready, "ready\n"),
            (Line::Focus("editor"), "focus editor\n"),
            (Line::FocusVisible(true), "focus-visible true\n"),
            (Line::Page("library"), "page library\n"),
            (Line::Books(2), "books 2\n"),
            (Line::Status(Status::Unsaved), "status unsaved\n"),
            (Line::Status(Status::Saved), "status saved\n"),
            (Line::Status(Status::NotSaved), "status not-saved\n"),
            (
                Line::Status(Status::RecoveryRequired),
                "status recovery-required\n",
            ),
            (Line::Status(Status::Recovered), "status recovered\n"),
            (
                Line::Status(Status::RecoveryPostponed),
                "status recovery-postponed\n",
            ),
            (Line::Action("library"), "action library\n"),
        ] {
            assert!(expected.is_ascii());
            assert_eq!(line.to_string(), expected);
        }
    }

    /// Returns before GTK is touched, so no display is needed.
    #[test]
    fn an_existing_library_directory_is_refused_and_left_untouched() {
        let work = tempfile::tempdir().unwrap();
        let library = work.path().join("library");
        fs::create_dir(&library).unwrap();
        let report = work.path().join("report");

        let error = run(&library, &report).unwrap_err();

        assert_eq!(
            error.downcast_ref::<io::Error>().map(io::Error::kind),
            Some(io::ErrorKind::AlreadyExists)
        );
        assert_eq!(fs::read_dir(&library).unwrap().count(), 0);
        assert!(!report.exists());
    }
}
