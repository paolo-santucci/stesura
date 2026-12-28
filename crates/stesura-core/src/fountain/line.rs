//! What the shape of a line says it is, when nothing at its start says it.

use crate::document::model::TitleField;

/// What a scene heading begins with, before a dot or a space.
const PLACES: [&str; 7] = [
    "INT./EXT", "INT/EXT", "EXT./INT", "EXT/INT", "INT", "EXT", "EST",
];
/// The short form of the first, which another application writes too.
const EITHER: &str = "I/E";

/// The keys of the title page, in small letters, with the field each one fills. The
/// first of a field is the one that is written.
const KEYS: [(&str, TitleField); 8] = [
    ("title", TitleField::Title),
    ("credit", TitleField::Credit),
    ("author", TitleField::Author),
    ("authors", TitleField::Author),
    ("source", TitleField::Source),
    ("contact", TitleField::Contact),
    ("draft date", TitleField::Draft),
    ("draft", TitleField::Draft),
];
/// Other keys that say a text begins with a title page.
const OTHER_KEYS: [&str; 6] = ["date", "notes", "copyright", "revision", "format", "font"];

/// Whether the line opens a scene: it begins with a place inside or outside.
#[must_use]
pub fn is_heading(line: &str) -> bool {
    place_in(line).is_some()
}

/// What a line that opens a scene says after `INT.` or its like; `None` for any other
/// line.
#[must_use]
pub fn place_in(line: &str) -> Option<&str> {
    let mut starts = PLACES.iter().chain([&EITHER]);
    starts.find_map(|place| {
        let (start, rest) = line.split_at_checked(place.len())?;
        let is_place = start.eq_ignore_ascii_case(place) && rest.starts_with(['.', ' ']);
        is_place.then(|| rest.strip_prefix('.').unwrap_or(rest).trim_start())
    })
}

/// Whether the line is in capitals and has a letter. What is in parentheses does not
/// count: `ELENA (cont'd)` is.
#[must_use]
pub fn is_capitals(line: &str) -> bool {
    let mut depth = 0_usize;
    let mut has_letter = false;
    for c in line.chars() {
        match c {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            _ if depth > 0 => {}
            c if c.is_lowercase() => return false,
            c => has_letter |= c.is_alphabetic(),
        }
    }
    has_letter
}

/// Whether the line is a transition: in capitals, and it ends in `TO:`.
#[must_use]
pub fn is_transition(line: &str) -> bool {
    line.ends_with("TO:") && is_capitals(line)
}

#[must_use]
pub fn is_parenthetical(line: &str) -> bool {
    line.len() > 1 && line.starts_with('(') && line.ends_with(')')
}

/// The field a key of the title page fills.
pub(super) fn title_field(key: &str) -> Option<TitleField> {
    let key = key.trim().to_lowercase();
    KEYS.iter()
        .find(|(name, _)| *name == key)
        .map(|(_, field)| *field)
}

/// The key that is written for a field.
pub(super) fn title_key(field: TitleField) -> &'static str {
    match field {
        TitleField::Title => "Title",
        TitleField::Credit => "Credit",
        TitleField::Author => "Author",
        TitleField::Source => "Source",
        TitleField::Contact => "Contact",
        TitleField::Draft => "Draft date",
    }
}

/// The key of a line of the title page and what follows it. A line that begins with
/// something else that Fountain has a meaning for has none.
pub(super) fn title_entry(line: &str) -> Option<(&str, &str)> {
    let (key, value) = line.split_once(':')?;
    let first = key.chars().next()?;
    let is_key = !first.is_whitespace() && !"#=/[!@>.~*_\\".contains(first);
    is_key.then_some((key, value))
}

/// Whether a text that begins with this line begins with a title page. Any line with
/// a colon could be one, and `FADE IN:` is not, so the key has to be a known one.
pub(super) fn opens_title_page(line: &str) -> bool {
    title_entry(line).is_some_and(|(key, _)| {
        let is_other = OTHER_KEYS.contains(&key.trim().to_lowercase().as_str());
        title_field(key).is_some() || is_other
    })
}
