//! The day of the author: it starts at four in the morning (GOA-01, STO-07).
//!
//! Words written after midnight belong to the evening before. Every count and
//! every daily task asks this module, so that they all change day together.

use gtk::glib;
use stesura_core::calendar::{Calendar, Moment};
use stesura_core::manuscript::CutDate;

/// The hour, in local time, at which a writing day starts.
const STARTS_AT: i32 = 4;

/// The clock of the system in the local time zone.
pub(super) struct SystemCalendar;

impl Calendar for SystemCalendar {
    fn now(&self) -> Option<Moment> {
        moment_of(&glib::DateTime::now_local().ok()?)
    }
}

/// The writing day at `seconds` since the epoch, in the local time zone.
pub(super) fn writing_day_of(seconds: i64) -> Option<CutDate> {
    Some(moment_of(&glib::DateTime::from_unix_local(seconds).ok()?)?.day)
}

/// The moment of `time` with the writing day it falls in.
fn moment_of(time: &glib::DateTime) -> Option<Moment> {
    // By the clock on the wall: a day of 23 or 25 hours starts at four too.
    let date = if time.hour() < STARTS_AT {
        time.add_days(-1).ok()?
    } else {
        time.clone()
    };
    let day = CutDate::new(
        u16::try_from(date.year()).ok()?,
        u8::try_from(date.month()).ok()?,
        u8::try_from(date.day_of_month()).ok()?,
    )?;
    Some(Moment {
        seconds: time.to_unix(),
        day,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The call that replaces it needs a newer glib than the plain build asks for; the
    /// libraries of the module Painted Covers ask for that one.
    #[allow(deprecated)]
    fn day(month: i32, day: i32, hour: i32, minute: i32) -> CutDate {
        let zone = glib::TimeZone::new(Some("Europe/Rome"));
        let time = glib::DateTime::new(&zone, 2026, month, day, hour, minute, 0.0).unwrap();
        moment_of(&time).unwrap().day
    }

    #[test]
    fn the_day_starts_at_four() {
        let on = |month, day| CutDate::new(2026, month, day).unwrap();
        assert_eq!(day(12, 26, 23, 59), on(12, 26));
        assert_eq!(day(12, 27, 3, 59), on(12, 26));
        assert_eq!(day(12, 27, 4, 0), on(12, 27));
        // The first of the month, and the night the clocks go forward.
        assert_eq!(day(3, 1, 1, 0), on(2, 28));
        assert_eq!(day(3, 29, 3, 30), on(3, 28));
        assert_eq!(day(3, 29, 4, 0), on(3, 29));
    }

    #[test]
    fn the_time_is_that_of_the_clock() {
        let zone = glib::TimeZone::utc();
        let time = glib::DateTime::new(&zone, 2026, 12, 26, 18, 4, 33.0).unwrap();
        assert_eq!(moment_of(&time).unwrap().seconds, 1_798_308_273);
        assert!(SystemCalendar.now().is_some());
    }
}
