//! The loose cards of a book as a view of the structure shows them (OUT-07).

use super::outline::opening;
use super::{count_words, Manuscript};
use crate::document::model::SectionId;
use crate::document::{LooseCard, LooseKind};
use uuid::Uuid;

/// One loose card, read for its author.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LooseOutline {
    pub id: Uuid,
    pub kind: LooseKind,
    /// The words that wait with the card; they are in no count of the book.
    pub words: usize,
    /// The sketch, empty when there is none.
    pub sketch: String,
    /// The first words of the prose on one line, empty while there are none.
    pub opening: String,
}

impl Manuscript {
    /// The loose cards, in the order the author gave them.
    #[must_use]
    pub fn loose_outline(&self) -> Vec<LooseOutline> {
        let entry = |card: &LooseCard| {
            let text = card.text_body().visible_text();
            LooseOutline {
                id: card.id,
                kind: card.kind.clone(),
                words: count_words(&text),
                sketch: self.loose_sketch(card),
                opening: opening(&text.chars().collect::<Vec<_>>()),
            }
        };
        self.items().loose().iter().map(entry).collect()
    }

    fn loose_sketch(&self, card: &LooseCard) -> String {
        match card.kind {
            LooseKind::Section => {
                let record = self.items().section(SectionId::from_uuid(card.id));
                record.map(|record| record.card.visible_text())
            }
            LooseKind::Chapter { .. } => self.outline_note(card.id).map(|note| note.text()),
        }
        .unwrap_or_default()
    }
}
