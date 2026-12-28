//! Document model types: identifiers, blocks, inlines and validating constructors.
//!
//! Every public constructor either returns a value that satisfies the model's
//! invariants or an [`Error`] and no value at all, so an ambiguous
//! state (two adjacent `Text` nodes, an empty mark, a mark that would not
//! re-parse) cannot be represented. Unknown nodes hold raw source and are built
//! only by the parser.

use crate::markdown::attributes::{classify, AttributeKind};
use crate::markdown::{canonical_block, litrpg, opening_char, segments};
use crate::page_kind::ChapterKind;
use crate::{Error, Result};
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::collections::HashSet;
use uuid::Uuid;

pub use super::litrpg::LitrpgBox;
pub use super::script::{ScriptElement, TitleField};

/// Defines a stable-identifier newtype over a [`Uuid`]. One definition keeps the
/// five identifier kinds identical while the type system keeps them apart: the
/// same UUID may be a section and an anchor, but never be passed as the other.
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
    /// Identity of a section of a chapter, stable across edits.
    SectionId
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

/// Where the lines of prose stand (EDT-05).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Alignment {
    Left,
    Center,
    Right,
    /// The prose of a book that says nothing.
    #[default]
    Justify,
}

impl Alignment {
    /// Every alignment, in the order the author sees them.
    pub const ALL: [Self; 4] = [Self::Left, Self::Center, Self::Right, Self::Justify];

    /// The word of the alignment in the file format, in a stylesheet and in Typst.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Left => "left",
            Self::Center => "center",
            Self::Right => "right",
            Self::Justify => "justify",
        }
    }

    /// The alignment `word` names, or `None` for another word.
    #[must_use]
    pub fn from_word(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|own| own.word() == word)
    }

    /// Whether the first line of a paragraph can be moved in: a centred line or one
    /// that ends at the right edge has no indent.
    #[must_use]
    pub const fn takes_indent(self) -> bool {
        matches!(self, Self::Left | Self::Justify)
    }
}

/// Layout style of a paragraph (FR-01). Verse is not a paragraph style: a stanza
/// is a [`Block::Verse`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ParagraphStyle {
    /// Ordinary body prose. It follows the alignment of the book.
    Body,
    /// Prose without first-line indent.
    Flush,
    /// Body prose with an alignment of its own, whatever the book has (EDT-05).
    Aligned(Alignment),
    /// A paragraph of a screenplay (SCR-02).
    Script(ScriptElement),
}

impl ParagraphStyle {
    /// Where the lines of a paragraph of this style stand on a page of the kind
    /// `page`, in a book whose prose is set as `book`.
    ///
    /// The choice for the book is about the prose of the story: flush paragraphs and
    /// the special pages keep their own look (EDT-05).
    #[must_use]
    pub const fn alignment_on(self, page: ChapterKind, book: Alignment) -> Alignment {
        match self {
            Self::Aligned(own) => own,
            _ if page.is_centred() => Alignment::Center,
            Self::Body if page.tells_story() => book,
            // One of a screenplay has the columns of its element instead.
            Self::Body | Self::Flush | Self::Script(_) => Alignment::Justify,
        }
    }
}

/// Inline emphasis applied to a run of content (FR-02).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Mark {
    /// Emphasis (italic).
    Emphasis,
    /// Strong emphasis (bold).
    Strong,
    /// Underline.
    Underline,
    /// Strike-through.
    Strike,
}

/// The attribute list of a generic span: the bytes between `{` and `}` of
/// `[text]{attributes}`, kept verbatim (FR-18, MR-04).
///
/// A value exists only for a list the grammar of MR-04 accepts and that holds no
/// token the model reserves, so it can never spell an underline, a flush
/// paragraph, an anchor, a placeholder or a section marker. The model never
/// edits it: an edit changes the text inside a span and leaves these bytes alone.
/// The bytes sit in a `Box<str>`, two words instead of three, because every
/// `Inline` is as large as its largest variant (see `markdown::performance`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpanAttributes(Box<str>);

impl SpanAttributes {
    /// Wraps an attribute list, or returns `None` when it is not a generic list
    /// (malformed, longer than 256 bytes, or holding a reserved token).
    pub(crate) fn new(raw: String) -> Option<Self> {
        (classify(&raw) == AttributeKind::Generic).then(|| Self(raw.into_boxed_str()))
    }

