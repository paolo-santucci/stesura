//! Edits applied to a document: replacing a range of visible text and cutting
//! or joining bodies.
//!
//! An edit never works on the tree in place. The blocks it touches are flattened
//! into one `Item` per scalar (an unknown inline is one item as wide as its raw
//! text), the splice is applied to those items, and the result is rebuilt into
//! inlines with the marks trimmed to non-space content, empty marks dropped
//! and adjacent equal marks merged. Blocks the range does not reach are copied
//! unchanged. The model's own constructors validate the outcome before it replaces
//! the old value, so a refused edit leaves the document equal to its previous value.

use super::model::{
    AnchorId, Block, Body, ChapterDocument, Inline, LineEnding, Mark, Paragraph, ParagraphStyle,
    PlaceholderId, UnknownInline,
};
use crate::markdown::canonical_block;
use crate::{Error, Result};
use std::ops::Range;

/// What one item of a flattened paragraph is.
#[derive(Debug, Clone)]
enum Atom {
    /// One typed scalar.
    Char(char),
    /// An atomic placeholder (one U+FFFC).
    Placeholder(PlaceholderId),
    /// An atomic anchor (one U+FFFC).
    Anchor(AnchorId),
    /// An unknown inline, as wide as its raw text.
    Unknown(UnknownInline),
}

/// One leaf of a flattened paragraph with the marks enclosing it, outermost first.
/// The marks of one item are pairwise different because the model forbids a mark
/// nested in itself.
#[derive(Debug, Clone)]
struct Item {
    marks: Vec<Mark>,
    atom: Atom,
}

impl Item {
    /// Width in scalars of the visible text.
    fn len(&self) -> usize {
        match &self.atom {
            Atom::Unknown(unknown) => unknown.raw().chars().count(),
            Atom::Char(_) | Atom::Placeholder(_) | Atom::Anchor(_) => 1,
        }
    }

    fn first_char(&self) -> Option<char> {
        match &self.atom {
            Atom::Char(c) => Some(*c),
            Atom::Placeholder(_) | Atom::Anchor(_) => Some('\u{FFFC}'),
            Atom::Unknown(unknown) => unknown.raw().chars().next(),
        }
    }

    fn last_char(&self) -> Option<char> {
        match &self.atom {
            Atom::Unknown(unknown) => unknown.raw().chars().next_back(),
            Atom::Char(_) | Atom::Placeholder(_) | Atom::Anchor(_) => self.first_char(),
        }
    }

    fn is_unknown(&self) -> bool {
        matches!(self.atom, Atom::Unknown(_))
    }
}

/// What remains of a block on one side of a cut.
enum Edge {
    /// Paragraph content. The style is `None` for the residue of an atomic block
    /// whose U+FFFC was removed: nothing of it survives, not even a style.
    Items(Option<ParagraphStyle>, Vec<Item>),
    /// An atomic block kept whole.
    Atomic(Block),
}

impl Edge {
    /// The residue of an atomic block that the cut removed.
    fn residue() -> Self {
        Self::Items(None, Vec::new())
    }
}

impl ChapterDocument {
    /// Replaces the visible-text range with plain text.
    ///
    /// A `\n` in the replacement splits the paragraph; the new paragraphs keep
    /// the style of the one that was split. Inserted text takes the marks of the
    /// character immediately before the range in the same paragraph, and none when
    /// that is the paragraph start or is not typed text, so insertion at the edge of
    /// an unknown inline never extends it. The result is normalised: marks are
    /// trimmed to non-space content, empty marks are removed and adjacent equal
    /// marks are merged, so a valid edit never produces an invalid document. If the
    /// edit leaves an empty body paragraph last, the final line ending becomes
    /// [`LineEnding::None`], the only ending the model accepts there.
    ///
    /// Returns the caret offset after the insertion.
    ///
    /// # Errors
    ///
    /// Nothing changes on error.
    ///
    /// - [`Error::InvalidLocation`]: the range is reversed or ends past the text.
    /// - [`Error::UnsupportedText`]: the replacement holds `\r`, NUL or U+FFFC.
    /// - [`Error::ProtectedContent`]: the range starts or ends inside an unknown inline,
    ///   covers an unknown inline or unknown block whole, or removes a block
    ///   separator next to an atomic block without covering that block (including
    ///   text that would have to join an atomic block). A range covering a scene
    ///   break, anchor or placeholder whole removes it.
    pub fn replace(&mut self, range: Range<usize>, replacement: &str) -> Result<usize> {
        if range.start > range.end {
            return Err(Error::InvalidLocation);
        }
        let blocks = self.body().blocks();
        let (first, from) = locate_block(blocks, range.start)?;
        let (last, to) = locate_block(blocks, range.end)?;
        if replacement.contains(['\r', '\0', '\u{FFFC}']) {
            return Err(Error::UnsupportedText);
        }
        if range.is_empty() && replacement.is_empty() {
            return Ok(range.start);
        }
        let covered: &[Block] = if last > first {
            &blocks[first + 1..last]
        } else {
            &[]
        };
        if covered.iter().any(contains_unknown) {
            return Err(Error::ProtectedContent);
        }
        let (left, right) = if first == last {
            cut_block(&blocks[first], from, to)?
        } else {
            let (left, _) = cut_block(&blocks[first], from, block_len(&blocks[first]))?;
            let (_, right) = cut_block(&blocks[last], 0, to)?;
            (left, right)
        };
        let mut next = blocks[..first].to_vec();
        next.extend(assemble(left, replacement, right, first == last)?);
        next.extend_from_slice(&blocks[last + 1..]);
        let ending = valid_ending(&next, self.body().ending());
        let body = Body::new(next, ending)?;
        *self = ChapterDocument::new(self.id(), self.title().map(str::to_owned), body);
        Ok(range.start + replacement.chars().count())
    }

