//! The popover of the corner status (mockup 13): the goals, the sprint and a page that
//! starts one.

use std::rc::{Rc, Weak};
use std::time::Duration;

use adw::prelude::*;
use gettextrs::{gettext, pgettext};
use gtk::{gdk, glib};
use stesura_core::progress::{fraction, SprintGoal};

use super::tool::GoalsTool;
use super::words;

const WIDTH: i32 = 270;
const SPACING: i32 = 6;
const MINUTE: Duration = Duration::from_secs(60);
/// The names of the two pages.
const GOALS: &str = "goals";
const SPRINT: &str = "sprint";
/// The names of the two kinds of sprint.
const BY_WORDS: &str = "words";
const BY_TIME: &str = "time";
/// The most a sprint can ask for.
const MOST_WORDS: f64 = 50_000.0;
const MOST_MINUTES: f64 = 600.0;
/// The minutes offered until the author says otherwise.
const FIRST_MINUTES: f64 = 25.0;
const FIRST_WORDS: f64 = 500.0;

/// A name, its count and, with a goal, a bar.
struct Meter {
    root: gtk::Box,
    count: gtk::Label,
    bar: gtk::ProgressBar,
}

impl Meter {
    fn new(name: &str) -> Self {
        let label = gtk::Label::builder()
            .label(name)
            .xalign(0.0)
            .hexpand(true)
            .build();
        let count = gtk::Label::new(None);
        count.add_css_class("numeric");
        count.add_css_class("heading");
        let line = gtk::Box::new(gtk::Orientation::Horizontal, SPACING);
        line.append(&label);
        line.append(&count);
        let bar = gtk::ProgressBar::new();
        bar.update_property(&[gtk::accessible::Property::Label(name)]);
        let root = gtk::Box::new(gtk::Orientation::Vertical, SPACING);
        root.append(&line);
        root.append(&bar);
        Self { root, count, bar }
    }

    /// Shows `count`, and how much of the goal it is when there is one.
    fn show(&self, count: &str, reached: Option<f64>) {
        self.count.set_label(count);
        self.bar.set_visible(reached.is_some());
        self.bar.set_fraction(reached.unwrap_or(0.0));
        self.bar
            .update_property(&[gtk::accessible::Property::ValueText(count)]);
    }
}

/// The meters of the sprint under way.
struct SprintMeters {
    words: Meter,
    time: Meter,
}

/// One opening of the popover. It holds the tool weakly.
pub(super) struct GoalsPopover {
    tool: Weak<GoalsTool>,
    popover: gtk::Popover,
    pages: gtk::Stack,
    /// Start a Sprint…, or End Sprint while one runs.
    first: gtk::Button,
    /// `None` when no sprint was running as it opened.
    sprint: Option<SprintMeters>,
    today: Meter,
    book: Meter,
    start: StartPage,
}

impl GoalsPopover {
    pub(super) fn new(tool: &Rc<GoalsTool>) -> Rc<Self> {
        let is_running = tool.sprint().is_some();
        let content = gtk::Box::new(gtk::Orientation::Vertical, 2 * SPACING);
        let first = gtk::Button::with_label(&if is_running {
            gettext("End Sprint")
        } else {
            gettext("Start a Sprint…")
        });
        let sprint = is_running.then(|| {
            let meters = SprintMeters {
                words: Meter::new(&pgettext("sprint", "Words")),
                time: Meter::new(&pgettext("sprint", "Time")),
            };
            content.append(&heading(&pgettext("goals", "Sprint")));
            content.append(&meters.words.root);
            content.append(&meters.time.root);
            content.append(&first);
            content.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
            meters
        });
        let today = Meter::new(&pgettext("goals", "Today"));
        let book = Meter::new(&gettext("Book"));
        content.append(&heading(&gettext("Goals")));
        content.append(&today.root);
        content.append(&book.root);
        let progress = gtk::Button::with_label(&gettext("Goals and Progress"));
        progress.add_css_class("flat");
        if !is_running {
            content.append(&first);
            content.append(&progress);
        }

        let start = StartPage::new(tool.chosen());
        // As big as its bigger page, so that it does not change size while open.
        let pages = gtk::Stack::builder()
            .transition_type(gtk::StackTransitionType::SlideLeftRight)
            .build();
        pages.add_named(&content, Some(GOALS));
        pages.add_named(&start.root, Some(SPRINT));
        pages.set_width_request(WIDTH);
        let popover = gtk::Popover::builder()
            .name("goals")
            .child(&pages)
            .position(gtk::PositionType::Top)
            .build();
        popover.update_property(&[gtk::accessible::Property::Label(&gettext("Goals"))]);
        let this = Rc::new(Self {
            tool: Rc::downgrade(tool),
            popover,
            pages,
            first,
            sprint,
            today,
            book,
            start,
        });
        press_at_once(&this.first, &this.first);
        this.connect(&progress);
        this.refresh();
        this
    }