    /// The exact bytes between the braces.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The alignment the list gives a paragraph when its span is around all of it.
    fn alignment(&self) -> Option<Alignment> {
        self.0.strip_prefix('.').and_then(Alignment::from_word)
    }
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
    /// A bracketed span with attributes the model does not interpret. Its text
    /// stays editable; the attribute bytes are never touched. It holds text,
    /// marks, anchors and placeholders, and no other span at any depth.
    Span(SpanAttributes, Vec<Inline>),
    /// An atomic placeholder; one U+FFFC in the visible text. The `reminder` is
    /// the author's note to self, plain text with no marks: it may be empty, it
    /// is not part of the visible text, and it holds none of `'\n'`, `'\r'`,
    /// NUL or U+FFFC. Resolving a placeholder is an edit over its one U+FFFC.
    Placeholder {
        /// The identifier, unique among the placeholders of a body.
        id: PlaceholderId,
        /// The reminder text.
        reminder: Box<str>,
    },
    /// An atomic anchor; one U+FFFC in the visible text.
    Anchor(AnchorId),
    /// An atomic footnote; one U+FFFC in the visible text, where its number shows.
    /// Its words are text and marks only, they may be none, and they are not part
    /// of the visible text. The number is counted, never stored (NOT-03).
    ///
    /// Its source ends in `]`, so no sibling whose source begins with `[`, `(` or
    /// `{` may follow it: Pandoc would read the two as one construct.
    Footnote(Vec<Inline>),
    /// Source the model does not understand; read-only.
    Unknown(UnknownInline),
}

/// Whether a section carries an identity of its own.
///
/// An identity is data on the section, never a node of the body: a section
/// without one is `Unmarked` and is given an identity only when the author
/// first needs one (FR-09).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SectionMark {
    /// A bare section: no identifier is stored.
    Unmarked,
    /// A section that carries this identifier.
    Marked(SectionId),
}

/// A top-level node of a body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Block {
    /// A paragraph of inline content.
    Paragraph(Paragraph),
    /// A stanza: one or more lines of inline content (FR-04).
    Verse(Verse),
    /// A LitRPG box: literal lines, whose spaces count (EDT-10).
    Litrpg(LitrpgBox),
    /// An atomic section break, which opens the next section and carries its
    /// mark; one U+FFFC in the visible text.
    SectionBreak(SectionMark),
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
    /// A body paragraph that is one span with an alignment is spelled as an aligned
    /// paragraph, so that is what it becomes.
    ///
    /// # Errors
    ///
    /// - [`Error::UnsupportedText`]: a `Text` or a placeholder reminder holds `'\n'`,
    ///   `'\r'`, NUL or U+FFFC.
    /// - [`Error::InvalidDocument`]: an empty `Text`, adjacent `Text` siblings, an
    ///   empty `Marked`, a `Marked` whose visible text starts or ends with a space
    ///   or tab, the same `Mark` nested inside itself, two adjacent `Marked`
    ///   siblings with the same `Mark`, an `Emphasis` whose only child is a
    ///   `Strong` (`***x***` has one model, `Strong` around `Emphasis`), an empty
    ///   `Span`, a `Span` inside a `Span` at any depth, a `Footnote` holding anything
    ///   but text and marks, or a `Footnote` directly followed by an inline whose
    ///   source begins with a bracket (see [`Inline::Footnote`]).
    pub fn new(style: ParagraphStyle, content: Vec<Inline>) -> Result<Self> {
        validate_inlines(&content, &mut Vec::new(), false)?;
        let own = match content.as_slice() {
            [Inline::Span(attributes, _)] if style == ParagraphStyle::Body => {
                attributes.alignment()
            }
            _ => None,
        };
        let Some(own) = own else {
            return Ok(Self { style, content });
        };
        let words = content.into_iter().flat_map(|inline| match inline {
            Inline::Span(_, words) => words,
            other => vec![other],
        });
        Ok(Self {
            style: ParagraphStyle::Aligned(own),
            content: words.collect(),
        })
    }

    /// The paragraph with another style and the same content.
    pub(crate) fn restyled(&self, style: ParagraphStyle) -> Self {
        Self {
            style,
            content: self.content.clone(),
        }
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

/// One stanza of verse: consecutive lines, each of inline content (FR-04).
///
/// The visible text of a stanza is its lines joined by one `'\n'`, so the line
/// feed inside a stanza is a character of the text, unlike the separator between
/// two blocks. A line is never empty and never starts with a space or tab: the
/// source of such a line (`|`, `| `, `|  x`) is not the canonical spelling of a
/// typed line, so the parser keeps it as an unknown block (MR-03).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Verse {
    lines: Vec<Vec<Inline>>,
}

impl Verse {
    /// Builds a stanza, taking ownership of `lines` only on success. Each line
    /// is checked like the content of a [`Paragraph`].
    ///
    /// # Errors
    ///
    /// - [`Error::InvalidDocument`]: no line, an empty line, a line whose visible
    ///   text starts with a space or tab, or any shape a paragraph refuses (see
    ///   [`Paragraph::new`]).
    /// - [`Error::UnsupportedText`]: a `Text` or a placeholder reminder of a line
    ///   holds `'\n'`, `'\r'`, NUL or U+FFFC.
    pub fn new(lines: Vec<Vec<Inline>>) -> Result<Self> {
        if lines.is_empty() {
            return Err(Error::InvalidDocument);
        }
        for line in &lines {
            validate_inlines(line, &mut Vec::new(), false)?;
            // A line has a first visible character exactly when it is not empty:
            // a mark or a span is never empty.
            let Some(first) = line.iter().find_map(first_visible_char) else {
                return Err(Error::InvalidDocument);
            };
            if first == ' ' || first == '\t' {
                return Err(Error::InvalidDocument);
            }
        }
        Ok(Self { lines })
    }

