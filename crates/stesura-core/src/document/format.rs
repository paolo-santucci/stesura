//! Chapter-document operations behind formatting: marks and block looks (M6D-11).
//!
//! Every operation reads a chapter and returns a new one; the chapter it was
//! called on is never changed, so a refusal leaves nothing behind. None of them
//! changes the visible text: a mark adds no scalar, and a stanza keeps the line
//! feed that separated two paragraphs as the line feed between two lines. The
//! offsets of a range are Unicode scalars of the chapter's visible text.
//!
//! A block that an operation rebuilds goes through the codec (see
//! [`kind_block`] and [`canonical_block`]), so what comes back is what parsing
//! its serialisation gives: a shape the codec cannot spell, such as a mark that
//! would cross a span the codec reads differently, is refused as
//! [`Error::ProtectedContent`].
//!
//! # Nesting of marks
//!
//! Marks are rebuilt from the set each scalar carries. Inside a span the runs
//! are maximal; the longest run becomes the outer node and the others nest in
//! it, a tie going to Strong, then Emphasis, Underline, Strike. That is the
//! order the model needs: an equal Strong and Emphasis give Strong around
//! Emphasis. A span always stays the outermost wrapper of its text, so a run of
//! one mark that crosses a span boundary becomes one node on each side of it.

use super::edit::{block_len, flatten, kind_block, Atom, BlockKind, Enclosing, Item, Wrapper};
use super::model::{
    Alignment, Block, Body, ChapterDocument, Inline, LineEnding, LitrpgBox, Mark, Paragraph,
    ParagraphStyle, Verse,
};
use crate::markdown::canonical_block;
use crate::{Error, Result};
use std::ops::Range;

/// The marks from the outermost to the innermost when their runs are equally long.
const NESTING_ORDER: [Mark; 4] = [Mark::Strong, Mark::Emphasis, Mark::Underline, Mark::Strike];

/// A chapter after a format edit and the range of its text that was restyled.
type Restyled = (ChapterDocument, Range<usize>);

impl ChapterDocument {
    /// Whether switching `mark` on over `range` has anything to do: `Some(true)`
    /// when a typed scalar of the range lacks the mark, `Some(false)` when every
    /// one has it, `None` when the range holds no typed scalar.
    ///
    /// Spaces and tabs at the edge of each line of the range do not count: a mark
    /// never starts or ends on them (see [`Paragraph::new`]), so counting them
    /// would make a toggle that includes one impossible to switch off.
    ///
    /// # Errors
    ///
    /// - [`Error::InvalidLocation`]: the range is reversed or ends past the text.
    /// - [`Error::ProtectedContent`]: the range touches an unknown inline or block.
    pub(crate) fn mark_state(&self, range: Range<usize>, mark: Mark) -> Result<Option<bool>> {
        let mut seen = false;
        let mut lacking = false;
        for part in marked_parts(self.body(), &range)? {
            for &index in &part.reached {
                let item = &part.items[index];
                if matches!(item.atom, Atom::Char(_)) {
                    seen = true;
                    lacking |= !has_mark(item, mark);
                }
            }
        }
        Ok(seen.then_some(lacking))
    }

    /// The chapter with `mark` switched `on` or off over `range`, and the range
    /// restyled; `None` when the chapter would come out equal.
    ///
    /// Only blocks the range reaches are rebuilt. Atomic inlines between typed
    /// scalars take the mark with them; the edge spaces of each line do not (see
    /// [`ChapterDocument::mark_state`]). Removing a mark from the middle of a run
    /// can leave a space at the edge of what stays; that space loses the mark too.
    ///
    /// # Errors
    ///
    /// As [`ChapterDocument::mark_state`], and [`Error::ProtectedContent`] for a
    /// block the codec has no spelling of with the new marks.
    pub(crate) fn with_mark(
        &self,
        range: Range<usize>,
        mark: Mark,
        on: bool,
    ) -> Result<Option<Restyled>> {
        let mut blocks = self.body().blocks().to_vec();
        for part in marked_parts(self.body(), &range)? {
            let Some(items) = remarked(part.items, &part.reached, mark, on) else {
                continue;
            };
            blocks[part.block] = kind_block(part.kind, items)?;
        }
        self.finished(blocks, range)
    }

