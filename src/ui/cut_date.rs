//! The day a Darling was cut: today's date for the core, and its words.

use gtk::glib;
use stesura_core::manuscript::CutDate;

/// Today in the author's time zone; `None` when the system has no usable clock.
pub(super) fn today() -> Option<CutDate> {
    date_of(&glib::DateTime::now_local().ok()?)
}

/// The day in the author's time zone at `seconds` since the epoch.
pub(super) fn day_of(seconds: i64) -> Option<CutDate> {
    date_of(&glib::DateTime::from_unix_local(seconds).ok()?)
}

fn date_of(time: &glib::DateTime) -> Option<CutDate> {
    CutDate::new(
        u16::try_from(time.year()).ok()?,
        u8::try_from(time.month()).ok()?,
        u8::try_from(time.day_of_month()).ok()?,
    )
}

/// `date` in words, such as `22 December`, with the year when it is not that of
/// `today`. The month is in the language of the system.
pub(super) fn in_words(date: CutDate, today: Option<CutDate>) -> String {
    let (year, month, day) = (
        i32::from(date.year()),
        i32::from(date.month()),
        i32::from(date.day()),
    );
    let same_year = today.is_some_and(|today| today.year() == date.year());
    let pattern = if same_year { "%-d %B" } else { "%-d %B %Y" };
    glib::DateTime::from_local(year, month, day, 12, 0, 0.0)
        .and_then(|moment| moment.format(pattern))
        .map_or_else(|_| format!("{year}-{month:02}-{day:02}"), Into::into)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_year_is_named_only_when_it_is_another_one() {
        let date = CutDate::new(2026, 12, 2).unwrap();
        let words = |today| in_words(date, today);
        assert_eq!(words(CutDate::new(2026, 12, 25)), "2 December");
        assert_eq!(words(CutDate::new(2027, 1, 1)), "2 December 2026");
        assert_eq!(words(None), "2 December 2026");
    }

    #[test]
    fn today_is_a_date() {
        assert!(today().is_some());
    }
}
