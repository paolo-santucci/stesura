//! Document model types: identifiers, blocks, inlines and validating constructors.
//!
//! Every public constructor either returns a value that satisfies the model's
//! invariants or an [`Error`] and no value at all, so an ambiguous
//! state (two adjacent `Text` nodes, an empty mark, a mark that would not
//! re-parse) cannot be represented. Unknown nodes hold raw source and are built
//! only by the parser.

use crate::{Error, Result};
use std::collections::HashSet;
use uuid::Uuid;

/// Defines a stable-identifier newtype over a [`Uuid`]. One definition keeps the
/// five identifier kinds identical while the type system keeps them apart: the
/// same UUID may be a scene and an anchor, but never be passed as the other.
macro_rules! identifier {
    ($(#[$meta:meta])* $name:ident) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct $name(Uuid);

        impl $name {
            /// Draws a fresh random (version 4) identifier.
            #[must_use]
            pub fn new() -> Self {
                Self(Uuid::new_v4())
            }

            /// Wraps an existing UUID, for example one read from storage.
            #[must_use]
            pub fn from_uuid(id: Uuid) -> Self {
                Self(id)
            }

            /// The underlying UUID.
            #[must_use]
            pub fn uuid(self) -> Uuid {
                self.0
            }
        }

        impl Default for $name {
            fn default() -> Self {
                Self::new()
            }
        }
    };
}

identifier!(
    /// Identity of a scene break, stable across edits.
    SceneId
);
identifier!(
    /// Identity of an anchor inline, stable across edits.
    AnchorId
);
identifier!(
    /// Identity of a placeholder inline, stable across edits.
    PlaceholderId
);
identifier!(
    /// Identity of a note.
    NoteId
);
identifier!(
    /// Identity of a darling (a passage set aside by the author).
    DarlingId
);

/// Whether a body's serialised form ends with a final newline after its last block.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LineEnding {
    /// No byte follows the last block.
    None,
    /// A single `"\n"` follows the last block.
    Newline,
}

/// Layout style of a paragraph (FR-01).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ParagraphStyle {
    /// Ordinary body prose.
    Body,
    /// Verse: line structure is kept.
    Poetry,
    /// Prose without first-line indent.
    Flush,
}

/// Inline emphasis applied to a run of content (FR-02).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Mark {
    /// Emphasis (italic).
    Emphasis,
    /// Underline.
    Underline,
    /// Strike-through.
    Strike,
}

/// Raw source of an inline construct the model does not understand.
///
/// Read-only; it is kept byte for byte so that serialising reproduces the
/// source. Only the parser builds one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnknownInline {
    raw: String,
}

impl UnknownInline {
    /// Wraps source text. Crate-private so that only the parser creates unknown nodes.
    pub(crate) fn new(raw: String) -> Self {
        Self { raw }
    }

    /// The exact source text.
    #[must_use]
    pub fn raw(&self) -> &str {
        &self.raw
    }
}

/// Raw source of a block the model does not understand.
///
/// Atomic: it occupies one U+FFFC in the visible text. Only the parser builds one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnknownBlock {
    raw: String,
}

impl UnknownBlock {
    /// Wraps source text. Crate-private so that only the parser creates unknown nodes.
    pub(crate) fn new(raw: String) -> Self {
        Self { raw }
    }

    /// The exact source text.
    #[must_use]
    pub fn raw(&self) -> &str {
        &self.raw
    }
}

/// A node inside a paragraph.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Inline {
    /// Plain text: non-empty and free of the reserved characters
    /// `'\n'`, `'\r'`, NUL and U+FFFC.
    Text(String),
    /// A run of content carrying a [`Mark`].
    Marked(Mark, Vec<Inline>),
    /// An atomic placeholder; one U+FFFC in the visible text.
    Placeholder(PlaceholderId),
    /// An atomic anchor; one U+FFFC in the visible text.
    Anchor(AnchorId),
    /// Source the model does not understand; read-only.
    Unknown(UnknownInline),
}