    /// Cuts the body at a visible-text offset into the text before and the text
    /// from the offset on.
    ///
    /// The halves hold `text[..offset]` and `text[offset..]`, so their visible texts
    /// concatenate to the original. A cut inside a paragraph keeps its style on both
    /// halves. The left half ends with [`LineEnding::None`]; the right half keeps the
    /// chapter's ending, or gets [`LineEnding::None`] when it ends in an empty body
    /// paragraph. An offset of 0 or at the end gives an empty half.
    ///
    /// # Errors
    ///
    /// - [`Error::InvalidLocation`]: `offset` is past the end of the text.
    /// - [`Error::ProtectedContent`]: the offset is inside an unknown inline, or on an
    ///   atomic block other than at offset 0 or the end.
    pub fn split(&self, offset: usize) -> Result<(Body, Body)> {
        let blocks = self.body().blocks();
        let (index, rel) = locate_block(blocks, offset)?;
        let atomic = !matches!(blocks[index], Block::Paragraph(_));
        if atomic && offset != 0 && offset != self.body().offsets().len() {
            return Err(Error::ProtectedContent);
        }
        let (prefix, suffix) = cut_block(&blocks[index], rel, rel)?;
        let mut before = blocks[..index].to_vec();
        before.push(edge_into_block(prefix)?);
        let mut after = vec![edge_into_block(suffix)?];
        after.extend_from_slice(&blocks[index + 1..]);
        let ending = valid_ending(&after, self.body().ending());
        Ok((
            Body::new(before, LineEnding::None)?,
            Body::new(after, ending)?,
        ))
    }
}

impl Body {
    /// Joins two chapter bodies: the blocks of `left` followed by those of `right`.
    ///
    /// The visible text is `left`'s, one `\n`, then `right`'s. The merged body
    /// takes the line ending of `right`; the ending of `left` is dropped because the
    /// separator replaces it.
    ///
    /// # Panics
    ///
    /// Panics if the two bodies share a scene, anchor or placeholder identifier.
    /// Chapters of one book never do (the book constructors and the loader
    /// guarantee it), so a caller that passes two of them cannot trigger this.
    #[must_use]
    pub fn merged(left: &Body, right: &Body) -> Body {
        let blocks = left
            .blocks()
            .iter()
            .chain(right.blocks())
            .cloned()
            .collect();
        Body::new(blocks, right.ending())
            .expect("bodies of different chapters of one book share no identifier")
    }
}

/// Finds the block that holds `offset` and the offset inside it. The separator after
/// a block belongs to that block, so the position just after it is the next block's start.
fn locate_block(blocks: &[Block], offset: usize) -> Result<(usize, usize)> {
    let mut start = 0;
    for (index, block) in blocks.iter().enumerate() {
        let len = block_len(block);
        if offset <= start + len {
            return Ok((index, offset - start));
        }
        start += len + 1;
    }
    Err(Error::InvalidLocation)
}

fn block_len(block: &Block) -> usize {
    match block {
        Block::Paragraph(paragraph) => inline_len(paragraph.content()),
        Block::SceneBreak(_) | Block::Unknown(_) => 1,
    }
}

fn inline_len(content: &[Inline]) -> usize {
    content
        .iter()
        .map(|inline| match inline {
            Inline::Text(text) => text.chars().count(),
            Inline::Marked(_, children) => inline_len(children),
            Inline::Placeholder(_) | Inline::Anchor(_) => 1,
            Inline::Unknown(unknown) => unknown.raw().chars().count(),
        })
        .sum()
}

