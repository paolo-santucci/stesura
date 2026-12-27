//! The words of each writing day of one book, while it is open.

use crate::calendar::days_before;
use crate::document::CutDate;
use std::collections::BTreeMap;

/// The words written on one day.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DayCount {
    pub day: CutDate,
    /// Zero for a day on which more was cut than written.
    pub words: u32,
}

/// Adds what is written to the day it is written on.
///
/// A day holds what was written less what was cut, below zero too: words cut and
/// written again are not new words. Only what is shown stops at zero.
#[derive(Clone, Debug, Default)]
pub struct Tally {
    /// What [`Tally::note`] was last told.
    noted: i64,
    days: BTreeMap<CutDate, i64>,
    unsaved: BTreeMap<CutDate, i64>,
}

impl Tally {
    /// A tally that goes on from the `days` on disk.
    #[must_use]
    pub fn new(days: BTreeMap<CutDate, i64>) -> Self {
        Self {
            days,
            ..Self::default()
        }
    }

    /// Notes that `written` words were written since the book was opened, the last of
    /// them on `day`.
    pub fn note(&mut self, written: i64, day: CutDate) {
        let more = written - self.noted;
        self.noted = written;
        if more != 0 {
            *self.days.entry(day).or_default() += more;
            *self.unsaved.entry(day).or_default() += more;
        }
    }

    /// The words since the book was opened, as last noted.
    #[must_use]
    pub fn written(&self) -> i64 {
        self.noted
    }

    /// The words written on `day`.
    #[must_use]
    pub fn words_on(&self, day: CutDate) -> u32 {
        let words = self.days.get(&day).copied().unwrap_or(0).max(0);
        u32::try_from(words).unwrap_or(u32::MAX)
    }

    /// The `count` days that end with `today`, the oldest first.
    #[must_use]
    pub fn last_days(&self, today: CutDate, count: u32) -> Vec<DayCount> {
        let days = (0..count).rev().filter_map(|back| days_before(today, back));
        days.map(|day| DayCount {
            day,
            words: self.words_on(day),
        })
        .collect()
    }

    /// Whether the disk does not have it all.
    #[must_use]
    pub fn has_unsaved(&self) -> bool {
        self.unsaved.values().any(|words| *words != 0)
    }

    /// What the disk does not have yet, to be written now.
    #[must_use]
    pub fn take_unsaved(&mut self) -> Vec<(CutDate, i64)> {
        let days = std::mem::take(&mut self.unsaved);
        days.into_iter().filter(|(_, words)| *words != 0).collect()
    }

    /// Gives back what [`Tally::take_unsaved`] gave and could not be written.
    pub fn put_back(&mut self, days: &[(CutDate, i64)]) {
        for (day, words) in days {
            *self.unsaved.entry(*day).or_default() += words;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(day: u8) -> CutDate {
        CutDate::new(2026, 12, day).unwrap()
    }

    #[test]
    fn words_go_to_the_day_they_are_written_on() {
        let mut tally = Tally::new(BTreeMap::from([(day(25), 700), (day(26), 40)]));
        tally.note(10, day(26));
        tally.note(25, day(26));
        // Midnight and the start of the writing day pass with the book open.
        tally.note(30, day(27));
        assert_eq!(tally.words_on(day(26)), 65);
        assert_eq!(tally.words_on(day(27)), 5);
        assert_eq!(tally.written(), 30);
        assert_eq!(tally.take_unsaved(), [(day(26), 25), (day(27), 5)]);
        assert!(tally.take_unsaved().is_empty());
    }

    #[test]
    fn words_cut_and_written_again_are_not_new() {
        let mut tally = Tally::default();
        tally.note(-50, day(27));
        assert_eq!(tally.words_on(day(27)), 0);
        tally.note(10, day(27));
        assert_eq!(tally.words_on(day(27)), 10);
        tally.note(0, day(27));
        assert!(tally.take_unsaved().is_empty());
    }

    #[test]
    fn what_could_not_be_written_is_offered_again() {
        let mut tally = Tally::default();
        tally.note(4, day(27));
        let days = tally.take_unsaved();
        tally.note(7, day(27));
        tally.put_back(&days);
        assert_eq!(tally.take_unsaved(), [(day(27), 7)]);
    }

    #[test]
    fn the_last_days_include_those_without_a_word() {
        let tally = Tally::new(BTreeMap::from([
            (CutDate::new(2026, 11, 30).unwrap(), 9),
            (day(1), -3),
            (day(2), 12),
        ]));
        let days = tally.last_days(day(2), 4);
        assert_eq!(
            days.iter().map(|day| day.words).collect::<Vec<_>>(),
            [0, 9, 0, 12]
        );
        assert_eq!(days[0].day, CutDate::new(2026, 11, 29).unwrap());
    }
}