    /// The lines in order; at least one, none empty.
    #[must_use]
    pub fn lines(&self) -> &[Vec<Inline>] {
        &self.lines
    }
}

/// Checks one sibling list. `ancestors` holds the marks enclosing the list, so a
/// mark nested in itself is found at any depth; `in_span` tells whether a span
/// encloses it, so a span nested in a span is found at any depth too.
fn validate_inlines(content: &[Inline], ancestors: &mut Vec<Mark>, in_span: bool) -> Result<()> {
    let mut previous: Option<&Inline> = None;
    for inline in content {
        match (previous, inline) {
            (Some(Inline::Text(_)), Inline::Text(_)) => return Err(Error::InvalidDocument),
            (Some(Inline::Marked(before, _)), Inline::Marked(mark, _)) if before == mark => {
                return Err(Error::InvalidDocument)
            }
            // Text is not refused: the escape table spells its first character.
            (Some(Inline::Footnote(_)), next)
                if matches!(opening_char(next), Some('[' | '(' | '{')) =>
            {
                return Err(Error::InvalidDocument)
            }
            _ => {}
        }
        match inline {
            Inline::Text(text) => validate_text(text)?,
            Inline::Marked(mark, children) => {
                validate_marked(*mark, children, ancestors, in_span)?;
            }
            Inline::Span(_, children) => {
                // An empty span has no text to keep it alive through an edit, and
                // a span in a span has no spelling the parser would read back.
                if children.is_empty() || in_span {
                    return Err(Error::InvalidDocument);
                }
                validate_inlines(children, ancestors, true)?;
            }
            Inline::Placeholder { reminder, .. } => validate_reminder(reminder)?,
            Inline::Footnote(words) => {
                if !words.iter().all(is_text_or_mark) {
                    return Err(Error::InvalidDocument);
                }
                // The words are a text of their own: a mark around the footnote is
                // not a mark of its words.
                validate_inlines(words, &mut Vec::new(), false)?;
            }
            Inline::Anchor(_) | Inline::Unknown(_) => {}
        }
        previous = Some(inline);
    }
    Ok(())
}

/// Whether the inline and everything in it is text or a mark: what a footnote holds.
fn is_text_or_mark(inline: &Inline) -> bool {
    match inline {
        Inline::Text(_) => true,
        Inline::Marked(_, children) => children.iter().all(is_text_or_mark),
        _ => false,
    }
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

/// A reminder may be empty; it holds no character that would end its source line
/// or that the visible text reserves.
fn validate_reminder(reminder: &str) -> Result<()> {
    if reminder.contains(['\n', '\r', '\0', '\u{FFFC}']) {
        return Err(Error::UnsupportedText);
    }
    Ok(())
}

fn validate_marked(
    mark: Mark,
    children: &[Inline],
    ancestors: &mut Vec<Mark>,
    in_span: bool,
) -> Result<()> {
    if children.is_empty() || ancestors.contains(&mark) {
        return Err(Error::InvalidDocument);
    }
    // `*` + `**x**` + `*` is spelled `***x***`, which reads back as `Strong` around
    // `Emphasis`, so the other nesting order of a lone child has no source of its own.
    if mark == Mark::Emphasis && matches!(children, [Inline::Marked(Mark::Strong, _)]) {
        return Err(Error::InvalidDocument);
    }
    let first = children.iter().find_map(first_visible_char);
    let last = children.iter().rev().find_map(last_visible_char);
    if [first, last].contains(&Some(' ')) || [first, last].contains(&Some('\t')) {
        return Err(Error::InvalidDocument);
    }
    ancestors.push(mark);
    let nested = validate_inlines(children, ancestors, in_span);
    ancestors.pop();
    nested
}

/// First character the inline contributes to the visible text, if any.
fn first_visible_char(inline: &Inline) -> Option<char> {
    match inline {
        Inline::Text(text) => text.chars().next(),
        Inline::Marked(_, children) | Inline::Span(_, children) => {
            children.iter().find_map(first_visible_char)
        }
        Inline::Placeholder { .. } | Inline::Anchor(_) | Inline::Footnote(_) => Some('\u{FFFC}'),
        Inline::Unknown(unknown) => unknown.raw().chars().next(),
    }
}

/// Last character the inline contributes to the visible text, if any.
fn last_visible_char(inline: &Inline) -> Option<char> {
    match inline {
        Inline::Text(text) => text.chars().next_back(),
        Inline::Marked(_, children) | Inline::Span(_, children) => {
            children.iter().rev().find_map(last_visible_char)
        }
        Inline::Placeholder { .. } | Inline::Anchor(_) | Inline::Footnote(_) => Some('\u{FFFC}'),
        Inline::Unknown(unknown) => unknown.raw().chars().next_back(),
    }
}

/// The blocks of one chapter, the mark of its first section and a line ending.
///
/// A body holds at least one block unless its first section is marked: a chapter
/// that is only a marker has no block (MR-06).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Body {
    first_section: SectionMark,
    blocks: Vec<Block>,
    ending: LineEnding,
}

