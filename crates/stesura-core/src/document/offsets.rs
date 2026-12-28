//! Offset arithmetic over document text.
//!
//! Visible text and its scalar-offset index follow the offset semantics frozen in
//! the parent module. [`OffsetIndex`] keeps prefix sums per block and per
//! leaf, so mapping an offset to a [`Locus`] and back is logarithmic.

use super::model::{Block, Body, Inline, Paragraph, ParagraphStyle, SectionMark};
use crate::{Error, Result};

/// A position inside a body, named by tree coordinates instead of an offset.
///
/// The leaf is a `Text`, atomic or `Unknown` node. Node identity
/// survives edits; an offset does not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Locus {
    /// Index of the block in the body.
    pub block: usize,
    /// Inline indices from the paragraph root down to the leaf; in a stanza the
    /// first index is the line, then the inline indices inside that line. Empty
    /// for an atomic block (section break, unknown block), for a LitRPG box, whose text
    /// is one leaf, and for an empty paragraph.
    pub path: Vec<usize>,
    /// Scalar offset inside the leaf, from 0 up to and including its length.
    /// An atomic leaf has length 1, so its end is 1.
    pub inner: usize,
}

/// A leaf of a block: where it starts inside the block and how long it is.
#[derive(Debug)]
struct Leaf {
    path: Vec<usize>,
    start: usize,
    len: usize,
}

/// One block: its start in the visible text and its leaves in document order.
/// The separator newline that follows it belongs to the block (see `locate`).
#[derive(Debug)]
struct BlockSpan {
    start: usize,
    leaves: Vec<Leaf>,
}

/// Prefix-sum index from visible-text offsets to [`Locus`] and back.
///
/// Built from a [`Body`] by [`Body::offsets`]; it is a snapshot and does not
/// follow later edits.
#[derive(Debug)]
pub struct OffsetIndex {
    blocks: Vec<BlockSpan>,
    len: usize,
}

impl Paragraph {
    /// The text a reader sees in this paragraph: see [`Body::visible_text`].
    #[must_use]
    pub fn visible_text(&self) -> String {
        let mut text = String::new();
        push_inlines(self.content(), &mut text);
        text
    }
}

impl Body {
    /// The text a reader sees: blocks joined by one `\n`, and the lines of a stanza
    /// or a LitRPG box joined by one `\n` too. `Marked` adds
    /// nothing; placeholders, anchors, section breaks and unknown blocks add one
    /// U+FFFC each; an unknown inline adds its raw text. A section marker, the first
    /// section's or a break's, adds no character, and neither does the line ending.
    #[must_use]
    pub fn visible_text(&self) -> String {
        let mut text = String::new();
        for (index, block) in self.blocks().iter().enumerate() {
            if index > 0 {
                text.push('\n');
            }
            match block {
                Block::Paragraph(paragraph) => push_inlines(paragraph.content(), &mut text),
                Block::Verse(verse) => {
                    for (line_index, line) in verse.lines().iter().enumerate() {
                        if line_index > 0 {
                            text.push('\n');
                        }
                        push_inlines(line, &mut text);
                    }
                }
                Block::Litrpg(boxed) => text.push_str(boxed.text()),
                Block::SectionBreak(_) | Block::Unknown(_) => text.push('\u{FFFC}'),
            }
        }
        text
    }

    /// Builds the offset index of this body's visible text.
    #[must_use]
    pub fn offsets(&self) -> OffsetIndex {
        let mut blocks = Vec::with_capacity(self.blocks().len());
        let mut start = 0;
        for block in self.blocks() {
            let mut leaves = Vec::new();
            let mut len = 0;
            match block {
                Block::Paragraph(paragraph) => {
                    collect_leaves(paragraph.content(), &mut Vec::new(), &mut len, &mut leaves);
                }
                Block::Verse(verse) => {
                    for (line_index, line) in verse.lines().iter().enumerate() {
                        if line_index > 0 {
                            // The line feed between two lines is one scalar of the block.
                            len += 1;
                        }
                        collect_leaves(line, &mut vec![line_index], &mut len, &mut leaves);
                    }
                }
                Block::Litrpg(boxed) => {
                    len = boxed.text().chars().count();
                    leaves.push(Leaf {
                        path: Vec::new(),
                        start: 0,
                        len,
                    });
                }
                Block::SectionBreak(_) | Block::Unknown(_) => {
                    leaves.push(Leaf {
                        path: Vec::new(),
                        start: 0,
                        len: 1,
                    });
                    len = 1;
                }
            }
            blocks.push(BlockSpan { start, leaves });
            // The separator newline after the block belongs to it (see `locate`).
            start += len + 1;
        }
        // A body of a marked first section may hold no block: its text is empty.
        let total = start.saturating_sub(1);
        OffsetIndex { blocks, len: total }
    }