    fn connect(self: &Rc<Self>, progress: &gtk::Button) {
        let tool = self.tool.clone();
        progress.connect_clicked(move |_| {
            if let Some(tool) = tool.upgrade() {
                tool.open_progress();
            }
        });
        let weak = Rc::downgrade(self);
        self.first.connect_clicked(move |_| {
            let this = weak.upgrade();
            let Some((this, tool)) =
                this.and_then(|this| Some((this.clone(), this.tool.upgrade()?)))
            else {
                return;
            };
            if this.sprint.is_some() {
                tool.end_sprint();
                tool.refresh();
                return;
            }
            this.pages.set_visible_child_name(SPRINT);
            this.start.focus_number();
        });
        let weak = Rc::downgrade(self);
        self.start.back.connect_clicked(move |_| {
            if let Some(this) = weak.upgrade() {
                this.pages.set_visible_child_name(GOALS);
                this.focus_first();
            }
        });
        let weak = Rc::downgrade(self);
        self.start.start.connect_clicked(move |_| {
            let Some(this) = weak.upgrade() else {
                return;
            };
            let goal = this.start.goal();
            this.popover.popdown();
            if let Some(tool) = this.tool.upgrade() {
                tool.start_sprint(goal);
            }
        });
    }

    pub(super) fn widget(&self) -> &gtk::Popover {
        &self.popover
    }

    /// Gives the focus to the first command, so that Enter starts a sprint.
    pub(super) fn focus_first(&self) {
        self.first.grab_focus();
    }

    /// Shows the words as they are now.
    pub(super) fn refresh(&self) {
        let Some(tool) = self.tool.upgrade() else {
            return;
        };
        let meters = self.sprint.as_ref().zip(tool.sprint());
        if let Some((meters, sprint)) = meters {
            let reached = Some(sprint.fraction());
            let (goal, by_words, by_time) = match sprint.goal {
                SprintGoal::Words(goal) => (Some(goal), reached, None),
                SprintGoal::Time(_) => (None, None, reached),
            };
            let count = words::count_of(sprint.words.into(), goal);
            meters.words.show(&count, by_words);
            meters.time.show(&words::time_of(&sprint), by_time);
        }
        let keeper = tool.keeper();
        let rows = [
            (&self.today, keeper.words_today().into(), keeper.day_goal()),
            (&self.book, tool.book_words(), keeper.book_goal()),
        ];
        for (meter, written, goal) in rows {
            let reached = goal.map(|goal| fraction(written, goal));
            meter.show(&words::count_of(written, goal), reached);
        }
    }
}

/// The page that asks what the sprint is for.
struct StartPage {
    root: gtk::Box,
    back: gtk::Button,
    kind: adw::ToggleGroup,
    words: gtk::SpinButton,
    minutes: gtk::SpinButton,
    start: gtk::Button,
}

