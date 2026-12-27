//! The edits of several cards, of the loose ones and of a pasted list, without GTK
//! (OUT-06, OUT-07, OUT-09).
//!
//! Like an [`Edit`](super::structure_edit::Edit), each is tied to the book as it is
//! and [`apply`] makes it one session call, and so one Undo step.

use gettextrs::ngettext;
use stesura_core::editing_session::{Arranged, Card, CardPlace, EditingSession, SessionError};
use stesura_core::manuscript::SectionPlace;
use stesura_core::pasted_outline::OutlineEntry;
use uuid::Uuid;

use super::cut_date;
use super::structure_edit::Line;

/// One change of cards.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    not(feature = "cards"),
    allow(dead_code, reason = "without the Corkboard only a list is pasted")
)]
pub(super) enum CardEdit {
    Move {
        cards: Vec<Card>,
        to: CardPlace,
    },
    Delete(Vec<Card>),
    /// A new loose card, this one of them.
    NewLoose(usize),
    Paste {
        entries: Vec<OutlineEntry>,
        to: CardPlace,
        /// The card the list was pasted on.
        on: Card,
    },
}

impl CardEdit {
    /// The one line whose text goes somewhere else.
    pub(super) fn carried(&self) -> Option<Line> {
        match self {
            Self::Move { cards, .. } => match cards.as_slice() {
                [card] => line_of(*card),
                _ => None,
            },
            Self::Delete(_) | Self::NewLoose(_) | Self::Paste { .. } => None,
        }
    }

    /// The words of the toast that offers Undo, for an edit that takes cards out of
    /// the manuscript or adds many at once. `to_darlings` tells that something went there.
    pub(super) fn told(&self, to_darlings: bool) -> Option<String> {
        let count = |cards: usize| u32::try_from(cards).unwrap_or(u32::MAX);
        let (text, cards) = match self {
            // The cards go out of sight when the pane is closed.
            Self::Move {
                cards,
                to: CardPlace::Loose(_),
            } if cards.iter().any(|card| line_of(*card).is_some()) => {
                let n = count(cards.len());
                let text = ngettext(
                    "{count} card moved to Loose Cards",
                    "{count} cards moved to Loose Cards",
                    n,
                );
                (text, n)
            }
            Self::Move { .. } | Self::NewLoose(_) => return None,
            Self::Delete(cards) if to_darlings => {
                let n = count(cards.len());
                let text = ngettext(
                    "{count} card moved to Darlings",
                    "{count} cards moved to Darlings",
                    n,
                );
                (text, n)
            }
            Self::Delete(cards) => {
                let n = count(cards.len());
                (
                    ngettext("{count} card deleted", "{count} cards deleted", n),
                    n,
                )
            }
            Self::Paste { entries, .. } => {
                let n = count(entries.len());
                (ngettext("{count} card added", "{count} cards added", n), n)
            }
        };
        Some(text.replace("{count}", &cards.to_string()))
    }
}

/// The card that shows `line`.
pub(super) fn card_of(line: Line) -> Card {
    match line {
        Line::Chapter(chapter) => Card::Chapter(chapter),
        Line::Section(place) => Card::Section(place),
    }
}

/// The line of the outline that `card` shows; `None` for a loose card.
pub(super) fn line_of(card: Card) -> Option<Line> {
    match card {
        Card::Chapter(chapter) => Some(Line::Chapter(chapter)),
        Card::Section(place) => Some(Line::Section(place)),
        Card::Loose(_) => None,
    }
}

/// The place right after `line`, among the lines of its kind.
///
/// `chapters` are those of the book in order.
pub(super) fn after(mut chapters: impl Iterator<Item = Uuid>, line: Line) -> Option<CardPlace> {
    match line {
        Line::Chapter(chapter) => {
            let index = chapters.position(|own| own == chapter)?;
            Some(CardPlace::Chapter(index + 1))
        }
        Line::Section(place) => Some(CardPlace::Section(SectionPlace {
            index: place.index + 1,
            ..place
        })),
    }
}

/// Runs `edit` as one history step. `None` when it changed nothing.
///
/// # Errors
/// The [`SessionError`] of the session call. A rejected edit changed nothing.
pub(super) fn apply(
    session: &mut EditingSession,
    edit: &CardEdit,
) -> Result<Option<Arranged>, SessionError> {
    match edit {
        CardEdit::Move { cards, to } => session.move_cards(cards, *to),
        CardEdit::Delete(cards) => session.delete_cards(cards, cut_date::today()),
        CardEdit::NewLoose(index) => session.add_loose_card(*index),
        CardEdit::Paste { entries, to, on } => session.insert_outline(entries, *to, Some(*on)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_an_edit_that_takes_away_or_adds_many_is_told() {
        let cards = vec![Card::Loose(Uuid::new_v4()), Card::Chapter(Uuid::new_v4())];
        let delete = CardEdit::Delete(cards.clone());
        assert_eq!(delete.told(false).unwrap(), "2 cards deleted");
        assert_eq!(delete.told(true).unwrap(), "2 cards moved to Darlings");
        let one = CardEdit::Delete(cards[..1].to_vec());
        assert_eq!(one.told(false).unwrap(), "1 card deleted");
        assert_eq!(CardEdit::NewLoose(0).told(false), None);
    }

    #[test]
    fn a_caret_goes_along_with_one_card_of_the_text_only() {
        let chapter = Card::Chapter(Uuid::new_v4());
        let to = CardPlace::Loose(0);
        let moved = |cards| CardEdit::Move { cards, to }.carried();
        assert_eq!(moved(vec![chapter]), line_of(chapter));
        assert_eq!(moved(vec![chapter, chapter]), None);
        assert_eq!(moved(vec![Card::Loose(Uuid::new_v4())]), None);
    }
}
