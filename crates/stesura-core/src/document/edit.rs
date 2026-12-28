//! Edits applied to a document: replacing a range of visible text and cutting
//! or joining bodies.
//!
//! An edit never works on the tree in place. The blocks it touches are flattened
//! into one `Item` per scalar (an unknown inline is one item as wide as its raw
//! text), the splice is applied to those items, and the result is rebuilt into
//! inlines with the marks trimmed to non-space content and empty marks dropped.
//! A stanza is flattened the same way, its lines joined by one unmarked line-feed
//! item, and is cut back into lines when it is rebuilt.
//! Two sibling nodes of one mark that an edit brings together are not merged
//! (no normalisation yet, OQ-29): the model refuses the result. Blocks the range does not reach are copied
//! unchanged. The model's own constructors validate the outcome before it replaces
//! the old value, so a refused edit leaves the document equal to its previous value.

use super::model::{
    AnchorId, Block, Body, ChapterDocument, Inline, LineEnding, LitrpgBox, Mark, Paragraph,
    ParagraphStyle, PlaceholderId, ScriptElement, SectionMark, SpanAttributes, UnknownInline,
    Verse,
};
use crate::markdown::canonical_block;
use crate::{Error, Result};
use std::ops::Range;
use std::rc::Rc;

/// What one item of a flattened paragraph is.
#[derive(Debug, Clone)]
pub(super) enum Atom {
    /// One typed scalar.
    Char(char),
    /// An atomic placeholder (one U+FFFC); its reminder travels with it.
    Placeholder {
        id: PlaceholderId,
        reminder: Box<str>,
    },
    /// An atomic anchor (one U+FFFC).
    Anchor(AnchorId),
    /// An atomic footnote (one U+FFFC); its words travel with it.
    Footnote(Vec<Inline>),
    /// An unknown inline, as wide as its raw text.
    Unknown(UnknownInline),
}

/// What encloses an item: a mark, or a span with its attribute bytes.
///
/// The attributes are shared (`Rc`) because every item of a span carries them and
/// the flattened paragraph holds one item per scalar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Wrapper {
    Mark(Mark),
    Span(Rc<SpanAttributes>),
}

/// A mark or span enclosing an item, with the identity of the node it came from.
///
/// Two items in the same run share a wrapper only when they share the node: the
/// rebuild keeps distinct nodes apart, so an edit that brings two sibling nodes
/// of one mark together leaves them adjacent and the model refuses it (OQ-29).
/// Inserted text copies the enclosing wrappers of the character before it, so it
/// joins that character's node and a span keeps its attributes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Enclosing {
    pub(super) wrapper: Wrapper,
    /// The address of the source `Marked` or `Span` node. It is only compared,
    /// never dereferenced, and the document is borrowed for the whole edit, so no
    /// two live nodes share one.
    pub(super) node: usize,
}

/// One leaf of a flattened paragraph with the marks and spans enclosing it,
/// outermost first. A mark or a span is never nested in itself, because the model
/// forbids it.
#[derive(Debug, Clone)]
pub(super) struct Item {
    pub(super) marks: Vec<Enclosing>,
    pub(super) atom: Atom,
}

impl Item {
    /// Width in scalars of the visible text.
    fn len(&self) -> usize {
        match &self.atom {
            Atom::Unknown(unknown) => unknown.raw().chars().count(),
            Atom::Char(_) | Atom::Placeholder { .. } | Atom::Anchor(_) | Atom::Footnote(_) => 1,
        }
    }

    fn first_char(&self) -> Option<char> {
        match &self.atom {
            Atom::Char(c) => Some(*c),
            Atom::Placeholder { .. } | Atom::Anchor(_) | Atom::Footnote(_) => Some('\u{FFFC}'),
            Atom::Unknown(unknown) => unknown.raw().chars().next(),
        }
    }

    fn last_char(&self) -> Option<char> {
        match &self.atom {
            Atom::Unknown(unknown) => unknown.raw().chars().next_back(),
            Atom::Char(_) | Atom::Placeholder { .. } | Atom::Anchor(_) | Atom::Footnote(_) => {
                self.first_char()
            }
        }
    }

    fn is_unknown(&self) -> bool {
        matches!(self.atom, Atom::Unknown(_))
    }
}

/// The kind of text block a run of items came from, and goes back to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum BlockKind {
    Paragraph(ParagraphStyle),
    /// A stanza: its items hold one `Atom::Char('\n')` between two lines.
    Verse,
    /// A LitRPG box: typed scalars only, the line feeds among them.
    Litrpg,
}

impl BlockKind {
    /// The kind of an empty residue and of a block with no ancestry.
    const BODY: Self = Self::Paragraph(ParagraphStyle::Body);

    /// The kind of the text after a line feed typed or pasted into a block of this kind.
    fn after_line_feed(self) -> Self {
        match self {
            Self::Paragraph(ParagraphStyle::Script(element)) => {
                Self::Paragraph(ParagraphStyle::Script(element.after_line_feed()))
            }
            other => other,
        }
    }

    fn is_script(self) -> bool {
        matches!(self, Self::Paragraph(ParagraphStyle::Script(_)))
    }
}

/// The item between two lines of a stanza. It carries no mark, so a mark never
/// spans a line.
pub(super) fn line_feed() -> Item {
    Item {
        marks: Vec::new(),
        atom: Atom::Char('\n'),
    }
}

