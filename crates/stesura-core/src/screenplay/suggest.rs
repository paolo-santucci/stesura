//! What the author is probably writing: a place, a time of day or a name that the
//! screenplay already has (SCR-03).
//!
//! A suggestion is only shown. It becomes text when the author accepts it, so none is
//! ever saved or exported.

use crate::document::model::ScriptElement;
use crate::document::script::speaker;
use crate::fountain::place_in;

/// A line of a screenplay: its element and its words.
pub type ScriptLine<'a> = (ScriptElement, &'a str);

/// The end of a line that is not written yet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Suggestion {
    /// The words after those that are written.
    pub rest: String,
    /// The line with them, spelled as it was before in the screenplay.
    pub line: String,
}

/// The times of day, the first two before the screenplay has any.
const TIMES: [&str; 8] = [
    "DAY",
    "NIGHT",
    "DAWN",
    "DUSK",
    "MORNING",
    "EVENING",
    "CONTINUOUS",
    "LATER",
];
/// The same in Italian.
const TIMES_IT: [&str; 7] = [
    "GIORNO", "NOTTE", "ALBA", "TRAMONTO", "MATTINA", "SERA", "CONTINUO",
];

/// Between the place and the time of a heading.
pub(crate) const DASH: &str = " - ";

/// How line `at` of `lines` may go on, with the caret at its end. `language` is the
/// tag of the language of the book.
#[must_use]
pub fn suggestion(lines: &[ScriptLine<'_>], at: usize, language: &str) -> Option<Suggestion> {
    let (element, line) = lines.get(at)?;
    match element {
        ScriptElement::SceneHeading(_) => in_heading(lines, at, line, language),
        ScriptElement::Character => in_name(lines, at, line),
        _ => None,
    }
}

/// The next of who is speaking, or the end of a name that has begun.
fn in_name(lines: &[ScriptLine<'_>], at: usize, line: &str) -> Option<Suggestion> {
    if line.is_empty() {
        let name = answered(&lines[..at])?;
        return Some(Suggestion {
            rest: name.to_owned(),
            line: name.to_owned(),
        });
    }
    // The nearest names first, back from here and then after.
    let (before, after) = (lines[..at].iter().rev(), lines[at + 1..].iter());
    let mut names = before.chain(after).filter_map(name_of);
    names.find_map(|name| completed(line, line, name))
}

/// The name of a line that has one.
fn name_of<'a>((element, line): &ScriptLine<'a>) -> Option<&'a str> {
    let name = speaker(line);
    (*element == ScriptElement::Character && !name.is_empty()).then_some(name)
}

/// Who was speaking with the last speaker of the scene that `lines` end in.
fn answered<'a>(lines: &[ScriptLine<'a>]) -> Option<&'a str> {
    let scene = lines
        .iter()
        .rev()
        .take_while(|(element, _)| !element.is_heading());
    let mut names = scene.filter_map(name_of);
    let last = names.next()?;
    names.find(|name| *name != last)
}

