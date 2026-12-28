//! Per-chapter layout of the manuscript for the view (M6D-12).
//!
//! A [`ChapterLayout`] is a read model of one chapter: its visible text, the
//! block ranges, the mark runs and the atomic or read-only places, all in the
//! chapter's scalar offsets. It is derived from the immutable document in one
//! pass, O(chapter), and never edits it.

use super::Manuscript;
pub use crate::document::model::{Alignment, Mark, ParagraphStyle, ScriptElement, TitleField};
use crate::document::model::{Block, Inline, PlaceholderId};
use crate::page_kind::ChapterKind;
use crate::{Error, Result};
use std::ops::Range;
use uuid::Uuid;

/// The marks active on a run, as a bit set over [`Mark`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct MarkSet(u8);

impl MarkSet {
    const fn bit(mark: Mark) -> u8 {
        match mark {
            Mark::Emphasis => 1,
            Mark::Strong => 2,
            Mark::Underline => 4,
            Mark::Strike => 8,
        }
    }

    /// The set holding exactly `marks`.
    #[must_use]
    pub fn of(marks: &[Mark]) -> Self {
        marks
            .iter()
            .fold(Self::default(), |set, mark| set.with(*mark))
    }

    /// This set plus `mark`.
    #[must_use]
    pub const fn with(self, mark: Mark) -> Self {
        Self(self.0 | Self::bit(mark))
    }

    /// Whether `mark` is in the set.
    #[must_use]
    pub const fn contains(self, mark: Mark) -> bool {
        self.0 & Self::bit(mark) != 0
    }

    /// Whether no mark is in the set.
    #[must_use]
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }
}

/// What a block of the chapter is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlockKind {
    /// A prose paragraph, possibly empty.
    Paragraph(ParagraphStyle),
    /// One line of a stanza; a stanza is reported line by line.
    StanzaLine {
        /// The first line of its stanza.
        first: bool,
        /// The last line of its stanza.
        last: bool,
    },
    /// One line of a LitRPG box, possibly blank; a box is reported line by line. Its
    /// text is literal: every space counts.
    BoxLine {
        /// The first line of its box.
        first: bool,
        /// The last line of its box.
        last: bool,
    },
    /// A scene break: one U+FFFC.
    SceneBreak,
    /// A block the model does not understand: one U+FFFC, read-only.
    Kept,
}

/// One block of the chapter text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BlockLayout {
    /// The block's scalars in the chapter text, separators excluded.
    pub range: Range<usize>,
    /// What the block is.
    pub kind: BlockKind,
    /// True for the first text block of the chapter and the first text block
    /// after a scene break (FR-23); false for every other block.
    pub opens_section: bool,
}

/// A maximal run of scalars that carry the same non-empty mark set.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MarkRun {
    /// The run's scalars in the chapter text.
    pub range: Range<usize>,
    /// The marks on every scalar of the run.
    pub marks: MarkSet,
}

/// An atomic inline: one U+FFFC in the chapter text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InlineAtom {
    /// A placeholder with the author's reminder.
    Placeholder {
        /// Identity of the placeholder, stable while its text moves.
        id: PlaceholderId,
        /// Offset of its scalar in the chapter text.
        at: usize,
        /// The reminder text.
        reminder: String,
    },
    /// An anchor.
    Anchor {
        /// Offset of its scalar in the chapter text.
        at: usize,
    },
    /// A footnote, which shows its number there. The number is that of its place in
    /// the book: see [`Manuscript::footnotes`].
    Footnote {
        /// Offset of its scalar in the chapter text.
        at: usize,
    },
}

/// The view's read model of one chapter.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChapterLayout {
    /// The chapter's identity.
    pub chapter: Uuid,
    /// The chapter title, which occupies no offsets.
    pub title: Option<String>,
    /// What the page is in the book.
    pub kind: ChapterKind,
    /// Where the prose of the book stands.
    pub alignment: Alignment,
    /// The chapter's visible text; equal to its span of the projection.
    pub text: String,
    /// The blocks in order; a stanza and a box contribute one entry per line.
    pub blocks: Vec<BlockLayout>,
    /// The mark runs in order; scalars with no mark belong to no run.
    pub marks: Vec<MarkRun>,
    /// The unknown inlines, whose text is read-only.
    pub kept_inlines: Vec<Range<usize>>,
    /// The placeholders, anchors and footnotes in order.
    pub atoms: Vec<InlineAtom>,
}

/// How the lines of a paragraph are set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProseSetting {
    /// Where the lines stand.
    pub alignment: Alignment,
    /// Whether the first line is moved in.
    pub is_indented: bool,
}

