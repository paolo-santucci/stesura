//! Formatted passages taken out of a chapter and put back.
//!
//! [`ChapterDocument::replace`] moves plain text only, so a passage that is cut
//! to the Darlings or pasted inside Stesura would lose its marks, its scene
//! breaks and its placeholders. A fragment is that passage as a [`Body`] of its
//! own: its visible text is exactly the text of the range it was taken from, and
//! putting it back where it was cut gives the chapter it came from.
//!
//! Both operations read a chapter and return new values, so a refusal leaves
//! nothing behind.

use super::edit::{
    block_len, cut_block, kind_block, locate_block, split_items, Atom, BlockKind, Edge, Item,
};
use super::format::renested;
use super::model::{
    AnchorId, Block, Body, ChapterDocument, Inline, LineEnding, Paragraph, ParagraphStyle,
    PlaceholderId, SectionMark, Verse,
};
use crate::markdown::demote::InTextId;
use crate::{Error, Result};
use std::collections::HashSet;
use std::ops::Range;

/// One block of the text being rebuilt around an insertion, kept as items while
/// a neighbour can still join it.
enum Piece {
    Text(BlockKind, Vec<Item>),
    Atomic(Block),
}

impl Piece {
    fn of_edge(edge: Edge) -> Self {
        match edge {
            Edge::Items(kind, items) => Self::Text(
                kind.unwrap_or(BlockKind::Paragraph(ParagraphStyle::Body)),
                items,
            ),
            Edge::Atomic(block) => Self::Atomic(block),
        }
    }

    /// Whether the piece is typed scalars only, which a LitRPG box can hold.
    fn is_literal(&self) -> bool {
        matches!(self, Self::Text(_, items)
            if items.iter().all(|item| matches!(item.atom, Atom::Char(_))))
    }

    /// A whole block as a piece: what is right of a cut at its start.
    fn of_block(block: &Block) -> Result<Self> {
        cut_block(block, 0, 0).map(|(_, whole)| Self::of_edge(whole))
    }

    fn is_empty_text(&self) -> bool {
        matches!(self, Self::Text(_, items) if items.is_empty())
    }

    fn into_block(self) -> Result<Block> {
        match self {
            Self::Text(kind, items) => kind_block(kind, renested(items)),
            Self::Atomic(block) => Ok(block),
        }
    }
}

impl ChapterDocument {
    /// The passage of `range` as a body of its own, with its formatting.
    ///
    /// The visible text of the result is the visible text of the range. A
    /// separator at an edge of the range becomes an empty paragraph there, so
    /// nothing of the passage is lost.
    ///
    /// # Errors
    ///
    /// - [`Error::InvalidLocation`]: the range is reversed or ends past the text.
    /// - [`Error::ProtectedContent`]: the range touches an unknown inline or block,
    ///   which no edit may remove or copy.
    pub(crate) fn fragment(&self, range: Range<usize>) -> Result<Body> {
        if range.start > range.end {
            return Err(Error::InvalidLocation);
        }
        let blocks = self.body().blocks();
        let (first, from) = locate_block(blocks, range.start)?;
        let (last, to) = locate_block(blocks, range.end)?;
        let mut taken = Vec::new();
        // From the block where the range starts to the one where it ends: each
        // gives the part of it inside the range.
        for (index, block) in blocks.iter().enumerate().take(last + 1).skip(first) {
            let start = if index == first { from } else { 0 };
            let end = if index == last { to } else { block_len(block) };
            taken.extend(part_of(block, start..end)?);
        }
        Body::new(SectionMark::Unmarked, taken, LineEnding::None)
    }