/// A place the screenplay has, or the time after the dash.
fn in_heading(
    lines: &[ScriptLine<'_>],
    at: usize,
    line: &str,
    language: &str,
) -> Option<Suggestion> {
    let rest = place_in(line)?;
    let before = lines[..at].iter().rev();
    let others = before.chain(lines[at + 1..].iter());
    let others = others.filter(|(element, _)| element.is_heading());
    let mut others = others.filter_map(|(_, line)| parted(place_in(line)?));
    let Some((_, time)) = parted_open(rest) else {
        if rest.is_empty() {
            return None;
        }
        return others.find_map(|(place, _)| completed(line, rest, place));
    };
    let usual: &[&str] = if language.starts_with("it") {
        &TIMES_IT
    } else {
        &TIMES
    };
    let mut times = others
        .filter_map(|(_, time)| (!time.is_empty()).then_some(time))
        .chain(usual.iter().copied());
    if time.is_empty() {
        let time = times.next()?;
        return Some(Suggestion {
            rest: time.to_owned(),
            line: format!("{line}{time}"),
        });
    }
    times.find_map(|usual| completed(line, time, usual))
}

/// The place and the time of a heading, after `INT.`; no time while there is no dash.
fn parted(heading: &str) -> Option<(&str, &str)> {
    let parts = parted_open(heading).unwrap_or((heading, ""));
    let (place, time) = (parts.0.trim(), parts.1.trim());
    (!place.is_empty()).then_some((place, time))
}

/// The two sides of the last dash of a heading; `None` when it has none.
pub(crate) fn parted_open(heading: &str) -> Option<(&str, &str)> {
    let dashes = [DASH, " \u{2013} ", " \u{2014} "];
    let last = dashes
        .iter()
        .filter_map(|dash| Some((heading.rfind(dash)?, dash.len())))
        .max()?;
    Some((&heading[..last.0], &heading[last.0 + last.1..]))
}

/// `line` with its end `begun` completed to `whole`, when `whole` begins so and says
/// more.
fn completed(line: &str, begun: &str, whole: &str) -> Option<Suggestion> {
    let mut rest = whole.chars();
    for own in begun.chars() {
        let next = rest.next()?;
        if !own.to_lowercase().eq(next.to_lowercase()) {
            return None;
        }
    }
    let rest = rest.as_str();
    (!rest.is_empty()).then(|| Suggestion {
        rest: rest.to_owned(),
        line: format!("{}{whole}", &line[..line.len() - begun.len()]),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::model::SectionMark;
    use ScriptElement::{Action, Character, Dialogue};

    const HEADING: ScriptElement = ScriptElement::SceneHeading(SectionMark::Unmarked);

    const SCENE: [ScriptLine<'static>; 7] = [
        (HEADING, "INT. HARBOUR OFFICE - NIGHT"),
        (Character, "SIGNORA FERRI"),
        (Dialogue, "No."),
        (HEADING, "EXT. FERRY, DECK - DAWN"),
        (Character, "ELIO"),
        (Dialogue, "Yes."),
        (Character, "MARTA (O.S.)"),
    ];

    fn after(line: ScriptLine<'static>, language: &str) -> Option<String> {
        let mut lines = SCENE.to_vec();
        lines.push(line);
        suggestion(&lines, lines.len() - 1, language).map(|found| found.line)
    }

    #[test]
    fn an_empty_name_is_that_of_who_is_answered() {
        assert_eq!(after((Character, ""), "en").as_deref(), Some("ELIO"));
        let alone = [(HEADING, "INT. A"), (Character, "ELIO"), (Character, "")];
        assert_eq!(suggestion(&alone, 2, "en"), None);
        let elsewhere = [SCENE[1], SCENE[3], SCENE[4], (Character, "")];
        assert_eq!(suggestion(&elsewhere, 3, "en"), None, "another scene");
    }

    #[test]
    fn a_name_that_has_begun_is_completed_as_it_was_written() {
        assert_eq!(after((Character, "M"), "en").as_deref(), Some("MARTA"));
        assert_eq!(
            after((Character, "sig"), "en").as_deref(),
            Some("SIGNORA FERRI")
        );
        assert_eq!(after((Character, "MARTA"), "en"), None);
        assert_eq!(after((Character, "Z"), "en"), None);
        let lines = [(Character, "MARTA"), (Character, "ma")];
        let found = suggestion(&lines, 1, "en").expect("the name begins so");
        assert_eq!((found.rest.as_str(), found.line.as_str()), ("RTA", "MARTA"));
    }

    #[test]
    fn a_heading_is_completed_with_places_and_times() {
        let heading = |line, language| after((HEADING, line), language);
        assert_eq!(heading("INT. ", "en"), None);
        assert_eq!(
            heading("EXT. H", "en").as_deref(),
            Some("EXT. HARBOUR OFFICE")
        );
        assert_eq!(
            heading("INT. FERRY - ", "en").as_deref(),
            Some("INT. FERRY - DAWN"),
            "the time of the scene before"
        );
        assert_eq!(
            heading("INT. FERRY - N", "en").as_deref(),
            Some("INT. FERRY - NIGHT")
        );
        assert_eq!(
            heading("INT. FERRY - t", "it").as_deref(),
            Some("INT. FERRY - TRAMONTO")
        );
        assert_eq!(heading("INT. FERRY - NIGHT", "en"), None);
    }

    #[test]
    fn the_first_heading_can_be_by_day() {
        let first = |language| suggestion(&[(HEADING, "INT. A - ")], 0, language);
        assert_eq!(first("en").expect("a time").rest, "DAY");
        assert_eq!(first("it-IT").expect("a time").rest, "GIORNO");
    }

    #[test]
    fn prose_has_no_suggestion() {
        assert_eq!(after((Action, "M"), "en"), None);
        assert_eq!(after((Dialogue, ""), "en"), None);
    }
}