    /// Whether the body is only body-style paragraphs of unmarked text, the shape
    /// the pre-M4 prose projection could represent. A marked first section makes
    /// it false, as does any section break.
    #[must_use]
    pub fn is_plain_prose(&self) -> bool {
        if self.first_section() != SectionMark::Unmarked {
            return false;
        }
        self.blocks().iter().all(|block| match block {
            Block::Paragraph(paragraph) => {
                paragraph.style() == ParagraphStyle::Body
                    && paragraph
                        .content()
                        .iter()
                        .all(|inline| matches!(inline, Inline::Text(_)))
            }
            Block::Verse(_) | Block::Litrpg(_) | Block::SectionBreak(_) | Block::Unknown(_) => {
                false
            }
        })
    }
}

/// Appends the visible text of a sibling list, descending through marks.
fn push_inlines(content: &[Inline], text: &mut String) {
    for inline in content {
        match inline {
            Inline::Text(value) => text.push_str(value),
            Inline::Marked(_, children) | Inline::Span(_, children) => push_inlines(children, text),
            Inline::Placeholder { .. } | Inline::Anchor(_) | Inline::Footnote(_) => {
                text.push('\u{FFFC}')
            }
            Inline::Unknown(unknown) => text.push_str(unknown.raw()),
        }
    }
}

/// Records the leaves of a sibling list in document order. `path` holds the
/// inline indices down to the list; `cursor` is the running offset inside the block.
fn collect_leaves(
    content: &[Inline],
    path: &mut Vec<usize>,
    cursor: &mut usize,
    leaves: &mut Vec<Leaf>,
) {
    for (index, inline) in content.iter().enumerate() {
        path.push(index);
        let len = match inline {
            Inline::Marked(_, children) | Inline::Span(_, children) => {
                collect_leaves(children, path, cursor, leaves);
                None
            }
            Inline::Text(value) => Some(value.chars().count()),
            Inline::Placeholder { .. } | Inline::Anchor(_) | Inline::Footnote(_) => Some(1),
            Inline::Unknown(unknown) => Some(unknown.raw().chars().count()),
        };
        if let Some(len) = len {
            leaves.push(Leaf {
                path: path.clone(),
                start: *cursor,
                len,
            });
            *cursor += len;
        }
        path.pop();
    }
}

impl OffsetIndex {
    /// Length of the visible text in Unicode scalar values.
    #[must_use]
    pub fn len(&self) -> usize {
        self.len
    }

    /// Maps an offset to the leaf holding it.
    ///
    /// Tie-break: an offset on the boundary between two leaves belongs to the
    /// earlier leaf, at its end. The newline after a block belongs to that block,
    /// so the offset just before it is the block's end and the offset just after
    /// it is the start of the next block.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidLocation`]: `offset` is greater than [`len`](Self::len).
    pub fn locate(&self, offset: usize) -> Result<Locus> {
        if offset > self.len {
            return Err(Error::InvalidLocation);
        }
        // Blocks start in ascending order and the first starts at 0, so the last
        // block starting at or before the offset is the one that holds it.
        // A body without a block holds no position at all.
        let Some(block) = self
            .blocks
            .partition_point(|span| span.start <= offset)
            .checked_sub(1)
        else {
            return Err(Error::InvalidLocation);
        };
        let span = &self.blocks[block];
        let relative = offset - span.start;
        // The first leaf ending at or after the offset is the earlier leaf of a boundary.
        let leaf = span
            .leaves
            .partition_point(|leaf| leaf.start + leaf.len < relative);
        let Some(leaf) = span.leaves.get(leaf) else {
            return Ok(Locus {
                block,
                path: Vec::new(),
                inner: relative,
            });
        };
        Ok(Locus {
            block,
            path: leaf.path.clone(),
            inner: relative - leaf.start,
        })
    }

