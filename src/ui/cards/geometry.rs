//! Where the cards go, without GTK (ROW-01 to ROW-04).
//!
//! A chapter and its sections are a group. The card of the chapter starts a row
//! at the start edge; the sections go to its right and wrap under the first of
//! them, so the column of the chapter stays empty beside them. No row holds cards
//! of two chapters.

/// Width of a card at zoom 100 % (bible 6.5).
const CARD_WIDTH: f64 = 220.0;
/// Height of a card that needs no more, at zoom 100 %.
const CARD_HEIGHT: f64 = 150.0;
/// Space between the cards of a group, at zoom 100 %.
const GAP: f64 = 12.0;
/// Space between two groups, at zoom 100 %.
const GROUP_GAP: f64 = 30.0;
/// How far a section is set in where only one card fits in a row.
const INDENT: i32 = 24;
/// The zoom of the cards (bible 6.5: 50 % to 150 %).
const ZOOM: std::ops::RangeInclusive<f64> = 0.5..=1.5;

/// The zoom of the cards for a zoom of the page, which goes further.
pub(super) fn card_zoom(zoom: f64) -> f64 {
    zoom.clamp(*ZOOM.start(), *ZOOM.end())
}

/// The measures of the cards in a board of one width.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Measures {
    pub(super) columns: usize,
    width: i32,
    pub(super) min_height: i32,
    gap: i32,
    pub(super) group_gap: i32,
}

/// Where a card is among the others.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Slot {
    /// The chapter, by its place in the book.
    pub(super) group: usize,
    /// `None` for the card of the chapter itself.
    pub(super) section: Option<usize>,
    /// Counted through the whole board.
    pub(super) row: usize,
    pub(super) column: usize,
}

/// Where a card is on the board, in pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Rect {
    pub(super) x: i32,
    pub(super) y: i32,
    pub(super) width: i32,
    pub(super) height: i32,
}

impl Rect {
    pub(super) fn bottom(self) -> i32 {
        self.y + self.height
    }

    pub(super) fn holds(self, x: f64, y: f64) -> bool {
        let (left, top) = (f64::from(self.x), f64::from(self.y));
        x >= left
            && x < left + f64::from(self.width)
            && y >= top
            && y < top + f64::from(self.height)
    }
}

impl Measures {
    /// As many cards in a row as fit in `available` pixels, one at least. A board
    /// narrower than a card has narrower cards, so nothing scrolls sideways.
    pub(super) fn new(available: i32, zoom: f64) -> Self {
        let scaled = |length: f64| (length * card_zoom(zoom)).round() as i32;
        let (width, gap) = (scaled(CARD_WIDTH), scaled(GAP));
        let columns = usize::try_from((available + gap) / (width + gap)).unwrap_or(0);
        Self {
            columns: columns.max(1),
            width: width.min(available.max(1)),
            min_height: scaled(CARD_HEIGHT),
            gap,
            group_gap: scaled(GROUP_GAP),
        }
    }

    /// The width that `columns` cards need.
    pub(super) fn width_of(columns: i32, zoom: f64) -> i32 {
        let one = Self::new(i32::MAX / 2, zoom);
        columns * (one.width + one.gap) - one.gap
    }

    fn left(self, slot: Slot) -> i32 {
        if self.columns == 1 {
            return if slot.section.is_some() {
                INDENT.min(self.width / 4)
            } else {
                0
            };
        }
        // A few columns: no board is wide enough to overflow.
        i32::try_from(slot.column).unwrap_or(0) * (self.width + self.gap)
    }

    /// The width of the card in `slot`.
    pub(super) fn width_in(self, slot: Slot) -> i32 {
        if self.columns == 1 {
            return self.width - self.left(slot);
        }
        self.width
    }
}

/// The place of every card, for chapters with these numbers of sections: the
/// card of a chapter, then those of its sections.
pub(super) fn slots(sections: &[usize], columns: usize) -> Vec<Slot> {
    let beside = columns.saturating_sub(1);
    let mut slots = Vec::with_capacity(sections.len() + sections.iter().sum::<usize>());
    let mut row = 0;
    for (group, count) in sections.iter().enumerate() {
        slots.push(Slot {
            group,
            section: None,
            row,
            column: 0,
        });
        for section in 0..*count {
            // One column holds the sections under the chapter.
            let (down, column) = match beside {
                0 => (section + 1, 0),
                _ => (section / beside, section % beside + 1),
            };
            slots.push(Slot {
                group,
                section: Some(section),
                row: row + down,
                column,
            });
        }
        row += match beside {
            0 => count + 1,
            _ => count.div_ceil(beside).max(1),
        };
    }
    slots
}