    /// The chapter with every paragraph `range` touches set to `style`, and every
    /// line of a stanza or a LitRPG box it touches turned into a paragraph of that style; the range
    /// restyled is the extent of the touched blocks. `None` when nothing changes.
    ///
    /// A stanza or a box the range touches only in part splits around the new
    /// paragraphs: the lines before and after stay stanzas or boxes of their own.
    ///
    /// # Errors
    ///
    /// - [`Error::InvalidLocation`]: the range is reversed or ends past the text.
    /// - [`Error::ProtectedContent`]: a touched block is, or holds, an unknown node.
    pub(crate) fn with_paragraph_style(
        &self,
        range: Range<usize>,
        style: ParagraphStyle,
    ) -> Result<Option<Restyled>> {
        let blocks = self.body().blocks();
        let extents = extents(blocks, &range)?;
        let mut next = Vec::with_capacity(blocks.len());
        let mut touched_extent: Option<Range<usize>> = None;
        for (block, extent) in blocks.iter().zip(&extents) {
            if !touches(extent, &range) {
                next.push(block.clone());
                continue;
            }
            match block {
                Block::Paragraph(paragraph) => {
                    if holds_unknown(paragraph.content()) {
                        return Err(Error::ProtectedContent);
                    }
                    next.push(paragraph_of(style, paragraph.content().to_vec())?);
                }
                Block::Verse(verse) => next.extend(unstanza(verse, extent.start, &range, style)?),
                Block::Litrpg(boxed) => {
                    let parts = parted(boxed, extent.start, &range)?;
                    next.extend(parts.before.map(Block::Litrpg));
                    for line in parts.touched {
                        next.push(paragraph_of(style, line)?);
                    }
                    next.extend(parts.after.map(Block::Litrpg));
                }
                Block::SectionBreak(_) => {
                    next.push(block.clone());
                    continue;
                }
                Block::Unknown(_) => return Err(Error::ProtectedContent),
            }
            touched_extent = Some(joined(touched_extent, extent));
        }
        match touched_extent {
            Some(restyled) => self.finished(next, restyled),
            None => Ok(None),
        }
    }

    /// The chapter with every paragraph `range` touches set to stand as `alignment`, or
    /// as the book when it is `None`; the range restyled is the extent of those
    /// paragraphs. `None` when nothing changes.
    ///
    /// Stanzas, LitRPG boxes and scene breaks have no alignment and stay as they are. A
    /// flush paragraph gives up being flush for an alignment, and keeps it for `None`.
    ///
    /// # Errors
    ///
    /// As [`ChapterDocument::with_paragraph_style`].
    pub(crate) fn with_alignment(
        &self,
        range: Range<usize>,
        alignment: Option<Alignment>,
    ) -> Result<Option<Restyled>> {
        let mut blocks = self.body().blocks().to_vec();
        let extents = extents(&blocks, &range)?;
        let mut touched_extent: Option<Range<usize>> = None;
        for (block, extent) in blocks.iter_mut().zip(&extents) {
            let paragraph = match block {
                Block::Paragraph(paragraph) if touches(extent, &range) => paragraph,
                _ => continue,
            };
            if holds_unknown(paragraph.content()) {
                return Err(Error::ProtectedContent);
            }
            let style = match (alignment, paragraph.style()) {
                // The element of a paragraph of a screenplay says where it stands.
                (_, kept @ ParagraphStyle::Script(_)) => kept,
                (Some(own), _) => ParagraphStyle::Aligned(own),
                (None, ParagraphStyle::Aligned(_)) => ParagraphStyle::Body,
                (None, kept) => kept,
            };
            *block = paragraph_of(style, paragraph.content().to_vec())?;
            touched_extent = Some(joined(touched_extent, extent));
        }
        match touched_extent {
            Some(restyled) => self.finished(blocks, restyled),
            None => Ok(None),
        }
    }

    /// The chapter with the paragraphs and stanzas `range` touches joined into one
    /// stanza, one line per paragraph and per touched line of a LitRPG box, and the
    /// lines of a touched stanza kept; the
    /// range restyled is the extent of the touched blocks. `None` when the chapter
    /// would come out equal.
    ///
    /// A touched section break ends the run: the text blocks on each side of it
    /// become a stanza each, because a stanza never spans a break.
    ///
    /// # Errors
    ///
    /// - [`Error::InvalidLocation`]: the range is reversed or ends past the text.
    /// - [`Error::ProtectedContent`]: a touched block is, or holds, an unknown
    ///   node; a touched paragraph is empty or starts with a space or a tab (a
    ///   stanza line is never empty and never starts with a space, MR-03).
    pub(crate) fn with_stanza(&self, range: Range<usize>) -> Result<Option<Restyled>> {
        let blocks = self.body().blocks();
        let extents = extents(blocks, &range)?;
        let mut next = Vec::with_capacity(blocks.len());
        let mut lines: Vec<Vec<Inline>> = Vec::new();
        let mut touched_extent: Option<Range<usize>> = None;
        for (block, extent) in blocks.iter().zip(&extents) {
            let touched = touches(extent, &range);
            match block {
                Block::Unknown(_) if touched => return Err(Error::ProtectedContent),
                Block::Paragraph(paragraph) if touched => {
                    if holds_unknown(paragraph.content()) {
                        return Err(Error::ProtectedContent);
                    }
                    lines.push(paragraph.content().to_vec());
                }
                Block::Verse(verse) if touched => {
                    if verse.lines().iter().any(|line| holds_unknown(line)) {
                        return Err(Error::ProtectedContent);
                    }
                    lines.extend(verse.lines().iter().cloned());
                }
                Block::Litrpg(boxed) if touched => {
                    let parts = parted(boxed, extent.start, &range)?;
                    // Only the first or the last line touched can stand inside a box.
                    if let Some(before) = parts.before {
                        close_stanza(&mut next, &mut lines)?;
                        next.push(Block::Litrpg(before));
                    }
                    lines.extend(parts.touched);
                    if let Some(after) = parts.after {
                        close_stanza(&mut next, &mut lines)?;
                        next.push(Block::Litrpg(after));
                    }
                }
                _ => {
                    close_stanza(&mut next, &mut lines)?;
                    next.push(block.clone());
                    continue;
                }
            }
            touched_extent = Some(joined(touched_extent, extent));
        }
        close_stanza(&mut next, &mut lines)?;
        match touched_extent {
            Some(restyled) => self.finished(next, restyled),
            None => Ok(None),
        }
    }