impl StartPage {
    /// The page with `chosen` ready.
    fn new(chosen: SprintGoal) -> Self {
        let back = gtk::Button::from_icon_name("go-previous-symbolic");
        back.add_css_class("flat");
        back.set_tooltip_text(Some(&gettext("Back")));
        back.update_property(&[gtk::accessible::Property::Label(&gettext("Back"))]);
        let title = gtk::Label::new(Some(&pgettext("goals", "Sprint")));
        title.add_css_class("heading");
        let bar = gtk::CenterBox::new();
        bar.set_start_widget(Some(&back));
        bar.set_center_widget(Some(&title));

        let kind = adw::ToggleGroup::builder().homogeneous(true).build();
        for (name, label) in [
            (BY_WORDS, pgettext("sprint", "Words")),
            (BY_TIME, pgettext("sprint", "Time")),
        ] {
            kind.add(adw::Toggle::builder().name(name).label(label).build());
        }
        let (by, count, time) = match chosen {
            SprintGoal::Words(words) => (BY_WORDS, f64::from(words), FIRST_MINUTES),
            SprintGoal::Time(time) => (
                BY_TIME,
                FIRST_WORDS,
                (time.as_secs_f64() / MINUTE.as_secs_f64()).round(),
            ),
        };
        let words = number(MOST_WORDS, 50.0, count);
        let minutes = number(MOST_MINUTES, 5.0, time);
        let numbers = gtk::Stack::new();
        for (name, title, spin) in [
            (BY_WORDS, gettext("Words to Write"), &words),
            (BY_TIME, gettext("Minutes"), &minutes),
        ] {
            spin.update_property(&[gtk::accessible::Property::Label(&title)]);
            let row = adw::ActionRow::builder().title(title).build();
            row.add_suffix(spin);
            row.set_activatable_widget(Some(spin));
            let list = gtk::ListBox::builder()
                .selection_mode(gtk::SelectionMode::None)
                .build();
            list.add_css_class("boxed-list");
            list.append(&row);
            numbers.add_named(&list, Some(name));
        }
        kind.bind_property("active-name", &numbers, "visible-child-name")
            .build();
        kind.set_active_name(Some(by));
        numbers.set_visible_child_name(by);

        let start = gtk::Button::with_label(&pgettext("sprint", "Start"));
        start.add_css_class("suggested-action");
        press_at_once(&start, &start);
        press_at_once(&words, &start);
        press_at_once(&minutes, &start);
        let root = gtk::Box::new(gtk::Orientation::Vertical, 2 * SPACING);
        root.append(&bar);
        root.append(&kind);
        root.append(&numbers);
        root.append(&start);
        Self {
            root,
            back,
            kind,
            words,
            minutes,
            start,
        }
    }

    fn is_by_time(&self) -> bool {
        self.kind.active_name().as_deref() == Some(BY_TIME)
    }

    /// Selects the number, so that typing replaces it.
    fn focus_number(&self) {
        let spin = if self.is_by_time() {
            &self.minutes
        } else {
            &self.words
        };
        spin.grab_focus();
        spin.select_region(0, -1);
    }

    /// What the author asked for. The number may still be only typed.
    fn goal(&self) -> SprintGoal {
        self.words.update();
        self.minutes.update();
        // Both numbers are from one up: see `number`.
        if self.is_by_time() {
            SprintGoal::Time(MINUTE * self.minutes.value_as_int().unsigned_abs())
        } else {
            SprintGoal::Words(self.words.value_as_int().unsigned_abs())
        }
    }
}

/// Makes Enter on `field` press `button` as soon as the key is down. GTK keeps a button
/// pressed for a quarter of a second before it acts, and what the author types
/// meanwhile, a number or the first words of the sprint, would be lost.
fn press_at_once(field: &impl IsA<gtk::Widget>, button: &gtk::Button) {
    let keys = gtk::EventControllerKey::new();
    // Before the text of a number, which keeps Enter for itself.
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    let weak = button.downgrade();
    keys.connect_key_pressed(move |_, key, _, _| match (weak.upgrade(), key) {
        (Some(button), gdk::Key::Return | gdk::Key::KP_Enter) => {
            button.emit_clicked();
            glib::Propagation::Stop
        }
        _ => glib::Propagation::Proceed,
    });
    field.add_controller(keys);
}

/// A number from 1 to `most`.
fn number(most: f64, step: f64, value: f64) -> gtk::SpinButton {
    let spin = gtk::SpinButton::with_range(1.0, most, step);
    spin.set_value(value);
    spin.set_numeric(true);
    spin.set_valign(gtk::Align::Center);
    spin
}

/// The small heading of a group.
fn heading(text: &str) -> gtk::Label {
    let label = gtk::Label::builder().label(text).xalign(0.0).build();
    label.add_css_class("caption-heading");
    label.add_css_class("dim-label");
    label
}
