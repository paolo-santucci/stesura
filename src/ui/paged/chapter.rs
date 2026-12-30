//! The pages of one chapter: its set paragraphs and where their lines fall.

use std::ops::Range;

use gtk::glib;
use stesura_core::layout::{Line, Pagination};
use stesura_core::manuscript::Footnote;
use stesura_core::page_style::{DropCap, ScriptStyle};
use stesura_core::screenplay::layout::{Remark, ScriptPages};

use super::display::{Paragraph, Sketch};
use super::footnotes::Endnotes;
use super::script;
use super::typeset::{pixels, units, Flow, SetParagraph, Typesetter};

/// A place in a chapter: the line, and the page and height it has.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Place {
    /// The page, counted from the first of the chapter.
    pub(super) page: usize,
    /// Left edge from that of the text, in page units.
    pub(super) x: f64,
    /// Top of the line from that of the text.
    pub(super) y: f64,
    /// Height of the line.
    pub(super) height: f64,
}

/// A place for the caret between two characters. Where a word was divided, the end
/// of one line and the start of the next are the same place in the text.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Spot {
    pub(super) offset: usize,
    /// The caret is shown at the end of the line before.
    pub(super) upstream: bool,
}

/// Part of a paragraph on one page.
pub(super) struct Piece<'a> {
    pub(super) set: &'a SetParagraph,
    /// The first character of the paragraph in the chapter.
    pub(super) start: usize,
    /// The lines of the paragraph that are on the page.
    pub(super) lines: Range<usize>,
    /// The top of the layout of the paragraph on the page, in page units: over
    /// the text area when the paragraph began on an earlier page.
    pub(super) origin: f64,
}

impl Piece<'_> {
    /// Top and height of line `line` of the paragraph on the page.
    pub(super) fn line_box(&self, line: usize) -> (f64, f64) {
        let set = &self.set.lines[line];
        (self.origin + pixels(set.top), pixels(set.box_height))
    }
}

/// The set text of a chapter.
pub(super) struct ChapterPages {
    sets: Vec<SetParagraph>,
    /// The first character of each paragraph in the chapter.
    starts: Vec<usize>,
    /// The first line of each paragraph in the chapter.
    first_lines: Vec<usize>,
    pagination: Pagination,
    /// The footnotes after the last line, which can take pages of their own.
    endnotes: Endnotes,
    /// The pages of a screenplay, which the core gives.
    script: Option<ScriptPages>,
}

impl ChapterPages {
    /// Sets `paragraphs` under a head `head` high. The paragraphs that `old` has
    /// too are taken from it, and so are the pages before and after an edit.
    ///
    /// # Errors
    ///
    /// The refusal of the page engine, when a line is higher than a page.
    pub(super) fn new(
        typesetter: &Typesetter,
        paragraphs: Vec<Paragraph>,
        head: i32,
        footnotes: &[Footnote],
        old: Option<Self>,
    ) -> Result<Self, stesura_core::layout::LayoutError> {
        let (old, pagination) = match old {
            Some(old) => (old.sets, Some(old.pagination)),
            None => (Vec::new(), None),
        };
        let same = |(set, paragraph): &(&SetParagraph, &Paragraph)| set.paragraph == **paragraph;
        let before = old.iter().zip(&paragraphs).take_while(same).count();
        let after = old[before..]
            .iter()
            .rev()
            .zip(paragraphs[before..].iter().rev())
            .take_while(same)
            .count();
        let changed = before..paragraphs.len() - after;
        let tail = old.len() - after;
        let mut old = old.into_iter().enumerate();
        let mut kept: Vec<SetParagraph> = Vec::with_capacity(paragraphs.len());
        let mut paragraphs = paragraphs.into_iter().enumerate().peekable();
        // From the first paragraph to the last: one can leave lines beside its initial
        // to the next. An unchanged paragraph that had other lines is set again.
        while let Some((index, paragraph)) = paragraphs.next() {
            let beside = kept.last().and_then(|set| set.left_beside);
            let has_room = paragraph.initial.is_some() || beside.is_some();
            let next = paragraphs.peek().map(|(_, next)| next);
            let flow = Flow {
                beside,
                goes_on: has_room
                    && paragraph.sketch.is_none()
                    && next.is_some_and(Paragraph::stands_beside),
            };
            let was = if changed.contains(&index) {
                None
            } else {
                // Those that were in the place of the changed ones are left out.
                old.find(|(was, _)| *was < before || *was >= tail)
            };
            let was = was.map(|(_, set)| set).filter(|set| set.flow == flow);
            kept.push(was.unwrap_or_else(|| typesetter.set(paragraph, flow)));
        }

        let (mut starts, mut first_lines) = (Vec::new(), Vec::new());
        let (mut lines, mut at) = (Vec::new(), 0);
        // The line with the initial, until those beside it are full.
        let mut opening = None;
        for set in &kept {
            starts.push(at);
            first_lines.push(lines.len());
            let first = lines.len();
            lines.extend(
                set.lines.iter().map(|line| {
                    Line::new(at + line.source.start..at + line.source.end, line.height)
                }),
            );
            if set.initial.is_some() {
                opening = Some(first);
            }
            // The initial is on one page with the lines beside it, which can be of the
            // next paragraphs too.
            if let Some(opening) = opening {
                let beside = &lines[opening..lines.len().min(opening + DropCap::LINES)];
                lines[opening].room = beside.iter().map(|line| line.height).sum();
            }
            if set.left_beside.is_none() {
                opening = None;
            }
            at += set.len();
        }
        if let Some(first) = lines.first_mut() {
            first.height += head;
            first.room += head;
        }
        let body = typesetter.body();
        let pagination = match pagination {
            Some(old) => old.reflow(&lines, at, body)?,
            None => Pagination::full(&lines, at, body)?,
        };
        let last = pagination.page_count() - 1;
        let text_end = pagination.lines().last();
        let text_end = text_end.map_or(0, |line| line.y + line.height);
        let endnotes = Endnotes::new(typesetter, footnotes, last, text_end);
        Ok(Self {
            sets: kept,
            starts,
            first_lines,
            pagination,
            endnotes,
            script: None,
        })
    }

