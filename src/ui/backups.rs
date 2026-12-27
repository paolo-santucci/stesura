//! The daily backup while the application runs (STO-06).
//!
//! The first try comes a little after the start, so that it does not slow it down,
//! and then every hour: one of them is the first of a new writing day. The archive is
//! made off the main thread and the author hears of it only when something is wrong.

use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::{Rc, Weak};
use std::time::Duration;

use gettextrs::gettext;
use gtk::{gio, glib};
use stesura_core::calendar::Calendar;
use stesura_core::manuscript::CutDate;
use stesura_core::storage::{BackupOutcome, Library};
use stesura_core::Error;

use super::backup_settings::BackupSettings;
use super::error_text;
use super::writing_day::SystemCalendar;

/// From the start of the application to the first try.
const FIRST: Duration = Duration::from_secs(2 * 60);
/// Between two tries.
const PAUSE: Duration = Duration::from_secs(60 * 60);

/// The backups of one library on this device.
pub(super) struct Backups {
    library: Library,
    /// The file of the settings.
    path: PathBuf,
    settings: RefCell<BackupSettings>,
    show_toast: Rc<dyn Fn(&adw::Toast)>,
    running: Cell<bool>,
    /// Set when the folder changed during a run, which was for the old one.
    again: Cell<bool>,
    /// The day the author last heard of a problem: once a day is enough.
    told: Cell<Option<CutDate>>,
    /// Called after every run, while Preferences show the last backup.
    finished: RefCell<Option<Box<dyn Fn()>>>,
}

impl Backups {
    /// The backups of `library` with the settings at `path`. Settings that cannot be
    /// read are replaced, and the author hears of it: without them no archive could
    /// be recognised as one of this device.
    pub(super) fn new(
        library: Library,
        path: PathBuf,
        show_toast: Rc<dyn Fn(&adw::Toast)>,
    ) -> Rc<Self> {
        let read = BackupSettings::load(&path);
        let damaged = read.is_err();
        let stored = read.ok().flatten();
        let is_new = stored.is_none();
        let this = Rc::new(Self {
            library,
            path,
            settings: RefCell::new(stored.unwrap_or_else(BackupSettings::new)),
            show_toast,
            running: Cell::new(false),
            again: Cell::new(false),
            told: Cell::new(None),
            finished: RefCell::default(),
        });
        if damaged {
            this.say(&gettext(
                "The backup settings could not be read. Backups go to the library folder.",
            ));
        }
        if is_new {
            let saved = this.settings.borrow().save(&this.path);
            if let Err(error) = saved {
                this.say(&error_text::message(&error.into()));
            }
        }
        this
    }

    /// Makes the backups for as long as the value lives.
    pub(super) fn start(self: &Rc<Self>) {
        let weak = Rc::downgrade(self);
        glib::timeout_add_local_once(FIRST, move || tick(&weak));
    }

    /// The folder the author chose, if any.
    pub(super) fn folder(&self) -> Option<PathBuf> {
        self.settings.borrow().folder.clone()
    }

    /// Sends the backups to `folder`, or to that of the library, and makes one there
    /// now: a folder that does not work shows at once.
    ///
    /// # Errors
    /// The settings cannot be written; the folder stays the one of before.
    pub(super) fn set_folder(self: &Rc<Self>, folder: Option<PathBuf>) -> Result<(), Error> {
        let mut settings = self.settings.borrow().clone();
        settings.folder = folder;
        settings.save(&self.path)?;
        self.settings.replace(settings);
        self.told.set(None);
        self.again.set(self.running.get());
        self.run();
        Ok(())
    }

    /// Calls `listener` after every run, in the place of the listener of before.
    pub(super) fn on_finished(&self, listener: impl Fn() + 'static) {
        self.finished.replace(Some(Box::new(listener)));
    }

    /// The day of the last complete backup, read off the main thread because the
    /// folder may be on a slow disk.
    pub(super) async fn last(&self) -> Result<Option<CutDate>, Error> {
        let library = self.library.clone();
        let settings = self.settings.borrow().clone();
        gio::spawn_blocking(move || {
            library.last_backup(settings.folder.as_deref(), settings.device)
        })
        .await
        .unwrap_or_else(|_| Err(Error::Io(std::io::Error::other("the reader stopped"))))
    }

    /// Makes the backup of the writing day, unless it is there or being made.
    pub(super) fn run(self: &Rc<Self>) {
        let Some(moment) = SystemCalendar.now() else {
            return;
        };
        if self.running.replace(true) {
            return;
        }
        let library = self.library.clone();
        let settings = self.settings.borrow().clone();
        // Strong for one run only: closing the window must not lose its result.
        let this = Rc::clone(self);
        glib::spawn_future_local(async move {
            let made = gio::spawn_blocking(move || {
                library.back_up(settings.folder.as_deref(), settings.device, moment.day)
            })
            .await;
            this.running.set(false);
            // A result for the folder of before says nothing about the new one.
            if this.again.take() {
                this.run();
                return;
            }
            let problem = match made {
                Ok(result) => problem_of(&result),
                Err(_) => Some(gettext("The backup could not be made.")),
            };
            if let Some(problem) = problem {
                if this.told.replace(Some(moment.day)) != Some(moment.day) {
                    this.say(&problem);
                }
            }
            if let Some(finished) = this.finished.borrow().as_ref() {
                finished();
            }
        });
    }

    fn say(&self, message: &str) {
        let toast = adw::Toast::builder()
            .title(message)
            .use_markup(false)
            .build();
        (self.show_toast)(&toast);
    }
}

/// Runs the backup and asks for the next try, while there is somebody to run it.
fn tick(backups: &Weak<Backups>) {
    let Some(this) = backups.upgrade() else {
        return;
    };
    this.run();
    let weak = backups.clone();
    glib::timeout_add_local_once(PAUSE, move || tick(&weak));
}

/// What the author must know of a backup; `None` when all is well.
fn problem_of(result: &Result<BackupOutcome, Error>) -> Option<String> {
    match result {
        Ok(BackupOutcome::Written { unavailable, .. }) if !unavailable.is_empty() => Some(gettext(
            "The backup is incomplete, because some files could not be read.",
        )),
        Ok(_) => None,
        Err(error) => {
            let about = gettext("The backup could not be made.");
            Some(format!("{about} {}", error_text::message(error)))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_an_incomplete_or_failed_backup_is_a_problem() {
        let written = |unavailable| {
            Ok(BackupOutcome::Written {
                archive: PathBuf::from("a.zip"),
                unavailable,
            })
        };
        assert_eq!(problem_of(&written(Vec::new())), None);
        assert_eq!(problem_of(&Ok(BackupOutcome::AlreadyDone)), None);
        assert_eq!(problem_of(&Ok(BackupOutcome::NothingToKeep)), None);
        let some = written(vec![PathBuf::from("books/x")]);
        assert!(problem_of(&some).unwrap().contains("incomplete"));
        let failed = Err(Error::Io(std::io::Error::other("detail")));
        assert!(problem_of(&failed).unwrap().starts_with("The backup could"));
    }
}