/// Whether the block is, or holds, an unknown node.
fn contains_unknown(block: &Block) -> bool {
    fn inlines_contain_unknown(content: &[Inline]) -> bool {
        content.iter().any(|inline| match inline {
            Inline::Unknown(_) => true,
            Inline::Marked(_, children) => inlines_contain_unknown(children),
            Inline::Text(_) | Inline::Placeholder(_) | Inline::Anchor(_) => false,
        })
    }
    match block {
        Block::Paragraph(paragraph) => inlines_contain_unknown(paragraph.content()),
        Block::Unknown(_) => true,
        Block::SceneBreak(_) => false,
    }
}

/// Appends the leaves of a sibling list in document order, each with its marks.
fn flatten(content: &[Inline], marks: &mut Vec<Mark>, items: &mut Vec<Item>) {
    for inline in content {
        let atom = match inline {
            Inline::Text(text) => {
                items.extend(text.chars().map(|c| Item {
                    marks: marks.clone(),
                    atom: Atom::Char(c),
                }));
                continue;
            }
            Inline::Marked(mark, children) => {
                marks.push(*mark);
                flatten(children, marks, items);
                marks.pop();
                continue;
            }
            Inline::Placeholder(id) => Atom::Placeholder(*id),
            Inline::Anchor(id) => Atom::Anchor(*id),
            Inline::Unknown(unknown) => Atom::Unknown(unknown.clone()),
        };
        items.push(Item {
            marks: marks.clone(),
            atom,
        });
    }
}

/// Splits the items at a scalar position.
///
/// # Errors
///
/// [`Error::ProtectedContent`]: the position falls inside an unknown inline.
fn split_items(mut items: Vec<Item>, at: usize) -> Result<(Vec<Item>, Vec<Item>)> {
    let mut start = 0;
    let mut cut = items.len();
    // Walk the items until one starts at the position (the cut goes before it); an
    // item that starts earlier but ends later holds the position in its middle.
    for (index, item) in items.iter().enumerate() {
        if start == at {
            cut = index;
            break;
        }
        if start + item.len() > at {
            return Err(Error::ProtectedContent);
        }
        start += item.len();
    }
    let tail = items.split_off(cut);
    Ok((items, tail))
}

/// Cuts `from..to` (offsets inside the block) out of a block and returns what
/// remains before and after the gap.
///
/// # Errors
///
/// [`Error::ProtectedContent`]: a cut falls inside an unknown inline, or the gap
/// covers an unknown inline or an unknown block whole.
fn cut_block(block: &Block, from: usize, to: usize) -> Result<(Edge, Edge)> {
    let paragraph = match block {
        Block::Paragraph(paragraph) => paragraph,
        Block::Unknown(_) if from == 0 && to == 1 => return Err(Error::ProtectedContent),
        Block::SceneBreak(_) | Block::Unknown(_) => {
            // An atomic block is one scalar wide: the gap is empty at either end, or
            // it is the block itself.
            return Ok(match (from, to) {
                (0, 0) => (Edge::residue(), Edge::Atomic(block.clone())),
                (0, _) => (Edge::residue(), Edge::residue()),
                _ => (Edge::Atomic(block.clone()), Edge::residue()),
            });
        }
    };
    let mut items = Vec::new();
    flatten(paragraph.content(), &mut Vec::new(), &mut items);
    let (prefix, rest) = split_items(items, from)?;
    let (removed, suffix) = split_items(rest, to - from)?;
    if removed.iter().any(Item::is_unknown) {
        return Err(Error::ProtectedContent);
    }
    let style = Some(paragraph.style());
    Ok((Edge::Items(style, prefix), Edge::Items(style, suffix)))
}

/// Typed items for plain text, all carrying the same marks.
fn typed(text: &str, marks: &[Mark]) -> Vec<Item> {
    text.chars()
        .map(|c| Item {
            marks: marks.to_vec(),
            atom: Atom::Char(c),
        })
        .collect()
}

