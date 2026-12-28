//! The page of a screenplay (SCR-01): which character is in which cell of it.
//!
//! The core gives each line its page, its row and its column, and the PDF has the same.
//! This file tells it what the screen shows and the file does not, such as the words on
//! a placeholder, and turns its rows into what the pages of the module are made of.

use stesura_core::layout::PlacedLine;
use stesura_core::manuscript::ScriptElement;
use stesura_core::page_style::ScriptStyle;
use stesura_core::screenplay::layout::{ScriptPages, ScriptParagraph, ScriptRow};

use super::display::{shown_columns, Paragraph, Setting};

/// A character that takes no column.
const NOTHING: char = '\u{2060}';

/// The pages of the screenplay `paragraphs`.
pub(super) fn lay_out(paragraphs: &[Paragraph], style: ScriptStyle) -> ScriptPages {
    let own: Vec<ScriptParagraph> = paragraphs.iter().map(typed).collect();
    ScriptPages::new(&own, style)
}

/// `paragraph` as the core lays it out: what stands for one character of the text and
/// is wider than one says so.
fn typed(paragraph: &Paragraph) -> ScriptParagraph {
    let element = match paragraph.setting {
        Setting::Script(element) => element,
        _ => ScriptElement::Action,
    };
    let is_hidden = |at: &usize| paragraph.hidden.contains(at);
    let shown = paragraph.text.chars().enumerate();
    let text: String = shown
        .map(|(at, c)| if is_hidden(&at) { NOTHING } else { c })
        .collect();
    let mut wider = Vec::new();
    for at in 0..paragraph.text.chars().count() {
        if let Some(columns) = shown_columns(paragraph, at) {
            wider.push((at, columns.saturating_sub(1)));
        }
        let composed = paragraph.preedit.iter().filter(|own| own.at == at);
        wider.extend(composed.map(|own| (at, own.text.chars().count())));
    }
    let end = text.chars().count();
    let composed = paragraph.preedit.iter().filter(|own| own.at == end);
    wider.extend(composed.map(|own| (end, own.text.chars().count())));
    ScriptParagraph {
        element,
        text,
        wider,
    }
}

/// The rows of paragraph `index` among `rows`, which are in the order of the text.
pub(super) fn rows_of(rows: &[ScriptRow], index: usize) -> &[ScriptRow] {
    let start = rows.partition_point(|row| row.paragraph < index);
    let end = rows.partition_point(|row| row.paragraph <= index);
    &rows[start..end]
}

/// `row` as a line of the chapter, `height` high. Its paragraph starts at the character
/// `start` and has `len` of them; the last line has the line break too.
pub(super) fn placed(row: &ScriptRow, start: usize, len: usize, height: i32) -> PlacedLine {
    let is_last = row.source.end == len;
    PlacedLine {
        source: start + row.source.start..start + row.source.end + usize::from(is_last),
        page: row.page,
        y: i32::try_from(row.row).unwrap_or(0) * height,
        height,
        room: height,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::paged::display::Preedit;

    #[test]
    fn what_the_screen_shows_takes_its_columns() {
        let mut paragraph = Paragraph::plain("a b", Setting::Script(ScriptElement::Action));
        paragraph.hidden.push(1);
        paragraph.preedit = Some(Preedit {
            at: 3,
            text: "xy".to_owned(),
            cursor: 2,
        });
        let own = typed(&paragraph);
        assert_eq!(own.text, "a\u{2060}b");
        assert_eq!(own.wider, [(3, 2)]);
    }

    #[test]
    fn a_line_of_a_paragraph_that_ends_it_has_the_line_break() {
        let row = |source, row| ScriptRow {
            paragraph: 0,
            source,
            page: 1,
            row,
            column: 0,
        };
        assert_eq!(placed(&row(0..4, 2), 10, 9, 5).source, 10..14);
        let last = placed(&row(4..9, 3), 10, 9, 5);
        assert_eq!((last.source, last.y), (14..20, 15));
    }
}
