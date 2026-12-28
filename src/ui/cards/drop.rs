//! What dropping a card does, without GTK (OUT-05, ROW-05).
//!
//! A section dropped beside a section goes there, on a chapter goes to its end,
//! and between two chapters becomes a chapter. A chapter dropped on the middle of
//! another becomes a section of it, and anywhere else goes before or after it.

use stesura_core::editing_session::CardPlace;
use stesura_core::manuscript::{OutlineChapter, SectionPlace};

use super::geometry::{Measures, Rect, Slot};
use crate::ui::structure_edit::{end_of, Edit, Line};

/// The side of a card where a drop would put what is dragged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Edge {
    Before,
    After,
    Above,
    Below,
    /// Into the chapter of the card.
    Into,
}

/// A place to drop, shown on a card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Hit {
    pub(super) card: usize,
    pub(super) edge: Edge,
}

/// The place under the pointer for a dragged section, or a dragged chapter.
/// `None` on an empty board.
pub(super) fn hit(
    slots: &[Slot],
    rects: &[Rect],
    is_section: bool,
    (x, y): (f64, f64),
) -> Option<Hit> {
    let cards = || slots.iter().zip(rects).enumerate();
    // The last group that starts above the pointer, or the first one.
    let group = cards()
        .filter(|(_, (_, rect))| f64::from(rect.y) <= y)
        .map(|(_, (slot, _))| slot.group)
        .max()
        .unwrap_or(0);
    let in_group = || cards().filter(move |(_, (slot, _))| slot.group == group);
    let (chapter, (_, head)) = in_group().next()?;
    let bottom = in_group().map(|(_, (_, rect))| rect.bottom()).max()?;
    // A screenplay has nothing above its first scene or below its last one: a drop there
    // goes beside the nearest card.
    let is_script = slots[chapter].section.is_some();
    let y = if is_script {
        y.clamp(f64::from(head.y), f64::from(bottom - 1))
    } else {
        y
    };
    if y < f64::from(head.y) {
        return Some(Hit {
            card: chapter,
            edge: Edge::Above,
        });
    }
    if y >= f64::from(bottom) {
        return below(slots, group);
    }
    if !is_section {
        return match chapter_edge(*head, bottom, (x, y)) {
            Edge::Below => below(slots, group),
            edge => Some(Hit {
                card: chapter,
                edge,
            }),
        };
    }
    if !is_script && head.holds(x, y) {
        return Some(Hit {
            card: chapter,
            edge: Edge::Into,
        });
    }
    // The section at or before the pointer in its row, else the first after it.
    let row = in_group()
        .filter(|(_, (slot, rect))| slot.section.is_some() && y < f64::from(rect.bottom()))
        .map(|(_, (slot, _))| slot.row)
        .min();
    let in_row = || in_group().filter(|(_, (s, _))| s.section.is_some() && Some(s.row) == row);
    let middle = |rect: &Rect| f64::from(rect.x) + f64::from(rect.width) / 2.0;
    let after = in_row().rfind(|(_, (_, rect))| middle(rect) <= x);
    let found = match (after, in_row().next()) {
        (Some((card, _)), _) => (card, Edge::After),
        (None, Some((card, _))) => (card, Edge::Before),
        (None, None) => (chapter, Edge::Into),
    };
    Some(Hit {
        card: found.0,
        edge: found.1,
    })
}

/// The line that shows the place `hit`: in the middle of the space beside the card,
/// a third of it wide, so that it touches no card. It stands between two sections
/// and lies between two chapters, which are one under the other. A drop into a
/// chapter has no line.
pub(super) fn line(rects: &[Rect], hit: Hit, measures: Measures) -> Option<Rect> {
    let card = rects.get(hit.card)?;
    let thickness = (measures.gap / 3).max(2);
    let across = |y| Rect {
        x: 0,
        y,
        width: rects.iter().map(|r| r.x + r.width).max().unwrap_or(0),
        height: thickness,
    };
    let upright = |x| Rect {
        x,
        y: card.y,
        width: thickness,
        height: card.height,
    };
    let (beside, between) = (measures.gap, measures.group_gap);
    match hit.edge {
        Edge::Before => Some(upright(card.x - (beside + thickness) / 2)),
        Edge::After => Some(upright(card.x + card.width + (beside - thickness) / 2)),
        Edge::Above => Some(across(card.y - (between + thickness) / 2)),
        Edge::Below => Some(across(card.bottom() + (between - thickness) / 2)),
        Edge::Into => None,
    }
}