/// The rectangle of every card and the height of the board. The cards of a row
/// are as high as the one of them that needs most, `heights` in slot order.
pub(super) fn arrange(slots: &[Slot], heights: &[i32], measures: Measures) -> (Vec<Rect>, i32) {
    let rows = slots.iter().map(|slot| slot.row + 1).max().unwrap_or(0);
    let mut row_heights = vec![measures.min_height; rows];
    let mut groups = vec![0; rows];
    for (slot, height) in slots.iter().zip(heights) {
        row_heights[slot.row] = row_heights[slot.row].max(*height);
        groups[slot.row] = slot.group;
    }
    let mut tops = Vec::with_capacity(rows);
    let mut y = 0;
    // Each row starts under the one before, further down when its group is new.
    for row in 0..rows {
        if row > 0 {
            let is_new = groups[row] != groups[row - 1];
            y += if is_new {
                measures.group_gap
            } else {
                measures.gap
            };
        }
        tops.push(y);
        y += row_heights[row];
    }
    let rect = |slot: &Slot| Rect {
        x: measures.left(*slot),
        y: tops[slot.row],
        width: measures.width_in(*slot),
        height: row_heights[slot.row],
    };
    (slots.iter().map(rect).collect(), y)
}

/// The card above or below the one at `from`: in the next row, the one that is
/// nearest in its column.
pub(super) fn neighbour(slots: &[Slot], from: usize, up: bool) -> Option<usize> {
    let own = slots.get(from)?;
    let row = if up {
        own.row.checked_sub(1)?
    } else {
        own.row + 1
    };
    let in_row = slots.iter().enumerate().filter(|(_, slot)| slot.row == row);
    in_row
        .min_by_key(|(_, slot)| slot.column.abs_diff(own.column))
        .map(|(index, _)| index)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Chapters with no section, one and twenty (ROW-03, E2E-02).
    const BOOK: [usize; 3] = [0, 1, 20];

    #[test]
    fn a_chapter_starts_its_own_row_at_the_start_edge_for_every_width() {
        for columns in [1, 2, 4, 8] {
            let slots = slots(&BOOK, columns);
            assert_eq!(slots.len(), 24);
            for slot in &slots {
                let first = slots.iter().find(|other| other.row == slot.row).unwrap();
                assert_eq!(first.group, slot.group, "a row holds one group");
                assert!(slot.column < columns);
                if slot.section.is_none() {
                    assert_eq!(slot.column, 0);
                    assert_eq!(first, slot, "the chapter opens the row");
                } else if columns > 1 {
                    assert!(slot.column > 0, "the column of the chapter stays empty");
                }
            }
            for pair in slots.windows(2) {
                assert!((pair[0].row, pair[0].column) < (pair[1].row, pair[1].column));
            }
        }
    }

    #[test]
    fn a_long_group_wraps_and_the_next_one_starts_after_its_last_row() {
        let rows = |columns| {
            let all = slots(&[20, 0], columns);
            all.last().unwrap().row
        };
        // Twenty sections in rows of columns - 1, or under the chapter.
        assert_eq!([rows(1), rows(2), rows(4), rows(8)], [21, 20, 7, 3]);
    }

    #[test]
    fn as_many_cards_fit_as_the_width_and_the_zoom_allow() {
        let columns = |width, zoom| Measures::new(width, zoom).columns;
        assert_eq!(columns(Measures::width_of(4, 1.0), 1.0), 4);
        assert_eq!(columns(Measures::width_of(4, 1.0) - 1, 1.0), 3);
        assert_eq!(columns(920, 1.0), 4);
        assert_eq!(columns(920, 1.5), 2);
        assert_eq!(columns(920, 0.5), 7);
        assert_eq!(columns(920, 2.0), columns(920, 1.5));
        assert_eq!(columns(0, 1.0), 1);
    }

    #[test]
    fn no_card_is_wider_than_a_narrow_board() {
        let measures = Measures::new(150, 1.0);
        let slots = slots(&[1], measures.columns);
        let (rects, _) = arrange(&slots, &[0, 0], measures);
        assert!(rects.iter().all(|rect| rect.x + rect.width <= 150));
        assert!(rects[1].x > rects[0].x, "a section is set in");
    }

    #[test]
    fn cards_never_overlap_and_a_row_is_as_high_as_its_highest_card() {
        for columns in [1, 2, 4, 8] {
            let measures = Measures::new(Measures::width_of(columns, 1.0), 1.0);
            let slots = slots(&BOOK, measures.columns);
            let mut heights = vec![100; slots.len()];
            heights[2] = 400;
            let (rects, height) = arrange(&slots, &heights, measures);
            assert_eq!(rects[2].height, 400);
            assert_eq!(rects[0].height, measures.min_height);
            assert_eq!(rects.iter().map(|r| r.bottom()).max(), Some(height));
            for (index, one) in rects.iter().enumerate() {
                for other in &rects[index + 1..] {
                    let apart = one.x + one.width <= other.x
                        || other.x + other.width <= one.x
                        || one.bottom() <= other.y;
                    assert!(apart, "{one:?} {other:?}");
                }
            }
        }
    }

    #[test]
    fn up_and_down_go_to_the_nearest_card_of_the_next_row() {
        // 0 | 1 2 3 / . | 4 / 5 | 6
        let slots = slots(&[4, 1], 4);
        assert_eq!(neighbour(&slots, 3, false), Some(4));
        assert_eq!(neighbour(&slots, 0, false), Some(4));
        assert_eq!(neighbour(&slots, 4, false), Some(6));
        assert_eq!(neighbour(&slots, 5, true), Some(4));
        assert_eq!(neighbour(&slots, 0, true), None);
        assert_eq!(neighbour(&slots, 6, false), None);
    }
}
