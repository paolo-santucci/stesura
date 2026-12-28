//! The paragraphs of a screenplay (SCR-02).
//!
//! A screenplay is one chapter of kind
//! [`ChapterKind::Screenplay`](crate::page_kind::ChapterKind). Each of its
//! paragraphs has a [`ScriptElement`], which decides how it stands on the page and
//! how it is spelled in a Fountain file; the spelling is in `fountain`.
//!
//! A scene is a section of the chapter that a heading opens, so its identity travels
//! with the heading. The text before the first heading, the title page included, is
//! a section too, but it is no scene.

use super::edit::{build_inlines, flatten, Atom, Enclosing, Item, Wrapper};
use super::format::trimmed_and_nested;
use super::model::{
    Block, Inline, Mark, Paragraph, ParagraphStyle, PlaceholderId, SectionMark, UnknownInline,
};
use crate::fountain;
use crate::{Error, Result};

/// What a paragraph of a screenplay is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ScriptElement {
    /// The heading that opens a scene, with the identity of the scene.
    SceneHeading(SectionMark),
    Action,
    /// A line of action that follows the one before it without a blank line.
    ActionLine,
    /// The name of who speaks.
    Character,
    /// How a speech is said. Its text holds the parentheses.
    Parenthetical,
    Dialogue,
    Transition,
    Shot,
    /// Action in the middle of the page.
    Centered,
    /// The text after it starts on a new page. It holds no text.
    PageBreak,
    /// A line of the title page.
    Title(TitleField),
}

/// What a line of the title page says.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TitleField {
    Title,
    /// The words between the title and the name, such as "Written by".
    Credit,
    Author,
    /// What the screenplay is based on.
    Source,
    Contact,
    /// The draft and its date.
    Draft,
}

impl TitleField {
    /// Every field, in the order of the title page.
    pub const ALL: [Self; 6] = [
        Self::Title,
        Self::Credit,
        Self::Author,
        Self::Source,
        Self::Contact,
        Self::Draft,
    ];
}

impl ScriptElement {
    /// The elements an author chooses, in the order of their keys: Ctrl+1 is the
    /// first.
    pub const CHOICES: [Self; 7] = [
        Self::SceneHeading(SectionMark::Unmarked),
        Self::Action,
        Self::Character,
        Self::Parenthetical,
        Self::Dialogue,
        Self::Transition,
        Self::Shot,
    ];

    /// Whether both are the same element, whatever scene a heading opens.
    #[must_use]
    pub fn is_like(self, other: Self) -> bool {
        self.bare() == other.bare()
    }

    /// The element without the identity of its scene.
    #[must_use]
    pub fn bare(self) -> Self {
        match self {
            Self::SceneHeading(_) => Self::SceneHeading(SectionMark::Unmarked),
            other => other,
        }
    }

    #[must_use]
    pub fn is_heading(self) -> bool {
        matches!(self, Self::SceneHeading(_))
    }

    #[must_use]
    pub fn is_title(self) -> bool {
        matches!(self, Self::Title(_))
    }

    /// Whether the element belongs to a speech, under the name.
    #[must_use]
    pub fn is_speech(self) -> bool {
        matches!(self, Self::Parenthetical | Self::Dialogue)
    }

    /// The element of the text after a line feed in a pasted text.
    pub(crate) fn after_line_feed(self) -> Self {
        match self {
            Self::Character | Self::Parenthetical | Self::Dialogue => Self::Dialogue,
            Self::Title(field) => Self::Title(field),
            Self::Centered => Self::Centered,
            _ => Self::Action,
        }
    }

    /// Whether two of them in a row stand without a blank line between them.
    #[must_use]
    pub fn joins(self, before: Self) -> bool {
        match self {
            Self::Parenthetical | Self::Dialogue => before == Self::Character || before.is_speech(),
            Self::ActionLine => matches!(before, Self::Action | Self::ActionLine),
            _ => false,
        }
    }
}

/// The name that a character line gives: without what follows in parentheses, such as
/// `(CONT'D)`, and without the caret of a speech beside another.
#[must_use]
pub fn speaker(line: &str) -> &str {
    let name = line.split('(').next().unwrap_or(line);
    name.trim_end_matches('^').trim()
}

