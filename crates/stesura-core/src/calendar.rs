//! The moment something is recorded: the time in UTC and the writing day.
//!
//! The core has no time zone of its own. The application implements [`Calendar`]
//! and decides when a writing day starts (04:00 in the author's time zone,
//! STO-07); the core only compares days and writes times.

use crate::document::CutDate;
use std::fmt::Write as _;

const SECONDS_PER_DAY: i64 = 86_400;

/// A point in time, with the writing day it belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Moment {
    /// Seconds since 1970-01-01 00:00:00 UTC.
    pub seconds: i64,
    /// The writing day in the author's time zone.
    pub day: CutDate,
}

/// Tells the time to whatever records it, replaceable in tests.
pub trait Calendar: Send + Sync {
    /// The current moment; `None` when the system has no usable clock.
    fn now(&self) -> Option<Moment>;
}

/// `day` as `YYYY-MM-DD`.
pub(crate) fn day_text(day: CutDate) -> String {
    format!("{:04}-{:02}-{:02}", day.year(), day.month(), day.day())
}

/// The day of a text [`day_text`] wrote; `None` for any other text.
pub(crate) fn parse_day(text: &str) -> Option<CutDate> {
    let mut parts = text.splitn(3, '-').map(str::parse::<u16>);
    let (year, month, day) = (parts.next()?, parts.next()?, parts.next()?);
    let day = CutDate::new(
        year.ok()?,
        u8::try_from(month.ok()?).ok()?,
        u8::try_from(day.ok()?).ok()?,
    )?;
    (day_text(day) == text).then_some(day)
}

/// `seconds` as an RFC 3339 time in UTC, such as `2026-12-26T18:04:33Z`.
///
/// Times outside the years 1 to 9999 are brought to the nearest that has four
/// digits, so that the text always reads back.
pub(crate) fn utc_text(seconds: i64) -> String {
    // 0001-01-01T00:00:00Z and 9999-12-31T23:59:59Z.
    let seconds = seconds.clamp(-62_135_596_800, 253_402_300_799);
    let (year, month, day) = civil_from_days(seconds.div_euclid(SECONDS_PER_DAY));
    let time = seconds.rem_euclid(SECONDS_PER_DAY);
    let mut text = format!("{year:04}-{month:02}-{day:02}T");
    let _ = write!(
        text,
        "{:02}:{:02}:{:02}Z",
        time / 3600,
        time / 60 % 60,
        time % 60
    );
    text
}

/// The seconds of a text [`utc_text`] wrote; `None` for any other text.
pub(crate) fn parse_utc(text: &str) -> Option<i64> {
    let (date, time) = text.strip_suffix('Z')?.split_once('T')?;
    let day = parse_day(date)?;
    let mut parts = time.splitn(3, ':').map(str::parse::<u32>);
    let (hours, minutes, seconds) = (parts.next()?, parts.next()?, parts.next()?);
    let (hours, minutes, seconds) = (hours.ok()?, minutes.ok()?, seconds.ok()?);
    let time = i64::from(hours) * 3600 + i64::from(minutes) * 60 + i64::from(seconds);
    let total = days_from_civil(day) * SECONDS_PER_DAY + time;
    // Refuses an hour of 25, a missing zero and every other second spelling.
    (utc_text(total) == text).then_some(total)
}

/// The day `days` before `day`; `None` before the year 1.
pub(crate) fn days_before(day: CutDate, days: u32) -> Option<CutDate> {
    let (year, month, day) = civil_from_days(days_from_civil(day) - i64::from(days));
    CutDate::new(
        u16::try_from(year).ok()?,
        u8::try_from(month).ok()?,
        u8::try_from(day).ok()?,
    )
}

/// The Gregorian date `days` after 1970-01-01 (H. Hinnant, `civil_from_days`).
/// Years are counted from 1 March, so that the leap day ends a year.
fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let shifted = days + 719_468;
    let era = shifted.div_euclid(146_097);
    let day_of_era = shifted.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
    let month = if shifted_month < 10 {
        shifted_month + 3
    } else {
        shifted_month - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

/// The days from 1970-01-01 to `day`, the inverse of [`civil_from_days`].
fn days_from_civil(day: CutDate) -> i64 {
    let (month, day_of_month) = (i64::from(day.month()), i64::from(day.day()));
    let year = i64::from(day.year()) - i64::from(month <= 2);
    let era = year.div_euclid(400);
    let year_of_era = year.rem_euclid(400);
    let shifted_month = (month + 9) % 12;
    let day_of_year = (153 * shifted_month + 2) / 5 + day_of_month - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_times_are_written_and_read_back() {
        for (seconds, text) in [
            (0, "1970-01-01T00:00:00Z"),
            (-1, "1969-12-31T23:59:59Z"),
            (951_782_400, "2000-02-29T00:00:00Z"),
            (1_798_308_273, "2026-12-26T18:04:33Z"),
            (4_107_542_399, "2100-02-28T23:59:59Z"),
            (4_107_542_400, "2100-03-01T00:00:00Z"),
        ] {
            assert_eq!(utc_text(seconds), text);
            assert_eq!(parse_utc(text), Some(seconds));
        }
    }

    #[test]
    fn every_day_of_four_centuries_reads_back() {
        for days in -146_097..146_097 {
            let seconds = days * SECONDS_PER_DAY;
            assert_eq!(parse_utc(&utc_text(seconds)), Some(seconds));
        }
    }

    #[test]
    fn a_day_before_another_crosses_months_and_years() {
        let day = |year, month, day| CutDate::new(year, month, day).unwrap();
        assert_eq!(days_before(day(2027, 1, 1), 0), Some(day(2027, 1, 1)));
        assert_eq!(days_before(day(2027, 1, 1), 1), Some(day(2026, 12, 31)));
        assert_eq!(days_before(day(2028, 3, 1), 1), Some(day(2028, 2, 29)));
        assert_eq!(days_before(day(1, 1, 1), 1), None);
    }

    #[test]
    fn other_spellings_are_refused() {
        for text in [
            "",
            "2026-12-26",
            "2026-12-26T18:04:33",
            "2026-12-26T18:04:33+01:00",
            "2026-12-26T24:00:00Z",
            "2026-12-26T18:4:33Z",
            "2026-02-30T00:00:00Z",
            "+2026-12-26T18:04:33Z",
        ] {
            assert_eq!(parse_utc(text), None, "{text}");
        }
        for text in ["2026-1-02", "2026-13-01", "26-01-01", "2026-01-01x"] {
            assert_eq!(parse_day(text), None, "{text}");
        }
    }
}