/// Joins what remains on the left of the gap, the replacement and what remains
/// on the right into blocks. `same_block` tells whether the gap lay inside one block.
///
/// # Errors
///
/// [`Error::ProtectedContent`]: text would have to join an atomic block, or a block
/// separator next to an atomic block would be removed without covering the block.
fn assemble(left: Edge, replacement: &str, right: Edge, same_block: bool) -> Result<Vec<Block>> {
    let pieces: Vec<&str> = replacement.split('\n').collect();
    let last = pieces.len() - 1;
    let (left_style, marks) = match &left {
        Edge::Items(style, items) => (
            style.unwrap_or(ParagraphStyle::Body),
            // Only an immediately preceding typed character lends its marks.
            items
                .last()
                .filter(|item| matches!(item.atom, Atom::Char(_)))
                .map(|item| item.marks.clone())
                .unwrap_or_default(),
        ),
        Edge::Atomic(_) => (ParagraphStyle::Body, Vec::new()),
    };
    if last == 0 {
        let piece = pieces[0];
        return match (left, right) {
            (Edge::Items(own_style, mut items), Edge::Items(right_style, tail)) => {
                items.extend(typed(piece, &marks));
                items.extend(tail);
                let style = own_style.or(right_style).unwrap_or(ParagraphStyle::Body);
                Ok(vec![paragraph_block(style, items)?])
            }
            // The U+FFFC of an atomic block was removed together with one
            // neighbouring separator: the other atomic block stays alone.
            (Edge::Atomic(block), Edge::Items(None, tail))
                if piece.is_empty() && tail.is_empty() =>
            {
                Ok(vec![block])
            }
            (Edge::Items(None, items), Edge::Atomic(block))
                if piece.is_empty() && items.is_empty() =>
            {
                Ok(vec![block])
            }
            _ => Err(Error::ProtectedContent),
        };
    }
    let mut blocks = Vec::with_capacity(pieces.len());
    match left {
        Edge::Atomic(block) if pieces[0].is_empty() => blocks.push(block),
        Edge::Atomic(_) => return Err(Error::ProtectedContent),
        Edge::Items(_, mut items) => {
            items.extend(typed(pieces[0], &marks));
            blocks.push(paragraph_block(left_style, items)?);
        }
    }
    for piece in &pieces[1..last] {
        blocks.push(paragraph_block(left_style, typed(piece, &[]))?);
    }
    match right {
        Edge::Atomic(block) if pieces[last].is_empty() => blocks.push(block),
        Edge::Atomic(_) => return Err(Error::ProtectedContent),
        Edge::Items(right_style, tail) => {
            // A tail that survives from another block keeps that block's style.
            let style = if same_block {
                left_style
            } else {
                right_style.unwrap_or(left_style)
            };
            let mut items = typed(pieces[last], &[]);
            items.extend(tail);
            blocks.push(paragraph_block(style, items)?);
        }
    }
    Ok(blocks)
}

/// Turns the surviving side of a split into a block: an atomic block as it is,
/// an empty residue as an empty body paragraph.
fn edge_into_block(edge: Edge) -> Result<Block> {
    match edge {
        Edge::Atomic(block) => Ok(block),
        Edge::Items(style, items) => paragraph_block(style.unwrap_or(ParagraphStyle::Body), items),
    }
}

/// Builds a paragraph block from items. The block is passed through the codec
/// (see [canonical_block]) so that what an edit returns is what parsing its
/// serialisation gives back.
///
/// # Errors
///
/// [`Error::ProtectedContent`]: the block has no canonical spelling of the same width.
fn paragraph_block(style: ParagraphStyle, items: Vec<Item>) -> Result<Block> {
    let paragraph = Paragraph::new(style, build_inlines(items, 0))?;
    canonical_block(Block::Paragraph(paragraph))
}

/// The line ending the model accepts: a final empty body paragraph forbids
/// [`LineEnding::Newline`].
fn valid_ending(blocks: &[Block], ending: LineEnding) -> LineEnding {
    let ends_in_empty_body_paragraph = matches!(
        blocks.last(),
        Some(Block::Paragraph(paragraph))
            if paragraph.style() == ParagraphStyle::Body && paragraph.content().is_empty()
    );
    if ends_in_empty_body_paragraph {
        LineEnding::None
    } else {
        ending
    }
}

/// Whether a visible character may not begin or end a mark.
fn is_edge_space(c: Option<char>) -> bool {
    matches!(c, Some(' ' | '\t'))
}

/// Strips the mark at `depth` from the space and tab items at the edges of every
/// run of items sharing it. Returns whether anything changed: stripping can put
/// an item next to a run of its new outer mark, so the caller repeats until stable.
fn trim_mark_edges(items: &mut [Item], depth: usize) -> bool {
    let mut changed = false;
    let mut start = 0;
    while start < items.len() {
        let Some(mark) = items[start].marks.get(depth).copied() else {
            start += 1;
            continue;
        };
        let mut end = start + 1;
        while end < items.len() && items[end].marks.get(depth) == Some(&mark) {
            end += 1;
        }
        let run = &items[start..end];
        let leading = run
            .iter()
            .take_while(|item| is_edge_space(item.first_char()))
            .count();
        let trailing = run[leading..]
            .iter()
            .rev()
            .take_while(|item| is_edge_space(item.last_char()))
            .count();
        for index in (start..start + leading).chain(end - trailing..end) {
            items[index].marks.remove(depth);
        }
        changed |= leading + trailing > 0;
        start = end;
    }
    changed
}