/// What remains of a block on one side of a cut.
pub(super) enum Edge {
    /// Text content. The kind is `None` for the residue of an atomic block
    /// whose U+FFFC was removed: nothing of it survives, not even a kind.
    Items(Option<BlockKind>, Vec<Item>),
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
    /// the style of the one that was split. Inside a stanza it splits the line
    /// instead, and removing the line feed between two lines joins them; the
    /// first block of the range decides the kind of the result, so a range that
    /// starts in a stanza keeps one stanza. A LitRPG box takes text the same way, blank
    /// lines included, and the text that joins it loses its marks. Inserted text takes the marks of the
    /// character immediately before the range in the same paragraph, and none when
    /// that is the paragraph start or is not typed text, so insertion at the edge of
    /// an unknown inline never extends it. The result is normalised only in part:
    /// marks are trimmed to non-space content and empty marks are removed. Adjacent
    /// marks of one kind are not merged, and an edit that would leave two of them,
    /// or an emphasis around nothing but strong, is refused (OQ-29), so a successful
    /// edit never produces an invalid document or one the parser reads differently. If the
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
    ///   covers an unknown inline or unknown block whole, would leave two adjacent
    ///   marked runs of one mark or an emphasis whose only child is strong, or removes a block
    ///   separator next to an atomic block without covering that block (including
    ///   text that would have to join an atomic block). A range covering a section
    ///   break, anchor or placeholder whole removes it. A stanza line would be left
    ///   empty or starting with a space or tab, a paragraph would have to take lines
    ///   of a stanza, or a stanza would have to join an atomic block.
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
        let body = Body::new(self.body().first_section(), next, ending)?;
        *self = self.with_body(body)?;
        Ok(range.start + replacement.chars().count())
    }

    /// Replaces each of `ranges` with `replacement`, which takes the look of the
    /// first scalar it stands in for: a word in bold is replaced in bold.
    ///
    /// `ranges` are ascending, not empty and apart from each other; each lies in
    /// one paragraph or stanza. Returns those that were replaced, in the offsets
    /// before the call. A range the document protects is left alone and is missing
    /// from the result: one that touches an unknown inline or block, or whose
    /// removal the model has no spelling for (see [`ChapterDocument::replace`]).
    ///
    /// # Errors
    ///
    /// Nothing changes on error.
    ///
    /// - [`Error::UnsupportedText`]: the replacement holds a line feed, `\r`, NUL
    ///   or U+FFFC.
    /// - [`Error::InvalidLocation`]: a range ends past the text or past its block.
    pub(crate) fn replace_in_place(
        &mut self,
        ranges: &[Range<usize>],
        replacement: &str,
    ) -> Result<Vec<Range<usize>>> {
        if replacement.contains(['\n', '\r', '\0', '\u{FFFC}']) {
            return Err(Error::UnsupportedText);
        }
        let mut blocks = self.body().blocks().to_vec();
        let mut replaced = Vec::with_capacity(ranges.len());
        // From the last to the first, so that no replacement moves a range that
        // is still to come.
        for range in ranges.iter().rev() {
            let (index, from) = locate_block(&blocks, range.start)?;
            let to = from + range.len();
            if range.is_empty() || to > block_len(&blocks[index]) {
                return Err(Error::InvalidLocation);
            }
            match replace_in_block(&blocks[index], from..to, replacement) {
                Ok(block) => {
                    blocks[index] = block;
                    replaced.push(range.clone());
                }
                Err(Error::ProtectedContent) => {}
                Err(error) => return Err(error),
            }
        }
        replaced.reverse();
        let ending = valid_ending(&blocks, self.body().ending());
        let body = Body::new(self.body().first_section(), blocks, ending)?;
        *self = self.with_body(body)?;
        Ok(replaced)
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
    /// - [`Error::ProtectedContent`]: the offset is inside an unknown inline, on an
    ///   atomic block other than at offset 0 or the end, or at a line boundary of a
    ///   stanza (a half would end or start with an empty line). A half that would be
    ///   an empty stanza is an empty body paragraph.
    pub fn split(&self, offset: usize) -> Result<(Body, Body)> {
        let blocks = self.body().blocks();
        let (index, rel) = locate_block(blocks, offset)?;
        let atomic = matches!(blocks[index], Block::SectionBreak(_) | Block::Unknown(_));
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
            Body::new(self.body().first_section(), before, LineEnding::None)?,
            Body::new(SectionMark::Unmarked, after, ending)?,
        ))
    }
}

impl Body {
    /// Joins two chapter bodies: the blocks of `left` followed by those of `right`.
    ///
    /// The visible text is `left`'s, one `\n`, then `right`'s. The merged body
    /// takes the first section of `left` and the line ending of `right`; the ending
    /// of `left` is dropped because the separator replaces it. The mark of the first
    /// section of `right` cannot be carried by this join (the section-aware merge,
    /// MR-20, inserts a break first, see the journal's merge builder), so a `right`
    /// that opens with a marked section is refused instead of losing the mark.
    ///
    /// # Errors
    ///
    /// - [`Error::ProtectedContent`]: `right` opens with a marked section.
    /// - [`Error::DuplicateIdentifier`]: the two bodies share an anchor or
    ///   placeholder identifier.
    pub fn merged(left: &Body, right: &Body) -> Result<Body> {
        if matches!(right.first_section(), SectionMark::Marked(_)) {
            return Err(Error::ProtectedContent);
        }
        let blocks = left
            .blocks()
            .iter()
            .chain(right.blocks())
            .cloned()
            .collect();
        Body::new(left.first_section(), blocks, right.ending())
    }
}

/// The block with `range`, which lies in it, replaced by text that looks like the
/// first scalar of the range.
///
/// # Errors
///
/// [`Error::ProtectedContent`]: the block is atomic, the range touches an unknown
/// inline, or the result has no canonical spelling.
fn replace_in_block(block: &Block, range: Range<usize>, replacement: &str) -> Result<Block> {
    let (Edge::Items(Some(kind), mut items), Edge::Items(_, tail)) =
        cut_block(block, range.start, range.end)?
    else {
        return Err(Error::ProtectedContent);
    };
    // What the cut leaves on the right of the start begins with the scalar whose
    // look the replacement takes.
    let (_, from_start) = cut_block(block, range.start, range.start)?;
    let marks = match from_start {
        Edge::Items(_, items) => items.first().map(|item| item.marks.clone()),
        Edge::Atomic(_) => None,
    };
    items.extend(typed(replacement, &marks.unwrap_or_default()));
    items.extend(tail);
    kind_block(kind, items)
}

