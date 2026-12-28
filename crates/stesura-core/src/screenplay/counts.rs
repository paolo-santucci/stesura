//! How long a screenplay and its scenes are (GOA-04).
//!
//! A page of a screenplay plays for about a minute, and a scene is measured in
//! eighths of a page.

use std::fmt;

use super::layout::{ScriptPages, ScriptParagraph, ScriptRow, PAGE_LINES};
use crate::document::model::{Block, Body, Inline};
use crate::page_style::ScriptStyle;

/// Eighths of a page.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Eighths(pub usize);

impl fmt::Display for Eighths {
    /// Whole pages and what is left: `1 2/8`, `4/8`, `2`.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match (self.0 / 8, self.0 % 8) {
            (0, rest) => write!(formatter, "{rest}/8"),
            (whole, 0) => write!(formatter, "{whole}"),
            (whole, rest) => write!(formatter, "{whole} {rest}/8"),
        }
    }
}

/// How long a scene is and where it begins.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SceneLength {
    /// The number of the page of its heading.
    pub page: usize,
    pub length: Eighths,
}

/// The counts of a screenplay.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ScriptCounts {
    /// The pages, without the title page. A page is a minute too.
    pub pages: usize,
    /// The scenes, in reading order.
    pub scenes: Vec<SceneLength>,
}

impl ScriptCounts {
    /// The counts of the screenplay `body`, set in `style`.
    #[must_use]
    pub fn of(body: &Body, style: ScriptStyle) -> Self {
        let paragraphs = paragraphs_of(body);
        let pages = ScriptPages::new(&paragraphs, style);
        let headings: Vec<&ScriptRow> = (0..paragraphs.len())
            .filter(|index| paragraphs[*index].element.is_heading())
            .filter_map(|index| pages.first_row(index))
            .collect();
        let line = |row: &ScriptRow| row.page * PAGE_LINES + row.row;
        let end = pages.rows().last().map_or(0, |row| line(row) + 1);
        let next = headings.iter().skip(1).map(|row| line(row));
        let scenes = headings.iter().zip(next.chain([end])).map(|(own, next)| {
            let eighths = ((next - line(own)) * 8 + PAGE_LINES / 2) / PAGE_LINES;
            SceneLength {
                page: pages.number_of(own.page).unwrap_or(1),
                length: Eighths(eighths.max(1)),
            }
        });
        Self {
            pages: pages.page_count(),
            scenes: scenes.collect(),
        }
    }
}

/// The paragraphs of the screenplay `body` as they are printed: without placeholders,
/// and without what the Fountain file keeps but no page shows.
#[must_use]
pub fn paragraphs_of(body: &Body) -> Vec<ScriptParagraph> {
    let paragraph = |block: &Block| {
        let Block::Paragraph(paragraph) = block else {
            return None;
        };
        let mut text = String::new();
        printed(paragraph.content(), &mut text);
        Some(ScriptParagraph::new(paragraph.element()?, text))
    };
    body.blocks().iter().filter_map(paragraph).collect()
}

/// Adds the words of `content` that are printed to `text`.
fn printed(content: &[Inline], text: &mut String) {
    for inline in content {
        match inline {
            Inline::Text(own) => text.push_str(own),
            Inline::Marked(_, children) | Inline::Span(_, children) => printed(children, text),
            Inline::Placeholder { .. }
            | Inline::Anchor(_)
            | Inline::Footnote(_)
            | Inline::Unknown(_) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fountain;

    fn counts(source: &str) -> ScriptCounts {
        ScriptCounts::of(&fountain::parse(source), ScriptStyle::default())
    }

    #[test]
    fn a_length_is_written_in_pages_and_eighths() {
        let written = [1, 4, 8, 10, 23].map(|eighths| Eighths(eighths).to_string());
        assert_eq!(written, ["1/8", "4/8", "1", "1 2/8", "2 7/8"]);
    }

    #[test]
    fn a_scene_is_as_long_as_the_way_to_the_next() {
        // 27 lines, half a page: the heading, 11 paragraphs and the space of each, and
        // the space before the next heading.
        let half = "Lights.\n\n".repeat(11);
        let source = format!(
            "Title: A\n\nINT. A - DAY\n\n{half}Lights.\nMore.\n\nEXT. B - DAY\n\n{half}\nEXT. C - DAY\n"
        );
        let counts = counts(&source);
        assert_eq!(counts.pages, 1);
        let lengths: Vec<_> = counts.scenes.iter().map(|s| s.length.to_string()).collect();
        assert_eq!(lengths, ["4/8", "4/8", "1/8"]);
        assert!(counts.scenes.iter().all(|scene| scene.page == 1));
    }

    #[test]
    fn an_empty_screenplay_has_one_page_and_no_scene() {
        let counts = counts("");
        assert_eq!((counts.pages, counts.scenes.len()), (1, 0));
    }

    #[test]
    fn remarks_and_placeholders_take_no_line() {
        let long = "word ".repeat(200);
        let plain = counts("INT. A - DAY\n\nHe waits.\n");
        let kept = counts(&format!(
            "INT. A - DAY\n\n= {long}\n\nHe [[{long}]]waits.\n\n/* {long} */\n"
        ));
        assert_eq!(plain, kept);
    }
}
