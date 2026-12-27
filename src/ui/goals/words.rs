//! The texts of the goals and the sprints.

use std::time::Duration;

use gettextrs::{gettext, ngettext, pgettext};
use gtk::glib;
use stesura_core::manuscript::CutDate;
use stesura_core::progress::{DayCount, SprintGoal, SprintProgress};

use crate::ui::corner_status::{grouped, words_label};

const SECONDS_IN_A_MINUTE: u64 = 60;

/// `1,240 / 2,000`, or `1,240` without a goal.
pub(super) fn count_of(words: u64, goal: Option<u32>) -> String {
    let Some(goal) = goal else {
        return grouped(words);
    };
    pgettext("goal", "{words} / {goal}")
        .replace("{words}", &grouped(words))
        .replace("{goal}", &grouped(goal.into()))
}

/// What the corner status says without a sprint: `1,240 today`.
pub(super) fn today(words: u32) -> String {
    pgettext("corner status", "{words} today").replace("{words}", &grouped(words.into()))
}

/// What the corner status says of a sprint: `312 / 500 sprint`, or `14 min left`.
pub(super) fn sprint(progress: &SprintProgress) -> String {
    match (progress.goal, progress.left()) {
        (_, Some(left)) => pgettext("corner status", "{minutes} min left")
            // The last minute is one minute, not none.
            .replace("{minutes}", &grouped(minutes(left, u64::div_ceil))),
        (SprintGoal::Words(goal), None) => pgettext("corner status", "{count} sprint")
            .replace("{count}", &count_of(progress.words.into(), Some(goal))),
        (SprintGoal::Time(_), None) => String::new(),
    }
}

/// The time of a sprint: `14 min`, or `14 / 25 min`.
pub(super) fn time_of(progress: &SprintProgress) -> String {
    let past = minutes(progress.elapsed, |seconds, minute| seconds / minute);
    let count = match progress.goal {
        SprintGoal::Words(_) => grouped(past),
        SprintGoal::Time(time) => {
            let whole = minutes(time, u64::div_ceil);
            count_of(past, u32::try_from(whole).ok())
        }
    };
    pgettext("sprint", "{minutes} min").replace("{minutes}", &count)
}

/// The end of a sprint: `Sprint finished: 512 words in 21 minutes`.
pub(super) fn finished(progress: &SprintProgress) -> String {
    // To the nearest minute, and at least one.
    let time = minutes(progress.elapsed, |seconds, minute| {
        (seconds + minute / 2) / minute
    })
    .max(1);
    let plural = u32::try_from(time).unwrap_or(u32::MAX);
    let time =
        ngettext("{count} minute", "{count} minutes", plural).replace("{count}", &grouped(time));
    gettext("Sprint finished: {words} in {time}")
        .replace("{words}", &words_label(progress.words.into()))
        .replace("{time}", &time)
}

/// `time` in minutes, rounded by `round`, which gets the seconds and those of a minute.
fn minutes(time: Duration, round: fn(u64, u64) -> u64) -> u64 {
    round(time.as_secs(), SECONDS_IN_A_MINUTE)
}

/// The sum of `days`: `33,304 words`.
pub(super) fn total(days: &[DayCount]) -> String {
    words_label(days.iter().map(|day| u64::from(day.words)).sum())
}

/// `24 days of writing · 1,240 words today`, where `days` ends with today.
pub(super) fn summary(days: &[DayCount]) -> String {
    let writing = days.iter().filter(|day| day.words > 0).count();
    let plural = u32::try_from(writing).unwrap_or(u32::MAX);
    let writing = ngettext("{count} day of writing", "{count} days of writing", plural)
        .replace("{count}", &writing.to_string());
    let words = days.last().map_or(0, |day| u64::from(day.words));
    let plural = u32::try_from(words).unwrap_or(u32::MAX);
    let today = ngettext("{count} word today", "{count} words today", plural)
        .replace("{count}", &grouped(words));
    pgettext("writing days", "{days} · {today}")
        .replace("{days}", &writing)
        .replace("{today}", &today)
}

/// `48,312 written, 60 %`, or `48,312 written` without a goal.
pub(super) fn written_of(words: u64, goal: Option<u32>) -> String {
    let written = grouped(words);
    let Some(goal) = goal.filter(|goal| *goal > 0) else {
        return pgettext("words of the book", "{words} written").replace("{words}", &written);
    };
    pgettext("words of the book", "{words} written, {percent} %")
        .replace("{words}", &written)
        // Down, as in the corner: 100 is only the end. Past it, how far past.
        .replace("{percent}", &grouped(words * 100 / u64::from(goal)))
}

/// `day` in a few letters, such as `28 Nov`.
pub(super) fn short_day(day: CutDate) -> String {
    let (year, month, date) = (day.year().into(), day.month().into(), day.day().into());
    glib::DateTime::from_local(year, month, date, 12, 0, 0.0)
        .and_then(|time| time.format("%-d %b"))
        .map_or_else(|_| format!("{month:02}-{date:02}"), Into::into)
}

#[cfg(test)]
mod tests {
    use super::*;

    const MINUTE: Duration = Duration::from_secs(60);

    fn progress(goal: SprintGoal, words: u32, elapsed: Duration) -> SprintProgress {
        SprintProgress {
            goal,
            words,
            elapsed,
        }
    }

    #[test]
    fn a_count_has_its_goal_when_there_is_one() {
        assert_eq!(count_of(1240, Some(2000)), "1,240 / 2,000");
        assert_eq!(count_of(1240, None), "1,240");
        assert_eq!(today(1240), "1,240 today");
        assert_eq!(written_of(48_312, Some(80_000)), "48,312 written, 60 %");
        assert_eq!(written_of(48_312, None), "48,312 written");
        assert_eq!(written_of(3, Some(2)), "3 written, 150 %");
    }

    #[test]
    fn a_sprint_of_words_says_the_words_and_one_of_time_what_is_left() {
        let words = progress(SprintGoal::Words(500), 312, MINUTE * 14);
        assert_eq!(sprint(&words), "312 / 500 sprint");
        assert_eq!(time_of(&words), "14 min");
        let time = |elapsed| progress(SprintGoal::Time(MINUTE * 25), 312, elapsed);
        assert_eq!(sprint(&time(Duration::ZERO)), "25 min left");
        assert_eq!(sprint(&time(MINUTE * 11)), "14 min left");
        assert_eq!(sprint(&time(Duration::from_secs(1499))), "1 min left");
        assert_eq!(time_of(&time(MINUTE * 14)), "14 / 25 min");
    }

    #[test]
    fn the_end_of_a_sprint_names_its_words_and_minutes() {
        let end = |words, seconds| {
            let elapsed = Duration::from_secs(seconds);
            finished(&progress(SprintGoal::Words(500), words, elapsed))
        };
        assert_eq!(end(512, 1265), "Sprint finished: 512 words in 21 minutes");
        assert_eq!(end(1, 10), "Sprint finished: 1 word in 1 minute");
    }

    #[test]
    fn the_days_are_summed_and_only_those_with_words_are_counted() {
        let day = |day, words| DayCount {
            day: CutDate::new(2026, 12, day).unwrap(),
            words,
        };
        let days = [day(24, 700), day(25, 0), day(26, 1240)];
        assert_eq!(total(&days), "1,940 words");
        assert_eq!(summary(&days), "2 days of writing · 1,240 words today");
        assert_eq!(summary(&days[1..2]), "0 days of writing · 0 words today");
        assert_eq!(short_day(days[0].day), "24 Dec");
    }
}