    /// The chapter with the paragraphs and the lines of stanzas `range` touches joined
    /// into one LitRPG box, one line each; a touched box takes them in. The range
    /// restyled is the extent of the touched blocks. `None` when the chapter would come
    /// out equal.
    ///
    /// The text of a box is literal, so the marks of the touched text are dropped. A
    /// touched section break ends the run, as for [`ChapterDocument::with_stanza`].
    ///
    /// # Errors
    ///
    /// - [`Error::InvalidLocation`]: the range is reversed or ends past the text.
    /// - [`Error::ProtectedContent`]: a touched block holds something that is not text,
    ///   such as a placeholder or a footnote.
    pub(crate) fn with_box(&self, range: Range<usize>) -> Result<Option<Restyled>> {
        let blocks = self.body().blocks();
        let extents = extents(blocks, &range)?;
        let mut next = Vec::with_capacity(blocks.len());
        let mut lines: Vec<String> = Vec::new();
        let mut touched_extent: Option<Range<usize>> = None;
        for (block, extent) in blocks.iter().zip(&extents) {
            let is_break = matches!(block, Block::SectionBreak(_));
            if is_break || !touches(extent, &range) {
                close_box(&mut next, &mut lines)?;
                next.push(block.clone());
                continue;
            }
            match block {
                Block::Paragraph(paragraph) => lines.push(literal(paragraph.content())?),
                Block::Litrpg(boxed) => lines.push(boxed.text().to_owned()),
                Block::Verse(verse) => {
                    let mut kept = Vec::new();
                    // The touched lines are neighbours, so the kept ones stand before
                    // or after all of them.
                    for (line, line_extent) in
                        verse.lines().iter().zip(line_extents(verse, extent.start))
                    {
                        if touches(&line_extent, &range) {
                            close_stanza(&mut next, &mut kept)?;
                            lines.push(literal(line)?);
                        } else {
                            close_box(&mut next, &mut lines)?;
                            kept.push(line.clone());
                        }
                    }
                    close_stanza(&mut next, &mut kept)?;
                }
                Block::SectionBreak(_) | Block::Unknown(_) => return Err(Error::ProtectedContent),
            }
            touched_extent = Some(joined(touched_extent, extent));
        }
        close_box(&mut next, &mut lines)?;
        match touched_extent {
            Some(restyled) => self.finished(next, restyled),
            None => Ok(None),
        }
    }

    /// This chapter with `blocks` as its body, or `None` when that is no change.
    /// A final empty body paragraph forbids the final newline, so the ending
    /// follows the last block as an edit does.
    fn finished(&self, blocks: Vec<Block>, restyled: Range<usize>) -> Result<Option<Restyled>> {
        let ends_in_empty_body_paragraph = matches!(
            blocks.last(),
            Some(Block::Paragraph(paragraph))
                if paragraph.style() == ParagraphStyle::Body && paragraph.content().is_empty()
        );
        let ending = if ends_in_empty_body_paragraph {
            LineEnding::None
        } else {
            self.body().ending()
        };
        let body = Body::new(self.body().first_section(), blocks, ending)?;
        let document = self.with_body(body)?;
        Ok((document != *self).then_some((document, restyled)))
    }
}

/// A text block a mark edit reaches, flattened to one item per scalar.
struct MarkedPart {
    /// Index of the block in the body.
    block: usize,
    kind: BlockKind,
    items: Vec<Item>,
    /// Indices into `items` of the scalars the mark applies to.
    reached: Vec<usize>,
}