/// Rebuilds the inline tree of items whose marks agree down to `depth`. Consecutive
/// items sharing the mark at `depth` form one `Marked` node (which merges
/// adjacent equal marks); consecutive typed scalars form one `Text`.
fn build_inlines(mut items: Vec<Item>, depth: usize) -> Vec<Inline> {
    while trim_mark_edges(&mut items, depth) {}
    let mut inlines = Vec::new();
    let mut text = String::new();
    let mut rest = items.into_iter().peekable();
    while let Some(item) = rest.next() {
        let Some(mark) = item.marks.get(depth).copied() else {
            match item.atom {
                Atom::Char(c) => text.push(c),
                Atom::Placeholder(id) => {
                    flush_text(&mut text, &mut inlines);
                    inlines.push(Inline::Placeholder(id));
                }
                Atom::Anchor(id) => {
                    flush_text(&mut text, &mut inlines);
                    inlines.push(Inline::Anchor(id));
                }
                Atom::Unknown(unknown) => {
                    flush_text(&mut text, &mut inlines);
                    inlines.push(Inline::Unknown(unknown));
                }
            }
            continue;
        };
        flush_text(&mut text, &mut inlines);
        let mut run = vec![item];
        while let Some(next) = rest.next_if(|next| next.marks.get(depth) == Some(&mark)) {
            run.push(next);
        }
        inlines.push(Inline::Marked(mark, build_inlines(run, depth + 1)));
    }
    flush_text(&mut text, &mut inlines);
    inlines
}