impl Body {
    /// Builds a body, taking ownership of `blocks` only on success.
    ///
    /// # Errors
    ///
    /// - [`Error::InvalidDocument`]: no block while `first_section` is
    ///   `Unmarked`, `LineEnding::Newline` after a final empty body paragraph, or a
    ///   code fence left open in one unknown block and closed in a later one, as
    ///   when two chapters are joined (those states would be read back as others).
    /// - [`Error::DuplicateIdentifier`]: an `AnchorId` or `PlaceholderId` occurs
    ///   twice. The kinds are independent: one UUID may be used once as each. A
    ///   [`SectionId`] may repeat inside a body (FR-11): the model stores what the
    ///   file says and the load report names the repeat.
    pub fn new(first_section: SectionMark, blocks: Vec<Block>, ending: LineEnding) -> Result<Self> {
        if blocks.is_empty() && first_section == SectionMark::Unmarked {
            return Err(Error::InvalidDocument);
        }
        let ends_in_empty_body_paragraph = matches!(
            blocks.last(),
            Some(Block::Paragraph(paragraph))
                if paragraph.style == ParagraphStyle::Body && paragraph.content.is_empty()
        );
        if ending == LineEnding::Newline && ends_in_empty_body_paragraph {
            return Err(Error::InvalidDocument);
        }
        // Only an unknown block can leave a fence open, but a box after it closes one.
        if blocks
            .iter()
            .any(|block| matches!(block, Block::Unknown(_)))
        {
            let fenced: Vec<Cow<'_, str>> = blocks
                .iter()
                .filter_map(|block| match block {
                    Block::Unknown(unknown) => Some(Cow::Borrowed(unknown.raw())),
                    Block::Litrpg(boxed) => Some(Cow::Owned(litrpg::source(boxed))),
                    Block::Paragraph(_) | Block::Verse(_) | Block::SectionBreak(_) => None,
                })
                .collect();
            if !segments::stay_apart(fenced.iter().map(AsRef::as_ref)) {
                return Err(Error::InvalidDocument);
            }
        }
        check_identifiers_unique(&blocks)?;
        Ok(Self {
            first_section,
            blocks,
            ending,
        })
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

    /// The blocks in document order; empty only when the first section is marked.
    #[must_use]
    pub fn blocks(&self) -> &[Block] {
        &self.blocks
    }

    /// The mark of the section that opens the chapter, before any break.
    #[must_use]
    pub fn first_section(&self) -> SectionMark {
        self.first_section
    }

    /// The mark of every section in reading order: the first section, then one
    /// per [`Block::SectionBreak`] or, in a screenplay, per scene heading.
    pub fn sections(&self) -> impl Iterator<Item = SectionMark> + '_ {
        let openings = self.blocks.iter().filter_map(Block::opens);
        std::iter::once(self.first_section).chain(openings)
    }

    /// The body as that of a book of prose: a paragraph of a screenplay, which can be
    /// pasted, becomes an ordinary one.
    ///
    /// # Errors
    /// [`Error::ProtectedContent`] when its text has no spelling in Markdown.
    fn of_prose(self) -> Result<Self> {
        if !self.blocks.iter().any(|block| block.element().is_some()) {
            return Ok(self);
        }
        let prose = |block: Block| match block {
            Block::Paragraph(paragraph) if paragraph.element().is_some() => {
                canonical_block(Block::Paragraph(paragraph.restyled(ParagraphStyle::Body)))
            }
            other => Ok(other),
        };
        let blocks = self.blocks.into_iter().map(prose).collect::<Result<_>>()?;
        Self::new(self.first_section, blocks, LineEnding::None)
    }

    /// The body as that of a screenplay: see [`super::script::script_blocks`]. What is
    /// before the first scene is no scene and has no identity, and the file always ends
    /// with a line feed.
    ///
    /// # Errors
    /// [`Error::ProtectedContent`] for what a screenplay has no place for.
    pub(crate) fn of_script(self) -> Result<Self> {
        let is_settled = self.first_section == SectionMark::Unmarked
            && self.ending == LineEnding::Newline
            && !self.blocks.is_empty();
        match super::script::script_blocks(&self.blocks)? {
            None if is_settled => Ok(self),
            None if self.blocks.is_empty() => {
                let action = ParagraphStyle::Script(ScriptElement::Action);
                let blank = Block::Paragraph(Paragraph::new(action, Vec::new())?);
                Self::new(SectionMark::Unmarked, vec![blank], LineEnding::Newline)
            }
            None => Self::new(SectionMark::Unmarked, self.blocks, LineEnding::Newline),
            Some(blocks) => Self::new(SectionMark::Unmarked, blocks, LineEnding::Newline),
        }
    }

