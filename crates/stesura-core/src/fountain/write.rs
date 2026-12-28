//! Writing the paragraphs of a screenplay as Fountain.

use super::inline::{self, Edges};
use super::line::{
    is_capitals, is_heading, is_parenthetical, is_transition, opens_title_page, title_key,
};
use super::note::{element_note, scene_note};
use super::parse::is_title_entry;
use crate::document::model::{Block, Body, Paragraph, ScriptElement};

/// Where the identities of the scenes and the placeholders are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Identities {
    /// Left out: another file has them, or nobody needs them.
    Apart,
    /// Written as notes that begin with a hash.
    InText,
}

/// The Fountain text of `body`, which ends with a line feed. [`super::parse`] reads it
/// as the same body, but for the identities that were left out.
#[must_use]
pub fn write(body: &Body, identities: Identities) -> String {
    let mut source = blocks_source(body.blocks(), identities);
    source.push('\n');
    source
}

fn blocks_source(blocks: &[Block], identities: Identities) -> String {
    let mut source = String::new();
    let mut title = TitlePage::default();
    let mut before = Before::Nothing;
    for (index, block) in blocks.iter().enumerate() {
        let entry = title.entry(block, blocks.get(index + 1), identities);
        if let Some(entry) = entry {
            if before != Before::Nothing {
                source.push('\n');
            }
            source.push_str(&entry);
            before = Before::Title;
            continue;
        }
        let (paragraph, element) = match block {
            Block::Paragraph(paragraph) => match paragraph.element() {
                Some(element) => (paragraph, element),
                None => (paragraph, ScriptElement::Action),
            },
            block => {
                if before != Before::Nothing {
                    source.push_str("\n\n");
                }
                if let Block::Unknown(unknown) = block {
                    source.push_str(unknown.raw());
                }
                before = Before::Kept;
                continue;
            }
        };
        let joins = matches!(before, Before::Element(before) if element.joins(before));
        let speaks = blocks.get(index + 1).is_some_and(says_something);
        source.push_str(match before {
            Before::Nothing => "",
            _ if joins => "\n",
            _ => "\n\n",
        });
        source.push_str(&line(paragraph, element, joins, speaks, identities));
        before = if element.is_speech() && !joins {
            // A speech with no name over it is a line of action to Fountain.
            Before::Kept
        } else {
            Before::Element(element)
        };
    }
    source
}

/// Whether the block is a line of a speech that is not blank.
fn says_something(block: &Block) -> bool {
    matches!(block, Block::Paragraph(paragraph)
        if paragraph.element().is_some_and(ScriptElement::is_speech)
            && !paragraph.content().is_empty())
}

/// What the last line that was written is.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Before {
    Nothing,
    Title,
    Element(ScriptElement),
    Kept,
}

/// The lines of the title page, which are together at the start of the text.
struct TitlePage {
    goes_on: bool,
    /// The entry the last line belongs to.
    last: Option<ScriptElement>,
}

impl Default for TitlePage {
    fn default() -> Self {
        Self {
            goes_on: true,
            last: None,
        }
    }
}

impl TitlePage {
    /// The source of `block` in the title page, or `None` when the page is over.
    fn entry(&mut self, block: &Block, next: Option<&Block>, ids: Identities) -> Option<String> {
        let element = block.element().filter(|element| element.is_title());
        let entry = match (block, element) {
            (Block::Unknown(unknown), _) if self.goes_on && is_title_entry(unknown.raw()) => {
                Some(unknown.raw().to_owned())
            }
            (Block::Paragraph(paragraph), Some(ScriptElement::Title(field))) if self.goes_on => {
                let value = inline::write(paragraph.content(), Edges::Trimmed, ids);
                let is_first = self.last != element;
                let has_more = next.and_then(Block::element) == element;
                Some(match (is_first, has_more) {
                    (true, false) if value.is_empty() => format!("{}:", title_key(field)),
                    (true, false) => format!("{}: {value}", title_key(field)),
                    (true, true) => format!("{}:\n\t{value}", title_key(field)),
                    (false, _) => format!("\t{value}"),
                })
            }
            _ => None,
        };
        self.goes_on = entry.is_some();
        self.last = element;
        entry
    }
}

/// The line of a paragraph. `joins` tells whether it follows the one before without a
/// blank line, and `speaks` whether a speech follows it.
fn line(
    paragraph: &Paragraph,
    element: ScriptElement,
    joins: bool,
    speaks: bool,
    identities: Identities,
) -> String {
    let edges = match element {
        ScriptElement::Action | ScriptElement::ActionLine => Edges::Kept,
        _ => Edges::Trimmed,
    };
    let text = inline::write(paragraph.content(), edges, identities);
    match element {
        ScriptElement::SceneHeading(mark) => {
            let heading = if is_heading(&text) {
                text
            } else {
                forced_heading(&text)
            };
            match scene_note(mark).filter(|_| identities == Identities::InText) {
                Some(note) => format!("{heading} {note}"),
                None => heading,
            }
        }
        ScriptElement::Action if text.is_empty() => text,
        ScriptElement::Action | ScriptElement::ActionLine | ScriptElement::Title(_) => {
            forced_action(text)
        }
        ScriptElement::Character => {
            let is_plain = speaks && is_capitals(&text) && !is_ambiguous(&text);
            if is_plain {
                text
            } else {
                format!("@{text}")
            }
        }
        ScriptElement::Parenthetical if joins && is_parenthetical(&text) => text,
        ScriptElement::Dialogue if joins && text.is_empty() => "  ".to_owned(),
        ScriptElement::Dialogue if joins && is_parenthetical(&text) => format!("\\{text}"),
        ScriptElement::Dialogue if joins => text,
        ScriptElement::Transition
            if is_transition(&text) && !is_marked(&text) && !is_heading(&text) =>
        {
            text
        }
        ScriptElement::Transition => match text.strip_suffix('<') {
            Some(start) => format!("> {start}\\<"),
            None if text.is_empty() => ">".to_owned(),
            None => format!("> {text}"),
        },
        ScriptElement::Centered => format!("> {text} <"),
        ScriptElement::PageBreak => "===".to_owned(),
        ScriptElement::Shot | ScriptElement::Parenthetical | ScriptElement::Dialogue => {
            let note = element_note(element).unwrap_or_default();
            if text.is_empty() {
                note
            } else {
                format!("{} {note}", forced_if(is_misread(&text), text))
            }
        }
    }
}

fn forced_heading(text: &str) -> String {
    if text.starts_with('.') {
        format!(".\\{text}")
    } else {
        format!(".{text}")
    }
}

/// The text of a line of action, with the mark that says it when the shape says
/// something else, here or in another application.
fn forced_action(text: String) -> String {
    forced_if(is_misread(&text) || is_capitals(&text), text)
}

fn forced_if(is_forced: bool, text: String) -> String {
    if is_forced {
        format!("!{text}")
    } else {
        text
    }
}

/// Whether a line of action with this text is blank or has another meaning.
fn is_misread(text: &str) -> bool {
    text.trim().is_empty() || is_ambiguous(text.trim())
}

/// Whether a line with this text could be read as something that is not what its
/// words say.
fn is_ambiguous(text: &str) -> bool {
    is_marked(text) || is_heading(text) || is_transition(text) || opens_title_page(text)
}

/// Whether the line begins with a character that has a meaning there.
fn is_marked(text: &str) -> bool {
    text.starts_with(['.', '!', '@', '>', '#', '=', '~']) || text.starts_with("/*")
}