impl ChapterLayout {
    /// How `block`, one of the blocks of this layout, is set; `None` when it is not a
    /// paragraph of prose.
    #[must_use]
    pub fn prose_setting(&self, block: &BlockLayout) -> Option<ProseSetting> {
        let BlockKind::Paragraph(style) = block.kind else {
            return None;
        };
        if matches!(style, ParagraphStyle::Script(_)) {
            return None;
        }
        let alignment = style.alignment_on(self.kind, self.alignment);
        Some(ProseSetting {
            alignment,
            is_indented: style != ParagraphStyle::Flush
                && !block.opens_section
                && alignment.takes_indent(),
        })
    }
}

/// State of the single walk over a chapter.
struct Walk {
    /// Scalars emitted so far.
    pos: usize,
    marks: Vec<MarkRun>,
    kept_inlines: Vec<Range<usize>>,
    atoms: Vec<InlineAtom>,
}

impl Walk {
    /// Records `len` scalars carrying `set`, merging with the previous run when
    /// that run ends here with the same marks, and moves on.
    fn leaf(&mut self, len: usize, set: MarkSet) {
        let range = self.pos..self.pos + len;
        self.pos = range.end;
        if set.is_empty() || len == 0 {
            return;
        }
        match self.marks.last_mut() {
            Some(last) if last.range.end == range.start && last.marks == set => {
                last.range.end = range.end;
            }
            _ => self.marks.push(MarkRun { range, marks: set }),
        }
    }

    /// Walks sibling inlines; `set` holds the marks of the enclosing runs.
    fn inlines(&mut self, content: &[Inline], set: MarkSet) {
        for inline in content {
            match inline {
                Inline::Text(value) => self.leaf(value.chars().count(), set),
                Inline::Marked(mark, children) => self.inlines(children, set.with(*mark)),
                Inline::Span(_, children) => self.inlines(children, set),
                Inline::Placeholder { id, reminder } => {
                    self.atoms.push(InlineAtom::Placeholder {
                        id: *id,
                        at: self.pos,
                        reminder: reminder.to_string(),
                    });
                    self.leaf(1, set);
                }
                Inline::Anchor(_) => {
                    self.atoms.push(InlineAtom::Anchor { at: self.pos });
                    self.leaf(1, set);
                }
                Inline::Footnote(_) => {
                    self.atoms.push(InlineAtom::Footnote { at: self.pos });
                    self.leaf(1, set);
                }
                Inline::Unknown(unknown) => {
                    let len = unknown.raw().chars().count();
                    self.kept_inlines.push(self.pos..self.pos + len);
                    self.leaf(len, set);
                }
            }
        }
    }
}

impl Manuscript {
    /// The layout of one chapter, in one pass over it.
    ///
    /// Blocks are separated by one scalar, as in the visible text; `text` is the
    /// chapter's span of [`Manuscript::project`].
    ///
    /// # Errors
    /// [`Error::InvalidLocation`] for an unknown chapter.
    pub fn chapter_layout(&self, chapter: Uuid) -> Result<ChapterLayout> {
        let document = self
            .chapters()
            .iter()
            .find(|candidate| candidate.id() == chapter)
            .ok_or(Error::InvalidLocation)?;
        let mut walk = Walk {
            pos: 0,
            marks: Vec::new(),
            kept_inlines: Vec::new(),
            atoms: Vec::new(),
        };
        let mut blocks = Vec::new();
        // The next text block starts a section: true at the chapter start and
        // after every scene break, cleared by the text block that takes it.
        let mut section_pending = true;
        for (index, block) in document.body().blocks().iter().enumerate() {
            if index > 0 {
                walk.pos += 1;
            }
            let start = walk.pos;
            match block {
                Block::Paragraph(paragraph) => {
                    walk.inlines(paragraph.content(), MarkSet::default());
                    blocks.push(BlockLayout {
                        range: start..walk.pos,
                        kind: BlockKind::Paragraph(paragraph.style()),
                        opens_section: std::mem::take(&mut section_pending),
                    });
                }
                Block::Verse(verse) => {
                    let count = verse.lines().len();
                    for (line_index, line) in verse.lines().iter().enumerate() {
                        if line_index > 0 {
                            walk.pos += 1;
                        }
                        let line_start = walk.pos;
                        walk.inlines(line, MarkSet::default());
                        blocks.push(BlockLayout {
                            range: line_start..walk.pos,
                            kind: BlockKind::StanzaLine {
                                first: line_index == 0,
                                last: line_index + 1 == count,
                            },
                            opens_section: std::mem::take(&mut section_pending),
                        });
                    }
                }
                Block::Litrpg(boxed) => {
                    let mut lines = boxed.lines().enumerate().peekable();
                    while let Some((line_index, line)) = lines.next() {
                        if line_index > 0 {
                            walk.pos += 1;
                        }
                        let line_start = walk.pos;
                        walk.leaf(line.chars().count(), MarkSet::default());
                        blocks.push(BlockLayout {
                            range: line_start..walk.pos,
                            kind: BlockKind::BoxLine {
                                first: line_index == 0,
                                last: lines.peek().is_none(),
                            },
                            opens_section: std::mem::take(&mut section_pending),
                        });
                    }
                }
                Block::SectionBreak(_) => {
                    walk.leaf(1, MarkSet::default());
                    blocks.push(BlockLayout {
                        range: start..walk.pos,
                        kind: BlockKind::SceneBreak,
                        opens_section: false,
                    });
                    section_pending = true;
                }
                Block::Unknown(_) => {
                    walk.leaf(1, MarkSet::default());
                    blocks.push(BlockLayout {
                        range: start..walk.pos,
                        kind: BlockKind::Kept,
                        opens_section: false,
                    });
                }
            }
        }
        Ok(ChapterLayout {
            chapter,
            title: document.title().map(str::to_owned),
            kind: document.kind(),
            alignment: self.alignment(),
            text: document.body().visible_text(),
            blocks,
            marks: walk.marks,
            kept_inlines: walk.kept_inlines,
            atoms: walk.atoms,
        })
    }