    /// Whether a final newline follows the last block.
    #[must_use]
    pub fn ending(&self) -> LineEnding {
        self.ending
    }
}

/// Identifiers seen so far, one set per kind. Sections are not tracked: a
/// section identifier may repeat inside a body.
#[derive(Default)]
struct SeenIdentifiers {
    anchors: HashSet<AnchorId>,
    placeholders: HashSet<PlaceholderId>,
}

fn check_identifiers_unique(blocks: &[Block]) -> Result<()> {
    let mut seen = SeenIdentifiers::default();
    for block in blocks {
        match block {
            Block::Paragraph(paragraph) => {
                record_inline_identifiers(&paragraph.content, &mut seen)?
            }
            Block::Verse(verse) => {
                for line in &verse.lines {
                    record_inline_identifiers(line, &mut seen)?;
                }
            }
            Block::Litrpg(_) | Block::SectionBreak(_) | Block::Unknown(_) => {}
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
            Inline::Placeholder { id, .. } if !seen.placeholders.insert(*id) => {
                return Err(Error::DuplicateIdentifier)
            }
            Inline::Marked(_, children) | Inline::Span(_, children) => {
                record_inline_identifiers(children, seen)?
            }
            Inline::Text(_)
            | Inline::Anchor(_)
            | Inline::Footnote(_)
            | Inline::Placeholder { .. }
            | Inline::Unknown(_) => {}
        }
    }
    Ok(())
}

/// One chapter: its identity, the title and the kind mirrored from the manifest,
/// and its body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChapterDocument {
    id: Uuid,
    title: Option<String>,
    kind: ChapterKind,
    body: Body,
}

impl ChapterDocument {
    /// Assembles a plain chapter from an already validated body. The title mirrors
    /// the manifest and is not validated here.
    #[must_use]
    pub fn new(id: Uuid, title: Option<String>, body: Body) -> Self {
        Self {
            id,
            title,
            kind: ChapterKind::Chapter,
            body,
        }
    }

    /// The same page as one of `kind`.
    #[must_use]
    pub fn of_kind(self, kind: ChapterKind) -> Self {
        Self { kind, ..self }
    }