    /// Maps a locus back to its offset.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidLocation`]: the block does not exist, the path names no
    /// leaf, or `inner` exceeds the leaf length.
    pub fn offset_of(&self, locus: &Locus) -> Result<usize> {
        let span = self.blocks.get(locus.block).ok_or(Error::InvalidLocation)?;
        if span.leaves.is_empty() {
            // An empty paragraph: the only position is its start.
            if !locus.path.is_empty() || locus.inner != 0 {
                return Err(Error::InvalidLocation);
            }
            return Ok(span.start);
        }
        // Leaves are in preorder, which is the lexicographic order of their paths.
        let found = span
            .leaves
            .binary_search_by(|leaf| leaf.path.cmp(&locus.path));
        let leaf = found
            .map(|index| &span.leaves[index])
            .map_err(|_| Error::InvalidLocation)?;
        if locus.inner > leaf.len {
            return Err(Error::InvalidLocation);
        }
        Ok(span.start + leaf.start + locus.inner)
    }
}

#[cfg(test)]
mod tests {
    use super::super::model::{
        AnchorId, Block, Body, Inline, LineEnding, Mark, Paragraph, ParagraphStyle, PlaceholderId,
        SectionId, SectionMark, SpanAttributes, UnknownBlock, UnknownInline, Verse,
    };
    use super::Locus;
    use crate::Error;

    const FFFC: char = '\u{FFFC}';

    fn paragraph(content: Vec<Inline>) -> Block {
        Block::Paragraph(Paragraph::new(ParagraphStyle::Body, content).unwrap())
    }

    fn text(value: &str) -> Inline {
        Inline::Text(value.to_owned())
    }

    /// Emphasis, anchor, placeholder, unknown inline, section break, unknown block
    /// and an empty paragraph, in one body of 22 scalar values.
    fn rich_body() -> Body {
        let first = paragraph(vec![
            text("ab"),
            Inline::Marked(
                Mark::Emphasis,
                vec![text("cd"), Inline::Anchor(AnchorId::new())],
            ),
            Inline::Placeholder {
                id: PlaceholderId::new(),
                reminder: "note".into(),
            },
            Inline::Unknown(UnknownInline::new("**x**".to_owned())),
            text("é🌱"),
        ]);
        Body::new(
            SectionMark::Unmarked,
            vec![
                first,
                Block::SectionBreak(SectionMark::Marked(SectionId::new())),
                Block::Unknown(UnknownBlock::new("> quote".to_owned())),
                paragraph(vec![]),
                paragraph(vec![text("end")]),
            ],
            LineEnding::Newline,
        )
        .unwrap()
    }

    fn plain_body(prose: &str) -> Body {
        let blocks = prose
            .split('\n')
            .map(|line| {
                paragraph(if line.is_empty() {
                    vec![]
                } else {
                    vec![text(line)]
                })
            })
            .collect();
        Body::new(SectionMark::Unmarked, blocks, LineEnding::None).unwrap()
    }

    #[test]
    fn a_placeholder_is_one_scalar_whatever_its_reminder() {
        let placeholder = Inline::Placeholder {
            id: PlaceholderId::new(),
            reminder: "long reminder \u{e8}\u{1F600}".into(),
        };
        let body = Body::new(
            SectionMark::Unmarked,
            vec![paragraph(vec![text("x"), placeholder, text("y")])],
            LineEnding::None,
        )
        .unwrap();
        assert_eq!(body.visible_text(), format!("x{FFFC}y"));
        assert_eq!(body.offsets().len(), 3);
    }

    #[test]
    fn a_span_is_transparent_to_offsets_like_a_mark() {
        let attributes = SpanAttributes::new(".x".to_owned()).unwrap();
        let span = Inline::Span(
            attributes,
            vec![text("bc"), Inline::Marked(Mark::Strike, vec![text("d")])],
        );
        let body = Body::new(
            SectionMark::Unmarked,
            vec![paragraph(vec![text("a"), span, text("e")])],
            LineEnding::None,
        )
        .unwrap();
        assert_eq!(body.visible_text(), "abcde");
        let index = body.offsets();
        assert_eq!(index.len(), 5);
        assert_eq!(index.locate(2).unwrap(), locus(0, &[1, 0], 1));
        assert_eq!(index.locate(4).unwrap(), locus(0, &[1, 1, 0], 1));
        for offset in 0..=5 {
            let found = index.locate(offset).unwrap();
            assert_eq!(index.offset_of(&found).unwrap(), offset);
        }
    }