/// The text blocks `range` overlaps, with the items it reaches in each.
///
/// A range that only touches the edge of a block, or the separator after it,
/// does not overlap it. An unknown node anywhere in the range, whole or in part,
/// refuses the range.
fn marked_parts(body: &Body, range: &Range<usize>) -> Result<Vec<MarkedPart>> {
    let extents = extents(body.blocks(), range)?;
    let mut parts = Vec::new();
    for (index, (block, extent)) in body.blocks().iter().zip(&extents).enumerate() {
        if extent.end <= range.start || range.end <= extent.start {
            continue;
        }
        let Some((kind, items)) = flattened(block)? else {
            continue;
        };
        let inside =
            range.start.max(extent.start) - extent.start..range.end.min(extent.end) - extent.start;
        let reached = reached_items(&items, &inside)?;
        parts.push(MarkedPart {
            block: index,
            kind,
            items,
            reached,
        });
    }
    Ok(parts)
}

/// The block as items, or `None` for one that takes no mark: a section break holds no
/// text, and that of a LitRPG box is literal.
///
/// # Errors
///
/// [`Error::ProtectedContent`]: an unknown block.
fn flattened(block: &Block) -> Result<Option<(BlockKind, Vec<Item>)>> {
    let mut items = Vec::new();
    match block {
        Block::Paragraph(paragraph) => {
            flatten(paragraph.content(), &mut Vec::new(), &mut items);
            Ok(Some((BlockKind::Paragraph(paragraph.style()), items)))
        }
        Block::Verse(verse) => {
            for (index, line) in verse.lines().iter().enumerate() {
                if index > 0 {
                    // The line feed carries no mark, so a mark never spans a line.
                    items.push(Item {
                        marks: Vec::new(),
                        atom: Atom::Char('\n'),
                    });
                }
                flatten(line, &mut Vec::new(), &mut items);
            }
            Ok(Some((BlockKind::Verse, items)))
        }
        Block::Litrpg(_) | Block::SectionBreak(_) => Ok(None),
        Block::Unknown(_) => Err(Error::ProtectedContent),
    }
}

/// Indices of the items that lie in `inside` (offsets inside the block), minus
/// the spaces and tabs at the edges of each line.
///
/// # Errors
///
/// [`Error::ProtectedContent`]: an unknown inline overlaps `inside`, whether it
/// is covered, or the range starts or ends in it.
fn reached_items(items: &[Item], inside: &Range<usize>) -> Result<Vec<usize>> {
    let mut position = 0;
    let mut reached = Vec::new();
    for (index, item) in items.iter().enumerate() {
        let item_range = position..position + item_width(item);
        position = item_range.end;
        if item_range.end <= inside.start || inside.end <= item_range.start {
            continue;
        }
        if matches!(item.atom, Atom::Unknown(_)) {
            return Err(Error::ProtectedContent);
        }
        reached.push(index);
    }
    let mut kept = Vec::with_capacity(reached.len());
    // A line feed splits the reached items into the lines of a stanza; a
    // paragraph is one line.
    for line in reached.split(|&index| matches!(items[index].atom, Atom::Char('\n'))) {
        let leading = line
            .iter()
            .take_while(|&&index| is_blank(&items[index]))
            .count();
        let trailing = line[leading..]
            .iter()
            .rev()
            .take_while(|&&index| is_blank(&items[index]))
            .count();
        kept.extend_from_slice(&line[leading..line.len() - trailing]);
    }
    Ok(kept)
}

/// The items with `mark` switched on or off at `reached`, rebuilt with canonical
/// nesting; `None` when no scalar ends up with a different set of marks.
fn remarked(items: Vec<Item>, reached: &[usize], mark: Mark, on: bool) -> Option<Vec<Item>> {
    let original = mark_sets(&items);
    let mut sets = original.clone();
    for &index in reached {
        if on {
            sets[index] |= mark_bit(mark);
        } else {
            sets[index] &= !mark_bit(mark);
        }
    }
    for segment in span_segments(&items) {
        trim_blank_edges(&items[segment.clone()], &mut sets[segment]);
    }
    (sets != original).then(|| nested(items, sets))
}

/// The items with the nesting of their marks rebuilt from the set each one
/// carries, so runs of one mark that came from two places become one node. A
/// passage put back in the middle of an italic run needs it, because the model
/// refuses two neighbouring runs of one mark.
pub(super) fn renested(items: Vec<Item>) -> Vec<Item> {
    let sets = mark_sets(&items);
    nested(items, sets)
}

/// The items with canonical nesting, and no mark on the spaces at the edges of its runs.
pub(super) fn trimmed_and_nested(items: Vec<Item>) -> Vec<Item> {
    let mut sets = mark_sets(&items);
    for segment in span_segments(&items) {
        trim_blank_edges(&items[segment.clone()], &mut sets[segment]);
    }
    nested(items, sets)
}