fn flush_text(text: &mut String, inlines: &mut Vec<Inline>) {
    if !text.is_empty() {
        inlines.push(Inline::Text(std::mem::take(text)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::markdown::{parse_chapter, serialise_chapter};
    use uuid::Uuid;

    const SCENE: &str = "*** {#s-00000000-0000-4000-8000-000000000001}";
    const ANCHOR: &str = "[]{#a-00000000-0000-4000-8000-000000000002}";
    const PLACEHOLDER: &str = "[]{#p-00000000-0000-4000-8000-000000000003}";

    fn chapter(source: &str) -> ChapterDocument {
        parse_chapter(Uuid::new_v4(), Some("Title".to_owned()), source)
    }

    fn markdown(chapter: &ChapterDocument) -> String {
        serialise_chapter(chapter)
    }

    fn splice(text: &str, range: Range<usize>, replacement: &str) -> String {
        let mut scalars: Vec<char> = text.chars().collect();
        scalars.splice(range, replacement.chars());
        scalars.into_iter().collect()
    }

    fn content(chapter: &ChapterDocument, block: usize) -> Vec<Inline> {
        match &chapter.body().blocks()[block] {
            Block::Paragraph(paragraph) => paragraph.content().to_vec(),
            other => panic!("not a paragraph: {other:?}"),
        }
    }

    /// Applies an edit that must succeed and checks what every success shares:
    /// the caret, the scalar-wise splice of the visible text and the round trip.
    fn applied(source: &str, range: Range<usize>, replacement: &str) -> ChapterDocument {
        let mut doc = chapter(source);
        let before = doc.body().visible_text();
        let caret = doc
            .replace(range.clone(), replacement)
            .expect("edit succeeds");
        assert_eq!(caret, range.start + replacement.chars().count());
        assert_eq!(
            doc.body().visible_text(),
            splice(&before, range, replacement)
        );
        let reparsed = parse_chapter(doc.id(), doc.title().map(str::to_owned), &markdown(&doc));
        assert_eq!(
            reparsed,
            doc,
            "result must round-trip: {:?}",
            markdown(&doc)
        );
        doc
    }

    /// Applies an edit that must be refused and checks the chapter is unchanged.
    fn refused(source: &str, range: Range<usize>, replacement: &str) -> Error {
        let mut doc = chapter(source);
        let before = doc.clone();
        let error = doc
            .replace(range, replacement)
            .expect_err("edit must be refused");
        assert_eq!(doc, before, "a refused edit changes nothing");
        error
    }

    fn range(start: usize, end: usize) -> Range<usize> {
        Range { start, end }
    }

    #[test]
    fn insert_delete_and_replace_inside_a_paragraph() {
        assert_eq!(markdown(&applied("hello world", 5..5, ",")), "hello, world");
        assert_eq!(markdown(&applied("hello world", 5..11, "")), "hello");
        assert_eq!(markdown(&applied("hello world", 0..5, "bye")), "bye world");
        assert_eq!(markdown(&applied("hello", 5..5, "!")), "hello!");
        assert_eq!(markdown(&applied("", 0..0, "x")), "x");
    }

    #[test]
    fn an_empty_edit_changes_nothing_and_returns_the_offset() {
        let mut doc = chapter("abc");
        let before = doc.clone();
        assert_eq!(doc.replace(2..2, "").expect("no-op"), 2);
        assert_eq!(doc, before);
    }

    #[test]
    fn a_newline_splits_the_paragraph_and_new_paragraphs_keep_the_style() {
        let poetry = applied("| ab", 1..1, "\n");
        assert_eq!(markdown(&poetry), "| a\n\n| b");
        let flush = applied("[abc]{.flush}", 1..2, "x\ny\nz");
        assert_eq!(
            markdown(&flush),
            "[ax]{.flush}\n\n[y]{.flush}\n\n[zc]{.flush}"
        );
        let body = applied("ab", 2..2, "\n");
        assert_eq!(body.body().blocks().len(), 2);
        assert_eq!(body.body().visible_text(), "ab\n");
    }

    #[test]
    fn a_range_across_paragraphs_joins_them_with_the_first_style() {
        let doc = applied("| ab\n\ncd\n\nef", 1..7, "");
        assert_eq!(markdown(&doc), "| af");
        let tail = applied("| ab\n\ncd", 1..4, "X\nY");
        assert_eq!(markdown(&tail), "| aX\n\nYd");
        assert_eq!(tail.body().visible_text(), "aX\nYd");
    }

    #[test]
    fn inserted_text_takes_the_marks_of_the_preceding_character() {
        assert_eq!(markdown(&applied("*abc*", 2..2, "X")), "*abXc*");
        assert_eq!(markdown(&applied("*abc*", 3..3, "!")), "*abc!*");
        assert_eq!(markdown(&applied("*abc*", 0..0, "X")), "X*abc*");
        assert_eq!(markdown(&applied("x*abc*", 1..1, "X")), "xX*abc*");
        assert_eq!(
            markdown(&applied("*[ab]{.underline}*", 1..1, "X")),
            "*[aXb]{.underline}*"
        );
    }

    #[test]
    fn a_tab_is_kept_as_text_and_serialised_as_a_character_reference() {
        let doc = applied("ab", 1..1, "\t");
        assert_eq!(content(&doc, 0), vec![Inline::Text("a\tb".to_owned())]);
        assert!(markdown(&doc).contains("&#9;"), "{:?}", markdown(&doc));
    }

    #[test]
    fn reversed_and_past_the_end_ranges_are_invalid_locations() {
        for (start, end) in [(3, 1), (0, 4), (4, 4), (usize::MAX, usize::MAX)] {
            let error = refused("abc", range(start, end), "x");
            assert!(matches!(error, Error::InvalidLocation), "{start}..{end}");
        }
    }

    #[test]
    fn reserved_characters_in_the_replacement_are_unsupported_text() {
        for replacement in ["\r", "a\rb", "\0", "x\u{FFFC}"] {
            let error = refused("abc", 1..2, replacement);
            assert!(matches!(error, Error::UnsupportedText), "{replacement:?}");
        }
    }

    #[test]
    fn insertion_at_the_boundary_of_an_unknown_inline_does_not_extend_it() {
        let before = applied("a**x**b", 1..1, "Q");
        let after = applied("a**x**b", 6..6, "Q");
        for (doc, text_before, text_after) in [(before, "aQ", "b"), (after, "a", "Qb")] {
            let inlines = content(&doc, 0);
            assert_eq!(inlines.len(), 3, "{inlines:?}");
            assert_eq!(inlines[0], Inline::Text(text_before.to_owned()));
            assert!(matches!(&inlines[1], Inline::Unknown(u) if u.raw() == "**x**"));
            assert_eq!(inlines[2], Inline::Text(text_after.to_owned()));
        }
    }

    #[test]
    fn a_range_that_touches_an_unknown_inline_inside_is_protected() {
        let cases = [
            ("a**x**b", range(0, 3), "ends inside"),
            ("a**x**b", range(3, 7), "starts inside"),
            ("a**x**b", range(1, 6), "covers whole"),
            ("a**x**b", range(0, 7), "covers whole with neighbours"),
            ("a**x**b", range(3, 3), "insertion inside"),
            ("a**x**b", range(2, 5), "inside only"),
        ];
        for (source, span, name) in cases {
            let error = refused(source, span, "Z");
            assert!(matches!(error, Error::ProtectedContent), "{name}");
        }
        let error = refused("a**x**b", range(1, 6), "");
        assert!(matches!(error, Error::ProtectedContent));
    }

    #[test]
    fn a_range_that_covers_an_anchor_and_ends_inside_an_unknown_inline_is_protected() {
        let source = format!("{ANCHOR}**x**");
        let error = refused(&source, 0..3, "");
        assert!(matches!(error, Error::ProtectedContent));
    }

    #[test]
    fn an_unknown_block_is_protected_whole_or_in_part() {
        let source = "a\n\n> q\n\nb";
        // Visible text: a, newline, U+FFFC, newline, b.
        for span in [
            range(2, 3),
            range(0, 3),
            range(2, 5),
            range(0, 5),
            range(1, 3),
        ] {
            let error = refused(source, span.clone(), "");
            assert!(matches!(error, Error::ProtectedContent), "{span:?}");
        }
        let error = refused(source, 2..2, "x");
        assert!(matches!(error, Error::ProtectedContent));
        let error = refused(source, 3..3, "x");
        assert!(matches!(error, Error::ProtectedContent));
    }

    #[test]
    fn only_the_separator_next_to_a_scene_break_is_protected() {
        // Visible text: a, newline, U+FFFC, newline, b.
        let source = format!("a\n\n{SCENE}\n\nb");
        for span in [range(1, 2), range(3, 4)] {
            let error = refused(&source, span.clone(), "");
            assert!(matches!(error, Error::ProtectedContent), "{span:?}");
        }
        let error = refused(&source, 3..4, "x");
        assert!(matches!(error, Error::ProtectedContent));
    }

    #[test]
    fn covering_a_scene_break_removes_exactly_it() {
        let source = format!("a\n\n{SCENE}\n\nb");
        let fixed = |doc: &ChapterDocument| {
            doc.body()
                .blocks()
                .iter()
                .all(|block| !matches!(block, Block::SceneBreak(_)))
        };
        let bare = applied(&source, 2..3, "");
        assert_eq!(markdown(&bare), "a\n\n\n\nb");
        assert_eq!(bare.body().blocks().len(), 3);
        assert!(fixed(&bare));
        for span in [range(1, 3), range(2, 4)] {
            let doc = applied(&source, span, "");
            assert_eq!(markdown(&doc), "a\n\nb");
            assert!(fixed(&doc));
        }
        let replaced = applied(&source, 2..3, "x");
        assert_eq!(markdown(&replaced), "a\n\nx\n\nb");
    }

    #[test]
    fn a_scene_break_survives_edits_next_to_it() {
        let source = format!("a\n\n{SCENE}\n\nb");
        let end_of_a = applied(&source, 1..1, "!");
        assert_eq!(markdown(&end_of_a), format!("a!\n\n{SCENE}\n\nb"));
        let new_line_after = applied(&source, 3..3, "\n");
        assert_eq!(new_line_after.body().visible_text(), "a\n\u{FFFC}\n\nb");
        let new_line_before = applied(&source, 2..2, "\n");
        assert_eq!(new_line_before.body().visible_text(), "a\n\n\u{FFFC}\nb");
        let removed_after = applied(&source, 2..4, "");
        assert_eq!(markdown(&removed_after), "a\n\nb");
        for (span, text) in [(2..2, "x"), (3..3, "x"), (3..3, "x\n"), (2..2, "\nx")] {
            let error = refused(&source, span, text);
            assert!(matches!(error, Error::ProtectedContent), "{text:?}");
        }
    }

    #[test]
    fn covering_an_anchor_or_a_placeholder_whole_removes_it() {
        for node in [ANCHOR, PLACEHOLDER] {
            let source = format!("a{node}b");
            let doc = applied(&source, 1..2, "");
            assert_eq!(content(&doc, 0), vec![Inline::Text("ab".to_owned())]);
            let both = applied(&source, 0..3, "");
            assert_eq!(content(&both, 0), Vec::<Inline>::new());
        }
    }

    #[test]
    fn marks_are_trimmed_to_non_space_content() {
        let text = |value: &str| Inline::Text(value.to_owned());
        let emphasis = |value: &str| Inline::Marked(Mark::Emphasis, vec![text(value)]);
        let cases = [
            ("*a b*", range(0, 1), "", vec![text(" "), emphasis("b")]),
            ("*a b*", range(2, 3), "", vec![emphasis("a"), text(" ")]),
            ("*abc*", range(1, 3), "  ", vec![emphasis("a"), text("  ")]),
            ("*abc*", range(3, 3), " ", vec![emphasis("abc"), text(" ")]),
        ];
        for (source, span, replacement, expected) in cases {
            let doc = applied(source, span, replacement);
            assert_eq!(content(&doc, 0), expected, "{source}");
        }
    }

    #[test]
    fn an_emptied_mark_is_removed() {
        assert_eq!(markdown(&applied("x*ab*y", 1..3, "")), "xy");
        let doc = applied("x*ab*y", 1..3, "");
        assert_eq!(content(&doc, 0), vec![Inline::Text("xy".to_owned())]);
        assert_eq!(
            markdown(&applied("*a [b]{.underline} c*", 2..3, "")),
            "*a  c*"
        );
    }

    #[test]
    fn adjacent_equal_marks_are_merged() {
        let doc = applied("*ab* *cd*", 2..3, "");
        assert_eq!(markdown(&doc), "*abcd*");
        assert_eq!(content(&doc, 0).len(), 1);
    }

    #[test]
    fn an_edit_that_ends_a_final_line_in_an_empty_paragraph_drops_the_newline_ending() {
        let mut doc = chapter("abc\n");
        assert_eq!(doc.body().ending(), LineEnding::Newline);
        doc.replace(3..3, "\n").expect("edit succeeds");
        assert_eq!(doc.body().ending(), LineEnding::None);
        assert_eq!(doc.body().visible_text(), "abc\n");
        let mut kept = chapter("abc\n");
        kept.replace(0..1, "X").expect("edit succeeds");
        assert_eq!(kept.body().ending(), LineEnding::Newline);
    }

    #[test]
    fn ranges_count_unicode_scalars_not_graphemes() {
        // 'e' + combining acute, a woman-woman-girl ZWJ family, an astral character.
        let source = "e\u{301}x\u{1F469}\u{200D}\u{1F469}\u{200D}\u{1F467}\u{1F331}z";
        for (start, end, replacement) in [
            (1, 2, ""),
            (0, 1, "E"),
            (3, 4, "A"),
            (4, 7, ""),
            (2, 9, "\u{301}"),
            (9, 9, "\u{1F331}"),
        ] {
            applied(source, range(start, end), replacement);
        }
        let split = applied(source, 2..3, "é\ny");
        assert_eq!(split.body().blocks().len(), 2);
    }

    #[test]
    fn a_split_at_the_ends_gives_an_empty_half() {
        let doc = chapter("ab\n\ncd\n");
        let len = doc.body().offsets().len();
        let (left, right) = doc.split(0).expect("split at start");
        assert_eq!(left.visible_text(), "");
        assert_eq!(right, *doc.body());
        let (left, right) = doc.split(len).expect("split at end");
        assert_eq!(left.visible_text(), doc.body().visible_text());
        assert_eq!(right.visible_text(), "");
        assert_eq!(right.ending(), LineEnding::None);
        assert_eq!(left.ending(), LineEnding::None);
    }

    #[test]
    fn a_split_conserves_the_text_and_the_style_of_the_cut_paragraph() {
        let doc = chapter("| ab*cd*\n\nef\n");
        let (left, right) = doc.split(3).expect("split");
        assert_eq!(left.visible_text(), "abc");
        assert_eq!(right.visible_text(), "d\nef");
        let both = format!("{}{}", left.visible_text(), right.visible_text());
        assert_eq!(both, doc.body().visible_text());
        assert_eq!(right.ending(), LineEnding::Newline);
        let (left, _) = doc.split(2).expect("split at a text boundary");
        assert_eq!(crate::markdown::serialise_body(&left), "| ab");
        let (_, right) = doc.split(2).expect("split at a text boundary");
        assert_eq!(crate::markdown::serialise_body(&right), "| *cd*\n\nef\n");
        let error = doc.split(100).expect_err("past the end");
        assert!(matches!(error, Error::InvalidLocation));
    }

    #[test]
    fn a_split_inside_an_unknown_inline_or_on_an_atomic_block_is_protected() {
        let unknown = chapter("a**x**b");
        for offset in 2..=5 {
            assert!(
                matches!(unknown.split(offset), Err(Error::ProtectedContent)),
                "{offset}"
            );
        }
        assert!(unknown.split(1).is_ok());
        assert!(unknown.split(6).is_ok());
        let scene = chapter(&format!("a\n\n{SCENE}\n\nb"));
        for offset in [2, 3] {
            assert!(
                matches!(scene.split(offset), Err(Error::ProtectedContent)),
                "{offset}"
            );
        }
        assert!(scene.split(1).is_ok());
        assert!(scene.split(4).is_ok());
        let only_scene = chapter(SCENE);
        assert!(only_scene.split(0).is_ok());
        assert!(only_scene.split(1).is_ok());
    }

    #[test]
    fn merging_takes_the_right_ending_and_conserves_the_visible_text() {
        let left = chapter("one\n\n| two\n").body().clone();
        let right = chapter("three\n").body().clone();
        let merged = Body::merged(&left, &right);
        assert_eq!(merged.ending(), LineEnding::Newline);
        assert_eq!(
            merged.visible_text(),
            format!("{}\n{}", left.visible_text(), right.visible_text())
        );
        let none = chapter("three").body().clone();
        assert_eq!(Body::merged(&left, &none).ending(), LineEnding::None);
        assert_eq!(merged.blocks().len(), 3);
    }

    #[test]
    fn splitting_then_merging_restores_the_text_with_one_separator() {
        let doc = chapter("ab\n\ncd");
        let (left, right) = doc.split(3).expect("split at a paragraph start");
        let merged = Body::merged(&left, &right);
        assert_eq!(left.visible_text(), "ab\n");
        assert_eq!(right.visible_text(), "cd");
        assert_eq!(merged.visible_text(), "ab\n\ncd");
    }
}
