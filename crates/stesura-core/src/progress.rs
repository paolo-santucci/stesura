//! How the writing goes: the words of each writing day, and sprints (GOA-01, GOA-02).
//!
//! Nothing here reads a clock, a file or a manuscript. The caller says how many words
//! were written since the book was opened, which day it is and what time it is; the
//! storage keeps the days and the goals (`Library::day_words`, `Library::book_goal`,
//! `Library::daily_goal`).

mod sprint;
mod tally;

pub use sprint::{Sprint, SprintGoal, SprintProgress};
pub use tally::{DayCount, Tally};

/// How much of `goal` the `words` are, from 0 to 1. A goal of nothing is reached.
#[must_use]
pub fn fraction(words: u64, goal: u32) -> f64 {
    if goal == 0 {
        return 1.0;
    }
    // Word counts are far below 2^52, where `f64` stops being exact.
    #[allow(clippy::cast_precision_loss)]
    let reached = words as f64 / f64::from(goal);
    reached.min(1.0)
}

#[cfg(test)]
mod tests {
    use super::fraction;

    #[test]
    fn a_fraction_goes_from_nothing_to_the_goal_and_no_further() {
        assert_eq!(fraction(0, 200), 0.0);
        assert_eq!(fraction(50, 200), 0.25);
        assert_eq!(fraction(900, 200), 1.0);
        assert_eq!(fraction(0, 0), 1.0);
    }
}