/// The set of marks each item carries, whatever their nesting.
fn mark_sets(items: &[Item]) -> Vec<u8> {
    items
        .iter()
        .map(|item| {
            item.marks
                .iter()
                .fold(0, |set, enclosing| match &enclosing.wrapper {
                    Wrapper::Mark(mark) => set | mark_bit(*mark),
                    Wrapper::Span(_) => set,
                })
        })
        .collect()
}

/// The span enclosing an item, if any; an item is never in two.
fn span_of(item: &Item) -> Option<&Enclosing> {
    item.marks
        .iter()
        .find(|enclosing| matches!(enclosing.wrapper, Wrapper::Span(_)))
}

/// The items with canonical nesting of the marks in `sets`. A run of one mark
/// never crosses a span boundary: the span stays outermost.
fn nested(mut items: Vec<Item>, mut sets: Vec<u8>) -> Vec<Item> {
    let mut stacks: Vec<Vec<Enclosing>> = vec![Vec::new(); items.len()];
    let mut next_node = 0;
    for segment in span_segments(&items) {
        nest(
            &mut sets[segment.clone()],
            &mut stacks[segment],
            &mut next_node,
        );
    }
    for (item, stack) in items.iter_mut().zip(stacks) {
        item.marks = span_of(item).cloned().into_iter().chain(stack).collect();
    }
    items
}

/// Maximal ranges of consecutive items that share one span, or none.
fn span_segments(items: &[Item]) -> Vec<Range<usize>> {
    let node = |index: usize| span_of(&items[index]).map(|span| span.node);
    let mut segments = Vec::new();
    let mut start = 0;
    for index in 1..=items.len() {
        if index == items.len() || node(index) != node(start) {
            segments.push(start..index);
            start = index;
        }
    }
    segments
}

/// Takes each mark off the spaces and tabs at the edges of its runs, because a
/// mark never starts or ends on one. `items` and `sets` are one segment.
fn trim_blank_edges(items: &[Item], sets: &mut [u8]) {
    for mark in NESTING_ORDER {
        let bit = mark_bit(mark);
        let mut index = 0;
        while index < sets.len() {
            if sets[index] & bit == 0 {
                index += 1;
                continue;
            }
            // The run of this mark is start..index once the scan below stops.
            let start = index;
            while index < sets.len() && sets[index] & bit != 0 {
                index += 1;
            }
            let mut low = start;
            while low < index && is_blank(&items[low]) {
                sets[low] &= !bit;
                low += 1;
            }
            let mut high = index;
            while high > low && is_blank(&items[high - 1]) {
                sets[high - 1] &= !bit;
                high -= 1;
            }
        }
    }
}

/// Turns the mark sets of one segment into stacks of nodes, outermost first.
///
/// Each step takes the longest run of any mark in a range (a tie goes to the
/// earlier mark in [`NESTING_ORDER`], then to the leftmost run), makes it the
/// outer node of its scalars and continues inside it and on both sides. Every
/// step removes a run from the sets, so it ends; ranges wait in a list instead
/// of the call stack, because a paragraph can hold thousands of runs.
fn nest(sets: &mut [u8], stacks: &mut [Vec<Enclosing>], next_node: &mut usize) {
    let mut pending = Vec::new();
    pending.push(0..sets.len());
    while let Some(range) = pending.pop() {
        let Some((rank, run)) = longest_run(&sets[range.clone()]) else {
            continue;
        };
        let run = range.start + run.start..range.start + run.end;
        let mark = NESTING_ORDER[rank];
        for index in run.clone() {
            sets[index] &= !mark_bit(mark);
            stacks[index].push(Enclosing {
                wrapper: Wrapper::Mark(mark),
                node: *next_node,
            });
        }
        *next_node += 1;
        pending.push(range.start..run.start);
        pending.push(run.clone());
        pending.push(run.end..range.end);
    }
}

/// The rank in [`NESTING_ORDER`] and the range of the longest run of one mark.
fn longest_run(sets: &[u8]) -> Option<(usize, Range<usize>)> {
    let mut best: Option<(usize, Range<usize>)> = None;
    for (rank, mark) in NESTING_ORDER.iter().enumerate() {
        let bit = mark_bit(*mark);
        let mut index = 0;
        while index < sets.len() {
            if sets[index] & bit == 0 {
                index += 1;
                continue;
            }
            let start = index;
            while index < sets.len() && sets[index] & bit != 0 {
                index += 1;
            }
            let longer = match &best {
                Some((_, run)) => index - start > run.len(),
                None => true,
            };
            if longer {
                best = Some((rank, start..index));
            }
        }
    }
    best
}

fn mark_bit(mark: Mark) -> u8 {
    match mark {
        Mark::Strong => 1,
        Mark::Emphasis => 2,
        Mark::Underline => 4,
        Mark::Strike => 8,
    }
}

fn has_mark(item: &Item, mark: Mark) -> bool {
    item.marks
        .iter()
        .any(|enclosing| enclosing.wrapper == Wrapper::Mark(mark))
}