    /// Sets the screenplay `paragraphs` in `style`. The paragraphs that `old` has too are
    /// taken from it.
    pub(super) fn typed(
        typesetter: &Typesetter,
        paragraphs: Vec<Paragraph>,
        style: ScriptStyle,
        old: Option<Self>,
    ) -> Self {
        let script = script::lay_out(&paragraphs, style);
        let height = units(typesetter.line_height());
        let mut kept = old.map(|old| old.sets).unwrap_or_default();
        let same = |(set, paragraph): &(&SetParagraph, &Paragraph)| set.paragraph == **paragraph;
        let before = kept.iter().zip(&paragraphs).take_while(same).count();
        let after = kept[before..]
            .iter()
            .rev()
            .zip(paragraphs[before..].iter().rev())
            .take_while(same)
            .count();
        // The lines of a paragraph depend on nothing around it: only its page moves.
        let mut tail = kept.split_off(kept.len() - after).into_iter();
        kept.truncate(before);
        let changed = before..paragraphs.len() - after;
        let (mut starts, mut first_lines) = (Vec::new(), Vec::new());
        let (mut lines, mut at) = (Vec::new(), 0);
        for (index, paragraph) in paragraphs.into_iter().enumerate() {
            let rows = script::rows_of(script.rows(), index);
            if changed.contains(&index) {
                kept.push(typesetter.set_typed(paragraph, rows));
            } else if index >= changed.end {
                kept.extend(tail.next());
            }
            starts.push(at);
            first_lines.push(lines.len());
            let len = kept[index].display.len();
            let own = rows.iter().map(|row| script::placed(row, at, len, height));
            lines.extend(own);
            at += len + 1;
        }
        Self {
            sets: kept,
            starts,
            first_lines,
            pagination: Pagination::placed(lines, typesetter.body()),
            endnotes: Endnotes::new(typesetter, &[], 0, 0),
            script: Some(script),
        }
    }

    /// The pages of the screenplay, as the core gives them.
    pub(super) fn script(&self) -> Option<&ScriptPages> {
        self.script.as_ref()
    }

    /// The words on `page` that are not in the text of the screenplay.
    pub(super) fn remarks(&self, page: usize) -> impl Iterator<Item = &Remark> {
        let all = self.script.iter().flat_map(ScriptPages::remarks);
        all.filter(move |remark| remark.page == page)
    }

    /// Pages of the chapter, one at least.
    pub(super) fn page_count(&self) -> usize {
        if let Some(script) = &self.script {
            return script.sheet_count();
        }
        self.endnotes
            .end_page()
            .map_or(0, |page| page + 1)
            .max(self.pagination.page_count())
    }

    /// The footnotes after the last line.
    pub(super) fn endnotes(&self) -> &Endnotes {
        &self.endnotes
    }

    /// How many lines the chapter has.
    pub(super) fn line_count(&self) -> usize {
        self.pagination.lines().len()
    }

    /// The line of the caret at character `at` of the chapter.
    pub(super) fn line_at(&self, at: usize) -> usize {
        self.pagination.line_at(at).unwrap_or(0)
    }

    /// The characters of line `line`, with the space or the line break that ends it.
    pub(super) fn line_source(&self, line: usize) -> Range<usize> {
        self.pagination.lines()[line].source.clone()
    }

    /// The page of line `line`.
    pub(super) fn line_page(&self, line: usize) -> usize {
        self.pagination.lines()[line].page
    }

    /// The paragraph of line `line`, and its number in it.
    fn paragraph_of(&self, line: usize) -> (usize, usize) {
        let paragraph = self.first_lines.partition_point(|first| *first <= line) - 1;
        (paragraph, line - self.first_lines[paragraph])
    }

    /// The top of the layout of the paragraph of `line` on the page of that line.
    fn origin(&self, line: usize) -> f64 {
        let (paragraph, own) = self.paragraph_of(line);
        let set = &self.sets[paragraph].lines[own];
        let placed = &self.pagination.lines()[line];
        // The head of the chapter is over the first line too.
        let head = placed.height - set.height;
        pixels(placed.y + head + set.above - set.top)
    }

