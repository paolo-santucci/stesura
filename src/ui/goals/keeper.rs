//! The writing days and the goals of the open book, on their way to the disk.
//!
//! Everything shows at once and is written a little later, off the main thread,
//! because a write waits while the text is being saved. What could not be written is
//! kept and tried again with the next write.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::thread::JoinHandle;
use std::time::Duration;

use gtk::glib;
use stesura_core::calendar::Calendar;
use stesura_core::manuscript::CutDate;
use stesura_core::progress::{DayCount, Tally};
use stesura_core::storage::{DeviceSettings, Library};
use stesura_core::Error;
use uuid::Uuid;

use crate::ui::writing_day::SystemCalendar;

/// How long a write waits, so that a burst of saves makes one.
const DELAY: Duration = Duration::from_secs(5);

/// Where the days and the goals are.
#[derive(Clone)]
pub(super) struct Place {
    pub(super) library: Library,
    pub(super) book: Uuid,
    pub(super) device: DeviceSettings,
}

/// What the disk does not have. A goal is `Some` when it changed.
#[derive(Default)]
struct Unwritten {
    days: Vec<(CutDate, i64)>,
    a_day: Option<Option<u32>>,
    book: Option<Option<u32>>,
}

impl Unwritten {
    fn is_empty(&self) -> bool {
        self.days.is_empty() && self.a_day.is_none() && self.book.is_none()
    }
}

/// What a write left, and why.
struct Outcome {
    left: Unwritten,
    error: Option<Error>,
}

/// Writes `what`. Each part is tried on its own: a damaged file must not keep the
/// others back.
fn write(place: &Place, mut what: Unwritten) -> Outcome {
    let mut error = None;
    let days = std::mem::take(&mut what.days);
    if !days.is_empty() {
        let device = place.device.device_id();
        let written =
            device.and_then(|device| place.library.add_day_words(place.book, device, &days));
        if let Err(fault) = written {
            what.days = days;
            error = Some(fault);
        }
    }
    if let Some(goal) = what.a_day {
        match place.library.set_daily_goal(goal) {
            Ok(()) => what.a_day = None,
            Err(fault) => error = Some(fault),
        }
    }
    if let Some(goal) = what.book {
        match place.library.set_book_goal(place.book, goal) {
            Ok(()) => what.book = None,
            Err(fault) => error = Some(fault),
        }
    }
    Outcome { left: what, error }
}

/// Runs with an error the author should hear of.
type Told = Box<dyn Fn(&Error)>;

pub(super) struct Keeper {
    place: Place,
    tally: RefCell<Tally>,
    a_day: Cell<Option<u32>>,
    book: Cell<Option<u32>>,
    /// The goals that changed since the last write.
    changed: RefCell<Unwritten>,
    writing: RefCell<Option<JoinHandle<Outcome>>>,
    /// True while a write waits for its delay.
    is_waiting: Cell<bool>,
    /// Whether the author knows of the failure: every write tries again.
    is_told: Cell<bool>,
    tell: Told,
}

impl Keeper {
    /// Reads what the book has. A file that cannot be read counts as nothing, and
    /// `tell` hears of it; it is not touched.
    pub(super) fn new(place: Place, tell: impl Fn(&Error) + 'static) -> Rc<Self> {
        let days = place.library.day_words(place.book);
        let a_day = place.library.daily_goal();
        let book = place.library.book_goal(place.book);
        let this = Self {
            place,
            tally: RefCell::default(),
            a_day: Cell::new(None),
            book: Cell::new(None),
            changed: RefCell::default(),
            writing: RefCell::default(),
            is_waiting: Cell::new(false),
            is_told: Cell::new(false),
            tell: Box::new(tell),
        };
        this.tally.replace(Tally::new(this.or_told(days)));
        this.a_day.set(this.or_told(a_day));
        this.book.set(this.or_told(book));
        Rc::new(this)
    }

    fn or_told<T: Default>(&self, read: Result<T, Error>) -> T {
        read.unwrap_or_else(|error| {
            self.told(&error);
            T::default()
        })
    }

    fn told(&self, error: &Error) {
        if !self.is_told.replace(true) {
            (self.tell)(error);
        }
    }

    /// Notes that `written` words were written since the book was opened.
    pub(super) fn note(&self, written: i64) {
        if let Some(today) = today() {
            self.tally.borrow_mut().note(written, today);
        }
    }

    /// Whether words are waiting to be written.
    pub(super) fn has_unsaved(&self) -> bool {
        self.tally.borrow().has_unsaved()
    }

    /// The words since the book was opened, as last noted.
    pub(super) fn written(&self) -> i64 {
        self.tally.borrow().written()
    }

    pub(super) fn words_today(&self) -> u32 {
        today().map_or(0, |today| self.tally.borrow().words_on(today))
    }

    /// The `count` days that end today, the oldest first.
    pub(super) fn last_days(&self, count: u32) -> Vec<DayCount> {
        today().map_or_else(Vec::new, |today| {
            self.tally.borrow().last_days(today, count)
        })
    }

    /// The words a day should have, in any book.
    pub(super) fn day_goal(&self) -> Option<u32> {
        self.a_day.get()
    }

    /// The words the book should have.
    pub(super) fn book_goal(&self) -> Option<u32> {
        self.book.get()
    }

    pub(super) fn set_day_goal(self: &Rc<Self>, goal: Option<u32>) {
        self.a_day.set(goal);
        self.changed.borrow_mut().a_day = Some(goal);
        self.write_soon();
    }