fn is_blank(item: &Item) -> bool {
    matches!(item.atom, Atom::Char(' ' | '\t'))
}

/// Width in scalars of the visible text.
fn item_width(item: &Item) -> usize {
    match &item.atom {
        Atom::Unknown(unknown) => unknown.raw().chars().count(),
        Atom::Char(_) | Atom::Placeholder { .. } | Atom::Anchor(_) | Atom::Footnote(_) => 1,
    }
}

/// The scalars of each block in the chapter text, separators excluded, after
/// checking `range` against the length of the text.
///
/// # Errors
///
/// [`Error::InvalidLocation`]: the range is reversed or ends past the text.
fn extents(blocks: &[Block], range: &Range<usize>) -> Result<Vec<Range<usize>>> {
    let mut extents = Vec::with_capacity(blocks.len());
    let mut start = 0;
    for block in blocks {
        let end = start + block_len(block);
        extents.push(start..end);
        // The separator between two blocks is one scalar.
        start = end + 1;
    }
    let len = extents.last().map_or(0, |extent| extent.end);
    if range.start > range.end || range.end > len {
        return Err(Error::InvalidLocation);
    }
    Ok(extents)
}

fn inlines_width(content: &[Inline]) -> usize {
    content
        .iter()
        .map(|inline| match inline {
            Inline::Text(text) => text.chars().count(),
            Inline::Marked(_, children) | Inline::Span(_, children) => inlines_width(children),
            Inline::Placeholder { .. } | Inline::Anchor(_) | Inline::Footnote(_) => 1,
            Inline::Unknown(unknown) => unknown.raw().chars().count(),
        })
        .sum()
}

/// The scalars of each line of a stanza that starts at `start`.
fn line_extents(verse: &Verse, start: usize) -> Vec<Range<usize>> {
    let mut extents = Vec::with_capacity(verse.lines().len());
    let mut line_start = start;
    for line in verse.lines() {
        let end = line_start + inlines_width(line);
        extents.push(line_start..end);
        // The line feed between two lines is one scalar.
        line_start = end + 1;
    }
    extents
}

/// Whether a block, or a line, whose scalars are `extent` is touched by `range`.
///
/// A caret (an empty range) touches the block it is in, at either end. A
/// selection touches every block it overlaps and the block it starts at the end
/// of, because the separator after that block is selected; it does not touch the
/// block it ends at the start of.
fn touches(extent: &Range<usize>, range: &Range<usize>) -> bool {
    if range.is_empty() {
        extent.start <= range.start && range.start <= extent.end
    } else {
        extent.start < range.end && range.start <= extent.end
    }
}

/// The extent that covers `so_far` and `extent`.
fn joined(so_far: Option<Range<usize>>, extent: &Range<usize>) -> Range<usize> {
    match so_far {
        Some(range) => range.start..extent.end,
        None => extent.clone(),
    }
}

fn holds_unknown(content: &[Inline]) -> bool {
    content.iter().any(|inline| match inline {
        Inline::Unknown(_) => true,
        Inline::Marked(_, children) | Inline::Span(_, children) => holds_unknown(children),
        Inline::Text(_) | Inline::Placeholder { .. } | Inline::Anchor(_) | Inline::Footnote(_) => {
            false
        }
    })
}

/// A paragraph block of `style` as the codec reads it back.
fn paragraph_of(style: ParagraphStyle, content: Vec<Inline>) -> Result<Block> {
    canonical_block(Block::Paragraph(Paragraph::new(style, content)?))
}

/// The blocks a stanza becomes when the lines `range` touches turn into
/// paragraphs of `style`: the lines before and after stay stanzas.
fn unstanza(
    verse: &Verse,
    start: usize,
    range: &Range<usize>,
    style: ParagraphStyle,
) -> Result<Vec<Block>> {
    let mut blocks = Vec::new();
    let mut kept: Vec<Vec<Inline>> = Vec::new();
    for (line, extent) in verse.lines().iter().zip(line_extents(verse, start)) {
        if !touches(&extent, range) {
            kept.push(line.clone());
            continue;
        }
        if holds_unknown(line) {
            return Err(Error::ProtectedContent);
        }
        if !kept.is_empty() {
            blocks.push(Block::Verse(Verse::new(std::mem::take(&mut kept))?));
        }
        blocks.push(paragraph_of(style, line.clone())?);
    }
    if !kept.is_empty() {
        blocks.push(Block::Verse(Verse::new(kept)?));
    }
    Ok(blocks)
}

/// A LitRPG box cut around the lines a range touches.
struct BoxParts {
    before: Option<LitrpgBox>,
    /// Each touched line as the content of a paragraph.
    touched: Vec<Vec<Inline>>,
    after: Option<LitrpgBox>,
}

