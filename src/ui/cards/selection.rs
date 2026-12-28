//! The cards that are selected and where commands on them lead, without GTK
//! (OUT-06).
//!
//! The order of the cards is that of the screen: the board, then the loose cards.
//! A selection always gives its cards in that order.

use stesura_core::editing_session::{Card, CardPlace};
use stesura_core::manuscript::{LooseOutline, OutlineChapter, SectionPlace};

use crate::ui::structure_edit::end_of;

/// The selected cards.
#[derive(Debug, Default)]
pub(super) struct Selection {
    cards: Vec<Card>,
    /// The card a run starts from: the last one that was chosen alone.
    anchor: Option<Card>,
}

impl Selection {
    pub(super) fn is_empty(&self) -> bool {
        self.cards.is_empty()
    }

    pub(super) fn contains(&self, card: Card) -> bool {
        self.cards.contains(&card)
    }

    pub(super) fn clear(&mut self) {
        *self = Self::default();
    }

    /// Adds `card`, or takes it away.
    pub(super) fn toggle(&mut self, card: Card) {
        self.anchor = Some(card);
        match self.cards.iter().position(|own| *own == card) {
            Some(index) => {
                self.cards.remove(index);
            }
            None => self.cards.push(card),
        }
    }

    /// Selects the cards of `order` from the anchor, or else from `from`, to `to`
    /// and no others.
    pub(super) fn run_to(&mut self, order: &[Card], from: Option<Card>, to: Card) {
        let from = self.anchor.or(from).unwrap_or(to);
        let at = |card| order.iter().position(|own| *own == card);
        let (Some(start), Some(end)) = (at(from), at(to)) else {
            return;
        };
        self.anchor = Some(from);
        self.cards = order[start.min(end)..=start.max(end)].to_vec();
    }

    /// Selects `cards` and no others.
    pub(super) fn set(&mut self, cards: Vec<Card>) {
        self.anchor = cards.first().copied();
        self.cards = cards;
    }

    /// The selected cards as they are in `order`.
    pub(super) fn in_order(&self, order: &[Card]) -> Vec<Card> {
        let selected = order.iter().copied();
        selected.filter(|card| self.contains(*card)).collect()
    }
}

/// The cards of the screen: those of the book, then the loose ones.
pub(super) fn order(outline: &[OutlineChapter], loose: &[LooseOutline]) -> Vec<Card> {
    let lines = outline.iter().flat_map(|chapter| {
        let sections = chapter.sections.iter();
        let sections = sections.map(|section| Card::Section(section.place));
        std::iter::once(Card::Chapter(chapter.id)).chain(sections)
    });
    let loose = loose.iter().map(|card| Card::Loose(card.id));
    lines.chain(loose).collect()
}

/// Whether `cards` can leave the manuscript: a copyright page or a dedication is no
/// part of the story to come back later.
pub(super) fn can_be_loose(outline: &[OutlineChapter], cards: &[Card]) -> bool {
    let holds = |chapter: &OutlineChapter| cards.contains(&Card::Chapter(chapter.id));
    let mut pages = outline.iter().filter(|chapter| holds(chapter));
    pages.all(|chapter| chapter.role.kind.tells_story())
}

/// Where `cards` go one place up or down: chapters among the chapters, sections in
/// their chapter, loose cards among the loose. `None` at the end of the list and for
/// cards of several lists, which have no one place.
pub(super) fn shifted(
    outline: &[OutlineChapter],
    loose: &[LooseOutline],
    cards: &[Card],
    up: bool,
) -> Option<CardPlace> {
    // The place before the first card, or after the one that follows the last.
    let next = |places: &[usize], least: usize, end: usize| {
        let (first, last) = (*places.iter().min()?, *places.iter().max()?);
        let to = if up { first.checked_sub(1)? } else { last + 2 };
        (to >= least && to <= end).then_some(to)
    };
    let all = |found: Vec<Option<usize>>| found.into_iter().collect::<Option<Vec<usize>>>();
    match *cards.first()? {
        Card::Chapter(_) => {
            let place = |card: &Card| outline.iter().position(|c| Card::Chapter(c.id) == *card);
            let places = all(cards.iter().map(place).collect())?;
            next(&places, 0, outline.len()).map(CardPlace::Chapter)
        }
        Card::Loose(_) => {
            let place = |card: &Card| loose.iter().position(|own| Card::Loose(own.id) == *card);
            let places = all(cards.iter().map(place).collect())?;
            next(&places, 0, loose.len()).map(CardPlace::Loose)
        }
        Card::Section(SectionPlace { chapter, .. }) => {
            let own = outline.iter().find(|own| own.id == chapter)?;
            let place = |card: &Card| match card {
                Card::Section(place) if place.chapter == chapter => Some(place.index),
                _ => None,
            };
            let places = all(cards.iter().map(place).collect())?;
            let least = own.sections.first()?.place.index;
            let index = next(&places, least, end_of(own).index)?;
            Some(CardPlace::Section(SectionPlace { chapter, index }))
        }
    }
}