/// A top-level node of a body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Block {
    /// A paragraph of inline content.
    Paragraph(Paragraph),
    /// An atomic scene break; one U+FFFC in the visible text.
    SceneBreak(SceneId),
    /// A block the model does not understand; atomic, one U+FFFC.
    Unknown(UnknownBlock),
}

/// A styled run of inline content with a validated shape.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Paragraph {
    style: ParagraphStyle,
    content: Vec<Inline>,
}

impl Paragraph {
    /// Builds a paragraph, taking ownership of `content` only on success.
    ///
    /// # Errors
    ///
    /// - [`Error::UnsupportedText`]: a `Text` holds `'\n'`, `'\r'`, NUL or U+FFFC.
    /// - [`Error::InvalidDocument`]: an empty `Text`, adjacent `Text` siblings, an
    ///   empty `Marked`, a `Marked` whose visible text starts or ends with a space
    ///   or tab, the same `Mark` nested inside itself, or two adjacent `Marked`
    ///   siblings with the same `Mark`.
    pub fn new(style: ParagraphStyle, content: Vec<Inline>) -> Result<Self> {
        validate_inlines(&content, &mut Vec::new())?;
        Ok(Self { style, content })
    }

    /// The paragraph style.
    #[must_use]
    pub fn style(&self) -> ParagraphStyle {
        self.style
    }

    /// The inline content in document order.
    #[must_use]
    pub fn content(&self) -> &[Inline] {
        &self.content
    }
}

/// Checks one sibling list. `ancestors` holds the marks enclosing the list, so a
/// mark nested in itself is found at any depth.
fn validate_inlines(content: &[Inline], ancestors: &mut Vec<Mark>) -> Result<()> {
    let mut previous: Option<&Inline> = None;
    for inline in content {
        match (previous, inline) {
            (Some(Inline::Text(_)), Inline::Text(_)) => return Err(Error::InvalidDocument),
            (Some(Inline::Marked(before, _)), Inline::Marked(mark, _)) if before == mark => {
                return Err(Error::InvalidDocument)
            }
            _ => {}
        }
        match inline {
            Inline::Text(text) => validate_text(text)?,
            Inline::Marked(mark, children) => {
                validate_marked(*mark, children, ancestors)?;
            }
            Inline::Placeholder(_) | Inline::Anchor(_) | Inline::Unknown(_) => {}
        }
        previous = Some(inline);
    }
    Ok(())
}

fn validate_text(text: &str) -> Result<()> {
    if text.is_empty() {
        return Err(Error::InvalidDocument);
    }
    if text.contains(['\n', '\r', '\0', '\u{FFFC}']) {
        return Err(Error::UnsupportedText);
    }
    Ok(())
}

fn validate_marked(mark: Mark, children: &[Inline], ancestors: &mut Vec<Mark>) -> Result<()> {
    if children.is_empty() || ancestors.contains(&mark) {
        return Err(Error::InvalidDocument);
    }
    let first = children.iter().find_map(first_visible_char);
    let last = children.iter().rev().find_map(last_visible_char);
    if [first, last].contains(&Some(' ')) || [first, last].contains(&Some('\t')) {
        return Err(Error::InvalidDocument);
    }
    ancestors.push(mark);
    let nested = validate_inlines(children, ancestors);
    ancestors.pop();
    nested
}

/// First character the inline contributes to the visible text, if any.
fn first_visible_char(inline: &Inline) -> Option<char> {
    match inline {
        Inline::Text(text) => text.chars().next(),
        Inline::Marked(_, children) => children.iter().find_map(first_visible_char),
        Inline::Placeholder(_) | Inline::Anchor(_) => Some('\u{FFFC}'),
        Inline::Unknown(unknown) => unknown.raw().chars().next(),
    }
}