    /// Where the caret at character `at` of the chapter is: at the start of its
    /// line or, `upstream`, at the end of the line before when that one was broken
    /// there.
    pub(super) fn place(&self, at: usize, upstream: bool) -> Place {
        let mut line = self.line_at(at);
        let upstream = upstream && line > 0 && self.line_source(line).start == at;
        line -= usize::from(upstream);
        let (paragraph, own) = self.paragraph_of(line);
        let set = &self.sets[paragraph];
        Place {
            page: self.line_page(line),
            x: if upstream {
                set.right_edge(own)
            } else {
                set.caret_x(at - self.starts[paragraph])
            },
            y: self.origin(line) + pixels(set.lines[own].top),
            height: pixels(set.lines[own].box_height),
        }
    }

    /// The place for the caret nearest to `x` in line `line`.
    pub(super) fn spot_in(&self, line: usize, x: f64) -> Spot {
        let (paragraph, own) = self.paragraph_of(line);
        let offset = self.starts[paragraph] + self.sets[paragraph].place_at(own, x);
        Spot {
            offset,
            upstream: offset == self.line_source(line).end,
        }
    }

    /// The line of `page` at a point, or the nearest one.
    pub(super) fn line_near(&self, page: usize, x: f64, y: f64) -> usize {
        let lines = self.pagination.page_lines(page);
        if self.script.is_some() {
            // On the title page two lines can be one beside the other.
            let nearest = lines.clone().min_by(|a, b| {
                let (a, b) = (self.away(*a, x, y), self.away(*b, x, y));
                a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1))
            });
            return nearest.unwrap_or_else(|| lines.end.max(1) - 1);
        }
        // The first line that ends under the point.
        let found = lines
            .clone()
            .find(|line| pixels(self.bottom(*line)) > y)
            .unwrap_or(lines.end.max(1) - 1);
        found.min(self.line_count() - 1)
    }

    /// How far line `line` is from a point of its page, down and across.
    fn away(&self, line: usize, x: f64, y: f64) -> (f64, f64) {
        let placed = &self.pagination.lines()[line];
        let (paragraph, own) = self.paragraph_of(line);
        let set = &self.sets[paragraph];
        let left = pixels(set.lines[own].left);
        let outside = |at: f64, from: f64, to: f64| (from - at).max(at - to).max(0.0);
        (
            outside(y, pixels(placed.y), pixels(placed.y + placed.height)),
            outside(x, left, set.right_edge(own)),
        )
    }

    fn bottom(&self, line: usize) -> i32 {
        let placed = &self.pagination.lines()[line];
        placed.y + placed.height
    }

    /// The parts of paragraphs on `page`, from the top.
    pub(super) fn pieces(&self, page: usize) -> Vec<Piece<'_>> {
        let lines = self.pagination.page_lines(page);
        let mut pieces = Vec::new();
        let mut line = lines.start;
        // Goes from paragraph to paragraph until the end of the page.
        while line < lines.end {
            let (paragraph, own) = self.paragraph_of(line);
            let set = &self.sets[paragraph];
            let count = (set.lines.len() - own).min(lines.end - line);
            pieces.push(Piece {
                set,
                start: self.starts[paragraph],
                lines: own..own + count,
                origin: self.origin(line),
            });
            line += count;
        }
        pieces
    }

    /// The sketches of the chapter with their page and their top on it. One that
    /// the words of an input method cover is left out.
    pub(super) fn sketches(&self) -> impl Iterator<Item = (&Sketch, usize, f64)> {
        let sets = self.sets.iter().zip(&self.first_lines);
        sets.filter_map(|(set, first)| {
            let sketch = set.paragraph.sketch.as_ref()?;
            if sketch.is_blank && set.paragraph.preedit.is_some() {
                return None;
            }
            let line = first + set.lines.len() - 1;
            let top = self.origin(line) + pixels(set.lines.last()?.top) + set.sketch_top();
            Some((sketch, self.line_page(line), top))
        })
    }

    /// The number of the footnote whose mark is character `at` of the chapter.
    pub(super) fn numeral_at(&self, at: usize) -> Option<usize> {
        let paragraph = self.starts.partition_point(|start| *start <= at) - 1;
        let own = at - self.starts[paragraph];
        let numerals = &self.sets[paragraph].paragraph.numerals;
        let found = numerals.iter().find(|numeral| numeral.at == own)?;
        Some(found.number)
    }

    /// The placeholder shown at character `at` of the chapter.
    pub(super) fn chip_at(&self, at: usize) -> Option<&super::display::Chip> {
        let paragraph = self.starts.partition_point(|start| *start <= at) - 1;
        let own = at - self.starts[paragraph];
        let chips = &self.sets[paragraph].paragraph.chips;
        chips.iter().find(|chip| chip.at == own)
    }
}

/// Logs that `chapter` could not be set.
pub(super) fn log_refusal(error: stesura_core::layout::LayoutError) {
    glib::g_warning!("stesura", "a chapter could not be set in pages: {error}");
}
