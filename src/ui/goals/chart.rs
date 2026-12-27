//! The chart of the writing days: one bar a day, and a line at the goal.
//!
//! One series in the accent colour of the system, so there is no legend. The figures
//! are in the tooltip of each bar, and the whole is said in words to assistive
//! technologies.

use std::cell::{Cell, RefCell};

use gettextrs::{gettext, pgettext};
use gtk::prelude::*;
use gtk::subclass::prelude::*;
use gtk::{glib, graphene, gsk, pango};
use stesura_core::progress::DayCount;

use super::words;
use crate::ui::corner_status::{grouped, words_label};
use crate::ui::cut_date;

/// The height of the bars, and of the line of labels under them.
const PLOT: f64 = 150.0;
const LABELS: f64 = 22.0;
/// The narrowest chart: a phone.
const LEAST_WIDTH: i32 = 240;
/// The space between two bars, and the rounding of their tops.
const GAP: f64 = 3.0;
const ROUNDING: f64 = 3.0;
/// How much of the plot the highest value takes: the label of the goal stays inside.
const FILLED: f64 = 0.85;
/// How strong the lines and the labels are, over the colour of the text.
const LINE: f32 = 0.25;
const LABEL: f32 = 0.7;

/// The value at the top of the plot, for the most words of a day and the goal.
fn top_of(days: &[DayCount], goal: Option<u32>) -> f64 {
    let most = days.iter().map(|day| day.words).max().unwrap_or(0);
    f64::from(most.max(goal.unwrap_or(0)).max(1)) / FILLED
}

/// The bar of the day at `index`: its place, width and height in a plot `width` wide.
fn bar(days: &[DayCount], index: usize, top: f64, width: f64) -> (f64, f64, f64) {
    #[allow(clippy::cast_precision_loss)]
    let (step, at) = (width / days.len() as f64, index as f64);
    let height = f64::from(days[index].words) / top * PLOT;
    // A few words still show.
    let height = if height > 0.0 { height.max(2.0) } else { 0.0 };
    (at * step + GAP / 2.0, (step - GAP).max(1.0), height)
}

/// The day under `x`; `None` outside the chart.
fn day_at(days: &[DayCount], x: f64, width: f64) -> Option<DayCount> {
    if x < 0.0 || width <= 0.0 {
        return None;
    }
    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss
    )]
    let index = (x / width * days.len() as f64) as usize;
    days.get(index).copied()
}

