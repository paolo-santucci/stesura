//! The pages of a text, and their update after an edit.

use super::line_pages::{check, LayoutError, Line, Pen, PlacedLine};

/// How much of a layout came from the one before it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Reuse {
    /// Lines before the edit, kept as they were.
    pub prefix: usize,
    /// Lines placed again.
    pub placed: usize,
    /// Lines after the edit, moved by whole pages.
    pub suffix: usize,
}

/// The lines of a text, each on its page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pagination {
    body: i32,
    lines: Vec<PlacedLine>,
    reuse: Reuse,
}

impl Pagination {
    /// Places `lines`, which cover a text of `text_len`, on pages whose text area
    /// is `body` high.
    ///
    /// # Errors
    /// [`LayoutError`] when the page has no height, a line does not fit on a page
    /// or the lines do not cover the text exactly.
    pub fn full(lines: &[Line], text_len: usize, body: i32) -> Result<Self, LayoutError> {
        let nothing = Self {
            body,
            lines: Vec::new(),
            reuse: Reuse::default(),
        };
        nothing.reflow(lines, text_len, body)
    }

    /// The layout of `lines` after an edit of the text this one was made from.
    /// It equals [`Pagination::full`] on the same lines.
    ///
    /// # Errors
    /// As [`Pagination::full`].
    pub fn reflow(&self, lines: &[Line], text_len: usize, body: i32) -> Result<Self, LayoutError> {
        check(lines, text_len, body)?;
        // Pages of another height share nothing with these.
        let old: &[PlacedLine] = if self.body == body { &self.lines } else { &[] };
        let prefix = old
            .iter()
            .zip(lines)
            .take_while(|(old, new)| {
                old.source == new.source && (old.height, old.room) == (new.height, new.room)
            })
            .count();
        // The offsets after an edit moved, so the lines there are compared by
        // their length and height.
        let suffix = old[prefix..]
            .iter()
            .rev()
            .zip(lines[prefix..].iter().rev())
            .take_while(|(old, new)| {
                old.source.len() == new.source.len()
                    && (old.height, old.room) == (new.height, new.room)
            })
            .count();
        let suffix_start = lines.len() - suffix;

        let mut placed = Vec::with_capacity(lines.len());
        placed.extend_from_slice(&old[..prefix]);
        let mut pen = placed.last().map_or_else(Pen::default, Pen::after);
        let mut reuse = Reuse {
            prefix,
            ..Reuse::default()
        };
        // Places the lines from the edit on, until one of the unchanged lines
        // falls at the height it had: from there every line keeps its height on
        // the page, and only the page numbers move.
        for (index, line) in lines.iter().enumerate().skip(prefix) {
            pen = pen.with_room_for(line, body);
            if index >= suffix_start {
                let old_tail = &old[old.len() - (lines.len() - index)..];
                if old_tail[0].y == pen.y {
                    placed.extend(old_tail.iter().zip(&lines[index..]).map(|(old, new)| {
                        PlacedLine {
                            source: new.source.clone(),
                            page: pen.page + old.page - old_tail[0].page,
                            y: old.y,
                            height: old.height,
                            room: old.room,
                        }
                    }));
                    reuse.suffix = old_tail.len();
                    break;
                }
            }
            let line = pen.place(line);
            pen = Pen::after(&line);
            placed.push(line);
            reuse.placed += 1;
        }
        Ok(Self {
            body,
            lines: placed,
            reuse,
        })
    }

    /// The layout of `lines` that another engine placed on pages `body` high: the lines
    /// of a screenplay. They are in text order, and no line is on an earlier page than
    /// the one before it.
    #[must_use]
    pub fn placed(lines: Vec<PlacedLine>, body: i32) -> Self {
        let reuse = Reuse {
            placed: lines.len(),
            ..Reuse::default()
        };
        Self { body, lines, reuse }
    }

    /// The lines in text order.
    #[must_use]
    pub fn lines(&self) -> &[PlacedLine] {
        &self.lines
    }