/// Last character the inline contributes to the visible text, if any.
fn last_visible_char(inline: &Inline) -> Option<char> {
    match inline {
        Inline::Text(text) => text.chars().next_back(),
        Inline::Marked(_, children) => children.iter().rev().find_map(last_visible_char),
        Inline::Placeholder(_) | Inline::Anchor(_) => Some('\u{FFFC}'),
        Inline::Unknown(unknown) => unknown.raw().chars().next_back(),
    }
}

/// The blocks of one chapter: at least one block and a line ending.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Body {
    blocks: Vec<Block>,
    ending: LineEnding,
}

impl Body {
    /// Builds a body, taking ownership of `blocks` only on success.
    ///
    /// # Errors
    ///
    /// - [`Error::InvalidDocument`]: no block, or `LineEnding::Newline` after a
    ///   final empty body paragraph (that state would serialise like a different one).
    /// - [`Error::DuplicateIdentifier`]: a `SceneId`, `AnchorId` or
    ///   `PlaceholderId` occurs twice. The three kinds are independent: one UUID
    ///   may be used once as each.
    pub fn new(blocks: Vec<Block>, ending: LineEnding) -> Result<Self> {
        let Some(last) = blocks.last() else {
            return Err(Error::InvalidDocument);
        };
        let ends_in_empty_body_paragraph = matches!(
            last,
            Block::Paragraph(paragraph)
                if paragraph.style == ParagraphStyle::Body && paragraph.content.is_empty()
        );
        if ending == LineEnding::Newline && ends_in_empty_body_paragraph {
            return Err(Error::InvalidDocument);
        }
        check_identifiers_unique(&blocks)?;
        Ok(Self { blocks, ending })
    }

    /// The only block of a body that holds exactly one.
    ///
    /// # Panics
    ///
    /// Panics when the body holds several blocks, a caller programming error.
    pub(crate) fn into_single_block(self) -> Block {
        let mut blocks = self.blocks;
        assert!(blocks.len() == 1, "the body holds more than one block");
        blocks.remove(0)
    }

    /// The blocks in document order; never empty.
    #[must_use]
    pub fn blocks(&self) -> &[Block] {
        &self.blocks
    }

    /// Whether a final newline follows the last block.
    #[must_use]
    pub fn ending(&self) -> LineEnding {
        self.ending
    }
}

/// Identifiers seen so far, one set per kind.
#[derive(Default)]
struct SeenIdentifiers {
    scenes: HashSet<SceneId>,
    anchors: HashSet<AnchorId>,
    placeholders: HashSet<PlaceholderId>,
}

fn check_identifiers_unique(blocks: &[Block]) -> Result<()> {
    let mut seen = SeenIdentifiers::default();
    for block in blocks {
        match block {
            Block::SceneBreak(id) if !seen.scenes.insert(*id) => {
                return Err(Error::DuplicateIdentifier)
            }
            Block::Paragraph(paragraph) => {
                record_inline_identifiers(&paragraph.content, &mut seen)?
            }
            Block::SceneBreak(_) | Block::Unknown(_) => {}
        }
    }
    Ok(())
}

fn record_inline_identifiers(content: &[Inline], seen: &mut SeenIdentifiers) -> Result<()> {
    for inline in content {
        match inline {
            Inline::Anchor(id) if !seen.anchors.insert(*id) => {
                return Err(Error::DuplicateIdentifier)
            }
            Inline::Placeholder(id) if !seen.placeholders.insert(*id) => {
                return Err(Error::DuplicateIdentifier)
            }
            Inline::Marked(_, children) => record_inline_identifiers(children, seen)?,
            Inline::Text(_) | Inline::Anchor(_) | Inline::Placeholder(_) | Inline::Unknown(_) => {}
        }
    }
    Ok(())
}

/// One chapter: its identity, the title mirrored from the manifest, and its body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChapterDocument {
    id: Uuid,
    title: Option<String>,
    body: Body,
}

impl ChapterDocument {
    /// Assembles a chapter from an already validated body. The title mirrors the
    /// manifest and is not validated here.
    #[must_use]
    pub fn new(id: Uuid, title: Option<String>, body: Body) -> Self {
        Self { id, title, body }
    }