    pub(super) fn set_book_goal(self: &Rc<Self>, goal: Option<u32>) {
        self.book.set(goal);
        self.changed.borrow_mut().book = Some(goal);
        self.write_soon();
    }

    /// Asks for a write after [`DELAY`], however many times it is asked before that.
    pub(super) fn write_soon(self: &Rc<Self>) {
        if self.is_waiting.replace(true) {
            return;
        }
        let weak = Rc::downgrade(self);
        glib::timeout_add_local_once(DELAY, move || {
            let Some(this) = weak.upgrade() else {
                return;
            };
            this.is_waiting.set(false);
            this.settle();
            this.start();
        });
    }

    /// Starts a write of what changed. The outcome is heard after another delay.
    fn start(self: &Rc<Self>) {
        let what = self.take_changed();
        if what.is_empty() {
            return;
        }
        let place = self.place.clone();
        self.writing
            .replace(Some(std::thread::spawn(move || write(&place, what))));
        self.write_soon();
    }

    fn take_changed(&self) -> Unwritten {
        let mut what = self.changed.take();
        what.days = self.tally.borrow_mut().take_unsaved();
        what
    }

    /// Hears of the last write, waiting for its end if it still runs.
    fn settle(&self) {
        let Some(writing) = self.writing.take() else {
            return;
        };
        // The thread runs `write` alone, which returns its errors.
        if let Ok(outcome) = writing.join() {
            self.hear(outcome);
        }
    }

    /// Keeps what was not written. A goal changed since then stays as it is now.
    fn hear(&self, Outcome { left, error }: Outcome) {
        self.tally.borrow_mut().put_back(&left.days);
        {
            let mut changed = self.changed.borrow_mut();
            changed.a_day = changed.a_day.or(left.a_day);
            changed.book = changed.book.or(left.book);
        }
        match error {
            Some(error) => self.told(&error),
            None => self.is_told.set(false),
        }
    }

    /// Writes the rest now: the book is leaving. The words of today go only when the
    /// text they are in is on disk.
    pub(super) fn finish(&self, is_saved: bool) {
        self.settle();
        let mut what = self.take_changed();
        if !is_saved {
            what.days.clear();
        }
        if !what.is_empty() {
            self.hear(write(&self.place, what));
        }
    }
}

/// The writing day it is now; `None` when the system has no usable clock.
pub(super) fn today() -> Option<CutDate> {
    SystemCalendar.now().map(|now| now.day)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    struct Rig {
        root: tempfile::TempDir,
        place: Place,
        errors: Rc<Cell<u32>>,
    }

    impl Rig {
        fn new() -> Self {
            let root = tempfile::tempdir().unwrap();
            let library = Library::open(&root.path().join("library")).unwrap();
            let book = library.create("Il ponte", "it-IT").unwrap();
            let place = Place {
                book: book.manifest.book.id,
                library,
                device: DeviceSettings::at(root.path().join("config")),
            };
            Self {
                root,
                place,
                errors: Rc::default(),
            }
        }

        fn keeper(&self) -> Rc<Keeper> {
            let errors = Rc::clone(&self.errors);
            Keeper::new(self.place.clone(), move |_| errors.set(errors.get() + 1))
        }
    }

    #[test]
    fn a_book_that_leaves_has_its_words_and_goals_on_disk() {
        let rig = Rig::new();
        let keeper = rig.keeper();
        keeper.note(40);
        keeper.finish(true);
        keeper.note(52);
        keeper.a_day.set(Some(2000));
        keeper.changed.borrow_mut().a_day = Some(Some(2000));
        keeper.changed.borrow_mut().book = Some(Some(80_000));
        keeper.finish(true);

        let again = rig.keeper();
        assert_eq!(again.words_today(), 52);
        assert_eq!(again.day_goal(), Some(2000));
        assert_eq!(again.book_goal(), Some(80_000));
        assert_eq!(again.written(), 0, "a book just opened has nothing new");
        assert_eq!(rig.errors.get(), 0);
    }

    #[test]
    fn the_words_of_a_text_thrown_away_do_not_count() {
        let rig = Rig::new();
        let keeper = rig.keeper();
        keeper.note(40);
        keeper.finish(false);
        assert_eq!(rig.keeper().words_today(), 0);
    }

    #[test]
    fn what_cannot_be_written_is_told_once_and_goes_with_the_next_write() {
        let rig = Rig::new();
        let config = rig.root.path().join("config");
        fs::write(&config, "a file where the folder should be").unwrap();
        let keeper = rig.keeper();
        keeper.note(40);
        keeper.finish(true);
        keeper.finish(true);
        assert_eq!(rig.errors.get(), 1);
        assert_eq!(keeper.words_today(), 40, "the status keeps counting");

        fs::remove_file(&config).unwrap();
        keeper.note(45);
        keeper.finish(true);
        assert_eq!(rig.keeper().words_today(), 45);
    }

    #[test]
    fn a_damaged_file_is_told_and_the_others_are_read() {
        let rig = Rig::new();
        let keeper = rig.keeper();
        keeper.note(40);
        keeper.changed.borrow_mut().book = Some(Some(80_000));
        keeper.finish(true);
        let books = rig.root.path().join("library/books");
        let goal = books
            .join(rig.place.book.to_string())
            .join("progress/goal.toml");
        fs::write(&goal, "damaged").unwrap();

        let again = rig.keeper();
        assert_eq!((again.book_goal(), again.words_today()), (None, 40));
        assert_eq!(rig.errors.get(), 1);
        assert_eq!(fs::read_to_string(&goal).unwrap(), "damaged");
    }
}
