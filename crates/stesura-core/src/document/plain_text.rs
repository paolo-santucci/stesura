//! The words of a body for a reader outside the editor.
//!
//! The visible text of a body has one U+FFFC for every atomic place, which says
//! nothing outside the page. Here a scene break is three asterisks, and the marks
//! only the author should see are left out, or spelled out for the author.

use super::model::{Block, Body, Inline};

/// How a scene break reads in plain text.
const SCENE_BREAK: &str = "***";

/// Whether the reminders of the placeholders are part of the text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Reminders {
    /// As `[reminder]`, for a view the author reads.
    Shown,
    /// Not at all, for text that leaves Stesura (NOT-02).
    LeftOut,
}

/// The text of `body`, one line per paragraph and per verse line. Content this
/// build does not understand reads as its source.
pub(crate) fn plain_text(body: &Body, reminders: Reminders) -> String {
    let mut lines = Vec::new();
    for block in body.blocks() {
        match block {
            Block::Paragraph(paragraph) => lines.push(line(paragraph.content(), reminders)),
            Block::Verse(verse) => {
                lines.extend(verse.lines().iter().map(|words| line(words, reminders)));
            }
            Block::Litrpg(boxed) => lines.push(boxed.text().to_owned()),
            Block::SectionBreak(_) => lines.push(SCENE_BREAK.to_owned()),
            Block::Unknown(unknown) => lines.push(unknown.raw().trim_end().to_owned()),
        }
    }
    lines.join("\n")
}

fn line(content: &[Inline], reminders: Reminders) -> String {
    let mut text = String::new();
    for inline in content {
        match inline {
            Inline::Text(value) => text.push_str(value),
            Inline::Marked(_, children) | Inline::Span(_, children) => {
                text.push_str(&line(children, reminders));
            }
            Inline::Placeholder { reminder, .. } if reminders == Reminders::Shown => {
                text.push_str(&format!("[{reminder}]"));
            }
            Inline::Placeholder { .. } | Inline::Anchor(_) => {}
            // A number means nothing without its list: the words stand there instead.
            Inline::Footnote(words) if words.is_empty() => {}
            Inline::Footnote(words) => {
                text.push_str(&format!("[{}]", line(words, reminders)));
            }
            Inline::Unknown(unknown) => text.push_str(unknown.raw()),
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::model::PlaceholderId;
    use crate::markdown::parse_body;

    #[test]
    fn marks_of_the_author_are_spelled_out_or_left_out() {
        let id = PlaceholderId::new().uuid();
        let body = parse_body(&format!(
            "Una *lunga* attesa[il nome?]{{#p-{id} .placeholder}}.\n\n***\n\nPoi 🌱.\n"
        ));
        assert_eq!(
            plain_text(&body, Reminders::LeftOut),
            "Una lunga attesa.\n***\nPoi 🌱."
        );
        assert_eq!(
            plain_text(&body, Reminders::Shown),
            "Una lunga attesa[il nome?].\n***\nPoi 🌱."
        );
    }
}