    /// This chapter with `fragment` inserted at `offset`, and the number of
    /// scalars the visible text grew by there.
    ///
    /// The first block of the fragment continues the text before the offset and
    /// the last one the text after it when they are of one kind (prose with
    /// prose, stanza with stanza); otherwise they stay blocks of their own. An
    /// empty side takes the block next to it whole, with its style. Inside a LitRPG box
    /// a passage of words alone is typed as it is, one line per paragraph.
    ///
    /// # Errors
    ///
    /// - [`Error::InvalidLocation`]: `offset` is past the end of the text.
    /// - [`Error::ProtectedContent`]: `offset` is inside an unknown inline, or a
    ///   joined block has no spelling.
    /// - [`Error::DuplicateIdentifier`]: the fragment holds an anchor or
    ///   placeholder the chapter holds too (see [`with_fresh_identifiers`]).
    pub(crate) fn with_fragment_at(&self, offset: usize, fragment: &Body) -> Result<(Self, usize)> {
        let blocks = self.body().blocks();
        let (index, rel) = locate_block(blocks, offset)?;
        let (before, after) = cut_block(&blocks[index], rel, rel)?;
        let passage = fragment
            .blocks()
            .iter()
            .map(Piece::of_block)
            .collect::<Result<Vec<_>>>()?;
        // A passage with a box of its own keeps its blocks: it may be going back to
        // where it was cut.
        let has_box = |block: &Block| matches!(block, Block::Litrpg(_));
        if has_box(&blocks[index])
            && !fragment.blocks().iter().any(has_box)
            && passage.iter().all(Piece::is_literal)
        {
            let mut document = self.clone();
            let text = fragment.visible_text();
            document.replace(offset..offset, &text)?;
            return Ok((document, text.chars().count()));
        }
        let mut pieces = vec![Piece::of_edge(before)];
        for (position, piece) in passage.into_iter().enumerate() {
            if position == 0 {
                join_last(&mut pieces, piece);
            } else {
                pieces.push(piece);
            }
        }
        join_last(&mut pieces, Piece::of_edge(after));
        let inserted = pieces
            .into_iter()
            .map(Piece::into_block)
            .collect::<Result<Vec<_>>>()?;
        let mut next = blocks.to_vec();
        next.splice(index..=index, inserted);
        let document = self.with_blocks(next)?;
        let grown = document.body().offsets().len() - self.body().offsets().len();
        Ok((document, grown))
    }
}

/// Puts `next` after the last piece, joined to it when both are text of one kind
/// or when either is empty.
fn join_last(pieces: &mut Vec<Piece>, next: Piece) {
    let Some(last) = pieces.pop() else {
        pieces.push(next);
        return;
    };
    if last.is_empty_text() && !next.is_empty_text() {
        pieces.push(next);
        return;
    }
    if next.is_empty_text() {
        pieces.push(last);
        return;
    }
    match (last, next) {
        (Piece::Text(kind, mut items), Piece::Text(other, tail)) if joins(kind, other) => {
            items.extend(tail);
            pieces.push(Piece::Text(kind, items));
        }
        (last, next) => pieces.extend([last, next]),
    }
}

/// Whether text of the two kinds can share a block: prose with prose whatever its
/// style, a stanza only with a stanza and a box only with a box.
fn joins(left: BlockKind, right: BlockKind) -> bool {
    let is_prose = |kind| matches!(kind, BlockKind::Paragraph(_));
    left == right || (is_prose(left) && is_prose(right))
}

/// The blocks that hold the part of `block` inside `range`; never empty, because
/// a range that only touches the edge of a block still takes its separator.
fn part_of(block: &Block, range: Range<usize>) -> Result<Vec<Block>> {
    // Refuses an unknown node inside the range, as cutting it out does.
    cut_block(block, range.start, range.end)?;
    let (_, tail) = cut_block(block, range.start, range.start)?;
    let (kind, items) = match tail {
        Edge::Atomic(whole) if range == (0..1) => return Ok(vec![whole]),
        Edge::Atomic(_) => return Ok(vec![empty_paragraph()?]),
        Edge::Items(kind, items) => (
            kind.unwrap_or(BlockKind::Paragraph(ParagraphStyle::Body)),
            items,
        ),
    };
    let (mut items, _) = split_items(items, range.len())?;
    let BlockKind::Verse = kind else {
        return Ok(vec![kind_block(kind, items)?]);
    };
    // A stanza has no empty line, so a line break at an edge of the passage
    // becomes the separator of an empty paragraph.
    let is_break = |item: Option<&Item>| matches!(item.map(|i| &i.atom), Some(Atom::Char('\n')));
    let mut parts = Vec::new();
    if is_break(items.first()) {
        items.remove(0);
        parts.push(empty_paragraph()?);
    }
    let ends_in_break = is_break(items.last());
    if ends_in_break {
        items.pop();
    }
    parts.push(if items.is_empty() {
        empty_paragraph()?
    } else {
        kind_block(kind, items)?
    });
    if ends_in_break {
        parts.push(empty_paragraph()?);
    }
    Ok(parts)
}

fn empty_paragraph() -> Result<Block> {
    Paragraph::new(ParagraphStyle::Body, Vec::new()).map(Block::Paragraph)
}

