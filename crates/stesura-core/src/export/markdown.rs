//! The text as Markdown, in the spelling of the files of a book (EXP-01).
//!
//! The spelling is that of Pandoc, as in `docs/FILE-FORMAT.md`: footnotes, verse,
//! boxes and aligned paragraphs come back whole when the file is read by it or by
//! Stesura. The marks only an author sees are gone.

use super::printed::{contents, pages, Page, Piece, Run};
use super::publication::Publication;
use crate::document::model::{Inline, UnknownInline};
use crate::markdown::{escape_line, inline_source};
use crate::page_kind::ChapterKind;

/// The Markdown of `publication`.
pub(super) fn write(publication: &Publication) -> String {
    let pages = pages(publication);
    let mut blocks = Vec::new();
    if publication.has_title_page {
        blocks.push(heading(1, &publication.title));
        blocks.extend(publication.author.as_deref().map(escape_line));
    }
    let top = if publication.has_title_page { 2 } else { 1 };
    for page in &pages {
        if let Some(text) = &page.heading.bookmark {
            blocks.push(heading(top + usize::from(page.is_in_part), text));
        }
        if page.kind == ChapterKind::Contents {
            blocks.extend(list(&pages));
        }
        blocks.extend(page.pieces.iter().map(piece));
    }
    let mut text = blocks.join("\n\n");
    text.push('\n');
    text
}

/// The Contents as a list; `None` when nothing is in them.
fn list(pages: &[Page]) -> Option<String> {
    let lines: Vec<String> = contents(pages)
        .iter()
        .map(|entry| {
            let indent = if entry.is_nested { "    " } else { "" };
            format!("{indent}- {}", escape_line(entry.text))
        })
        .collect();
    (!lines.is_empty()).then(|| lines.join("\n"))
}

/// A heading of `level`. Pandoc takes hashes at the end of the line for its closing
/// ones, and a brace for attributes.
fn heading(level: usize, text: &str) -> String {
    let mut text = escape_line(text).replace('{', "\\{");
    if text.ends_with('#') {
        text.pop();
        text.push_str("\\#");
    }
    format!("{} {text}", "#".repeat(level))
}

fn piece(piece: &Piece) -> String {
    match piece {
        // The first line of a paragraph and its indent are a matter of the page.
        Piece::Paragraph {
            alignment,
            has_own_alignment,
            runs,
            ..
        } => {
            let alignment = alignment.filter(|_| *has_own_alignment);
            let text = inline_source(&inlines(runs));
            alignment.map_or(text.clone(), |alignment| {
                format!("[{text}]{{.{}}}", alignment.word())
            })
        }
        Piece::Verse(lines) => {
            let lines: Vec<String> = lines
                .iter()
                .map(|line| format!("| {}", inline_source(&inlines(line))))
                .collect();
            lines.join("\n")
        }
        Piece::SceneBreak => "***".to_owned(),
        Piece::GameBox(lines) => {
            // Longer than any row of backticks that starts a line of the box.
            let longest = lines
                .iter()
                .map(|line| line.len() - line.trim_start_matches('`').len());
            let fence = "`".repeat(longest.max().unwrap_or(0).max(2) + 1);
            format!("{fence} litrpg\n{}\n{fence}", lines.join("\n"))
        }
        Piece::Kept(lines) => lines.join("\n"),
    }
}

/// `runs` as the codec takes them.
fn inlines(runs: &[Run]) -> Vec<Inline> {
    runs.iter()
        .map(|run| match run {
            Run::Text(text) => Inline::Text(text.clone()),
            Run::Marked(mark, children) => Inline::Marked(*mark, inlines(children)),
            Run::Kept(source) => Inline::Unknown(UnknownInline::new(source.clone())),
            Run::Footnote { words, .. } => Inline::Footnote(inlines(words)),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::super::printed::tests::{heading as heading_of, publication, rich_book};
    use super::*;

    #[test]
    fn the_book_is_written_as_its_files_are() {
        let expected = "# Il ponte & l'\"acqua\"\n\nAnna \\<Rossi>\n\nA *te*.\n\n## Indice\n\n\
            - Prologo\n- Parte I – Il mare\n    - Capitolo uno – A & B\n    - Capitolo due\n- Epilogo\n\n\
            ## Prologo\n\nPrima.\n\n## Parte I – Il mare\n\n### Capitolo uno – A & B\n\n\
            Uno *due **tre*** e [sotto]{.underline} ~~via~~^[Una *nota* \\[1\\].].\n\n\
            Due < tre & \\*quattro\\*.\n\n***\n\nDopo.\n\nSenza rientro.\n\n[Al centro]{.center}\n\n\
            | Un verso^[Due.]\n| e un altro\n\n``` litrpg\nHP   10\n\n<forza>\n```\n\n> citato\n\n\
            ### Capitolo due\n\nFine^[Tre.].\n\n## Epilogo\n\nPoi.\n";
        assert_eq!(write(&rich_book()), expected);
    }

    #[test]
    fn what_stesura_does_not_understand_stays_source() {
        let book = publication(&[(
            ChapterKind::Chapter,
            heading_of(None, None),
            "Vedi [qui](https://a.it).\n",
        )]);
        assert!(write(&book).ends_with("\n\nVedi [qui](https://a.it).\n"));
    }

    #[test]
    fn a_heading_ends_where_its_text_does() {
        assert_eq!(heading(2, "In C #"), "## In C \\#");
        assert_eq!(heading(1, "A {b}"), "# A \\{b}");
        assert_eq!(heading(1, "1984"), "# 1984");
    }
}
