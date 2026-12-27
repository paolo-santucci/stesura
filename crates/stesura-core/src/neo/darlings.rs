//! The Darlings of NEO, `darlings.json`: passages cut from the text, with the words
//! that stood around them.

use super::book::without_controls;
use super::files::string;
use super::identity::Identities;
use super::markup::{self, Page, SourceParagraph};
use super::prose::{self, plain_item, Reminders};
use super::ImportOptions;
use crate::calendar::{parse_day, parse_utc};
use crate::document::model::{Body, DarlingId};
use crate::document::{CutDate, Darling, DarlingKind, DarlingOrigin};
use crate::storage::Chapter;
use serde_json::Value;

/// How many characters around a cut Stesura keeps.
const CONTEXT: usize = 40;

pub(super) struct Read {
    /// The oldest first, which is their order.
    pub(super) darlings: Vec<Darling>,
    /// How many lost something of their look.
    pub(super) rough: usize,
}

/// Reads the `cards` of a book with these `chapters`.
pub(super) fn read(
    cards: &[Value],
    chapters: &[(&Chapter, &Body)],
    ids: &mut Identities,
    options: &ImportOptions,
) -> Read {
    let date = |card: &Value| string(card, "date").unwrap_or_default().to_owned();
    // The list has the newest first, but for a few that were added at its end.
    let mut order: Vec<usize> = (0..cards.len()).rev().collect();
    order.sort_by_key(|index| date(&cards[*index]));
    let mut read = Read {
        darlings: Vec::new(),
        rough: 0,
    };
    for index in order {
        let card = &cards[index];
        let (body, exact) = match string(card, "html") {
            Some(html) => prose::item(&page(html), ids, &mut Reminders::default()),
            None => (plain_item(string(card, "text").unwrap_or_default()), true),
        };
        read.rough += usize::from(!exact);
        let name = string(card, "id").map_or_else(|| index.to_string(), str::to_owned);
        read.darlings.push(Darling {
            id: DarlingId::from_uuid(ids.claim("darling", &name)),
            kind: DarlingKind::Passage,
            cut: cut_day(&date(card), options),
            origin: origin(card, chapters, ids),
            order: i64::try_from(read.darlings.len()).unwrap_or(i64::MAX),
            body,
        });
    }
    read
}

/// The text of a card. A passage from inside one paragraph has no `<p>`.
fn page(html: &str) -> Page {
    let mut page = markup::read(html);
    // The line feeds around the paragraphs of a paste are not lines of it.
    while page.paragraphs.len() > 1
        && page
            .paragraphs
            .last()
            .is_some_and(SourceParagraph::is_blank)
    {
        page.paragraphs.pop();
    }
    page
}

/// The day of an ISO time in the time zone of the author.
fn cut_day(date: &str, options: &ImportOptions) -> Option<CutDate> {
    let whole = date.split_once('.').map(|(whole, _)| format!("{whole}Z"));
    let seconds = parse_utc(whole.as_deref().unwrap_or(date))?;
    (options.day_of)(seconds).or_else(|| parse_day(date.get(..10)?))
}

/// Where the passage came from, as NEO knows it.
fn origin(card: &Value, chapters: &[(&Chapter, &Body)], ids: &Identities) -> Option<DarlingOrigin> {
    let label = string(card, "chapterLabel").map(without_controls);
    let name = string(card, "chapterId");
    if name.is_none() && label.is_none() {
        return None;
    }
    // A chapter that is gone has its old identifier and the name it had.
    let chapter = match name {
        Some(name) => ids.of("chapter", name),
        None => ids.of("place", label.as_deref().unwrap_or_default()),
    };
    let live = chapters.iter().find(|(entry, _)| entry.id == chapter);
    let text = |key: &str| card.get(key).and_then(Value::as_str).unwrap_or_default();
    let (prefix, suffix) = (text("anchorPrefix"), text("anchorSuffix"));
    let around = live.and_then(|(_, body)| around(&body.visible_text(), prefix, suffix));
    let (before, after) = around.unwrap_or_else(|| {
        let before: Vec<char> = plain(prefix).collect();
        let from = before.len().saturating_sub(CONTEXT);
        (
            before[from..].iter().collect(),
            plain(suffix).take(CONTEXT).collect(),
        )
    });
    Some(DarlingOrigin {
        chapter,
        title: match live {
            Some((entry, _)) => entry.title.clone().or(label),
            None => label,
        },
        section: None,
        before,
        after,
    })
}

/// The characters of a context that a line can hold.
fn plain(text: &str) -> impl Iterator<Item = char> + '_ {
    text.chars().filter(|c| !c.is_control() && *c != '\u{FFFC}')
}

/// The words around the cut as the text has them now.
///
/// NEO joins the paragraphs without a sign between them, and Stesura looks for the
/// words with the line feeds and up to the nearest mark. So the place is looked for in
/// the letters alone, and the words are taken from the text again. `None` when the
/// two contexts no longer meet anywhere.
fn around(text: &str, prefix: &str, suffix: &str) -> Option<(String, String)> {
    let is_letter = |c: &char| !c.is_whitespace() && !matches!(c, '\u{FFFC}' | '⚑' | '\u{200B}');
    let text: Vec<char> = text.chars().collect();
    let places: Vec<usize> = (0..text.len()).filter(|at| is_letter(&text[*at])).collect();
    let letters: String = places.iter().map(|at| text[*at]).collect();
    let before: String = prefix.chars().filter(is_letter).collect();
    let after: String = suffix.chars().filter(is_letter).collect();
    if before.is_empty() || after.is_empty() {
        return None;
    }
    let found = letters.find(&format!("{before}{after}"))?;
    let after_cut = letters[..found + before.len()].chars().count();
    // The cut is before the next letter; the space between them goes to the left
    // when the prefix ends with one.
    let next = places[after_cut];
    let last = places[after_cut - 1] + 1;
    let at = if prefix.ends_with(char::is_whitespace) {
        next
    } else {
        last
    };
    let near = &text[at.saturating_sub(CONTEXT)..at];
    let from = near
        .iter()
        .rposition(|c| *c == '\u{FFFC}')
        .map_or(0, |mark| mark + 1);
    let following = text[at..].iter().take(CONTEXT);
    Some((
        near[from..].iter().collect(),
        following.take_while(|c| **c != '\u{FFFC}').collect(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_words_around_a_cut_are_those_of_the_text_now() {
        let text = "Elisa arrivò al ponte.\nNessuno la aspettava.";
        assert_eq!(
            around(text, "arrivò al ponte.", "Nessuno la"),
            Some((
                "Elisa arrivò al ponte.".into(),
                "\nNessuno la aspettava.".into()
            ))
        );
        assert_eq!(
            around(text, "arrivò ", "al ponte"),
            Some((
                "Elisa arrivò ".into(),
                text[14..].chars().take(40).collect()
            ))
        );
        assert_eq!(around(text, "Marco", "Nessuno"), None);
        assert_eq!(around(text, "", "Nessuno"), None);
    }
}