/// Where the row of the label of the goal starts: over the line, and over the bars that
/// the label, `label` wide at the end of the chart, would cover.
fn goal_label_row(days: &[DayCount], goal: u32, width: f64, label: f64) -> f64 {
    let top = top_of(days, Some(goal));
    let highest = (0..days.len())
        .map(|index| bar(days, index, top, width))
        .filter(|(x, bar_width, _)| x + bar_width > width - label)
        .map(|(_, _, height)| height)
        .fold(f64::from(goal) / top * PLOT, f64::max);
    PLOT - highest - LABELS
}

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct DayChart {
        pub(super) days: RefCell<Vec<DayCount>>,
        pub(super) goal: Cell<Option<u32>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for DayChart {
        const NAME: &'static str = "StesuraDayChart";
        type Type = super::DayChart;
        type ParentType = gtk::Widget;

        fn class_init(class: &mut Self::Class) {
            class.set_accessible_role(gtk::AccessibleRole::Img);
        }
    }

    impl ObjectImpl for DayChart {
        fn constructed(&self) {
            self.parent_constructed();
            self.obj().set_has_tooltip(true);
        }
    }

    impl WidgetImpl for DayChart {
        #[allow(clippy::cast_possible_truncation)]
        fn measure(&self, orientation: gtk::Orientation, _: i32) -> (i32, i32, i32, i32) {
            let size = match orientation {
                gtk::Orientation::Horizontal => LEAST_WIDTH,
                _ => (PLOT + LABELS) as i32,
            };
            (size, size, -1, -1)
        }

        fn query_tooltip(&self, x: i32, _: i32, _: bool, tooltip: &gtk::Tooltip) -> bool {
            let days = self.days.borrow();
            let width = f64::from(self.obj().width());
            let Some(day) = day_at(&days, x.into(), width) else {
                return false;
            };
            let today = days.last().map(|day| day.day);
            let text = pgettext("writing days", "{day}: {words}")
                .replace("{day}", &cut_date::in_words(day.day, today))
                .replace("{words}", &words_label(day.words.into()));
            tooltip.set_text(Some(&text));
            true
        }

        fn snapshot(&self, snapshot: &gtk::Snapshot) {
            let days = self.days.borrow();
            let (Some(first), true) = (days.first(), self.obj().width() > 0) else {
                return;
            };
            let width = f64::from(self.obj().width());
            let top = top_of(&days, self.goal.get());
            for index in 0..days.len() {
                self.draw_bar(snapshot, bar(&days, index, top, width));
            }
            let ink = self.obj().color();
            let line = ink.with_alpha(ink.alpha() * LINE);
            snapshot.append_color(&line, &rect(0.0, PLOT, width, 1.0));
            let first_day = self.label(&words::short_day(first.day));
            self.draw_label(snapshot, &first_day, 0.0, PLOT);
            let today = self.label(&pgettext("goals", "Today"));
            self.draw_label(snapshot, &today, width - width_of(&today), PLOT);
            if let Some(goal) = self.goal.get() {
                let y = PLOT - f64::from(goal) / top * PLOT;
                self.draw_goal(snapshot, y, width);
                let label =
                    pgettext("goals", "Goal {words}").replace("{words}", &grouped(goal.into()));
                let label = self.label(&label);
                let label_width = width_of(&label);
                let row = goal_label_row(&days, goal, width, label_width);
                self.draw_label(snapshot, &label, width - label_width, row);
            }
        }
    }

    fn width_of(label: &pango::Layout) -> f64 {
        label.pixel_size().0.into()
    }

    #[allow(clippy::cast_possible_truncation)]
    fn rect(x: f64, y: f64, width: f64, height: f64) -> graphene::Rect {
        graphene::Rect::new(x as f32, y as f32, width as f32, height as f32)
    }

    impl DayChart {
        /// A bar on the baseline, rounded at its top.
        #[allow(clippy::cast_possible_truncation)]
        fn draw_bar(&self, snapshot: &gtk::Snapshot, (x, width, height): (f64, f64, f64)) {
            if height <= 0.0 {
                return;
            }
            let bounds = rect(x, PLOT - height, width, height);
            let round = ROUNDING.min(height) as f32;
            let corner = graphene::Size::new(round, round);
            let flat = graphene::Size::zero();
            let shape = gsk::RoundedRect::new(bounds, corner, corner, flat, flat);
            snapshot.push_rounded_clip(&shape);
            snapshot.append_color(&adw::StyleManager::default().accent_color_rgba(), &bounds);
            snapshot.pop();
        }

        #[allow(clippy::cast_possible_truncation)]
        fn draw_goal(&self, snapshot: &gtk::Snapshot, y: f64, width: f64) {
            let ink = self.obj().color();
            let path = gsk::PathBuilder::new();
            // Half a pixel down: the line fills one row of pixels.
            let y = y.round() as f32 + 0.5;
            path.move_to(0.0, y);
            path.line_to(width as f32, y);
            let stroke = gsk::Stroke::new(1.0);
            stroke.set_dash(&[4.0, 4.0]);
            snapshot.append_stroke(
                &path.to_path(),
                &stroke,
                &ink.with_alpha(ink.alpha() * LABEL),
            );
        }

        fn label(&self, text: &str) -> pango::Layout {
            let layout = self.obj().create_pango_layout(Some(text));
            let small = pango::AttrList::new();
            small.insert(pango::AttrFloat::new_scale(pango::SCALE_SMALL));
            layout.set_attributes(Some(&small));
            layout
        }

        /// Draws `label` at `x`, in the middle of the row of [`LABELS`] that starts at `y`.
        #[allow(clippy::cast_possible_truncation)]
        fn draw_label(&self, snapshot: &gtk::Snapshot, label: &pango::Layout, x: f64, y: f64) {
            let y = y + (LABELS - f64::from(label.pixel_size().1)) / 2.0;
            let ink = self.obj().color();
            snapshot.save();
            snapshot.translate(&graphene::Point::new(x as f32, y as f32));
            snapshot.append_layout(label, &ink.with_alpha(ink.alpha() * LABEL));
            snapshot.restore();
        }
    }
}