    /// The length of one chapter's visible text in scalars, without building it.
    ///
    /// # Errors
    /// [`Error::InvalidLocation`] for an unknown chapter.
    pub fn chapter_len(&self, chapter: Uuid) -> Result<usize> {
        let document = self
            .chapters()
            .iter()
            .find(|candidate| candidate.id() == chapter)
            .ok_or(Error::InvalidLocation)?;
        Ok(document.body().offsets().len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::model::{
        AnchorId, Body, ChapterDocument, LineEnding, Paragraph, PlaceholderId, SectionMark,
        UnknownBlock, UnknownInline, Verse,
    };

    fn text(value: &str) -> Inline {
        Inline::Text(value.to_owned())
    }

    fn paragraph(style: ParagraphStyle, content: Vec<Inline>) -> Block {
        Block::Paragraph(Paragraph::new(style, content).unwrap())
    }

    fn chapter(number: u128, title: Option<&str>, blocks: Vec<Block>) -> ChapterDocument {
        let body = Body::new(SectionMark::Unmarked, blocks, LineEnding::None).unwrap();
        ChapterDocument::new(Uuid::from_u128(number), title.map(str::to_owned), body)
    }

    /// Body, flush, a two-line stanza, a scene break, a paragraph with Strong.
    fn mixed() -> Manuscript {
        let blocks = vec![
            paragraph(ParagraphStyle::Body, vec![text("Body")]),
            paragraph(ParagraphStyle::Flush, vec![text("Flush")]),
            Block::Verse(Verse::new(vec![vec![text("one")], vec![text("two")]]).unwrap()),
            Block::SectionBreak(SectionMark::Unmarked),
            paragraph(
                ParagraphStyle::Body,
                vec![
                    text("a "),
                    Inline::Marked(Mark::Strong, vec![text("bold")]),
                    text(" c"),
                ],
            ),
        ];
        Manuscript::new(vec![chapter(1, Some("One"), blocks)]).unwrap()
    }

    #[test]
    fn layout_reports_blocks_sections_marks_and_the_projection_text() {
        let manuscript = mixed();
        let id = Uuid::from_u128(1);
        let layout = manuscript.chapter_layout(id).unwrap();
        let kinds: Vec<_> = layout
            .blocks
            .iter()
            .map(|block| (block.kind, block.opens_section))
            .collect();
        assert_eq!(
            kinds,
            vec![
                (BlockKind::Paragraph(ParagraphStyle::Body), true),
                (BlockKind::Paragraph(ParagraphStyle::Flush), false),
                (
                    BlockKind::StanzaLine {
                        first: true,
                        last: false
                    },
                    false
                ),
                (
                    BlockKind::StanzaLine {
                        first: false,
                        last: true
                    },
                    false
                ),
                (BlockKind::SceneBreak, false),
                (BlockKind::Paragraph(ParagraphStyle::Body), true),
            ]
        );
        let ranges: Vec<_> = layout.blocks.iter().map(|b| b.range.clone()).collect();
        assert_eq!(ranges, vec![0..4, 5..10, 11..14, 15..18, 19..20, 21..29]);
        assert_eq!(
            layout.marks,
            vec![MarkRun {
                range: 23..27,
                marks: MarkSet::of(&[Mark::Strong])
            }]
        );
        assert_eq!(layout.title.as_deref(), Some("One"));
        let projection = manuscript.project();
        let span = &projection.spans[0];
        assert_eq!(layout.text, projection.text);
        assert_eq!(layout.text.chars().count(), span.characters.len());
        assert_eq!(manuscript.chapter_len(id).unwrap(), span.characters.len());
    }

    #[test]
    fn nested_marks_split_into_maximal_runs() {
        let content = vec![
            Inline::Marked(
                Mark::Strong,
                vec![text("ab"), Inline::Marked(Mark::Emphasis, vec![text("cd")])],
            ),
            text("e"),
        ];
        let manuscript = Manuscript::new(vec![chapter(
            1,
            None,
            vec![paragraph(ParagraphStyle::Body, content)],
        )])
        .unwrap();
        let layout = manuscript.chapter_layout(Uuid::from_u128(1)).unwrap();
        let strong = MarkSet::of(&[Mark::Strong]);
        let both = MarkSet::of(&[Mark::Strong, Mark::Emphasis]);
        assert!(both.contains(Mark::Emphasis) && !strong.contains(Mark::Emphasis));
        assert_eq!(
            layout.marks,
            vec![
                MarkRun {
                    range: 0..2,
                    marks: strong
                },
                MarkRun {
                    range: 2..4,
                    marks: both
                },
            ]
        );
    }

    #[test]
    fn atoms_unknown_blocks_and_unknown_inlines_are_located() {
        let placeholder = PlaceholderId::from_uuid(Uuid::from_u128(7));
        let anchor = AnchorId::from_uuid(Uuid::from_u128(8));
        let blocks = vec![
            paragraph(
                ParagraphStyle::Body,
                vec![
                    text("x"),
                    Inline::Placeholder {
                        id: placeholder,
                        reminder: "later".into(),
                    },
                    Inline::Anchor(anchor),
                    Inline::Unknown(UnknownInline::new("[?]".to_owned())),
                ],
            ),
            Block::Unknown(UnknownBlock::new("<div/>".to_owned())),
            paragraph(ParagraphStyle::Body, vec![]),
        ];
        let manuscript = Manuscript::new(vec![chapter(1, None, blocks)]).unwrap();
        let layout = manuscript.chapter_layout(Uuid::from_u128(1)).unwrap();
        assert_eq!(
            layout.atoms,
            vec![
                InlineAtom::Placeholder {
                    id: placeholder,
                    at: 1,
                    reminder: "later".into()
                },
                InlineAtom::Anchor { at: 2 },
            ]
        );
        assert_eq!(layout.kept_inlines, vec![3..6]);
        let blocks: Vec<_> = layout
            .blocks
            .iter()
            .map(|b| (b.range.clone(), b.kind, b.opens_section))
            .collect();
        assert_eq!(
            blocks,
            vec![
                (0..6, BlockKind::Paragraph(ParagraphStyle::Body), true),
                (7..8, BlockKind::Kept, false),
                (9..9, BlockKind::Paragraph(ParagraphStyle::Body), false),
            ]
        );
        assert_eq!(layout.text, manuscript.project().text);
    }

    #[test]
    fn layout_text_equals_every_projection_span() {
        let manuscript = Manuscript::new(vec![
            chapter(
                1,
                None,
                vec![paragraph(ParagraphStyle::Body, vec![text("é\u{1F600}x")])],
            ),
            chapter(
                2,
                Some("Two"),
                vec![Block::Unknown(UnknownBlock::new("raw".to_owned()))],
            ),
            chapter(3, None, vec![paragraph(ParagraphStyle::Flush, vec![])]),
        ])
        .unwrap();
        let projection = manuscript.project();
        for span in &projection.spans {
            let layout = manuscript.chapter_layout(span.chapter).unwrap();
            let expected: String = projection
                .text
                .chars()
                .skip(span.characters.start)
                .take(span.characters.len())
                .collect();
            assert_eq!(layout.text, expected);
            assert_eq!(
                manuscript.chapter_len(span.chapter).unwrap(),
                span.characters.len()
            );
        }
    }

    #[test]
    fn an_unknown_chapter_is_an_invalid_location() {
        let manuscript = mixed();
        let unknown = Uuid::from_u128(99);
        assert!(matches!(
            manuscript.chapter_layout(unknown),
            Err(Error::InvalidLocation)
        ));
        assert!(matches!(
            manuscript.chapter_len(unknown),
            Err(Error::InvalidLocation)
        ));
    }
}