/// Cuts the box that starts at `start` around the lines `range` touches.
fn parted(boxed: &LitrpgBox, start: usize, range: &Range<usize>) -> Result<BoxParts> {
    let mut before: Vec<&str> = Vec::new();
    let mut touched = Vec::new();
    let mut after: Vec<&str> = Vec::new();
    let mut line_start = start;
    for line in boxed.lines() {
        let extent = line_start..line_start + line.chars().count();
        line_start = extent.end + 1;
        if touches(&extent, range) {
            let text = (!line.is_empty()).then(|| Inline::Text(line.to_owned()));
            touched.push(text.into_iter().collect());
        } else if touched.is_empty() {
            before.push(line);
        } else {
            after.push(line);
        }
    }
    let of = |lines: Vec<&str>| {
        (!lines.is_empty())
            .then(|| LitrpgBox::new(&lines.join("\n")))
            .transpose()
    };
    Ok(BoxParts {
        before: of(before)?,
        touched,
        after: of(after)?,
    })
}

/// The words of a sibling list without their marks.
///
/// # Errors
///
/// [`Error::ProtectedContent`]: the list holds something that is not text.
fn literal(content: &[Inline]) -> Result<String> {
    let mut text = String::new();
    for inline in content {
        match inline {
            Inline::Text(value) => text.push_str(value),
            Inline::Marked(_, children) | Inline::Span(_, children) => {
                text.push_str(&literal(children)?);
            }
            Inline::Placeholder { .. }
            | Inline::Anchor(_)
            | Inline::Footnote(_)
            | Inline::Unknown(_) => return Err(Error::ProtectedContent),
        }
    }
    Ok(text)
}

/// Ends the box being collected: its lines become one block of `next`.
fn close_box(next: &mut Vec<Block>, lines: &mut Vec<String>) -> Result<()> {
    if !lines.is_empty() {
        let text = std::mem::take(lines).join("\n");
        next.push(Block::Litrpg(LitrpgBox::new(&text)?));
    }
    Ok(())
}

