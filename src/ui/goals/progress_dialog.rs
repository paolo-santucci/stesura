//! Goals and Progress: the words of the last thirty days, and the two goals (GOA-01).

use std::rc::Rc;

use adw::prelude::*;
use gettextrs::gettext;

use super::chart::DayChart;
use super::tool::GoalsTool;
use super::words;
use crate::ui::style::margin;

/// The size of the dialog, which a small window makes smaller.
const WIDTH: i32 = 580;
const HEIGHT: i32 = 600;
const DAYS: u32 = 30;
/// The space inside the card of the chart.
const CARD_SPACE: i32 = 12;
/// The most a goal can ask for, and the step of each.
const MOST_A_DAY: f64 = 50_000.0;
const MOST_IN_A_BOOK: f64 = 5_000_000.0;
const STEP_A_DAY: f64 = 100.0;
const STEP_IN_A_BOOK: f64 = 1_000.0;

/// Builds the dialog on what `tool` knows now.
pub(super) fn build(tool: &Rc<GoalsTool>) -> adw::Dialog {
    let page = adw::PreferencesPage::new();
    let chart = DayChart::new();
    chart.show(tool.keeper().last_days(DAYS), tool.keeper().day_goal());
    page.add(&days_group(tool, &chart));
    page.add(&goals_group(tool, &chart));
    let view = adw::ToolbarView::new();
    view.add_top_bar(&adw::HeaderBar::new());
    view.set_content(Some(&page));
    adw::Dialog::builder()
        .title(gettext("Goals and Progress"))
        .content_width(WIDTH)
        .content_height(HEIGHT)
        .child(&view)
        .build()
}

fn days_group(tool: &Rc<GoalsTool>, chart: &DayChart) -> adw::PreferencesGroup {
    let days = tool.keeper().last_days(DAYS);
    let total = gtk::Label::builder()
        .label(words::total(&days))
        .xalign(0.0)
        .wrap(true)
        .build();
    total.add_css_class("title-1");
    total.add_css_class("numeric");
    let summary = gtk::Label::builder()
        .label(words::summary(&days))
        .xalign(0.0)
        .wrap(true)
        .margin_bottom(CARD_SPACE)
        .build();
    summary.add_css_class("dim-label");
    let content = gtk::Box::new(gtk::Orientation::Vertical, 0);
    margin(&content, CARD_SPACE);
    content.append(&total);
    content.append(&summary);
    content.append(chart);
    let card = adw::Bin::builder().child(&content).build();
    card.add_css_class("card");
    let group = adw::PreferencesGroup::builder()
        .title(gettext("Last 30 Days"))
        .build();
    group.add(&card);
    group
}

fn goals_group(tool: &Rc<GoalsTool>, chart: &DayChart) -> adw::PreferencesGroup {
    let keeper = tool.keeper();
    let a_day = goal_row(
        &gettext("Words a Day"),
        &gettext("A day begins at 4 in the morning"),
        (MOST_A_DAY, STEP_A_DAY),
        keeper.day_goal(),
    );
    let (weak, chart) = (Rc::downgrade(tool), chart.clone());
    a_day.connect_value_notify(move |row| {
        if let Some(tool) = weak.upgrade() {
            let goal = goal_of(row);
            tool.keeper().set_day_goal(goal);
            chart.show(tool.keeper().last_days(DAYS), goal);
        }
    });
    let of_book = keeper.book_goal();
    let book = goal_row(
        &gettext("Words in the Book"),
        &words::written_of(tool.book_words(), of_book),
        (MOST_IN_A_BOOK, STEP_IN_A_BOOK),
        of_book,
    );
    let weak = Rc::downgrade(tool);
    book.connect_value_notify(move |row| {
        if let Some(tool) = weak.upgrade() {
            let goal = goal_of(row);
            tool.keeper().set_book_goal(goal);
            row.set_subtitle(&words::written_of(tool.book_words(), goal));
        }
    });
    let group = adw::PreferencesGroup::builder()
        .title(gettext("Goals"))
        .description(gettext("Zero means no goal."))
        .build();
    group.add(&a_day);
    group.add(&book);
    group
}

fn goal_row(
    title: &str,
    subtitle: &str,
    (most, step): (f64, f64),
    goal: Option<u32>,
) -> adw::SpinRow {
    let row = adw::SpinRow::with_range(0.0, most, step);
    row.set_title(title);
    row.set_subtitle(subtitle);
    row.set_numeric(true);
    row.set_value(goal.unwrap_or(0).into());
    row
}

/// The goal in `row`; `None` for zero.
fn goal_of(row: &adw::SpinRow) -> Option<u32> {
    // From 0 to MOST_IN_A_BOOK, in whole words.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let words = row.value() as u32;
    (words > 0).then_some(words)
}