impl Paragraph {
    /// The element of a paragraph of a screenplay.
    #[must_use]
    pub fn element(&self) -> Option<ScriptElement> {
        match self.style() {
            ParagraphStyle::Script(element) => Some(element),
            _ => None,
        }
    }
}

impl Block {
    /// The element of a paragraph of a screenplay.
    #[must_use]
    pub fn element(&self) -> Option<ScriptElement> {
        match self {
            Self::Paragraph(paragraph) => paragraph.element(),
            _ => None,
        }
    }

    /// The mark of the section this block opens, when it opens one.
    pub(crate) fn opens(&self) -> Option<SectionMark> {
        match self {
            Self::SectionBreak(mark) => Some(*mark),
            Self::Paragraph(paragraph) => match paragraph.style() {
                ParagraphStyle::Script(ScriptElement::SceneHeading(mark)) => Some(mark),
                _ => None,
            },
            _ => None,
        }
    }

    /// The block with `mark` as that of the section it opens; any other block as it is.
    pub(crate) fn opening(&self, mark: SectionMark) -> Self {
        match self {
            Self::SectionBreak(_) => Self::SectionBreak(mark),
            Self::Paragraph(paragraph)
                if paragraph.element().is_some_and(ScriptElement::is_heading) =>
            {
                let heading = ParagraphStyle::Script(ScriptElement::SceneHeading(mark));
                Self::Paragraph(paragraph.restyled(heading))
            }
            other => other.clone(),
        }
    }
}

/// `blocks` as those of a screenplay: every paragraph has an element, and none that
/// its neighbours do not allow. `None` when they are so already.
///
/// Prose that comes from another book becomes action, one paragraph per line of a
/// stanza or a LitRPG box.
///
/// # Errors
///
/// [`Error::ProtectedContent`] for a scene break, a footnote or an anchor, which a
/// screenplay has no place for.
pub(crate) fn script_blocks(blocks: &[Block]) -> Result<Option<Vec<Block>>> {
    if is_script(blocks) {
        return Ok(None);
    }
    let mut script: Vec<Block> = Vec::with_capacity(blocks.len());
    let mut in_title = true;
    for block in blocks {
        let paragraphs = match block {
            Block::Paragraph(paragraph) if paragraph.element().is_some() => {
                vec![paragraph.clone()]
            }
            Block::Paragraph(paragraph) => vec![action(paragraph.content().to_vec())?],
            Block::Verse(verse) => {
                let lines = verse.lines().iter();
                lines
                    .map(|line| action(line.clone()))
                    .collect::<Result<_>>()?
            }
            Block::Litrpg(boxed) => {
                let lines = boxed.text().split('\n');
                lines
                    .map(|line| action(literal(line)))
                    .collect::<Result<_>>()?
            }
            Block::SectionBreak(_) => return Err(Error::ProtectedContent),
            Block::Unknown(unknown) => {
                in_title &= fountain::is_title_entry(unknown.raw());
                script.push(block.clone());
                continue;
            }
        };
        for paragraph in paragraphs {
            let element = settled(&paragraph, script.last(), in_title);
            in_title &= element.is_title();
            let style = ParagraphStyle::Script(element);
            script.push(Block::Paragraph(paragraph.restyled(style)));
        }
    }
    Ok(Some(script))
}

/// Whether `blocks` are those of a screenplay as they are.
fn is_script(blocks: &[Block]) -> bool {
    let mut in_title = true;
    let mut before = None;
    blocks.iter().all(|block| {
        let fits = match block {
            Block::Unknown(unknown) => {
                in_title &= fountain::is_title_entry(unknown.raw());
                true
            }
            Block::Paragraph(paragraph) => {
                let element = paragraph.element();
                let fits = element == Some(settled(paragraph, before, in_title));
                in_title &= element.is_some_and(ScriptElement::is_title);
                fits
            }
            Block::Verse(_) | Block::Litrpg(_) | Block::SectionBreak(_) => false,
        };
        before = Some(block);
        fits
    })
}

/// The element of `paragraph` after the block `before`. The lines of the title page
/// are together at the start, which `in_title` tells.
fn settled(paragraph: &Paragraph, before: Option<&Block>, in_title: bool) -> ScriptElement {
    let is_empty = paragraph.content().is_empty();
    match paragraph.element().unwrap_or(ScriptElement::Action) {
        ScriptElement::Title(_) if !in_title => ScriptElement::Action,
        ScriptElement::PageBreak if !is_empty => ScriptElement::Action,
        // A line has a line before it, and neither is blank.
        ScriptElement::ActionLine if is_empty || !before.is_some_and(is_action) => {
            ScriptElement::Action
        }
        element => element,
    }
}