/// Ends the stanza being collected: its lines become one block of `next`.
///
/// # Errors
///
/// [`Error::ProtectedContent`]: a line is empty or starts with a space or tab.
fn close_stanza(next: &mut Vec<Block>, lines: &mut Vec<Vec<Inline>>) -> Result<()> {
    if lines.is_empty() {
        return Ok(());
    }
    let verse = match Verse::new(std::mem::take(lines)) {
        Ok(verse) => verse,
        // The lines come from valid paragraphs, so the only way the stanza is
        // invalid is a line a stanza cannot hold.
        Err(Error::InvalidDocument) => return Err(Error::ProtectedContent),
        Err(error) => return Err(error),
    };
    next.push(canonical_block(Block::Verse(verse))?);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::markdown::{parse_chapter, serialise_chapter};
    use uuid::Uuid;

    fn chapter(source: &str) -> ChapterDocument {
        parse_chapter(Uuid::new_v4(), None, source)
    }

    /// The restyled chapter: its text is unchanged and parsing its Markdown gives it back.
    fn restyled(original: &ChapterDocument, outcome: Result<Option<Restyled>>) -> ChapterDocument {
        let (document, _) = outcome.unwrap().expect("the edit changes the chapter");
        assert_eq!(
            document.body().visible_text(),
            original.body().visible_text()
        );
        let source = serialise_chapter(&document);
        assert_eq!(
            parse_chapter(document.id(), None, &source).body(),
            document.body(),
            "{source}"
        );
        document
    }

    fn content(document: &ChapterDocument) -> Vec<Inline> {
        match &document.body().blocks()[0] {
            Block::Paragraph(paragraph) => paragraph.content().to_vec(),
            other => panic!("not a paragraph: {other:?}"),
        }
    }

    #[test]
    fn a_span_stays_outermost_and_the_mark_goes_inside_it() {
        let original = chapter("a [bc]{.k} d");
        let document = restyled(&original, original.with_mark(1..6, Mark::Strong, true));
        let inlines = content(&document);
        assert!(
            inlines.iter().any(|inline| matches!(
                inline,
                Inline::Span(_, children)
                    if matches!(children.as_slice(), [Inline::Marked(Mark::Strong, _)])
            )),
            "{inlines:?}"
        );
        assert_eq!(
            document.mark_state(0..6, Mark::Strong).unwrap(),
            Some(true),
            "the edge spaces do not count, the blank between does"
        );
        assert_eq!(
            document.mark_state(2..4, Mark::Strong).unwrap(),
            Some(false)
        );
    }

    #[test]
    fn an_alignment_is_for_prose_and_takes_the_place_of_flush() {
        let source = "a\n\n[b]{.flush}\n\n| c\n\n***\n\nd";
        let original = chapter(source);
        let all = 0..original.body().offsets().len();
        let aligned = original.with_alignment(all.clone(), Some(Alignment::Right));
        let aligned = restyled(&original, aligned);
        assert_eq!(
            serialise_chapter(&aligned),
            "[a]{.right}\n\n[b]{.right}\n\n| c\n\n***\n\n[d]{.right}"
        );
        let back = restyled(&aligned, aligned.with_alignment(0..0, None));
        assert!(serialise_chapter(&back).starts_with("a\n\n[b]{.right}"));
        // Nothing to take away: a flush paragraph stays one.
        assert!(original.with_alignment(all, None).unwrap().is_none());
    }

    #[test]
    fn a_paragraph_of_a_screenplay_takes_no_alignment() {
        let action = ParagraphStyle::Script(crate::document::model::ScriptElement::Action);
        let blocks = vec![Block::Paragraph(
            Paragraph::new(action, vec![Inline::Text("a".to_owned())]).unwrap(),
        )];
        let body = chapter("a").body().clone();
        let body = Body::new(body.first_section(), blocks, body.ending()).unwrap();
        let page = chapter("a").of_kind(crate::page_kind::ChapterKind::Screenplay);
        let page = page.with_body(body).unwrap();
        let aligned = page.with_alignment(0..1, Some(Alignment::Right));
        assert!(aligned.unwrap().is_none());
    }

    #[test]
    fn a_mark_run_across_a_span_becomes_one_node_on_each_side() {
        let original = chapter("x [y]{.k} z");
        let document = restyled(&original, original.with_mark(0..5, Mark::Emphasis, true));
        let state = document.mark_state(0..5, Mark::Emphasis).unwrap();
        assert_eq!(state, Some(true), "the space between stays unmarked");
        assert_eq!(
            document.mark_state(0..1, Mark::Emphasis).unwrap(),
            Some(false)
        );
        assert_eq!(
            document.mark_state(2..3, Mark::Emphasis).unwrap(),
            Some(false)
        );
        assert_eq!(
            document.mark_state(4..5, Mark::Emphasis).unwrap(),
            Some(false)
        );
    }

    #[test]
    fn a_touched_section_break_ends_the_run_into_two_stanzas() {
        let original = chapter("a\n\nb\n\n***\n\nc");
        let document = restyled(&original, original.with_stanza(0..7));
        let kinds: Vec<_> = document
            .body()
            .blocks()
            .iter()
            .map(|block| matches!(block, Block::Verse(_)))
            .collect();
        assert_eq!(kinds, vec![true, false, true]);
        let Block::Verse(first) = &document.body().blocks()[0] else {
            panic!("a stanza")
        };
        assert_eq!(first.lines().len(), 2);
    }

    #[test]
    fn an_edit_that_changes_nothing_is_none_and_a_bad_range_is_refused() {
        let original = chapter("[a]{.flush}\n\n| b\n| c");
        assert!(original
            .with_paragraph_style(0..1, ParagraphStyle::Flush)
            .unwrap()
            .is_none());
        assert!(original.with_stanza(2..5).unwrap().is_none());
        assert!(original
            .with_mark(0..1, Mark::Strong, false)
            .unwrap()
            .is_none());
        for (start, end) in [(3, 1), (0, 6)] {
            assert!(matches!(
                original.with_stanza(start..end),
                Err(Error::InvalidLocation)
            ));
            assert!(matches!(
                original.mark_state(start..end, Mark::Strong),
                Err(Error::InvalidLocation)
            ));
        }
    }

    #[test]
    fn a_stanza_line_may_not_be_empty_or_start_with_a_space() {
        let mut blank = chapter("a");
        blank.replace(1..1, "\n").unwrap();
        // The caret in the empty second paragraph.
        assert!(matches!(
            blank.with_stanza(2..2),
            Err(Error::ProtectedContent)
        ));
        // A selection that ends where that paragraph starts does not touch it.
        assert!(blank.with_stanza(0..2).unwrap().is_some());
        let mut spaced = chapter("a\n\nb");
        spaced.replace(2..2, " ").unwrap();
        assert!(matches!(
            spaced.with_stanza(0..4),
            Err(Error::ProtectedContent)
        ));
        assert!(spaced.with_stanza(0..1).unwrap().is_some());
    }

    #[test]
    fn thousands_of_runs_nest_without_deep_recursion() {
        let mut sets: Vec<u8> = (0..6000).map(|index| u8::from(index % 2 == 0)).collect();
        let mut stacks = vec![Vec::new(); sets.len()];
        let mut next_node = 0;
        nest(&mut sets, &mut stacks, &mut next_node);
        assert_eq!(next_node, 3000);
        assert!(stacks.iter().step_by(2).all(|stack| stack.len() == 1));
        assert!(stacks.iter().skip(1).step_by(2).all(Vec::is_empty));
    }
}