/// `fragment` with every anchor and placeholder whose identifier is in `taken`
/// given a fresh one, and every section break in `taken` left without one.
///
/// A passage that was cut comes back with its own identifiers, so a placeholder
/// keeps its identity when its text moves; a passage that was copied cannot,
/// because an identifier names one place in the book.
///
/// # Errors
///
/// None for a valid body: replacing an identifier breaks no rule of the model.
pub(crate) fn with_fresh_identifiers(fragment: &Body, taken: &HashSet<InTextId>) -> Result<Body> {
    let mut blocks = Vec::with_capacity(fragment.blocks().len());
    for block in fragment.blocks() {
        blocks.push(match block {
            Block::Paragraph(paragraph) => Block::Paragraph(Paragraph::new(
                paragraph.style(),
                fresh_inlines(paragraph.content(), taken),
            )?),
            Block::Verse(verse) => Block::Verse(Verse::new(
                verse
                    .lines()
                    .iter()
                    .map(|line| fresh_inlines(line, taken))
                    .collect(),
            )?),
            Block::SectionBreak(SectionMark::Marked(id))
                if taken.contains(&InTextId::Section(*id)) =>
            {
                Block::SectionBreak(SectionMark::Unmarked)
            }
            Block::Litrpg(_) | Block::SectionBreak(_) | Block::Unknown(_) => block.clone(),
        });
    }
    Body::new(SectionMark::Unmarked, blocks, fragment.ending())
}

fn fresh_inlines(content: &[Inline], taken: &HashSet<InTextId>) -> Vec<Inline> {
    content
        .iter()
        .map(|inline| match inline {
            Inline::Placeholder { id, reminder } if taken.contains(&InTextId::Placeholder(*id)) => {
                Inline::Placeholder {
                    id: PlaceholderId::new(),
                    reminder: reminder.clone(),
                }
            }
            Inline::Anchor(id) if taken.contains(&InTextId::Anchor(*id)) => {
                Inline::Anchor(AnchorId::new())
            }
            Inline::Marked(mark, children) => Inline::Marked(*mark, fresh_inlines(children, taken)),
            Inline::Span(attributes, children) => {
                Inline::Span(attributes.clone(), fresh_inlines(children, taken))
            }
            other => other.clone(),
        })
        .collect()
}

/// Adds the identifiers the text of `body` holds to `ids`.
pub(crate) fn collect_identifiers(body: &Body, ids: &mut HashSet<InTextId>) {
    for section in body.sections() {
        if let SectionMark::Marked(id) = section {
            ids.insert(InTextId::Section(id));
        }
    }
    for block in body.blocks() {
        match block {
            Block::Paragraph(paragraph) => collect_inlines(paragraph.content(), ids),
            Block::Verse(verse) => verse
                .lines()
                .iter()
                .for_each(|line| collect_inlines(line, ids)),
            Block::Litrpg(_) | Block::SectionBreak(_) | Block::Unknown(_) => {}
        }
    }
}