/// Where loose cards go in the manuscript: after `line`, the last card of the book
/// the author was on. A whole chapter among them has its place between chapters only.
///
/// Without such a card, or on a page without sections, they go to the end.
pub(super) fn into_manuscript(
    outline: &[OutlineChapter],
    line: Option<Card>,
    has_chapter: bool,
) -> CardPlace {
    let chapter = match line {
        Some(Card::Chapter(id)) => Some(id),
        Some(Card::Section(place)) => Some(place.chapter),
        Some(Card::Loose(_)) | None => None,
    };
    let own = outline.iter().position(|own| Some(own.id) == chapter);
    let end = CardPlace::Chapter(own.map_or(outline.len(), |own| own + 1));
    if has_chapter {
        return end;
    }
    let is_story = |chapter: &&OutlineChapter| chapter.role.kind.tells_story();
    let here = own.map(|own| &outline[own]).filter(is_story);
    match (line, here) {
        (Some(Card::Section(place)), Some(_)) => CardPlace::Section(SectionPlace {
            index: place.index + 1,
            ..place
        }),
        (_, Some(chapter)) => CardPlace::Section(end_of(chapter)),
        (_, None) => {
            let last = outline.iter().rfind(is_story);
            last.map_or(end, |chapter| CardPlace::Section(end_of(chapter)))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use stesura_core::manuscript::LooseKind;
    use stesura_core::manuscript::OutlineSection;
    use stesura_core::page_kind::{ChapterKind, PageRole};
    use uuid::Uuid;

    fn chapter(kind: ChapterKind, sections: usize) -> OutlineChapter {
        let id = Uuid::new_v4();
        let section = |index| OutlineSection {
            place: SectionPlace { chapter: id, index },
            ordinal: index,
            id: None,
            scene: None,
            start: 0,
            words: 1,
            sketch: String::new(),
            dismissed: false,
            opening: String::new(),
        };
        OutlineChapter {
            id,
            role: PageRole {
                kind,
                number: None,
                is_alone: false,
            },
            title: None,
            words: sections,
            sketch: String::new(),
            opening: String::new(),
            sections: (0..sections).map(section).collect(),
            parts: sections.max(1),
        }
    }

    fn loose() -> LooseOutline {
        LooseOutline {
            id: Uuid::new_v4(),
            kind: LooseKind::Section,
            words: 0,
            sketch: String::new(),
            opening: String::new(),
        }
    }

    #[test]
    fn a_run_goes_from_the_anchor_over_both_lists() {
        let outline = [
            chapter(ChapterKind::Chapter, 2),
            chapter(ChapterKind::Chapter, 0),
        ];
        let order = order(&outline, &[loose(), loose()]);
        assert_eq!(order.len(), 6);
        let mut selection = Selection::default();
        selection.toggle(order[4]);
        selection.run_to(&order, None, order[2]);
        assert_eq!(selection.in_order(&order), order[2..=4]);
        // A second run starts from the same card.
        selection.run_to(&order, None, order[5]);
        assert_eq!(selection.in_order(&order), order[4..]);
        selection.toggle(order[5]);
        selection.toggle(order[0]);
        assert_eq!(selection.in_order(&order), [order[0], order[4]]);
        selection.clear();
        assert!(selection.is_empty());
        // Without an anchor the card with the focus is where the run starts.
        selection.run_to(&order, Some(order[1]), order[2]);
        assert_eq!(selection.in_order(&order), order[1..=2]);
    }

    #[test]
    fn cards_move_together_by_one_place_and_stop_at_the_ends() {
        let outline = [
            chapter(ChapterKind::Chapter, 3),
            chapter(ChapterKind::Chapter, 0),
            chapter(ChapterKind::Chapter, 0),
        ];
        let id = |at: usize| Card::Chapter(outline[at].id);
        let shift = |cards: &[Card], up| shifted(&outline, &[], cards, up);
        let two = [id(0), id(1)];
        assert_eq!(shift(&two, true), None);
        assert_eq!(shift(&two, false), Some(CardPlace::Chapter(3)));
        assert_eq!(shift(&[id(1), id(2)], false), None);
        assert_eq!(shift(&[id(1), id(2)], true), Some(CardPlace::Chapter(0)));
        let place = |index| SectionPlace {
            chapter: outline[0].id,
            index,
        };
        let sections = [Card::Section(place(1)), Card::Section(place(2))];
        assert_eq!(shift(&sections, true), Some(CardPlace::Section(place(0))));
        assert_eq!(shift(&sections, false), None);
        assert_eq!(shift(&[id(1), sections[0]], true), None);
        let cards = [loose(), loose()];
        let first = [Card::Loose(cards[0].id)];
        let down = shifted(&outline, &cards, &first, false);
        assert_eq!(down, Some(CardPlace::Loose(2)));
    }

    #[test]
    fn loose_cards_go_after_the_last_card_of_the_book() {
        let outline = [
            chapter(ChapterKind::Copyright, 0),
            chapter(ChapterKind::Chapter, 2),
        ];
        let story = outline[1].id;
        let at = |index| {
            CardPlace::Section(SectionPlace {
                chapter: story,
                index,
            })
        };
        let first = outline[1].sections[0].place;
        let on_section = Some(Card::Section(first));
        assert_eq!(into_manuscript(&outline, on_section, false), at(1));
        let on_chapter = Some(Card::Chapter(story));
        assert_eq!(into_manuscript(&outline, on_chapter, false), at(2));
        assert_eq!(into_manuscript(&outline, None, false), at(2));
        // A copyright page holds no sections, and a chapter goes between chapters.
        let on_page = Some(Card::Chapter(outline[0].id));
        assert_eq!(into_manuscript(&outline, on_page, false), at(2));
        let between = CardPlace::Chapter(1);
        assert_eq!(into_manuscript(&outline, on_page, true), between);
        assert!(!can_be_loose(&outline, &[Card::Chapter(outline[0].id)]));
        assert!(can_be_loose(&outline, &[Card::Section(first)]));
    }
}