    fn locus(block: usize, path: &[usize], inner: usize) -> Locus {
        Locus {
            block,
            path: path.to_vec(),
            inner,
        }
    }

    #[test]
    fn visible_text_follows_the_offset_semantics() {
        let expected = format!("abcd{FFFC}{FFFC}**x**é🌱\n{FFFC}\n{FFFC}\n\nend");
        assert_eq!(rich_body().visible_text(), expected);
    }

    #[test]
    fn title_free_line_ending_adds_nothing() {
        let blocks = || vec![paragraph(vec![text("a")])];
        let none = Body::new(SectionMark::Unmarked, blocks(), LineEnding::None).unwrap();
        let newline = Body::new(SectionMark::Unmarked, blocks(), LineEnding::Newline).unwrap();
        assert_eq!(none.visible_text(), "a");
        assert_eq!(newline.visible_text(), "a");
        assert_eq!(newline.offsets().len(), 1);
    }

    #[test]
    fn len_matches_the_scalar_count_and_every_offset_round_trips() {
        let body = rich_body();
        let index = body.offsets();
        assert_eq!(index.len(), body.visible_text().chars().count());
        assert_eq!(index.len(), 22);
        for offset in 0..=index.len() {
            let position = index.locate(offset).unwrap();
            assert_eq!(index.offset_of(&position).unwrap(), offset, "{position:?}");
        }
    }

    #[test]
    fn locate_past_the_end_is_invalid() {
        let index = rich_body().offsets();
        assert!(matches!(index.locate(23), Err(Error::InvalidLocation)));
        assert!(matches!(
            index.locate(usize::MAX),
            Err(Error::InvalidLocation)
        ));
    }

    #[test]
    fn offset_of_rejects_loci_that_name_no_leaf() {
        let index = rich_body().offsets();
        let invalid = [
            ("block past the end", locus(5, &[], 0)),
            ("path past the leaves", locus(0, &[9], 0)),
            ("path names a mark, not a leaf", locus(0, &[1], 0)),
            ("inner past a text leaf", locus(0, &[0], 3)),
            ("inner past an unknown inline", locus(0, &[3], 6)),
            ("inner past an atomic leaf", locus(1, &[], 2)),
            ("path inside an atomic block", locus(1, &[0], 0)),
            ("inner past an empty paragraph", locus(3, &[], 1)),
            ("path inside an empty paragraph", locus(3, &[0], 0)),
            ("empty path in a populated paragraph", locus(4, &[], 0)),
        ];
        for (name, bad) in invalid {
            assert!(
                matches!(index.offset_of(&bad), Err(Error::InvalidLocation)),
                "{name}"
            );
        }
    }

    #[test]
    fn boundary_between_leaves_belongs_to_the_earlier_leaf() {
        let index = rich_body().offsets();
        let expected = [
            (0, locus(0, &[0], 0)),
            (2, locus(0, &[0], 2)),
            (4, locus(0, &[1, 0], 2)),
            (5, locus(0, &[1, 1], 1)),
            (6, locus(0, &[2], 1)),
            (11, locus(0, &[3], 5)),
            (13, locus(0, &[4], 2)),
        ];
        for (offset, position) in expected {
            assert_eq!(index.locate(offset).unwrap(), position, "offset {offset}");
        }
    }

    #[test]
    fn newline_after_a_block_belongs_to_that_block() {
        let index = rich_body().offsets();
        let expected = [
            (13, locus(0, &[4], 2)),
            (14, locus(1, &[], 0)),
            (15, locus(1, &[], 1)),
            (16, locus(2, &[], 0)),
            (17, locus(2, &[], 1)),
            (18, locus(3, &[], 0)),
            (19, locus(4, &[0], 0)),
            (22, locus(4, &[0], 3)),
        ];
        for (offset, position) in expected {
            assert_eq!(index.locate(offset).unwrap(), position, "offset {offset}");
        }
    }

    /// A paragraph, then a stanza of two lines, the second one with a mark.
    fn stanza_body() -> Body {
        let stanza = Verse::new(vec![
            vec![text("ab")],
            vec![Inline::Marked(Mark::Emphasis, vec![text("cd")]), text("e")],
        ])
        .unwrap();
        Body::new(
            SectionMark::Unmarked,
            vec![paragraph(vec![text("x")]), Block::Verse(stanza)],
            LineEnding::None,
        )
        .unwrap()
    }