fn collect_inlines(content: &[Inline], ids: &mut HashSet<InTextId>) {
    for inline in content {
        match inline {
            Inline::Placeholder { id, .. } => {
                ids.insert(InTextId::Placeholder(*id));
            }
            Inline::Anchor(id) => {
                ids.insert(InTextId::Anchor(*id));
            }
            Inline::Marked(_, children) | Inline::Span(_, children) => {
                collect_inlines(children, ids);
            }
            Inline::Text(_) | Inline::Footnote(_) | Inline::Unknown(_) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::markdown::{parse_chapter, serialise_body, serialise_chapter};
    use uuid::Uuid;

    const NOTE: &str = "[controllare]{#p-00000000-0000-4000-8000-000000000003 .placeholder}";

    fn chapter(source: &str) -> ChapterDocument {
        parse_chapter(Uuid::from_u128(1), None, source)
    }

    /// Cuts every possible range out of `source` and puts the fragment back at
    /// the cut. The text must come back whatever the range; where the cut kept
    /// one block on each side, so must the bytes.
    fn round_trips(source: &str) {
        let whole = chapter(source);
        let text: Vec<char> = whole.body().visible_text().chars().collect();
        let mut tried = 0;
        for start in 0..text.len() {
            for end in start + 1..=text.len() {
                let Ok(fragment) = whole.fragment(start..end) else {
                    continue;
                };
                let passage: String = text[start..end].iter().collect();
                assert_eq!(fragment.visible_text(), passage, "{start}..{end}");
                let mut cut = whole.clone();
                if cut.replace(start..end, "").is_err() {
                    continue;
                }
                let Ok((back, grown)) = cut.with_fragment_at(start, &fragment) else {
                    continue;
                };
                tried += 1;
                let rest = cut.body().visible_text();
                let returned = back.body().visible_text();
                let head: String = rest.chars().take(start).collect();
                let tail: String = rest.chars().skip(start).collect();
                assert!(returned.starts_with(&head), "{start}..{end}: {returned:?}");
                assert!(returned.ends_with(&tail), "{start}..{end}: {returned:?}");
                assert_eq!(returned.chars().count(), rest.chars().count() + grown);
                assert!(
                    returned.contains(passage.trim_matches('\n')),
                    "{start}..{end}"
                );
            }
        }
        assert!(tried > 0);
    }

    #[test]
    fn a_passage_cut_and_put_back_keeps_its_text_for_every_range() {
        round_trips("È *una **città** di* notte\n\nseconda ~~riga~~");
        round_trips("uno\n\n***\n\ndue 🌱 tre");
        round_trips(&format!("prima {NOTE} dopo\n\nfine"));
        round_trips("prosa\n\n| verso uno\n| verso *due*\n\nprosa");
    }

    #[test]
    fn a_passage_inside_a_paragraph_comes_back_byte_for_byte() {
        for (source, range) in [
            ("È *una **città** di* notte", 3..9),
            ("un *corsivo* qui", 5..7),
            ("uno due tre", 4..8),
        ] {
            let whole = chapter(source);
            let fragment = whole.fragment(range.clone()).unwrap();
            let mut cut = whole.clone();
            cut.replace(range.clone(), "").unwrap();
            let (back, grown) = cut.with_fragment_at(range.start, &fragment).unwrap();
            assert_eq!(serialise_chapter(&back), source);
            assert_eq!(grown, range.len());
        }
    }

    #[test]
    fn whole_paragraphs_come_back_with_their_scene_break() {
        let source = "uno\n\ndue\n\n***\n\ntre";
        let whole = chapter(source);
        // "\ndue\n￼": from the end of the first paragraph to the scene break.
        let fragment = whole.fragment(3..9).unwrap();
        assert_eq!(serialise_body(&fragment), "\n\ndue\n\n***");
        let mut cut = whole.clone();
        cut.replace(3..9, "").unwrap();
        assert_eq!(serialise_chapter(&cut), "uno\n\ntre");
        let (back, _) = cut.with_fragment_at(3, &fragment).unwrap();
        assert_eq!(serialise_chapter(&back), source);
    }

    #[test]
    fn a_stanza_put_in_the_middle_of_prose_stays_a_stanza() {
        let stanza = chapter("| verso uno\n| verso due");
        let fragment = stanza.fragment(0..19).unwrap();
        let (mixed, grown) = chapter("primadopo").with_fragment_at(5, &fragment).unwrap();
        assert_eq!(
            mixed.body().visible_text(),
            "prima\nverso uno\nverso due\ndopo"
        );
        assert_eq!(grown, 21);
    }

    #[test]
    fn an_unknown_node_is_never_taken_and_a_bad_range_is_refused() {
        let whole = chapter("a `codice` b");
        assert!(matches!(whole.fragment(0..5), Err(Error::ProtectedContent)));
        #[allow(clippy::reversed_empty_ranges)]
        let reversed = whole.fragment(3..1);
        assert!(matches!(reversed, Err(Error::InvalidLocation)));
        assert!(matches!(
            chapter("abc").fragment(0..4),
            Err(Error::InvalidLocation)
        ));
    }

    #[test]
    fn identifiers_already_in_the_book_are_replaced_and_the_others_kept() {
        let whole = chapter(&format!("prima {NOTE} dopo"));
        let fragment = whole.fragment(0..7).unwrap();
        let unchanged = with_fresh_identifiers(&fragment, &HashSet::new()).unwrap();
        assert_eq!(unchanged, fragment);
        let mut taken = HashSet::new();
        collect_identifiers(whole.body(), &mut taken);
        assert_eq!(taken.len(), 1);
        let fresh = with_fresh_identifiers(&fragment, &taken).unwrap();
        assert_ne!(fresh, fragment);
        assert_eq!(fresh.visible_text(), fragment.visible_text());
        assert!(serialise_body(&fresh).contains("[controllare]"));
        // Both can now live in one chapter.
        assert!(whole.with_fragment_at(0, &fresh).is_ok());
        assert!(matches!(
            whole.with_fragment_at(0, &fragment),
            Err(Error::DuplicateIdentifier)
        ));
    }
}