    /// The chapter UUID.
    #[must_use]
    pub fn id(&self) -> Uuid {
        self.id
    }

    /// The chapter title node (FR-01); it occupies no offsets.
    #[must_use]
    pub fn title(&self) -> Option<&str> {
        self.title.as_deref()
    }

    /// The chapter body.
    #[must_use]
    pub fn body(&self) -> &Body {
        &self.body
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{BTreeSet, HashSet};

    fn text(value: &str) -> Inline {
        Inline::Text(value.to_owned())
    }

    fn body_paragraph(content: Vec<Inline>) -> Result<Paragraph> {
        Paragraph::new(ParagraphStyle::Body, content)
    }

    fn error_of(content: Vec<Inline>) -> Option<Error> {
        body_paragraph(content).err()
    }

    #[test]
    fn reserved_characters_in_text_are_unsupported() {
        for reserved in ["a\nb", "\r", "\0", "\u{FFFC}"] {
            let error = error_of(vec![text(reserved)]);
            assert!(
                matches!(error, Some(Error::UnsupportedText)),
                "{reserved:?}: {error:?}"
            );
        }
    }

    #[test]
    fn ambiguous_inline_shapes_are_invalid() {
        let nested_same = Inline::Marked(
            Mark::Emphasis,
            vec![Inline::Marked(Mark::Emphasis, vec![text("a")])],
        );
        let deep_same = Inline::Marked(
            Mark::Strike,
            vec![Inline::Marked(
                Mark::Underline,
                vec![Inline::Marked(Mark::Strike, vec![text("a")])],
            )],
        );
        let cases = [
            ("empty text", vec![text("")]),
            ("adjacent text", vec![text("a"), text("b")]),
            ("empty marked", vec![Inline::Marked(Mark::Emphasis, vec![])]),
            (
                "leading space",
                vec![Inline::Marked(Mark::Emphasis, vec![text(" a")])],
            ),
            (
                "trailing tab",
                vec![Inline::Marked(Mark::Strike, vec![text("a\t")])],
            ),
            (
                "space at nested edge",
                vec![Inline::Marked(
                    Mark::Underline,
                    vec![Inline::Marked(Mark::Strike, vec![text("a ")])],
                )],
            ),
            ("same mark nested", vec![nested_same]),
            ("same mark nested at depth", vec![deep_same]),
            (
                "adjacent same mark",
                vec![
                    Inline::Marked(Mark::Strike, vec![text("a")]),
                    Inline::Marked(Mark::Strike, vec![text("b")]),
                ],
            ),
        ];
        for (name, content) in cases {
            let error = error_of(content);
            assert!(
                matches!(error, Some(Error::InvalidDocument)),
                "{name}: {error:?}"
            );
        }
    }

    #[test]
    fn valid_shapes_and_every_style_are_accepted() {
        let content = vec![
            text("a"),
            Inline::Marked(
                Mark::Emphasis,
                vec![text("b c"), Inline::Placeholder(PlaceholderId::new())],
            ),
            Inline::Marked(Mark::Strike, vec![text("d")]),
            Inline::Marked(
                Mark::Underline,
                vec![Inline::Marked(Mark::Emphasis, vec![text("e")])],
            ),
            Inline::Unknown(UnknownInline::new("**x**".to_owned())),
            Inline::Anchor(AnchorId::new()),
        ];
        for style in [
            ParagraphStyle::Body,
            ParagraphStyle::Poetry,
            ParagraphStyle::Flush,
        ] {
            let paragraph = Paragraph::new(style, content.clone()).expect("valid paragraph");
            assert_eq!(paragraph.style(), style);
            assert_eq!(paragraph.content(), content.as_slice());
        }
        assert!(body_paragraph(vec![]).is_ok());
    }

    #[test]
    fn body_requires_a_block_and_a_stable_ending() {
        assert!(matches!(
            Body::new(vec![], LineEnding::None),
            Err(Error::InvalidDocument)
        ));
        let empty = Block::Paragraph(body_paragraph(vec![]).unwrap());
        assert!(matches!(
            Body::new(vec![empty.clone()], LineEnding::Newline),
            Err(Error::InvalidDocument)
        ));
        assert!(Body::new(vec![empty], LineEnding::None).is_ok());
        let empty_poetry =
            Block::Paragraph(Paragraph::new(ParagraphStyle::Poetry, vec![]).unwrap());
        assert!(Body::new(vec![empty_poetry], LineEnding::Newline).is_ok());
        let filled = Block::Paragraph(body_paragraph(vec![text("a")]).unwrap());
        let body = Body::new(vec![filled], LineEnding::Newline).unwrap();
        assert_eq!(body.ending(), LineEnding::Newline);
        assert_eq!(body.blocks().len(), 1);
    }

    #[test]
    fn repeated_identifiers_are_duplicates_but_kinds_are_independent() {
        let scene = SceneId::new();
        let anchor = AnchorId::new();
        let placeholder = PlaceholderId::new();
        let with = |content: Vec<Inline>| Block::Paragraph(body_paragraph(content).unwrap());
        let duplicates = [
            vec![Block::SceneBreak(scene), Block::SceneBreak(scene)],
            vec![
                with(vec![Inline::Anchor(anchor)]),
                with(vec![Inline::Anchor(anchor)]),
            ],
            vec![with(vec![
                Inline::Placeholder(placeholder),
                Inline::Marked(Mark::Emphasis, vec![Inline::Placeholder(placeholder)]),
            ])],
        ];
        for blocks in duplicates {
            let error = Body::new(blocks, LineEnding::None).err();
            assert!(
                matches!(error, Some(Error::DuplicateIdentifier)),
                "{error:?}"
            );
        }
        let shared = Uuid::new_v4();
        let blocks = vec![
            Block::SceneBreak(SceneId::from_uuid(shared)),
            with(vec![
                Inline::Anchor(AnchorId::from_uuid(shared)),
                Inline::Placeholder(PlaceholderId::from_uuid(shared)),
            ]),
        ];
        assert!(Body::new(blocks, LineEnding::None).is_ok());
    }

    #[test]
    fn chapter_document_exposes_its_parts() {
        let body = Body::new(vec![Block::SceneBreak(SceneId::new())], LineEnding::None).unwrap();
        let id = Uuid::new_v4();
        let chapter = ChapterDocument::new(id, Some("One".to_owned()), body.clone());
        assert_eq!(chapter.id(), id);
        assert_eq!(chapter.title(), Some("One"));
        assert_eq!(chapter.body(), &body);
        assert_eq!(ChapterDocument::new(id, None, body).title(), None);
    }

    #[test]
    fn unknown_nodes_keep_their_raw_source() {
        assert_eq!(UnknownInline::new("[t](u)".to_owned()).raw(), "[t](u)");
        assert_eq!(UnknownBlock::new("> q".to_owned()).raw(), "> q");
    }

    #[test]
    fn identifiers_are_distinct_round_trip_and_collectable() {
        let ids: Vec<SceneId> = (0..1000).map(|_| SceneId::new()).collect();
        assert_eq!(ids.iter().collect::<HashSet<_>>().len(), 1000);
        assert_eq!(ids.iter().collect::<BTreeSet<_>>().len(), 1000);
        let uuid = Uuid::new_v4();
        assert_eq!(SceneId::from_uuid(uuid).uuid(), uuid);
        assert_eq!(AnchorId::from_uuid(uuid).uuid(), uuid);
        assert_eq!(PlaceholderId::from_uuid(uuid).uuid(), uuid);
        assert_eq!(NoteId::from_uuid(uuid).uuid(), uuid);
        assert_eq!(DarlingId::from_uuid(uuid).uuid(), uuid);
    }
}
