//! The word goals and the words of each day that NEO keeps (GOA-01).
//!
//! NEO counts words, or characters for an author who asks for it, and its goals and
//! days are in the same unit without saying which. Stesura counts words only, so the
//! numbers of a library that counts characters are kept as they are and not used.

use crate::calendar::parse_day;
use crate::document::CutDate;
use serde_json::Value;

/// Whether the numbers of the library with these settings are words. Without the
/// setting NEO counts words, except where its interface is Japanese or Chinese; that is
/// not in the library, so it cannot be known here.
pub(super) fn counts_words(settings: &Value) -> bool {
    settings.get("countUnit").and_then(Value::as_str) != Some("chars")
}

/// The goal under `key`; `None` when there is none. As in NEO, zero is none.
pub(super) fn goal(value: &Value, key: &str) -> Option<u32> {
    let words = u32::try_from(value.get(key)?.as_u64()?).ok()?;
    (words > 0).then_some(words)
}

/// The words written on each day in the book `meta`, for the days that have any.
///
/// NEO keeps the length of the story at the start and at the end of a day, and shows no
/// day below zero. An entry it could not have written is passed over, as there.
pub(super) fn days(meta: &Value) -> Vec<(CutDate, i64)> {
    let Some(entries) = meta.get("dailyCounts").and_then(Value::as_object) else {
        return Vec::new();
    };
    let day = |(day, entry): (&String, &Value)| {
        let count = |key: &str| entry.get(key)?.as_u64().and_then(|n| i64::try_from(n).ok());
        let written = count("end")? - count("start")?;
        (written > 0).then_some((parse_day(day)?, written))
    };
    entries.iter().filter_map(day).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_goal_is_a_whole_number_above_zero() {
        let book = json!({ "a": 50_000, "b": 0, "c": "molte", "d": -3, "e": 4_294_967_296_u64 });
        assert_eq!(goal(&book, "a"), Some(50_000));
        for key in ["b", "c", "d", "e", "missing"] {
            assert_eq!(goal(&book, key), None, "{key}");
        }
    }

    #[test]
    fn a_day_is_what_was_added_to_the_story() {
        let book = json!({ "dailyCounts": {
            "2026-10-01": { "start": 100, "end": 742 },
            "2026-10-02": { "start": 742, "end": 700 },
            "2026-10-03": { "start": 700, "end": 700 },
            "2026-02-31": { "start": 0, "end": 5 },
            "ieri": { "start": 0, "end": 5 },
            "2026-10-04": { "start": null, "end": 5 },
            "2026-10-05": 9,
            "2026-10-06": { "start": -9_223_372_036_854_775_807_i64, "end": 5 }
        } });
        let first = CutDate::new(2026, 10, 1).unwrap();
        assert_eq!(days(&book), [(first, 642)]);
        assert_eq!(days(&json!({ "dailyCounts": [] })), []);
        assert_eq!(days(&json!({})), []);
    }
}
