//! The identities of a screenplay that its Fountain text does not hold: `script.toml`
//! (FILE-FORMAT.md).
//!
//! The text can be changed by another application, which knows nothing of this file. So
//! each identity is written with the words it belongs to, in the order of the text, and
//! is given back to the same words: first where the order agrees, then wherever they
//! are. An identity whose words are gone is left out, and the scene gets a new one at the
//! next save.

use crate::document::model::{
    Block, Body, Inline, LineEnding, Paragraph, ParagraphStyle, PlaceholderId, ScriptElement,
    SectionId, SectionMark,
};
use crate::{Error, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use uuid::Uuid;

const SCHEMA_VERSION: u32 = 1;

/// The file as it is written.
#[derive(Debug, Default, PartialEq, Serialize, Deserialize)]
struct Index {
    schema_version: u32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    scenes: Vec<Entry>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    placeholders: Vec<Entry>,
}

/// An identity and the words it belongs to: a scene heading or a reminder.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Entry {
    id: Uuid,
    text: String,
}

/// The source of the file for `body`.
///
/// # Errors
/// [`Error::Serialization`] when the text cannot be written as TOML.
pub(crate) fn source(body: &Body) -> Result<String> {
    let mut index = Index {
        schema_version: SCHEMA_VERSION,
        ..Index::default()
    };
    for block in body.blocks() {
        let Block::Paragraph(paragraph) = block else {
            continue;
        };
        if let Some(SectionMark::Marked(id)) = block.opens() {
            index.scenes.push(Entry {
                id: id.uuid(),
                text: heading(paragraph),
            });
        }
        placeholders(paragraph.content(), &mut index.placeholders);
    }
    toml::to_string_pretty(&index).map_err(|_| Error::Serialization)
}

/// The words of a heading as the file holds them.
fn heading(paragraph: &Paragraph) -> String {
    let mut words = String::new();
    collect_text(paragraph.content(), &mut words);
    words
}

fn collect_text(content: &[Inline], words: &mut String) {
    for inline in content {
        match inline {
            Inline::Text(text) => words.push_str(text),
            Inline::Marked(_, children) | Inline::Span(_, children) => {
                collect_text(children, words);
            }
            _ => {}
        }
    }
}

fn placeholders(content: &[Inline], found: &mut Vec<Entry>) {
    for inline in content {
        match inline {
            Inline::Placeholder { id, reminder } => found.push(Entry {
                id: id.uuid(),
                text: reminder.to_string(),
            }),
            Inline::Marked(_, children) | Inline::Span(_, children) => {
                placeholders(children, found);
            }
            _ => {}
        }
    }
}

/// `body`, as its Fountain text gives it, with the identities that `source` holds.
/// `None` when `source` is no such file: the body then stays as it is.
pub(crate) fn applied(body: &Body, source: &str) -> Option<Body> {
    let index: Index = toml::from_str(source).ok()?;
    if index.schema_version != SCHEMA_VERSION {
        return None;
    }
    let (mut headings, mut reminders) = (Vec::new(), Vec::new());
    for block in body.blocks() {
        if let Block::Paragraph(paragraph) = block {
            if block.opens().is_some() {
                headings.push(heading(paragraph));
            }
            placeholders(paragraph.content(), &mut reminders);
        }
    }
    let reminders: Vec<String> = reminders.into_iter().map(|entry| entry.text).collect();
    let mut scenes = matched(&index.scenes, &headings).into_iter();
    let mut ids = matched(&index.placeholders, &reminders).into_iter();
    let identified = |block: &Block| {
        let Block::Paragraph(paragraph) = block else {
            return Some(block.clone());
        };
        let style = match paragraph.element() {
            Some(ScriptElement::SceneHeading(mark)) => {
                let id = scenes.next().flatten().map(SectionId::from_uuid);
                let mark = id.map_or(mark, SectionMark::Marked);
                ParagraphStyle::Script(ScriptElement::SceneHeading(mark))
            }
            _ => paragraph.style(),
        };
        let content = with_ids(paragraph.content(), &mut ids);
        Paragraph::new(style, content).ok().map(Block::Paragraph)
    };
    let blocks = body
        .blocks()
        .iter()
        .map(identified)
        .collect::<Option<_>>()?;
    // A file edited by hand can give one identity twice.
    Body::new(SectionMark::Unmarked, blocks, LineEnding::Newline).ok()
}

/// `content` with the next of `ids` for each placeholder; one that has none keeps its own.
fn with_ids(content: &[Inline], ids: &mut impl Iterator<Item = Option<Uuid>>) -> Vec<Inline> {
    let mut identified = Vec::with_capacity(content.len());
    for inline in content {
        identified.push(match inline {
            Inline::Placeholder { id, reminder } => Inline::Placeholder {
                id: ids.next().flatten().map_or(*id, PlaceholderId::from_uuid),
                reminder: reminder.clone(),
            },
            Inline::Marked(mark, children) => Inline::Marked(*mark, with_ids(children, ids)),
            Inline::Span(attributes, children) => {
                Inline::Span(attributes.clone(), with_ids(children, ids))
            }
            other => other.clone(),
        });
    }
    identified
}

/// The identity for each of `texts`, each at most once.
///
/// The entries that agree with the texts from the start and from the end are given in
/// order. Of those between, a text gets the first entry with the same words; and when as
/// many entries as texts are left, one of each, they are the same thing with other words.
fn matched(entries: &[Entry], texts: &[String]) -> Vec<Option<Uuid>> {
    let same = |(entry, text): &(&Entry, &String)| entry.text == **text;
    let before = entries.iter().zip(texts).take_while(same).count();
    let after = entries[before..]
        .iter()
        .rev()
        .zip(texts[before..].iter().rev())
        .take_while(same)
        .count();
    let between = &entries[before..entries.len() - after];
    let changed = before..texts.len() - after;
    let mut by_text: HashMap<&str, Vec<usize>> = HashMap::new();
    // From the last to the first, so that the first is on top.
    for (index, entry) in between.iter().enumerate().rev() {
        by_text.entry(&entry.text).or_default().push(index);
    }
    let mut taken = vec![false; between.len()];
    let mut middle: Vec<Option<usize>> = Vec::with_capacity(changed.len());
    for text in &texts[changed.clone()] {
        let index = by_text.get_mut(text.as_str()).and_then(Vec::pop);
        if let Some(index) = index {
            taken[index] = true;
        }
        middle.push(index);
    }
    let left: Vec<usize> = (0..between.len()).filter(|index| !taken[*index]).collect();
    let mut missing = middle.iter_mut().filter(|index| index.is_none());
    if let ([only], Some(text), None) = (left.as_slice(), missing.next(), missing.next()) {
        *text = Some(*only);
    }
    let ids = |entries: &[Entry]| {
        entries
            .iter()
            .map(|entry| Some(entry.id))
            .collect::<Vec<_>>()
    };
    let mut matched = ids(&entries[..before]);
    matched.extend(middle.into_iter().map(|index| Some(between[index?].id)));
    matched.extend(ids(&entries[entries.len() - after..]));
    matched
}