glib::wrapper! {
    pub struct DayChart(ObjectSubclass<imp::DayChart>)
        @extends gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl DayChart {
    pub(super) fn new() -> Self {
        let chart: Self = glib::Object::new();
        let style = adw::StyleManager::default();
        let weak = chart.downgrade();
        let handler = style.connect_accent_color_notify(move |_| {
            if let Some(chart) = weak.upgrade() {
                chart.queue_draw();
            }
        });
        let handler = Cell::new(Some(handler));
        chart.connect_destroy(move |_| {
            if let Some(handler) = handler.take() {
                adw::StyleManager::default().disconnect(handler);
            }
        });
        chart
    }

    /// Shows `days`, the oldest first and today last, with the goal of a day.
    pub(super) fn show(&self, days: Vec<DayCount>, goal: Option<u32>) {
        let said = gettext("Words of each day: {total}, {summary}")
            .replace("{total}", &words::total(&days))
            .replace("{summary}", &words::summary(&days));
        self.update_property(&[gtk::accessible::Property::Label(&said)]);
        self.imp().days.replace(days);
        self.imp().goal.set(goal);
        self.queue_draw();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use stesura_core::manuscript::CutDate;

    fn days(words: &[u32]) -> Vec<DayCount> {
        let day = |(day, words): (u8, &u32)| DayCount {
            day: CutDate::new(2026, 12, day).unwrap(),
            words: *words,
        };
        (1..).zip(words).map(day).collect()
    }

    #[test]
    fn the_highest_day_or_the_goal_fills_the_plot() {
        let written = days(&[0, 500, 1000]);
        let height = |goal, index| bar(&written, index, top_of(&written, goal), 300.0).2;
        assert!((height(None, 2) - PLOT * FILLED).abs() < 0.001);
        assert!((height(Some(2000), 2) - PLOT * FILLED / 2.0).abs() < 0.001);
        assert!((height(None, 1) * 2.0 - height(None, 2)).abs() < 0.001);
        assert!(height(None, 0) == 0.0, "a day without words has no bar");
    }

    #[test]
    fn the_label_of_the_goal_covers_no_bar_and_stays_in_the_chart() {
        // Three bars of 100 px: the label is over the last one.
        let row = |words: &[u32]| goal_label_row(&days(words), 1000, 300.0, 60.0);
        let line = |words: &[u32]| PLOT - 1000.0 / top_of(&days(words), Some(1000)) * PLOT;
        let lower = [1500, 0, 900];
        assert!((row(&lower) - (line(&lower) - LABELS)).abs() < 0.001);
        let higher = [0, 0, 1500];
        assert!((row(&higher) - (PLOT * (1.0 - FILLED) - LABELS)).abs() < 0.001);
        assert!(row(&higher) >= 0.0);
    }

    #[test]
    fn a_month_without_words_has_no_bars_and_a_few_words_still_show() {
        let none = days(&[0, 0]);
        assert!(bar(&none, 1, top_of(&none, None), 300.0).2 == 0.0);
        let few = days(&[1, 5000]);
        assert!(bar(&few, 0, top_of(&few, None), 300.0).2 >= 2.0);
    }

    #[test]
    fn every_day_has_its_own_part_of_the_width() {
        let written = days(&[10, 20, 30]);
        for index in 0..3 {
            let (x, width, _) = bar(&written, index, 30.0, 300.0);
            for inside in [x, x + width] {
                assert_eq!(day_at(&written, inside, 300.0), Some(written[index]));
            }
        }
        assert_eq!(day_at(&written, 300.0, 300.0), None);
        assert_eq!(day_at(&written, -1.0, 300.0), None);
        assert_eq!(day_at(&[], 10.0, 300.0), None);
    }
}