    #[test]
    fn the_lines_of_a_stanza_are_joined_by_one_line_feed() {
        let body = stanza_body();
        assert_eq!(body.visible_text(), "x\nab\ncde");
        assert_eq!(body.offsets().len(), 8);
    }

    #[test]
    fn a_stanza_locates_its_leaves_by_line_and_inline_and_every_offset_round_trips() {
        let index = stanza_body().offsets();
        let expected = [
            (2, locus(1, &[0, 0], 0)),
            (4, locus(1, &[0, 0], 2)),
            (5, locus(1, &[1, 0, 0], 0)),
            (7, locus(1, &[1, 0, 0], 2)),
            (8, locus(1, &[1, 1], 1)),
        ];
        for (offset, position) in expected {
            assert_eq!(index.locate(offset).unwrap(), position, "offset {offset}");
        }
        for offset in 0..=index.len() {
            let position = index.locate(offset).unwrap();
            assert_eq!(index.offset_of(&position).unwrap(), offset, "{position:?}");
        }
        assert!(matches!(
            index.offset_of(&locus(1, &[2, 0], 0)),
            Err(Error::InvalidLocation)
        ));
    }

    #[test]
    fn plain_prose_is_only_body_paragraphs_of_unmarked_text() {
        assert!(plain_body("one\n\ntwo").is_plain_prose());
        let verse = Verse::new(vec![vec![text("a")]]).unwrap();
        let flush = Paragraph::new(ParagraphStyle::Flush, vec![text("a")]).unwrap();
        let marked = vec![Inline::Marked(Mark::Strike, vec![text("a")])];
        let not_plain = [
            vec![Block::Verse(verse)],
            vec![Block::Paragraph(flush)],
            vec![paragraph(marked)],
            vec![paragraph(vec![Inline::Anchor(AnchorId::new())])],
            vec![paragraph(vec![Inline::Placeholder {
                id: PlaceholderId::new(),
                reminder: Box::default(),
            }])],
            vec![paragraph(vec![Inline::Unknown(UnknownInline::new(
                "x".to_owned(),
            ))])],
            vec![Block::SectionBreak(SectionMark::Marked(SectionId::new()))],
            vec![Block::Unknown(UnknownBlock::new("> q".to_owned()))],
        ];
        for blocks in not_plain {
            let body = Body::new(SectionMark::Unmarked, blocks, LineEnding::None).unwrap();
            assert!(!body.is_plain_prose(), "{:?}", body.blocks());
        }
    }

    #[test]
    fn a_marked_first_section_is_not_plain_prose_and_adds_no_offset() {
        let unmarked = plain_body("one\n\ntwo");
        let blocks = unmarked.blocks().to_vec();
        let marked = Body::new(
            SectionMark::Marked(SectionId::new()),
            blocks,
            LineEnding::None,
        )
        .unwrap();
        assert!(!marked.is_plain_prose());
        assert_eq!(marked.visible_text(), unmarked.visible_text());
        assert_eq!(marked.offsets().len(), unmarked.offsets().len());
        assert_eq!(
            marked.offsets().locate(5).unwrap(),
            unmarked.offsets().locate(5).unwrap()
        );
    }

    #[test]
    fn a_break_counts_one_replacement_character_and_a_marker_none() {
        let blocks = vec![
            paragraph(vec![text("ab")]),
            Block::SectionBreak(SectionMark::Unmarked),
            paragraph(vec![text("cd")]),
        ];
        let body = Body::new(SectionMark::Unmarked, blocks, LineEnding::None).unwrap();
        assert_eq!(body.visible_text(), "ab\n\u{FFFC}\ncd");
        assert_eq!(body.offsets().len(), 7);
        assert!(!body.is_plain_prose());
        let empty = Body::new(
            SectionMark::Marked(SectionId::new()),
            vec![],
            LineEnding::None,
        )
        .unwrap();
        assert_eq!(empty.offsets().len(), 0);
    }

    #[test]
    fn plain_prose_visible_text_equals_the_manuscript_fixture_prose() {
        let fixtures = [
            "È 🌱",
            "",
            "e\u{301}\n",
            "È uno",
            "due",
            "tre 🌱",
            "quattro",
            "🌱",
            "second",
        ];
        for prose in fixtures {
            let body = plain_body(prose);
            assert!(body.is_plain_prose());
            assert_eq!(body.visible_text(), prose);
            assert_eq!(body.offsets().len(), prose.chars().count());
        }
    }
}