/// Whether the block is a line of action with text.
fn is_action(block: &Block) -> bool {
    let lines = [ScriptElement::Action, ScriptElement::ActionLine];
    matches!(block, Block::Paragraph(paragraph)
        if !paragraph.content().is_empty()
            && paragraph.element().is_some_and(|element| lines.contains(&element)))
}

fn literal(line: &str) -> Vec<Inline> {
    match line {
        "" => Vec::new(),
        line => vec![Inline::Text(line.to_owned())],
    }
}

fn action(content: Vec<Inline>) -> Result<Paragraph> {
    let style = ParagraphStyle::Script(ScriptElement::Action);
    Paragraph::new(style, content_of(leaves(&content)?)?)
}

/// The marks of one character of a screenplay. Fountain has no other.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct LeafMarks {
    pub(crate) strong: bool,
    pub(crate) emphasis: bool,
    pub(crate) underline: bool,
}

/// One character of the text of a screenplay, or what stands in its place.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Leaf {
    Char(char),
    Placeholder(PlaceholderId, Box<str>),
    /// Source kept as it is, such as a remark in the middle of a line.
    Unknown(UnknownInline),
}

/// The characters of `content` with the marks of each. Strike-through is left out:
/// Fountain has no spelling for it.
///
/// # Errors
///
/// [`Error::ProtectedContent`] for a footnote or an anchor.
pub(crate) fn leaves(content: &[Inline]) -> Result<Vec<(LeafMarks, Leaf)>> {
    let mut items = Vec::new();
    flatten(content, &mut Vec::new(), &mut items);
    let leaf = |item: Item| {
        let has = |mark| {
            let mut around = item.marks.iter();
            around.any(|enclosing| enclosing.wrapper == Wrapper::Mark(mark))
        };
        let marks = LeafMarks {
            strong: has(Mark::Strong),
            emphasis: has(Mark::Emphasis),
            underline: has(Mark::Underline),
        };
        let leaf = match item.atom {
            Atom::Char(c) => Leaf::Char(c),
            Atom::Placeholder { id, reminder } => Leaf::Placeholder(id, reminder),
            Atom::Unknown(unknown) => Leaf::Unknown(unknown),
            Atom::Anchor(_) | Atom::Footnote(_) => return Err(Error::ProtectedContent),
        };
        Ok((marks, leaf))
    };
    items.into_iter().map(leaf).collect()
}

/// The content that has these characters with these marks, in the one shape it has in
/// a screenplay.
///
/// # Errors
///
/// None for characters that a text can hold; see [`Paragraph::new`].
pub(crate) fn content_of(leaves: Vec<(LeafMarks, Leaf)>) -> Result<Vec<Inline>> {
    let item = |(marks, leaf): (LeafMarks, Leaf)| {
        let of_mark = |(has, mark): (bool, Mark)| {
            has.then_some(Enclosing {
                wrapper: Wrapper::Mark(mark),
                node: 0,
            })
        };
        let marks = [
            (marks.strong, Mark::Strong),
            (marks.emphasis, Mark::Emphasis),
            (marks.underline, Mark::Underline),
        ];
        Item {
            marks: marks.into_iter().filter_map(of_mark).collect(),
            atom: match leaf {
                Leaf::Char(c) => Atom::Char(c),
                Leaf::Placeholder(id, reminder) => Atom::Placeholder { id, reminder },
                Leaf::Unknown(unknown) => Atom::Unknown(unknown),
            },
        }
    };
    let items = leaves.into_iter().map(item).collect();
    Ok(build_inlines(trimmed_and_nested(items), 0))
}

/// A paragraph of a screenplay in the shape a Fountain file gives back.
///
/// # Errors
///
/// [`Error::ProtectedContent`] for what a screenplay does not hold.
pub(crate) fn canonical_paragraph(paragraph: &Paragraph) -> Result<Paragraph> {
    Paragraph::new(paragraph.style(), content_of(leaves(paragraph.content())?)?)
}
