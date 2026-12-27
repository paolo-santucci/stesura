//! A sprint: writing towards a number of words, or for a time (GOA-02).

use super::fraction;
use std::time::{Duration, Instant};

/// What ends a sprint, chosen when it starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SprintGoal {
    Words(u32),
    Time(Duration),
}

/// A sprint under way.
#[derive(Clone, Copy, Debug)]
pub struct Sprint {
    goal: SprintGoal,
    started: Instant,
    /// The words written in the book before it.
    before: i64,
}

/// A sprint at one moment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SprintProgress {
    pub goal: SprintGoal,
    /// The words written in it, never below zero.
    pub words: u32,
    pub elapsed: Duration,
}

impl Sprint {
    /// A sprint that starts `now`, when `written` words are written since the book
    /// was opened.
    #[must_use]
    pub fn begin(goal: SprintGoal, now: Instant, written: i64) -> Self {
        Self {
            goal,
            started: now,
            before: written,
        }
    }

    /// The sprint at `now`, with `written` words since the book was opened.
    #[must_use]
    pub fn at(&self, now: Instant, written: i64) -> SprintProgress {
        let words = (written - self.before).max(0);
        SprintProgress {
            goal: self.goal,
            words: u32::try_from(words).unwrap_or(u32::MAX),
            elapsed: now.saturating_duration_since(self.started),
        }
    }
}

impl SprintProgress {
    /// Whether the goal is reached.
    #[must_use]
    pub fn is_reached(&self) -> bool {
        match self.goal {
            SprintGoal::Words(words) => self.words >= words,
            SprintGoal::Time(time) => self.elapsed >= time,
        }
    }

    /// How much of the goal is done, from 0 to 1.
    #[must_use]
    pub fn fraction(&self) -> f64 {
        match self.goal {
            SprintGoal::Words(words) => fraction(u64::from(self.words), words),
            SprintGoal::Time(time) if time.is_zero() => 1.0,
            SprintGoal::Time(time) => (self.elapsed.as_secs_f64() / time.as_secs_f64()).min(1.0),
        }
    }

    /// The time left; `None` for a sprint of words.
    #[must_use]
    pub fn left(&self) -> Option<Duration> {
        match self.goal {
            SprintGoal::Words(_) => None,
            SprintGoal::Time(time) => Some(time.saturating_sub(self.elapsed)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MINUTE: Duration = Duration::from_secs(60);

    #[test]
    fn a_sprint_of_words_ends_at_the_word() {
        let start = Instant::now();
        let sprint = Sprint::begin(SprintGoal::Words(500), start, 1_000);
        let nearly = sprint.at(start + 90 * MINUTE, 1_499);
        assert!(!nearly.is_reached());
        assert_eq!((nearly.words, nearly.left()), (499, None));
        let done = sprint.at(start + 21 * MINUTE, 1_512);
        assert!(done.is_reached());
        assert_eq!((done.words, done.elapsed), (512, 21 * MINUTE));
        assert_eq!(done.fraction(), 1.0);
    }

    #[test]
    fn a_sprint_of_time_ends_at_the_minute_whatever_was_written() {
        let start = Instant::now();
        let sprint = Sprint::begin(SprintGoal::Time(20 * MINUTE), start, 0);
        let half = sprint.at(start + 10 * MINUTE, 9_000);
        assert!(!half.is_reached());
        assert_eq!((half.fraction(), half.left()), (0.5, Some(10 * MINUTE)));
        assert!(sprint.at(start + 20 * MINUTE, 0).is_reached());
    }

    #[test]
    fn cutting_more_than_was_written_counts_as_nothing() {
        let start = Instant::now();
        let sprint = Sprint::begin(SprintGoal::Words(10), start, 50);
        assert_eq!(sprint.at(start, 20).words, 0);
    }
}