/// The place after `group`: above the card of the next chapter or, after the last
/// one, below the last card.
fn below(slots: &[Slot], group: usize) -> Option<Hit> {
    let next = slots.iter().position(|slot| slot.group == group + 1);
    let next = next.map(|card| Hit {
        card,
        edge: Edge::Above,
    });
    next.or(slots.len().checked_sub(1).map(|card| Hit {
        card,
        edge: Edge::Below,
    }))
}

/// A chapter goes into the card of another by its middle half; the rest of the
/// group, cut in two, stands for the places before and after it.
fn chapter_edge(head: Rect, bottom: i32, (x, y): (f64, f64)) -> Edge {
    let quarter = f64::from(head.height) / 4.0;
    let (top, end) = (f64::from(head.y), f64::from(head.bottom()));
    let is_middle = y >= top + quarter && y < end - quarter;
    if head.holds(x, y) && is_middle {
        Edge::Into
    } else if y < (top + f64::from(bottom)) / 2.0 {
        Edge::Above
    } else {
        Edge::Below
    }
}

/// The place among all cards that `hit` is, for a drop of several or of a loose one.
pub(super) fn place(outline: &[OutlineChapter], slots: &[Slot], hit: Hit) -> Option<CardPlace> {
    let slot = slots.get(hit.card)?;
    let target = outline.get(slot.group)?;
    Some(match hit.edge {
        Edge::Above => CardPlace::Chapter(slot.group),
        Edge::Below => CardPlace::Chapter(slot.group + 1),
        Edge::Into => CardPlace::Section(end_of(target)),
        Edge::Before | Edge::After => {
            let beside = target.sections.get(slot.section?)?.place;
            let index = beside.index + usize::from(hit.edge == Edge::After);
            CardPlace::Section(SectionPlace { index, ..beside })
        }
    })
}

/// The edit that drops `dragged` at `hit`, or `None` where it would change
/// nothing or cannot go.
pub(super) fn edit(
    outline: &[OutlineChapter],
    slots: &[Slot],
    dragged: Line,
    hit: Hit,
) -> Option<Edit> {
    let slot = slots.get(hit.card)?;
    let target = outline.get(slot.group)?;
    let own = outline.iter().position(|c| c.id == dragged.chapter())?;
    match (dragged, hit.edge) {
        // Only the pages of the story hold sections.
        (Line::Chapter(chapter), Edge::Into) => (target.id != chapter
            && target.role.kind.tells_story()
            && outline[own].role.kind.tells_story())
        .then_some({
            Edit::ChapterToSection {
                chapter,
                into: target.id,
            }
        }),
        (Line::Chapter(chapter), edge) => {
            let before = slot.group + usize::from(edge == Edge::Below);
            move_chapter(chapter, own, before)
        }
        (Line::Section(from), Edge::Above | Edge::Below) => {
            let before = slot.group + usize::from(hit.edge == Edge::Below);
            if outline[own].parts < 2 {
                return move_chapter(from.chapter, own, before);
            }
            // Nothing is above the first chapter that the section could follow.
            let above = outline.get(before.checked_sub(1)?)?;
            Some(Edit::SectionToOwnChapter {
                section: from,
                above: above.id,
            })
        }
        (Line::Section(_), Edge::Into) if !target.role.kind.tells_story() => None,
        (Line::Section(from), Edge::Into) => move_section(from, end_of(target)),
        (Line::Section(from), edge) => {
            let beside = target.sections.get(slot.section?)?.place;
            let index = beside.index + usize::from(edge == Edge::After);
            move_section(from, SectionPlace { index, ..beside })
        }
    }
}

/// Moves a chapter before the one now at `before`, one past the last for the end.
fn move_chapter(chapter: uuid::Uuid, own: usize, before: usize) -> Option<Edit> {
    // Without the chapter, those after it are one place nearer the start.
    let destination = if before > own { before - 1 } else { before };
    (destination != own).then_some(Edit::MoveChapter {
        chapter,
        destination,
    })
}

/// Moves a section before the one now at `to`.
fn move_section(from: SectionPlace, to: SectionPlace) -> Option<Edit> {
    let is_past = to.chapter == from.chapter && to.index > from.index;
    let to = SectionPlace {
        index: to.index - usize::from(is_past),
        ..to
    };
    (to != from).then_some(Edit::MoveSection { from, to })
}