    /// How many pages the text takes: one at least, for an empty text too.
    #[must_use]
    pub fn page_count(&self) -> usize {
        self.lines.last().map_or(1, |line| line.page + 1)
    }

    /// The indexes of the lines on `page`; empty when there is no such page.
    #[must_use]
    pub fn page_lines(&self, page: usize) -> std::ops::Range<usize> {
        let start = self.lines.partition_point(|line| line.page < page);
        let end = self.lines.partition_point(|line| line.page <= page);
        start..end
    }

    /// The index of the line that holds `offset`; an offset where one line ends
    /// and the next starts belongs to the next. `None` when there are no lines.
    #[must_use]
    pub fn line_at(&self, offset: usize) -> Option<usize> {
        self.lines
            .partition_point(|line| line.source.start <= offset)
            .checked_sub(1)
    }

    /// What this layout took from the one before it.
    #[must_use]
    pub fn reuse(&self) -> Reuse {
        self.reuse
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Lines of two scalars each.
    fn lines(heights: &[i32]) -> Vec<Line> {
        let line = |(index, &height): (usize, &i32)| Line::new(2 * index..2 * index + 2, height);
        heights.iter().enumerate().map(line).collect()
    }

    fn full(lines: &[Line], body: i32) -> Pagination {
        let length = lines.last().map_or(0, |line| line.source.end);
        Pagination::full(lines, length, body).unwrap()
    }

    #[test]
    fn a_paragraph_splits_across_pages_and_keeps_every_scalar() {
        let text = "È uno 🌱 due tre";
        let cuts = [0, 6, 12, text.chars().count()];
        let lines: Vec<Line> = cuts
            .windows(2)
            .map(|cut| Line::new(cut[0]..cut[1], 20))
            .collect();
        let layout = full(&lines, 40);
        let pages: Vec<usize> = layout.lines().iter().map(|line| line.page).collect();
        assert_eq!(pages, [0, 0, 1]);
        assert_eq!(layout.lines()[2].y, 0);
        let scalars: Vec<char> = text.chars().collect();
        let shown: String = layout
            .lines()
            .iter()
            .flat_map(|line| &scalars[line.source.clone()])
            .collect();
        assert_eq!(shown, text);
    }

    #[test]
    fn an_empty_last_line_keeps_a_place_for_the_caret() {
        let lines = [Line::new(0..2, 20), Line::new(2..2, 20)];
        let layout = full(&lines, 20);
        assert_eq!(layout.lines()[1].page, 1);
        assert_eq!(layout.line_at(2), Some(1));
    }

    #[test]
    fn pages_and_offsets_find_their_lines() {
        let layout = full(&lines(&[20; 5]), 40);
        assert_eq!(layout.page_count(), 3);
        assert_eq!(layout.page_lines(1), 2..4);
        assert_eq!(layout.page_lines(2), 4..5);
        assert_eq!(layout.page_lines(3), 5..5);
        assert_eq!(layout.line_at(3), Some(1));
        assert_eq!(layout.line_at(4), Some(2));
        assert_eq!(layout.line_at(10), Some(4));
    }

    #[test]
    fn an_empty_text_has_one_page() {
        let layout = full(&[], 40);
        assert_eq!(layout.page_count(), 1);
        assert_eq!(layout.line_at(0), None);
    }

    #[test]
    fn a_line_that_keeps_the_next_ones_goes_to_the_next_page_with_them() {
        let mut input = lines(&[20; 6]);
        input[2].room = 60;
        let layout = full(&input, 70);
        let pages: Vec<usize> = layout.lines().iter().map(|line| line.page).collect();
        assert_eq!(pages, [0, 0, 1, 1, 1, 2]);

        input[2].room = 900;
        assert_eq!(full(&input, 70).lines()[2].page, 1, "a page at most");
    }

    #[test]
    fn an_unchanged_text_places_nothing_again() {
        let input = lines(&[20; 4]);
        let old = full(&input, 40);
        let new = old.reflow(&input, 8, 40).unwrap();
        assert_eq!(new.lines(), old.lines());
        assert_eq!(
            new.reuse(),
            Reuse {
                prefix: 4,
                placed: 0,
                suffix: 0
            }
        );
    }

    #[test]
    fn a_page_of_new_lines_moves_the_rest_by_one_page() {
        let old_lines = lines(&[20; 8]);
        let old = full(&old_lines, 40);
        let mut new_lines = old_lines[..2].to_vec();
        for source in [4..7, 7..10] {
            new_lines.push(Line::new(source, 20));
        }
        new_lines.extend(
            old_lines[2..]
                .iter()
                .map(|line| Line::new(line.source.start + 6..line.source.end + 6, line.height)),
        );
        let new = old.reflow(&new_lines, 22, 40).unwrap();
        assert_eq!(new.lines(), full(&new_lines, 40).lines());
        assert_eq!(
            new.reuse(),
            Reuse {
                prefix: 2,
                placed: 2,
                suffix: 6
            }
        );
        assert_eq!(new.lines()[4].page, 2);
    }

    #[test]
    fn every_change_of_one_line_equals_the_full_layout() {
        let original = lines(&[7, 19, 15, 20, 12, 8, 13, 16, 19, 10]);
        let old = full(&original, 40);
        for index in 0..original.len() {
            for height in 1..=40 {
                let mut changed = original.clone();
                changed[index] = Line::new(changed[index].source.clone(), height);
                let new = old.reflow(&changed, 20, 40).unwrap();
                assert_eq!(new.lines(), full(&changed, 40).lines());
                let reuse = new.reuse();
                assert_eq!(reuse.prefix + reuse.placed + reuse.suffix, changed.len());
            }
            let mut heights: Vec<i32> = original.iter().map(|line| line.height).collect();
            heights.remove(index);
            let removed = lines(&heights);
            let new = old.reflow(&removed, 18, 40).unwrap();
            assert_eq!(new.lines(), full(&removed, 40).lines());
        }
    }

    /// A long run of edits of many shapes, each reflowed from the one before:
    /// an error in one step would show in the next ones (risk R-06).
    #[test]
    fn a_chain_of_edits_equals_the_full_layout_at_every_step() {
        // A small congruential generator: the run is the same every time.
        let mut state = 0x2545_u64;
        let mut next = |bound: usize| {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1);
            usize::try_from(state >> 33).unwrap() % bound
        };
        // Length, height and room.
        type Shape = (usize, i32, i32);
        let mut shape: Vec<Shape> = (0..60).map(|index| (index % 7, 20, 20)).collect();
        let build = |shape: &[Shape]| {
            let mut start = 0;
            let line = |&(length, height, room): &Shape| {
                let source = start..start + length;
                start = source.end;
                Line {
                    source,
                    height,
                    room,
                }
            };
            shape.iter().map(line).collect::<Vec<Line>>()
        };
        let mut layout = full(&build(&shape), 90);
        for _ in 0..2_000 {
            let at = next(shape.len() + 1);
            let removed = next(4).min(shape.len() - at);
            let added: Vec<Shape> = (0..next(4))
                .map(|_| {
                    let height = [20, 20, 30, 45][next(4)];
                    (next(9), height, height + [0, 0, 0, 40][next(4)])
                })
                .collect();
            shape.splice(at..at + removed, added);
            let lines = build(&shape);
            let length = lines.last().map_or(0, |line| line.source.end);
            layout = layout.reflow(&lines, length, 90).unwrap();
            assert_eq!(layout.lines(), full(&lines, 90).lines());
        }
    }

    #[test]
    fn pages_of_another_height_are_laid_out_again() {
        let input = lines(&[20; 3]);
        let new = full(&input, 40).reflow(&input, 6, 20).unwrap();
        assert_eq!(new.reuse().placed, 3);
        assert_eq!(new.lines(), full(&input, 20).lines());
    }

    #[test]
    fn a_refused_edit_leaves_the_layout_as_it_was() {
        let input = lines(&[20; 3]);
        let layout = full(&input, 40);
        assert_eq!(
            layout.reflow(&input[1..], 6, 40),
            Err(LayoutError::Coverage)
        );
        assert_eq!(layout, full(&input, 40));
    }
}