    /// The same page with `body` as its text. Every edit of a text ends here.
    ///
    /// # Errors
    /// [`Error::GeneratedContents`] when the page is the Contents and would gain
    /// text: its list is generated, never written (DOC-04). In a screenplay,
    /// [`Error::ProtectedContent`] for what it has no place for.
    pub(crate) fn with_body(&self, body: Body) -> Result<Self> {
        let body = match self.kind {
            ChapterKind::Screenplay => body.of_script()?,
            _ => body.of_prose()?,
        };
        if self.kind == ChapterKind::Contents && body.offsets().len() > self.body.offsets().len() {
            return Err(Error::GeneratedContents);
        }
        Ok(Self {
            id: self.id,
            title: self.title.clone(),
            kind: self.kind,
            body,
        })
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

    /// What the page is in the book; like the title, it occupies no offsets.
    #[must_use]
    pub fn kind(&self) -> ChapterKind {
        self.kind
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

    fn span(list: &str, children: Vec<Inline>) -> Inline {
        Inline::Span(
            SpanAttributes::new(list.to_owned()).expect("a generic list"),
            children,
        )
    }

    #[test]
    fn span_attributes_take_only_a_generic_list() {
        let uuid = "0a1b2c3d-4e5f-4a6b-8c7d-9e0f1a2b3c4d";
        let kept = SpanAttributes::new(".a #b k=\"c d\"".to_owned()).expect("generic");
        assert_eq!(kept.as_str(), ".a #b k=\"c d\"");
        for list in [
            "".to_owned(),
            ".underline".to_owned(),
            ".flush".to_owned(),
            ".a .underline".to_owned(),
            format!("#a-{uuid}"),
            format!("#p-{uuid}"),
            format!("#s-{uuid}"),
            ".placeholder".to_owned(),
            "k=\"v}\"".to_owned(),
            ".a  .b".to_owned(),
            format!(".{}", "a".repeat(256)),
        ] {
            assert!(SpanAttributes::new(list.clone()).is_none(), "{list:?}");
        }
    }

    #[test]
    fn a_span_inside_a_span_at_any_depth_is_invalid() {
        let inner = || span(".b", vec![text("x")]);
        let cases = [
            ("direct", vec![span(".a", vec![inner()])]),
            (
                "through a mark",
                vec![span(
                    ".a",
                    vec![Inline::Marked(Mark::Emphasis, vec![inner()])],
                )],
            ),
            (
                "deep",
                vec![span(
                    ".a",
                    vec![
                        text("t"),
                        Inline::Marked(
                            Mark::Strike,
                            vec![Inline::Marked(Mark::Emphasis, vec![inner()])],
                        ),
                    ],
                )],
            ),
            ("empty span", vec![span(".a", vec![])]),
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
    fn spans_and_marks_nest_each_other_and_a_span_may_hold_edge_spaces() {
        let content = vec![
            span(
                ".a",
                vec![
                    text(" x "),
                    Inline::Marked(Mark::Strong, vec![text("y")]),
                    Inline::Anchor(AnchorId::new()),
                ],
            ),
            span(".a", vec![text("z")]),
            Inline::Marked(Mark::Emphasis, vec![span(".b", vec![text("w")])]),
        ];
        let paragraph = body_paragraph(content.clone()).expect("valid");
        assert_eq!(paragraph.content(), content.as_slice());
        let spaced = vec![Inline::Marked(
            Mark::Emphasis,
            vec![span(".b", vec![text(" w")])],
        )];
        assert!(matches!(error_of(spaced), Some(Error::InvalidDocument)));
    }

    #[test]
    fn a_duplicate_anchor_inside_a_span_is_found() {
        let anchor = AnchorId::new();
        let content = vec![
            Inline::Anchor(anchor),
            span(".a", vec![Inline::Anchor(anchor)]),
        ];
        let paragraph = body_paragraph(content).expect("valid paragraph");
        let error = Body::new(
            SectionMark::Unmarked,
            vec![Block::Paragraph(paragraph)],
            LineEnding::None,
        )
        .err();
        assert!(
            matches!(error, Some(Error::DuplicateIdentifier)),
            "{error:?}"
        );
    }

    fn body_paragraph(content: Vec<Inline>) -> Result<Paragraph> {
        Paragraph::new(ParagraphStyle::Body, content)
    }

    fn line(value: &str) -> Vec<Inline> {
        vec![text(value)]
    }

    #[test]
    fn a_verse_keeps_its_lines_in_order_and_each_line_may_carry_marks() {
        let lines = vec![
            line("a"),
            vec![
                Inline::Marked(Mark::Emphasis, vec![text("b")]),
                text(" c"),
                Inline::Anchor(AnchorId::new()),
            ],
        ];
        let verse = Verse::new(lines.clone()).expect("valid stanza");
        assert_eq!(verse.lines(), lines.as_slice());
        assert!(Verse::new(vec![line("only line")]).is_ok());
    }

    #[test]
    fn a_verse_refuses_no_line_an_empty_line_and_a_space_led_line() {
        let cases = [
            ("no line", vec![]),
            ("one empty line", vec![vec![]]),
            ("empty second line", vec![line("a"), vec![]]),
            ("space-led", vec![line(" a")]),
            ("tab-led", vec![line("a"), line("\ta")]),
            (
                "space-led inside a span",
                vec![vec![span(".a", vec![text(" x")])]],
            ),
            ("adjacent text", vec![vec![text("a"), text("b")]]),
        ];
        for (name, lines) in cases {
            let error = Verse::new(lines).err();
            assert!(
                matches!(error, Some(Error::InvalidDocument)),
                "{name}: {error:?}"
            );
        }
    }

    #[test]
    fn a_verse_line_with_a_reserved_character_is_unsupported_text() {
        for reserved in ["a\rb", "a\0b", "a\u{FFFC}b"] {
            let error = Verse::new(vec![line("ok"), line(reserved)]).err();
            assert!(
                matches!(error, Some(Error::UnsupportedText)),
                "{reserved:?}: {error:?}"
            );
        }
    }

    #[test]
    fn an_identifier_repeated_across_verse_lines_is_a_duplicate() {
        let anchor = AnchorId::new();
        let stanza = Verse::new(vec![
            vec![Inline::Anchor(anchor)],
            vec![text("x"), Inline::Anchor(anchor)],
        ])
        .expect("each line is valid alone");
        let error = Body::new(
            SectionMark::Unmarked,
            vec![Block::Verse(stanza)],
            LineEnding::None,
        )
        .err();
        assert!(
            matches!(error, Some(Error::DuplicateIdentifier)),
            "{error:?}"
        );
    }

    #[test]
    fn a_verse_block_ends_a_body_with_a_newline_and_sections_ignore_it() {
        let stanza = Block::Verse(Verse::new(vec![line("a"), line("b")]).unwrap());
        let body = Body::new(
            SectionMark::Unmarked,
            vec![stanza, Block::SectionBreak(SectionMark::Unmarked)],
            LineEnding::Newline,
        )
        .expect("valid");
        assert_eq!(body.sections().count(), 2);
    }

    fn empty_placeholder(id: PlaceholderId) -> Inline {
        Inline::Placeholder {
            id,
            reminder: Box::default(),
        }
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
                "emphasis whose only child is strong",
                vec![Inline::Marked(
                    Mark::Emphasis,
                    vec![Inline::Marked(Mark::Strong, vec![text("a b")])],
                )],
            ),
            (
                "strong nested in strong",
                vec![Inline::Marked(
                    Mark::Strong,
                    vec![Inline::Marked(Mark::Strong, vec![text("a")])],
                )],
            ),
            (
                "adjacent strong",
                vec![
                    Inline::Marked(Mark::Strong, vec![text("a")]),
                    Inline::Marked(Mark::Strong, vec![text("b")]),
                ],
            ),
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
                vec![text("b c"), empty_placeholder(PlaceholderId::new())],
            ),
            Inline::Marked(Mark::Strike, vec![text("d")]),
            Inline::Marked(
                Mark::Underline,
                vec![Inline::Marked(Mark::Emphasis, vec![text("e")])],
            ),
            Inline::Unknown(UnknownInline::new("**x**".to_owned())),
            Inline::Anchor(AnchorId::new()),
        ];
        for style in [ParagraphStyle::Body, ParagraphStyle::Flush] {
            let paragraph = Paragraph::new(style, content.clone()).expect("valid paragraph");
            assert_eq!(paragraph.style(), style);
            assert_eq!(paragraph.content(), content.as_slice());
        }
        assert!(body_paragraph(vec![]).is_ok());
    }

    #[test]
    fn a_placeholder_reminder_may_be_empty_but_never_holds_a_reserved_character() {
        let with = |reminder: &str| {
            body_paragraph(vec![Inline::Placeholder {
                id: PlaceholderId::new(),
                reminder: reminder.into(),
            }])
        };
        assert!(with("").is_ok());
        assert!(with("a *b* [c] \\ \u{e8}\u{1F600} \u{ab}\u{bb}").is_ok());
        for reminder in ["a\nb", "a\rb", "a\0b", "a\u{FFFC}b"] {
            let error = with(reminder).err();
            assert!(
                matches!(error, Some(Error::UnsupportedText)),
                "{reminder:?}: {error:?}"
            );
        }
    }

    #[test]
    fn strong_and_emphasis_nest_each_other_except_as_an_only_child() {
        let strong = |children: Vec<Inline>| Inline::Marked(Mark::Strong, children);
        let emphasis = |children: Vec<Inline>| Inline::Marked(Mark::Emphasis, children);
        let shapes = [
            vec![strong(vec![emphasis(vec![text("x")])])],
            vec![strong(vec![text("a "), emphasis(vec![text("b")])])],
            vec![emphasis(vec![text("a "), strong(vec![text("b")])])],
            vec![strong(vec![emphasis(vec![text("a")]), text(" b")])],
            vec![emphasis(vec![strong(vec![text("a")]), text(" b")])],
        ];
        for content in shapes {
            assert!(body_paragraph(content.clone()).is_ok(), "{content:?}");
        }
    }

    #[test]
    fn body_requires_a_block_and_a_stable_ending() {
        assert!(matches!(
            Body::new(SectionMark::Unmarked, vec![], LineEnding::None),
            Err(Error::InvalidDocument)
        ));
        let empty = Block::Paragraph(body_paragraph(vec![]).unwrap());
        assert!(matches!(
            Body::new(
                SectionMark::Unmarked,
                vec![empty.clone()],
                LineEnding::Newline
            ),
            Err(Error::InvalidDocument)
        ));
        assert!(Body::new(SectionMark::Unmarked, vec![empty], LineEnding::None).is_ok());
        let empty_flush = Block::Paragraph(Paragraph::new(ParagraphStyle::Flush, vec![]).unwrap());
        assert!(Body::new(
            SectionMark::Unmarked,
            vec![empty_flush],
            LineEnding::Newline
        )
        .is_ok());
        let filled = Block::Paragraph(body_paragraph(vec![text("a")]).unwrap());
        let body = Body::new(SectionMark::Unmarked, vec![filled], LineEnding::Newline).unwrap();
        assert_eq!(body.ending(), LineEnding::Newline);
        assert_eq!(body.blocks().len(), 1);
    }

    #[test]
    fn repeated_identifiers_are_duplicates_but_kinds_are_independent() {
        let anchor = AnchorId::new();
        let placeholder = PlaceholderId::new();
        let with = |content: Vec<Inline>| Block::Paragraph(body_paragraph(content).unwrap());
        let duplicates = [
            vec![
                with(vec![Inline::Anchor(anchor)]),
                with(vec![Inline::Anchor(anchor)]),
            ],
            vec![with(vec![
                empty_placeholder(placeholder),
                Inline::Marked(Mark::Emphasis, vec![empty_placeholder(placeholder)]),
            ])],
        ];
        for blocks in duplicates {
            let error = Body::new(SectionMark::Unmarked, blocks, LineEnding::None).err();
            assert!(
                matches!(error, Some(Error::DuplicateIdentifier)),
                "{error:?}"
            );
        }
        let shared = Uuid::new_v4();
        let blocks = vec![
            Block::SectionBreak(SectionMark::Marked(SectionId::from_uuid(shared))),
            with(vec![
                Inline::Anchor(AnchorId::from_uuid(shared)),
                empty_placeholder(PlaceholderId::from_uuid(shared)),
            ]),
        ];
        assert!(Body::new(SectionMark::Unmarked, blocks, LineEnding::None).is_ok());
    }

    #[test]
    fn a_body_without_a_block_needs_a_marked_first_section() {
        assert!(matches!(
            Body::new(SectionMark::Unmarked, vec![], LineEnding::None),
            Err(Error::InvalidDocument)
        ));
        let id = SectionId::new();
        let body = Body::new(SectionMark::Marked(id), vec![], LineEnding::None).unwrap();
        assert_eq!(body.first_section(), SectionMark::Marked(id));
        assert!(body.blocks().is_empty());
        assert_eq!(body.visible_text(), "");
    }

    #[test]
    fn a_section_identifier_may_repeat_in_a_body_unlike_an_anchor() {
        let id = SectionId::new();
        let blocks = vec![
            Block::SectionBreak(SectionMark::Marked(id)),
            Block::SectionBreak(SectionMark::Marked(id)),
        ];
        assert!(Body::new(SectionMark::Marked(id), blocks, LineEnding::None).is_ok());
        let anchor = AnchorId::new();
        let with = |content: Vec<Inline>| Block::Paragraph(body_paragraph(content).unwrap());
        let twice = vec![
            with(vec![Inline::Anchor(anchor)]),
            with(vec![Inline::Anchor(anchor)]),
        ];
        assert!(matches!(
            Body::new(SectionMark::Unmarked, twice, LineEnding::None),
            Err(Error::DuplicateIdentifier)
        ));
    }

    #[test]
    fn sections_yield_the_first_section_then_one_per_break_in_order() {
        let (first, second) = (SectionId::new(), SectionId::new());
        let blocks = vec![
            Block::Paragraph(body_paragraph(vec![text("a")]).unwrap()),
            Block::SectionBreak(SectionMark::Unmarked),
            Block::SectionBreak(SectionMark::Marked(second)),
        ];
        let body = Body::new(SectionMark::Marked(first), blocks, LineEnding::None).unwrap();
        let sections: Vec<SectionMark> = body.sections().collect();
        assert_eq!(
            sections,
            [
                SectionMark::Marked(first),
                SectionMark::Unmarked,
                SectionMark::Marked(second)
            ]
        );
    }

    #[test]
    fn chapter_document_exposes_its_parts() {
        let body = Body::new(
            SectionMark::Unmarked,
            vec![Block::SectionBreak(SectionMark::Marked(SectionId::new()))],
            LineEnding::None,
        )
        .unwrap();
        let id = Uuid::new_v4();
        let chapter = ChapterDocument::new(id, Some("One".to_owned()), body.clone());
        assert_eq!(chapter.id(), id);
        assert_eq!(chapter.title(), Some("One"));
        assert_eq!(chapter.body(), &body);
        assert_eq!(ChapterDocument::new(id, None, body.clone()).title(), None);
        assert_eq!(chapter.kind(), ChapterKind::Chapter);
        let part = chapter.of_kind(ChapterKind::Part);
        assert_eq!(
            (part.kind(), part.title()),
            (ChapterKind::Part, Some("One"))
        );
        assert_eq!(part.with_body(body).unwrap(), part);
    }

    #[test]
    fn unknown_nodes_keep_their_raw_source() {
        assert_eq!(UnknownInline::new("[t](u)".to_owned()).raw(), "[t](u)");
        assert_eq!(UnknownBlock::new("> q".to_owned()).raw(), "> q");
    }

    #[test]
    fn identifiers_are_distinct_round_trip_and_collectable() {
        let ids: Vec<SectionId> = (0..1000).map(|_| SectionId::new()).collect();
        assert_eq!(ids.iter().collect::<HashSet<_>>().len(), 1000);
        assert_eq!(ids.iter().collect::<BTreeSet<_>>().len(), 1000);
        let uuid = Uuid::new_v4();
        assert_eq!(SectionId::from_uuid(uuid).uuid(), uuid);
        assert_eq!(AnchorId::from_uuid(uuid).uuid(), uuid);
        assert_eq!(PlaceholderId::from_uuid(uuid).uuid(), uuid);
        assert_eq!(NoteId::from_uuid(uuid).uuid(), uuid);
        assert_eq!(DarlingId::from_uuid(uuid).uuid(), uuid);
    }
}