#[cfg(test)]
mod tests {
    use super::super::geometry::{arrange, slots, BoardKind, Measures};
    use super::*;
    use stesura_core::manuscript::OutlineSection;
    use stesura_core::page_kind::{ChapterKind, PageRole};
    use uuid::Uuid;

    /// Two chapters: one with three sections in two rows, one that is one text.
    struct Board {
        outline: Vec<OutlineChapter>,
        slots: Vec<Slot>,
        rects: Vec<Rect>,
    }

    fn chapter(sections: usize) -> OutlineChapter {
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
            opening: "one".to_owned(),
        };
        OutlineChapter {
            id,
            role: PageRole {
                kind: ChapterKind::Chapter,
                number: Some(1),
                is_alone: false,
            },
            title: None,
            words: sections,
            sketch: String::new(),
            opening: "one".to_owned(),
            sections: (0..sections).map(section).collect(),
            parts: sections.max(1),
        }
    }

    fn board() -> Board {
        let outline = vec![chapter(3), chapter(0), chapter(2)];
        let measures = Measures::new(Measures::width_of(3, 1.0), 1.0, BoardKind::Chapters);
        let slots = slots(&[3, 0, 2], measures.columns, BoardKind::Chapters);
        let (rects, _) = arrange(&slots, &[0; 8], measures);
        Board {
            outline,
            slots,
            rects,
        }
    }

    impl Board {
        /// Drops `dragged` at a part of the card at `card`, from its top left.
        fn drop(&self, dragged: Line, card: usize, across: f64, down: f64) -> Option<Edit> {
            let rect = self.rects[card];
            let x = f64::from(rect.x) + across * f64::from(rect.width);
            let y = f64::from(rect.y) + down * f64::from(rect.height);
            let is_section = matches!(dragged, Line::Section(_));
            let hit = hit(&self.slots, &self.rects, is_section, (x, y))?;
            edit(&self.outline, &self.slots, dragged, hit)
        }

        fn at(&self, chapter: usize, index: usize) -> SectionPlace {
            SectionPlace {
                chapter: self.outline[chapter].id,
                index,
            }
        }

        fn id(&self, chapter: usize) -> Uuid {
            self.outline[chapter].id
        }
    }

    #[test]
    fn a_section_goes_before_or_after_the_section_under_the_pointer() {
        let board = board();
        let from = board.at(0, 0);
        let drop = |card, across| board.drop(Line::Section(from), card, across, 0.5);
        let to = |chapter, index| {
            Some(Edit::MoveSection {
                from,
                to: board.at(chapter, index),
            })
        };
        // Cards: 0 is chapter 1, 1 to 3 its sections, 4 is chapter 2.
        assert_eq!(drop(1, 0.2), None, "where it is");
        assert_eq!(drop(1, 0.8), None, "where it is");
        assert_eq!(drop(2, 0.8), to(0, 1));
        assert_eq!(drop(3, 0.2), to(0, 1), "the start of the second row");
        assert_eq!(drop(3, 1.8), to(0, 2), "the space after the last card");
        assert_eq!(drop(6, 0.2), to(2, 0));
        assert_eq!(drop(7, 0.8), to(2, 2));
    }

    #[test]
    fn a_section_stays_after_the_text_that_is_the_own_of_the_chapter() {
        let mut board = board();
        let chapter = &mut board.outline[2];
        chapter.parts = 3;
        for section in &mut chapter.sections {
            section.place.index += 1;
        }
        let from = board.at(0, 0);
        let drop = |card, across| board.drop(Line::Section(from), card, across, 0.5);
        let to = |index| {
            Some(Edit::MoveSection {
                from,
                to: board.at(2, index),
            })
        };
        // Cards: 5 is the chapter, 6 and 7 its sections.
        assert_eq!(drop(6, 0.2), to(1));
        assert_eq!(drop(7, 0.8), to(3));
        assert_eq!(drop(5, 0.5), to(3));
    }

    #[test]
    fn a_section_on_a_chapter_goes_to_its_end() {
        let board = board();
        let from = board.at(0, 0);
        let drop = |card| board.drop(Line::Section(from), card, 0.5, 0.5);
        let end = |chapter, index| {
            Some(Edit::MoveSection {
                from,
                to: board.at(chapter, index),
            })
        };
        assert_eq!(drop(0), end(0, 2));
        // A chapter that is one text becomes the section before it.
        assert_eq!(drop(4), end(1, 1));
        assert_eq!(drop(5), end(2, 2));
    }

    #[test]
    fn a_section_between_chapters_becomes_one() {
        let board = board();
        let section = board.at(2, 1);
        let drop = |card, down| board.drop(Line::Section(section), card, 0.5, down);
        let own = |above| {
            Some(Edit::SectionToOwnChapter {
                section,
                above: board.id(above),
            })
        };
        assert_eq!(drop(3, 1.05), own(0));
        assert_eq!(drop(4, 1.05), own(1));
        assert_eq!(drop(5, 1.5), own(2));
        assert_eq!(drop(0, -0.1), None, "nothing is above the first chapter");
    }

    #[test]
    fn a_chapter_goes_around_or_into_another() {
        let board = board();
        let last = board.id(2);
        let drop = |card, across, down| board.drop(Line::Chapter(last), card, across, down);
        let to = |destination| {
            Some(Edit::MoveChapter {
                chapter: last,
                destination,
            })
        };
        assert_eq!(drop(0, 0.5, 0.1), to(0));
        assert_eq!(drop(1, 0.5, 0.5), to(0), "the upper row of the group");
        assert_eq!(drop(3, 0.5, 0.5), to(1), "the lower row of the group");
        assert_eq!(drop(4, 0.5, 0.9), None, "where it is");
        assert_eq!(drop(5, 0.5, 0.5), None, "into itself");
        assert_eq!(
            drop(4, 0.5, 0.5),
            Some(Edit::ChapterToSection {
                chapter: last,
                into: board.id(1)
            })
        );
        let first = board.id(0);
        assert_eq!(
            board.drop(Line::Chapter(first), 5, 0.5, 0.95),
            Some(Edit::MoveChapter {
                chapter: first,
                destination: 2
            })
        );
    }

    #[test]
    fn the_only_section_of_a_chapter_takes_the_chapter_along() {
        let mut board = board();
        board.outline[1] = chapter(1);
        let only = board.at(1, 0);
        let hit = Hit {
            card: 0,
            edge: Edge::Above,
        };
        assert_eq!(
            edit(&board.outline, &board.slots, Line::Section(only), hit),
            Some(Edit::MoveChapter {
                chapter: only.chapter,
                destination: 0
            })
        );
    }

    #[test]
    fn the_line_touches_no_card_and_one_space_has_one_line() {
        for zoom in [0.5, 1.0, 1.5] {
            let measures = Measures::new(Measures::width_of(4, zoom), zoom, BoardKind::Chapters);
            let slots = slots(&[3, 1], measures.columns, BoardKind::Chapters);
            let (rects, _) = arrange(&slots, &[0; 6], measures);
            let at = |card, edge| line(&rects, Hit { card, edge }, measures);
            for card in 0..rects.len() {
                for edge in [Edge::Before, Edge::After, Edge::Above, Edge::Below] {
                    let line = at(card, edge).unwrap();
                    let apart = |r: &Rect| {
                        line.x + line.width < r.x
                            || r.x + r.width < line.x
                            || line.bottom() < r.y
                            || r.bottom() < line.y
                    };
                    assert!(rects.iter().all(apart), "{card} {edge:?} at {zoom}");
                }
                assert_eq!(at(card, Edge::Into), None);
            }
            let upright = at(1, Edge::After).unwrap();
            assert_eq!(Some(upright), at(2, Edge::Before));
            assert_eq!(upright.height, rects[1].height);
            assert!(upright.width < upright.height);
            let between = at(4, Edge::Above).unwrap();
            assert!(between.width > between.height, "chapters are rows");
        }
    }

    #[test]
    fn an_empty_board_has_no_place() {
        assert_eq!(hit(&[], &[], true, (5.0, 5.0)), None);
    }

    #[test]
    fn a_scene_goes_beside_the_nearest_scene_wherever_it_is_dropped() {
        let measures = Measures::new(Measures::width_of(4, 1.0), 1.0, BoardKind::Scenes);
        let slots = slots(&[6], measures.columns, BoardKind::Scenes);
        let (rects, height) = arrange(&slots, &[0; 6], measures);
        let at = |x: f64, y: f64| hit(&slots, &rects, true, (x, y)).unwrap();
        let place = |card, edge| Hit { card, edge };
        assert_eq!(at(1.0, 1.0), place(0, Edge::Before));
        assert_eq!(at(1.0, -20.0), place(0, Edge::Before));
        let end = f64::from(rects[3].x + rects[3].width) - 1.0;
        assert_eq!(at(end, 90.0), place(3, Edge::After));
        assert_eq!(at(end, f64::from(height) + 200.0), place(5, Edge::After));
    }
}
