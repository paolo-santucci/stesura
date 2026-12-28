//! The notes that say something to this reader: what a line is, and which scene a
//! heading opens. Another application hides them, as it hides every note.

use super::inline::{ends_escaped, trimmed};
use crate::document::model::{ScriptElement, SectionId, SectionMark};
use uuid::Uuid;

/// The first word of the note that says what the line is.
pub(super) const ELEMENT: &str = "element";
/// The character that follows the brackets of an identity.
pub(super) const IDENTITY: char = '#';

/// The elements Fountain has no line for, with the word for each in the note.
const NOTED: [(&str, ScriptElement); 3] = [
    ("shot", ScriptElement::Shot),
    ("dialogue", ScriptElement::Dialogue),
    ("parenthetical", ScriptElement::Parenthetical),
];

/// The note at the end of a line of `element`, which Fountain has no line for.
pub(super) fn element_note(element: ScriptElement) -> Option<String> {
    let noted = NOTED.iter().find(|(_, noted)| *noted == element)?;
    Some(format!("[[{ELEMENT}: {}]]", noted.0))
}

/// The element the note at the end of the line says, and the text before it.
pub(super) fn note_element(line: &str) -> Option<(ScriptElement, &str)> {
    let line = line.trim_end();
    let (text, note) = line.strip_suffix("]]")?.rsplit_once("[[")?;
    let name = note.strip_prefix(ELEMENT)?.strip_prefix(':')?.trim();
    let noted = NOTED.iter().find(|(word, _)| *word == name)?;
    if ends_escaped(text) {
        return None;
    }
    let text = text.strip_prefix('!').unwrap_or(text);
    Some((noted.1, trimmed(text)))
}

/// The note that holds the identity of a scene.
pub(super) fn scene_note(mark: SectionMark) -> Option<String> {
    match mark {
        SectionMark::Unmarked => None,
        SectionMark::Marked(id) => Some(format!("[[{IDENTITY}{}]]", id.uuid())),
    }
}

/// The element of a heading and its text without the identity at its end.
pub(super) fn scene_heading(text: &str) -> (ScriptElement, &str) {
    let marked = text
        .strip_suffix("]]")
        .and_then(|text| text.rsplit_once("[["))
        .filter(|(text, _)| !ends_escaped(text))
        .and_then(|(text, note)| Some((text, Uuid::try_parse(note.strip_prefix(IDENTITY)?).ok()?)));
    match marked {
        Some((text, id)) => {
            let mark = SectionMark::Marked(SectionId::from_uuid(id));
            (ScriptElement::SceneHeading(mark), trimmed(text))
        }
        None => (ScriptElement::SceneHeading(SectionMark::Unmarked), text),
    }
}
