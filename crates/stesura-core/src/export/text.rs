//! The words alone, for any program (EXP-01): UTF-8, one line for each paragraph and
//! a blank line between two.

use super::printed::{contents, pages, Page, Piece, Run};
use super::publication::Publication;
use crate::page_kind::ChapterKind;

/// The plain text of `publication`. Italic, bold, underline and strikethrough have
/// no place in it; the footnotes stand after their page, by number.
pub(super) fn write(publication: &Publication) -> String {
    let pages = pages(publication);
    let mut sheets = Vec::new();
    if publication.has_title_page {
        let lines = [Some(&publication.title), publication.author.as_ref()];
        let lines: Vec<&str> = lines.into_iter().flatten().map(String::as_str).collect();
        sheets.push(lines.join("\n"));
    }
    sheets.extend(pages.iter().map(|page| sheet(page, &pages)));
    let mut text = sheets.join("\n\n\n");
    text.push('\n');
    text
}

fn sheet(page: &Page, pages: &[Page]) -> String {
    let mut blocks: Vec<String> = page.heading.bookmark.iter().cloned().collect();
    if page.kind == ChapterKind::Contents {
        let lines: Vec<String> = contents(pages)
            .iter()
            .map(|entry| {
                format!(
                    "{}{}",
                    if entry.is_nested { "    " } else { "" },
                    entry.text
                )
            })
            .collect();
        blocks.push(lines.join("\n"));
    }
    let mut notes = Vec::new();
    for piece in &page.pieces {
        blocks.push(match piece {
            Piece::Paragraph { runs, .. } => words(runs, &mut notes),
            Piece::Verse(lines) => {
                let lines: Vec<String> = lines.iter().map(|line| words(line, &mut notes)).collect();
                lines.join("\n")
            }
            Piece::SceneBreak => "* * *".to_owned(),
            Piece::GameBox(lines) | Piece::Kept(lines) => lines.join("\n"),
        });
    }
    if !notes.is_empty() {
        blocks.push(notes.join("\n"));
    }
    blocks.join("\n\n")
}

/// The words of `runs`, with `[1]` where a footnote stands; its own go to `notes`.
fn words(runs: &[Run], notes: &mut Vec<String>) -> String {
    let mut text = String::new();
    for run in runs {
        match run {
            Run::Text(own) | Run::Kept(own) => text.push_str(own),
            Run::Marked(_, children) => text.push_str(&words(children, notes)),
            Run::Footnote { number, words: own } => {
                text.push_str(&format!("[{number}]"));
                // A footnote holds no footnote.
                let own = words(own, &mut Vec::new());
                notes.push(format!("[{number}] {own}"));
            }
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use super::super::printed::tests::*;
    use super::*;

    #[test]
    fn the_book_is_its_words_in_order() {
        let expected = "Il ponte & l'\"acqua\"\nAnna <Rossi>\n\n\nA te.\n\n\nIndice\n\n\
            Prologo\nParte I – Il mare\n    Capitolo uno – A & B\n    Capitolo due\nEpilogo\n\n\n\
            Prologo\n\nPrima.\n\n\nParte I – Il mare\n\n\nCapitolo uno – A & B\n\n\
            Uno due tre e sotto via[1].\n\nDue < tre & *quattro*.\n\n* * *\n\nDopo.\n\nSenza rientro.\n\n\
            Al centro\n\nUn verso[2]\ne un altro\n\nHP   10\n\n<forza>\n\n> citato\n\n\
            [1] Una nota [1].\n[2] Due.\n\n\nCapitolo due\n\nFine[3].\n\n[3] Tre.\n\n\n\
            Epilogo\n\nPoi.\n";
        assert_eq!(write(&rich_book()), expected);
    }
}