/// Finds the block that holds `offset` and the offset inside it. The separator after
/// a block belongs to that block, so the position just after it is the next block's start.
pub(super) fn locate_block(blocks: &[Block], offset: usize) -> Result<(usize, usize)> {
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

impl Block {
    /// The characters it has in the visible text of its chapter.
    pub(crate) fn scalars(&self) -> usize {
        block_len(self)
    }
}

pub(super) fn block_len(block: &Block) -> usize {
    match block {
        Block::Paragraph(paragraph) => inline_len(paragraph.content()),
        // The lines, and one line feed between two of them.
        Block::Verse(verse) => {
            verse
                .lines()
                .iter()
                .map(|line| inline_len(line))
                .sum::<usize>()
                + verse.lines().len().saturating_sub(1)
        }
        Block::Litrpg(boxed) => boxed.text().chars().count(),
        Block::SectionBreak(_) | Block::Unknown(_) => 1,
    }
}

fn inline_len(content: &[Inline]) -> usize {
    content
        .iter()
        .map(|inline| match inline {
            Inline::Text(text) => text.chars().count(),
            Inline::Marked(_, children) | Inline::Span(_, children) => inline_len(children),
            Inline::Placeholder { .. } | Inline::Anchor(_) | Inline::Footnote(_) => 1,
            Inline::Unknown(unknown) => unknown.raw().chars().count(),
        })
        .sum()
}

/// Whether the block is, or holds, an unknown node.
fn contains_unknown(block: &Block) -> bool {
    fn inlines_contain_unknown(content: &[Inline]) -> bool {
        content.iter().any(|inline| match inline {
            Inline::Unknown(_) => true,
            Inline::Marked(_, children) | Inline::Span(_, children) => {
                inlines_contain_unknown(children)
            }
            Inline::Text(_)
            | Inline::Placeholder { .. }
            | Inline::Anchor(_)
            | Inline::Footnote(_) => false,
        })
    }
    match block {
        Block::Paragraph(paragraph) => inlines_contain_unknown(paragraph.content()),
        Block::Verse(verse) => verse
            .lines()
            .iter()
            .any(|line| inlines_contain_unknown(line)),
        Block::Unknown(_) => true,
        Block::Litrpg(_) | Block::SectionBreak(_) => false,
    }
}

/// Appends the leaves of a sibling list in document order, each with its marks.
pub(super) fn flatten(content: &[Inline], marks: &mut Vec<Enclosing>, items: &mut Vec<Item>) {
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
                marks.push(Enclosing {
                    wrapper: Wrapper::Mark(*mark),
                    node: std::ptr::from_ref(inline).addr(),
                });
                flatten(children, marks, items);
                marks.pop();
                continue;
            }
            Inline::Span(attributes, children) => {
                marks.push(Enclosing {
                    wrapper: Wrapper::Span(Rc::new(attributes.clone())),
                    node: std::ptr::from_ref(inline).addr(),
                });
                flatten(children, marks, items);
                marks.pop();
                continue;
            }
            Inline::Placeholder { id, reminder } => Atom::Placeholder {
                id: *id,
                reminder: reminder.clone(),
            },
            Inline::Anchor(id) => Atom::Anchor(*id),
            Inline::Footnote(words) => Atom::Footnote(words.clone()),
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
pub(super) fn split_items(mut items: Vec<Item>, at: usize) -> Result<(Vec<Item>, Vec<Item>)> {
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
pub(super) fn cut_block(block: &Block, from: usize, to: usize) -> Result<(Edge, Edge)> {
    let mut items = Vec::new();
    let kind = match block {
        // A page break has a kind and no text: what joins it keeps its own.
        Block::Paragraph(paragraph) if paragraph.element() == Some(ScriptElement::PageBreak) => {
            return Ok((Edge::residue(), Edge::residue()));
        }
        Block::Paragraph(paragraph) => {
            flatten(paragraph.content(), &mut Vec::new(), &mut items);
            BlockKind::Paragraph(paragraph.style())
        }
        Block::Verse(verse) => {
            for (index, line) in verse.lines().iter().enumerate() {
                if index > 0 {
                    items.push(line_feed());
                }
                flatten(line, &mut Vec::new(), &mut items);
            }
            BlockKind::Verse
        }
        Block::Litrpg(boxed) => {
            items = typed(boxed.text(), &[]);
            BlockKind::Litrpg
        }
        Block::Unknown(_) if from == 0 && to == 1 => return Err(Error::ProtectedContent),
        Block::SectionBreak(_) | Block::Unknown(_) => {
            // An atomic block is one scalar wide: the gap is empty at either end, or
            // it is the block itself.
            return Ok(match (from, to) {
                (0, 0) => (Edge::residue(), Edge::Atomic(block.clone())),
                (0, _) => (Edge::residue(), Edge::residue()),
                _ => (Edge::Atomic(block.clone()), Edge::residue()),
            });
        }
    };
    let (prefix, rest) = split_items(items, from)?;
    let (removed, suffix) = split_items(rest, to - from)?;
    if removed.iter().any(Item::is_unknown) {
        return Err(Error::ProtectedContent);
    }
    let kind = Some(kind);
    Ok((Edge::Items(kind, prefix), Edge::Items(kind, suffix)))
}

/// Typed items for plain text, all carrying the same marks.
pub(super) fn typed(text: &str, marks: &[Enclosing]) -> Vec<Item> {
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
    let (left, right) = match (left, right) {
        // Nothing is left of the block the range starts in: what follows keeps its look.
        (Edge::Items(Some(BlockKind::Litrpg), items), right) if items.is_empty() && !same_block => {
            (Edge::residue(), right)
        }
        (Edge::Items(Some(BlockKind::Litrpg), items), right) => {
            return assemble_in_box(items, replacement, right);
        }
        (Edge::Items(Some(_), items), right @ Edge::Items(Some(BlockKind::Litrpg), _))
            if items.is_empty() && replacement.is_empty() =>
        {
            (Edge::residue(), right)
        }
        (left @ Edge::Items(Some(kind), _), Edge::Items(Some(BlockKind::Litrpg), tail))
            if kind == BlockKind::Verse || !replacement.contains('\n') =>
        {
            return assemble_before_box(left, replacement, tail);
        }
        other => other,
    };
    // The first block decides the kind of the result: a stanza on the left keeps
    // everything that follows in one stanza, and the line feeds of the replacement
    // become line breaks of that stanza instead of block separators.
    let left = match left {
        Edge::Items(Some(BlockKind::Verse), items) => {
            return assemble_in_stanza(items, replacement, right).map(|block| vec![block]);
        }
        other => other,
    };
    let pieces: Vec<&str> = replacement.split('\n').collect();
    let last = pieces.len() - 1;
    let (left_kind, marks) = match &left {
        Edge::Items(kind, items) => (
            kind.unwrap_or(BlockKind::BODY),
            // Only an immediately preceding typed character lends its marks.
            items
                .last()
                .filter(|item| matches!(item.atom, Atom::Char(_)))
                .map(|item| item.marks.clone())
                .unwrap_or_default(),
        ),
        Edge::Atomic(_) => (BlockKind::BODY, Vec::new()),
    };
    if last == 0 {
        let piece = pieces[0];
        return match (left, right) {
            // Nothing is left of an element of a screenplay: what follows keeps its own.
            (Edge::Items(Some(own), items), Edge::Items(Some(kind), tail))
                if own.is_script() && !same_block && items.is_empty() && piece.is_empty() =>
            {
                Ok(vec![kind_block(kind, tail)?])
            }
            (Edge::Items(own_kind, mut items), Edge::Items(right_kind, tail)) => {
                items.extend(typed(piece, &marks));
                items.extend(tail);
                let kind = own_kind.or(right_kind).unwrap_or(BlockKind::BODY);
                Ok(vec![kind_block(kind, items)?])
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
    // A line feed at the start of an element of a screenplay moves it down whole.
    let moves_down = matches!(&left, Edge::Items(Some(kind), items)
        if kind.is_script() && items.is_empty() && pieces[0].is_empty() && same_block);
    let below = left_kind.after_line_feed();
    let (left_kind, last_kind) = if moves_down {
        (below, left_kind)
    } else {
        (left_kind, below)
    };
    let mut blocks = Vec::with_capacity(pieces.len());
    match left {
        Edge::Atomic(block) if pieces[0].is_empty() => blocks.push(block),
        Edge::Atomic(_) => return Err(Error::ProtectedContent),
        Edge::Items(_, mut items) => {
            items.extend(typed(pieces[0], &marks));
            blocks.push(kind_block(left_kind, items)?);
        }
    }
    for piece in &pieces[1..last] {
        blocks.push(kind_block(below, typed(piece, &[]))?);
    }
    match right {
        Edge::Atomic(block) if pieces[last].is_empty() => blocks.push(block),
        Edge::Atomic(_) => return Err(Error::ProtectedContent),
        Edge::Items(right_kind, tail) => {
            // A tail that survives from another block keeps that block's kind.
            let kind = if same_block {
                last_kind
            } else {
                right_kind.unwrap_or(last_kind)
            };
            let mut items = typed(pieces[last], &[]);
            items.extend(tail);
            blocks.push(kind_block(kind, items)?);
        }
    }
    Ok(blocks)
}

/// Joins what remains of a LitRPG box, the replacement and the right side. What
/// follows continues the box as literal text, so it loses its marks.
///
/// # Errors
///
/// [`Error::ProtectedContent`]: the right side is an atomic block that no line feed
/// parts from the text, or it holds something that is not text.
fn assemble_in_box(mut items: Vec<Item>, replacement: &str, right: Edge) -> Result<Vec<Block>> {
    let (replacement, after) = match (right, replacement.strip_suffix('\n')) {
        (Edge::Items(_, tail), _) => {
            items.extend(typed(replacement, &[]));
            items.extend(tail);
            return Ok(vec![box_block(items)?]);
        }
        (Edge::Atomic(block), Some(replacement)) => (replacement, block),
        (Edge::Atomic(_), None) => return Err(Error::ProtectedContent),
    };
    items.extend(typed(replacement, &[]));
    Ok(vec![box_block(items)?, after])
}

/// Joins `left`, which is no box, the replacement and the rest of a box on one line.
/// The first line of the rest continues the text before it; the lines after it stay a
/// box.
///
/// # Errors
///
/// As [`assemble`].
fn assemble_before_box(left: Edge, replacement: &str, mut tail: Vec<Item>) -> Result<Vec<Block>> {
    let line_feed = tail
        .iter()
        .position(|item| matches!(item.atom, Atom::Char('\n')));
    let rest = line_feed.map(|at| tail.split_off(at));
    let joined = Edge::Items(Some(BlockKind::BODY), tail);
    let mut blocks = assemble(left, replacement, joined, false)?;
    if let Some(mut rest) = rest {
        // The line feed is now the separator between the two blocks.
        rest.remove(0);
        blocks.push(box_block(rest)?);
    }
    Ok(blocks)
}

/// Joins what remains of a stanza, the replacement and the right side into one
/// stanza block. A line feed of the replacement starts a new line; only the first
/// piece takes the marks of the character before the range.
///
/// # Errors
///
/// [`Error::ProtectedContent`]: the right side is an atomic block, or a line would
/// be empty or would start with a space or tab.
fn assemble_in_stanza(mut items: Vec<Item>, replacement: &str, right: Edge) -> Result<Block> {
    let marks = items
        .last()
        .filter(|item| matches!(item.atom, Atom::Char(_)))
        .map(|item| item.marks.clone())
        .unwrap_or_default();
    for (index, piece) in replacement.split('\n').enumerate() {
        if index == 0 {
            items.extend(typed(piece, &marks));
        } else {
            items.push(line_feed());
            items.extend(typed(piece, &[]));
        }
    }
    match right {
        Edge::Items(_, tail) => items.extend(tail),
        Edge::Atomic(_) => return Err(Error::ProtectedContent),
    }
    verse_block(items)
}

/// Turns the surviving side of a split into a block: an atomic block as it is,
/// an empty residue as an empty body paragraph.
fn edge_into_block(edge: Edge) -> Result<Block> {
    match edge {
        Edge::Atomic(block) => Ok(block),
        // A stanza has no empty form, and an empty box would be one nobody opened: what
        // is left when nothing remains is an empty body paragraph.
        Edge::Items(Some(BlockKind::Verse | BlockKind::Litrpg), items) if items.is_empty() => {
            paragraph_block(ParagraphStyle::Body, items)
        }
        Edge::Items(kind, items) => kind_block(kind.unwrap_or(BlockKind::BODY), items),
    }
}

/// Builds the block of a kind from items.
///
/// # Errors
///
/// See [paragraph_block], [verse_block] and [box_block].
pub(super) fn kind_block(kind: BlockKind, items: Vec<Item>) -> Result<Block> {
    match kind {
        BlockKind::Paragraph(style) => paragraph_block(style, items),
        BlockKind::Verse => verse_block(items),
        BlockKind::Litrpg => box_block(items),
    }
}

/// Builds a LitRPG box from items. Marks have no place in its literal text and are
/// left out.
///
/// # Errors
///
/// [`Error::ProtectedContent`]: an item is not a typed scalar.
fn box_block(items: Vec<Item>) -> Result<Block> {
    let text: Option<String> = items
        .iter()
        .map(|item| match item.atom {
            Atom::Char(c) => Some(c),
            _ => None,
        })
        .collect();
    let text = text.ok_or(Error::ProtectedContent)?;
    LitrpgBox::new(&text).map(Block::Litrpg)
}

/// Builds a paragraph block from items. The block is passed through the codec
/// (see [canonical_block]) so that what an edit returns is what parsing its
/// serialisation gives back.
///
/// # Errors
///
/// [`Error::ProtectedContent`]: the block has no canonical spelling of the same width,
/// or the items hold a line feed (a paragraph cannot take lines of a stanza).
pub(super) fn paragraph_block(style: ParagraphStyle, items: Vec<Item>) -> Result<Block> {
    if items
        .iter()
        .any(|item| matches!(item.atom, Atom::Char('\n')))
    {
        return Err(Error::ProtectedContent);
    }
    let paragraph = match Paragraph::new(style, build_inlines(items, 0)) {
        Ok(paragraph) => paragraph,
        // The items come from a valid document and checked text, so the only
        // way the rebuild is invalid is a shape the model has no spelling for.
        Err(Error::InvalidDocument) => return Err(Error::ProtectedContent),
        Err(error) => return Err(error),
    };
    canonical_block(Block::Paragraph(paragraph))
}

/// Builds a stanza block from items, cutting them into lines at every line-feed
/// item. The block is passed through the codec like a paragraph (see
/// [canonical_block]).
///
/// # Errors
///
/// [`Error::ProtectedContent`]: a line is empty or starts with a space or tab, or
/// the block has no canonical spelling of the same width.
pub(super) fn verse_block(items: Vec<Item>) -> Result<Block> {
    let mut lines = Vec::new();
    let mut line_items = Vec::new();
    for item in items {
        if matches!(item.atom, Atom::Char('\n')) {
            lines.push(build_inlines(std::mem::take(&mut line_items), 0));
        } else {
            line_items.push(item);
        }
    }
    lines.push(build_inlines(line_items, 0));
    let verse = match Verse::new(lines) {
        Ok(verse) => verse,
        // The items come from a valid document and checked text, so the only
        // way the rebuild is invalid is a line the model has no spelling for.
        Err(Error::InvalidDocument) => return Err(Error::ProtectedContent),
        Err(error) => return Err(error),
    };
    canonical_block(Block::Verse(verse))
}

/// The line ending the model accepts: a final empty body paragraph forbids
/// [`LineEnding::Newline`].
pub(super) fn valid_ending(blocks: &[Block], ending: LineEnding) -> LineEnding {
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
        let Some(mark) = items[start].marks.get(depth).cloned() else {
            start += 1;
            continue;
        };
        let mut end = start + 1;
        while end < items.len() && items[end].marks.get(depth) == Some(&mark) {
            end += 1;
        }
        // A span may start or end with a space: only marks are trimmed.
        if matches!(mark.wrapper, Wrapper::Span(_)) {
            start = end;
            continue;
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
/// items sharing the mark node at `depth` form one `Marked` node; items of two
/// nodes of one mark stay two nodes, which the model then refuses. Consecutive
/// typed scalars form one `Text`.
pub(super) fn build_inlines(mut items: Vec<Item>, depth: usize) -> Vec<Inline> {
    while trim_mark_edges(&mut items, depth) {}
    let mut inlines = Vec::new();
    let mut text = String::new();
    let mut rest = items.into_iter().peekable();
    while let Some(item) = rest.next() {
        let Some(mark) = item.marks.get(depth).cloned() else {
            match item.atom {
                Atom::Char(c) => text.push(c),
                Atom::Placeholder { id, reminder } => {
                    flush_text(&mut text, &mut inlines);
                    inlines.push(Inline::Placeholder { id, reminder });
                }
                Atom::Anchor(id) => {
                    flush_text(&mut text, &mut inlines);
                    inlines.push(Inline::Anchor(id));
                }
                Atom::Footnote(words) => {
                    flush_text(&mut text, &mut inlines);
                    inlines.push(Inline::Footnote(words));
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
        let children = build_inlines(run, depth + 1);
        inlines.push(match mark.wrapper {
            Wrapper::Mark(mark) => Inline::Marked(mark, children),
            Wrapper::Span(attributes) => Inline::Span(SpanAttributes::clone(&attributes), children),
        });
    }
    flush_text(&mut text, &mut inlines);
    take_in_footnotes(inlines)
}

/// Puts a footnote that stands directly before an underline or a span inside it, as
/// its first character: side by side their sources would read as one construct (see
/// [`Inline::Footnote`]). No character moves.
fn take_in_footnotes(mut siblings: Vec<Inline>) -> Vec<Inline> {
    // From the last to the first, so that of two footnotes in a row both go in.
    for index in (1..siblings.len()).rev() {
        let is_followed = matches!(
            &siblings[index - 1..=index],
            [
                Inline::Footnote(_),
                Inline::Marked(Mark::Underline, _) | Inline::Span(..)
            ]
        );
        if !is_followed {
            continue;
        }
        let footnote = siblings.remove(index - 1);
        if let Inline::Marked(_, children) | Inline::Span(_, children) = &mut siblings[index - 1] {
            children.insert(0, footnote);
            // The one that was first inside can be an underline or a span too.
            *children = take_in_footnotes(std::mem::take(children));
        }
    }
    siblings
}

fn flush_text(text: &mut String, inlines: &mut Vec<Inline>) {
    if !text.is_empty() {
        inlines.push(Inline::Text(std::mem::take(text)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::markdown::{parse_chapter, serialise_body, serialise_chapter};
    use uuid::Uuid;

    const SCENE: &str = "***";
    const ANCHOR: &str = "[]{#a-00000000-0000-4000-8000-000000000002}";
    const PLACEHOLDER: &str = "[note]{#p-00000000-0000-4000-8000-000000000003 .placeholder}";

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

    fn stanza_lines(chapter: &ChapterDocument, block: usize) -> Vec<Vec<Inline>> {
        match &chapter.body().blocks()[block] {
            Block::Verse(verse) => verse.lines().to_vec(),
            other => panic!("not a stanza: {other:?}"),
        }
    }

    #[test]
    fn text_typed_in_a_stanza_line_keeps_a_canonical_stanza() {
        let doc = applied("| ab\n| cd", 1..1, "X");
        assert_eq!(markdown(&doc), "| aXb\n| cd");
        assert_eq!(stanza_lines(&doc, 0).len(), 2);
        assert_eq!(markdown(&applied("| ab\n| cd", 3..4, "")), "| ab\n| d");
        assert_eq!(markdown(&applied("| ab\n| cd", 5..5, "!")), "| ab\n| cd!");
        assert_eq!(
            markdown(&applied("| *ab*\n| cd", 1..1, "X")),
            "| *aXb*\n| cd"
        );
    }

    #[test]
    fn a_line_feed_inside_a_stanza_line_splits_the_line_and_removing_it_joins() {
        let split = applied("| ab\n| cd", 1..1, "\n");
        assert_eq!(markdown(&split), "| a\n| b\n| cd");
        assert_eq!(stanza_lines(&split, 0).len(), 3);
        let joined = applied("| a\n| b\n| cd", 1..2, "");
        assert_eq!(markdown(&joined), "| ab\n| cd");
        let marked = applied("| *ab*\n| cd", 1..1, "\n");
        assert_eq!(markdown(&marked), "| *a*\n| *b*\n| cd");
    }

    #[test]
    fn an_edit_that_leaves_an_empty_or_space_led_stanza_line_is_protected() {
        for (source, from, to, replacement) in [
            ("| a\n| b", 0, 1, ""),
            ("| a\n| b", 2, 3, ""),
            ("| a", 0, 1, ""),
            ("| ab\n| c", 0, 1, " "),
            ("| ab\n| c", 0, 0, " "),
            ("| ab\n| c", 2, 2, "\n"),
            ("| ab\n| c", 3, 3, "\n"),
            ("| ab\n| c", 1, 1, "\n\n"),
        ] {
            let error = refused(source, range(from, to), replacement);
            assert!(
                matches!(error, Error::ProtectedContent),
                "{source:?} {from}..{to} {replacement:?}: {error:?}"
            );
        }
    }

    #[test]
    fn joining_blocks_at_a_stanza_follows_the_kind_of_the_first_block() {
        let stanza_first = applied("| a\n| b\n\nlast", 3..4, "");
        assert_eq!(markdown(&stanza_first), "| a\n| blast");
        let error = refused("first\n\n| a\n| b", 5..6, "");
        assert!(matches!(error, Error::ProtectedContent), "{error:?}");
        let one_line_tail = applied("first\n\n| a\n| b", 5..8, "");
        assert_eq!(markdown(&one_line_tail), "firstb");
    }

    #[test]
    fn a_stanza_survives_a_range_over_the_blocks_around_it() {
        let doc = applied("one\n\n| a\n| b\n\ntwo", 1..2, "");
        assert_eq!(markdown(&doc), "oe\n\n| a\n| b\n\ntwo");
        let doc = applied("one\n\n| a\n| b\n\ntwo", 2..9, "X\nY");
        assert_eq!(markdown(&doc), "onX\n\nYwo");
    }

    #[test]
    fn a_range_that_cuts_into_an_unknown_inline_of_a_stanza_is_protected() {
        let error = refused("| a _xy_ b\n| c", 3..4, "");
        assert!(matches!(error, Error::ProtectedContent), "{error:?}");
    }

    #[test]
    fn splitting_inside_a_stanza_keeps_it_a_stanza_on_both_sides() {
        let doc = chapter("| ab\n| cd");
        let (left, right) = doc.split(1).expect("split inside a line");
        assert_eq!(serialise_body(&left), "| a");
        assert_eq!(serialise_body(&right), "| b\n| cd");
        let (left, right) = doc.split(5).expect("split at the end");
        assert_eq!(serialise_body(&left), "| ab\n| cd");
        assert_eq!(right.visible_text(), "");
        let (left, right) = doc.split(0).expect("split at the start");
        assert_eq!(left.visible_text(), "");
        assert_eq!(serialise_body(&right), "| ab\n| cd");
    }

    #[test]
    fn splitting_at_a_line_boundary_of_a_stanza_is_protected() {
        let doc = chapter("| ab\n| cd");
        for offset in [2, 3] {
            let error = doc.split(offset).expect_err("an empty line would remain");
            assert!(
                matches!(error, Error::ProtectedContent),
                "{offset}: {error:?}"
            );
        }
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
        let doc = applied("[ab]{.flush}\n\ncd\n\nef", 1..7, "");
        assert_eq!(markdown(&doc), "[af]{.flush}");
        let tail = applied("[ab]{.flush}\n\ncd", 1..4, "X\nY");
        assert_eq!(markdown(&tail), "[aX]{.flush}\n\nYd");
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
    fn an_edit_inside_a_span_keeps_its_attribute_bytes() {
        let source = "a [Ciao]{.nuovo #r k=\"due parole\"} b";
        let attributes = ".nuovo #r k=\"due parole\"";
        // Visible text: "a Ciao b". Insert, delete and replace inside the span.
        assert_eq!(
            markdown(&applied(source, 4..4, "X")),
            format!("a [CiXao]{{{attributes}}} b")
        );
        assert_eq!(
            markdown(&applied(source, 2..3, "")),
            format!("a [iao]{{{attributes}}} b")
        );
        assert_eq!(
            markdown(&applied(source, 3..5, "OO")),
            format!("a [COOo]{{{attributes}}} b")
        );
        // Text typed at the end of the span joins it; at its start it does not.
        assert_eq!(
            markdown(&applied(source, 6..6, "!")),
            format!("a [Ciao!]{{{attributes}}} b")
        );
        assert_eq!(
            markdown(&applied(source, 2..2, "!")),
            format!("a !{}", &source[2..])
        );
    }

    #[test]
    fn removing_the_whole_text_of_a_span_removes_the_span() {
        assert_eq!(markdown(&applied("a [Ciao]{.x} b", 2..6, "")), "a  b");
        let doc = applied("[ab]{.x} [cd]{.x}", 1..4, "");
        assert_eq!(markdown(&doc), "[a]{.x}[d]{.x}");
    }

    #[test]
    fn a_split_inside_a_span_keeps_the_attributes_on_both_sides() {
        let doc = applied("[abcd]{.x}", 2..2, "\n");
        assert_eq!(markdown(&doc), "[ab]{.x}\n\n[cd]{.x}");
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
        let before = applied("a__x__b", 1..1, "Q");
        let after = applied("a__x__b", 6..6, "Q");
        for (doc, text_before, text_after) in [(before, "aQ", "b"), (after, "a", "Qb")] {
            let inlines = content(&doc, 0);
            assert_eq!(inlines.len(), 3, "{inlines:?}");
            assert_eq!(inlines[0], Inline::Text(text_before.to_owned()));
            assert!(matches!(&inlines[1], Inline::Unknown(u) if u.raw() == "__x__"));
            assert_eq!(inlines[2], Inline::Text(text_after.to_owned()));
        }
    }

    #[test]
    fn a_range_that_touches_an_unknown_inline_inside_is_protected() {
        let cases = [
            ("a__x__b", range(0, 3), "ends inside"),
            ("a__x__b", range(3, 7), "starts inside"),
            ("a__x__b", range(1, 6), "covers whole"),
            ("a__x__b", range(0, 7), "covers whole with neighbours"),
            ("a__x__b", range(3, 3), "insertion inside"),
            ("a__x__b", range(2, 5), "inside only"),
        ];
        for (source, span, name) in cases {
            let error = refused(source, span, "Z");
            assert!(matches!(error, Error::ProtectedContent), "{name}");
        }
        let error = refused("a__x__b", range(1, 6), "");
        assert!(matches!(error, Error::ProtectedContent));
    }

    #[test]
    fn a_range_that_covers_an_anchor_and_ends_inside_an_unknown_inline_is_protected() {
        let source = format!("{ANCHOR}__x__");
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
                .all(|block| !matches!(block, Block::SectionBreak(_)))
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
    fn markers_take_no_offset_and_survive_edits() {
        let (first, second) = (
            "[]{#s-00000000-0000-4000-8000-000000000001}",
            "[]{#s-00000000-0000-4000-8000-000000000002}",
        );
        let source = format!("{first}\n\na\n\n***\n\n{second}\n\nb");
        assert_eq!(chapter(&source).body().visible_text(), "a\n\u{FFFC}\nb");
        let at_start = applied(&source, 0..0, "x");
        assert_eq!(
            markdown(&at_start),
            format!("{first}\n\nxa\n\n***\n\n{second}\n\nb")
        );
        let at_end = applied(&source, 5..5, "!");
        assert_eq!(
            markdown(&at_end),
            format!("{first}\n\na\n\n***\n\n{second}\n\nb!")
        );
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
    fn an_edit_beside_a_placeholder_keeps_its_identifier_and_reminder() {
        let source = format!("a{PLACEHOLDER}b");
        let doc = applied(&source, 0..1, "Z");
        let expected = Inline::Placeholder {
            id: PlaceholderId::from_uuid(
                Uuid::parse_str("00000000-0000-4000-8000-000000000003").unwrap(),
            ),
            reminder: "note".into(),
        };
        assert_eq!(
            content(&doc, 0),
            vec![
                Inline::Text("Z".to_owned()),
                expected.clone(),
                Inline::Text("b".to_owned())
            ]
        );
        let doc = applied(&source, 2..3, "Y");
        assert_eq!(
            content(&doc, 0),
            vec![
                Inline::Text("a".to_owned()),
                expected,
                Inline::Text("Y".to_owned())
            ]
        );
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
    fn an_edit_that_would_leave_adjacent_equal_marks_is_refused() {
        // OQ-29: no normalisation in this milestone, so the siblings are not merged.
        for (source, span) in [
            ("*ab* *cd*", range(2, 3)),
            ("**a** x **b**", range(1, 4)),
            ("[a]{.underline} ~~x~~ [b]{.underline}", range(1, 4)),
        ] {
            let error = refused(source, span, "");
            assert!(
                matches!(error, Error::ProtectedContent),
                "{source}: {error:?}"
            );
        }
    }

    #[test]
    fn editing_inside_one_bold_run_keeps_it_one_run() {
        let doc = applied("**ab**", 1..1, "X");
        assert_eq!(markdown(&doc), "**aXb**");
        assert_eq!(content(&doc, 0).len(), 1);
    }

    #[test]
    fn an_edit_that_leaves_emphasis_around_only_strong_is_refused() {
        let error = refused("***a** b*", range(1, 3), "");
        assert!(matches!(error, Error::ProtectedContent), "{error:?}");
        let doc = applied("***a* b**", 1..3, "");
        assert_eq!(markdown(&doc), "***a***");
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
        let unknown = chapter("a__x__b");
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
        let merged = Body::merged(&left, &right).unwrap();
        assert_eq!(merged.ending(), LineEnding::Newline);
        assert_eq!(
            merged.visible_text(),
            format!("{}\n{}", left.visible_text(), right.visible_text())
        );
        let none = chapter("three").body().clone();
        assert_eq!(
            Body::merged(&left, &none).unwrap().ending(),
            LineEnding::None
        );
        assert_eq!(merged.blocks().len(), 3);
    }

    #[test]
    fn merging_bodies_that_share_an_anchor_is_a_typed_error() {
        let left = chapter(&format!("a{ANCHOR}")).body().clone();
        let right = chapter(&format!("b{ANCHOR}")).body().clone();
        assert!(matches!(
            Body::merged(&left, &right),
            Err(Error::DuplicateIdentifier)
        ));
    }

    #[test]
    fn merging_refuses_a_right_body_that_opens_with_a_marked_section() {
        let marked = format!("[]{{#s-{}}}\n\nx", Uuid::from_u128(7).hyphenated());
        let left = chapter("alpha").body().clone();
        let right = chapter(&marked).body().clone();
        assert!(matches!(right.first_section(), SectionMark::Marked(_)));
        let before = left.visible_text();
        assert!(matches!(
            Body::merged(&left, &right),
            Err(Error::ProtectedContent)
        ));
        assert_eq!(left.visible_text(), before);
        let plain = chapter("beta").body().clone();
        let joined = Body::merged(&left, &plain).unwrap();
        assert_eq!(joined.visible_text(), "alpha\nbeta");
    }

    #[test]
    fn splitting_then_merging_restores_the_text_with_one_separator() {
        let doc = chapter("ab\n\ncd");
        let (left, right) = doc.split(3).expect("split at a paragraph start");
        let merged = Body::merged(&left, &right).unwrap();
        assert_eq!(left.visible_text(), "ab\n");
        assert_eq!(right.visible_text(), "cd");
        assert_eq!(merged.visible_text(), "ab\n\ncd");
    }

    /// The source after replacing `ranges`, and the ranges that were replaced.
    fn replaced_in_place(
        source: &str,
        ranges: &[Range<usize>],
        replacement: &str,
    ) -> (String, Vec<Range<usize>>) {
        let mut chapter = chapter(source);
        let done = chapter.replace_in_place(ranges, replacement).unwrap();
        (markdown(&chapter), done)
    }

    #[test]
    fn a_replacement_in_place_keeps_the_look_of_what_it_replaces() {
        for (source, range, expected) in [
            ("Un **lume** qui\n", 3..7, "Un **faro** qui\n"),
            ("Un *lume* qui\n", 3..7, "Un *faro* qui\n"),
            ("**lume** qui\n", 0..4, "**faro** qui\n"),
            ("Un **bel** lume\n", 7..11, "Un **bel** faro\n"),
            ("Un **lu**me\n", 3..7, "Un **faro**\n"),
            ("Un lu**me**\n", 3..7, "Un faro\n"),
        ] {
            let (after, done) = replaced_in_place(source, std::slice::from_ref(&range), "faro");
            assert_eq!(after, expected, "{source}");
            assert_eq!(done, [range], "{source}");
        }
    }

    #[test]
    fn many_ranges_are_replaced_at_once_across_paragraphs_and_stanzas() {
        let source = "Un lume, un **lume**.\n\n***\n\n| Il lume\n| lume\n";
        let text: Vec<char> = chapter(source).body().visible_text().chars().collect();
        let lume: Vec<char> = "lume".chars().collect();
        let ranges: Vec<Range<usize>> = (0..=text.len() - 4)
            .filter(|&at| text[at..at + 4] == lume[..])
            .map(|at| at..at + 4)
            .collect();
        assert_eq!(ranges.len(), 4);
        let (after, done) = replaced_in_place(source, &ranges, "faro 🌱");
        assert_eq!(after, source.replace("lume", "faro 🌱"));
        assert_eq!(done, ranges);
        let (after, _) = replaced_in_place("Un lume qui\n", std::slice::from_ref(&(3..8)), "");
        assert_eq!(after, "Un qui\n");
    }

    #[test]
    fn a_protected_range_is_left_alone_and_the_others_are_replaced() {
        let source = "lume `lume` lume\n";
        let (after, done) = replaced_in_place(source, &[0..4, 6..10, 12..16], "faro");
        assert_eq!(after, "faro `lume` faro\n");
        assert_eq!(done, [0..4, 12..16]);
    }

    #[test]
    fn a_replacement_in_place_refuses_text_and_places_that_cannot_be() {
        let source = "Un lume\n\nQui\n";
        let before = chapter(source);
        for (range, text, error) in [
            (3..7, "a\nb", Error::UnsupportedText),
            (3..7, "\u{FFFC}", Error::UnsupportedText),
            (5..9, "x", Error::InvalidLocation),
            (3..70, "x", Error::InvalidLocation),
        ] {
            let mut edited = before.clone();
            let refused = edited
                .replace_in_place(std::slice::from_ref(&range), text)
                .unwrap_err();
            assert_eq!(refused.to_string(), error.to_string());
            assert_eq!(edited, before);
        }
    }
}
