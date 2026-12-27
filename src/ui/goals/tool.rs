//! The tool of the corner status: it follows the words of the open book, runs the
//! sprint and opens the popover (GOA-01, GOA-02).

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};
use std::time::{Duration, Instant};

use gettextrs::gettext;
use gtk::glib;
use gtk::prelude::*;
use stesura_core::progress::{Sprint, SprintGoal, SprintProgress};

use super::keeper::{Keeper, Place};
use super::popover::GoalsPopover;
use super::progress_dialog;
use super::words;
use crate::ui::error_text;
use crate::ui::hosts::status_host::{BookWords, StatusBook, StatusTool};

/// How often a sprint looks at the clock.
const TICK: Duration = Duration::from_secs(1);
/// The words of the first sprint.
const FIRST_SPRINT: SprintGoal = SprintGoal::Words(500);

pub(super) struct GoalsTool {
    this: Weak<Self>,
    book: StatusBook,
    keeper: Rc<Keeper>,
    /// The words the book had when it was opened, less those carried by then.
    opening: Cell<Option<i64>>,
    last: Cell<BookWords>,
    sprint: Cell<Option<Sprint>>,
    /// What the last sprint was for, offered for the next one.
    chosen: Cell<SprintGoal>,
    popover: RefCell<Option<Rc<GoalsPopover>>>,
}

impl GoalsTool {
    pub(super) fn new(book: &StatusBook) -> Rc<Self> {
        let place = Place {
            library: book.library.clone(),
            book: book.id,
            device: book.device.clone(),
        };
        let show = Rc::clone(&book.show_toast);
        let keeper = Keeper::new(place, move |error| {
            let about = gettext("The words of the day or the goals could not be kept.");
            let toast = adw::Toast::builder()
                .title(format!("{about} {}", error_text::message(error)))
                .use_markup(false)
                .build();
            show(&toast);
        });
        Rc::new_cyclic(|this| Self {
            this: this.clone(),
            book: book.clone(),
            keeper,
            opening: Cell::new(None),
            last: Cell::new(BookWords {
                total: 0,
                carried: 0,
                is_saved: true,
            }),
            sprint: Cell::new(None),
            chosen: Cell::new(FIRST_SPRINT),
            popover: RefCell::default(),
        })
    }

    pub(super) fn keeper(&self) -> &Rc<Keeper> {
        &self.keeper
    }

    /// The words of the book, as last followed.
    pub(super) fn book_words(&self) -> u64 {
        self.last.get().total
    }

    /// Asks for the status again: a goal changed, or a sprint.
    pub(super) fn refresh(&self) {
        (self.book.refresh)();
    }

    pub(super) fn sprint(&self) -> Option<SprintProgress> {
        let sprint = self.sprint.get()?;
        Some(sprint.at(Instant::now(), self.keeper.written()))
    }

    /// What the next sprint is for, until the author says otherwise.
    pub(super) fn chosen(&self) -> SprintGoal {
        self.chosen.get()
    }

    pub(super) fn start_sprint(&self, goal: SprintGoal) {
        self.chosen.set(goal);
        let sprint = Sprint::begin(goal, Instant::now(), self.keeper.written());
        self.sprint.set(Some(sprint));
        let this = self.this.clone();
        glib::timeout_add_local(TICK, move || {
            let running = this.upgrade().filter(|this| this.sprint.get().is_some());
            let Some(this) = running else {
                return glib::ControlFlow::Break;
            };
            this.refresh();
            glib::ControlFlow::Continue
        });
        self.refresh();
    }

    /// Ends the sprint, reached or not, and says what it gave.
    pub(super) fn end_sprint(&self) {
        let Some(progress) = self.sprint() else {
            return;
        };
        self.sprint.set(None);
        self.close_popover();
        let toast = adw::Toast::builder()
            .title(words::finished(&progress))
            .use_markup(false)
            .build();
        (self.book.show_toast)(&toast);
    }

    pub(super) fn open_progress(&self) {
        self.close_popover();
        if let Some(this) = self.this.upgrade() {
            (self.book.show_dialog)(&progress_dialog::build(&this));
        }
    }

    fn close_popover(&self) {
        // The borrow ends before the popover closes: its handler takes it out.
        let open = self.popover.borrow().clone();
        if let Some(open) = open {
            open.widget().popdown();
        }
    }
}

impl StatusTool for GoalsTool {
    fn follow(&self, words: BookWords) -> String {
        let now = i64::try_from(words.total).unwrap_or(i64::MAX) - words.carried;
        let opening = self.opening.get().unwrap_or(now);
        self.opening.set(Some(opening));
        self.last.set(words);
        self.keeper.note(now - opening);
        if words.is_saved && self.keeper.has_unsaved() {
            self.keeper.write_soon();
        }
        if self.sprint().is_some_and(|sprint| sprint.is_reached()) {
            self.end_sprint();
        }
        let open = self.popover.borrow().clone();
        if let Some(open) = open {
            open.refresh();
        }
        match self.sprint() {
            Some(sprint) => words::sprint(&sprint),
            None => words::today(self.keeper.words_today()),
        }
    }

    fn open(&self) {
        let Some(this) = self.this.upgrade() else {
            return;
        };
        if self.popover.borrow().is_some() {
            return;
        }
        let popover = GoalsPopover::new(&this);
        let widget = popover.widget().clone();
        let weak = self.this.clone();
        widget.connect_closed(move |_| {
            if let Some(this) = weak.upgrade() {
                this.popover.replace(None);
            }
        });
        self.popover.replace(Some(Rc::clone(&popover)));
        (self.book.show_popover)(&widget);
        popover.focus_first();
    }

    fn leave(&self) {
        self.sprint.set(None);
        self.close_popover();
        self.keeper.finish(self.last.get().is_saved);
    }
}
