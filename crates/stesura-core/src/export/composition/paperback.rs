//! The two files of a paperback as Typst source: the inside pages, set by the same
//! template as every other book, and the cover (EXP-05, EXP-06).

use super::super::paperback::{has_spine_words, spine, BackPage, Paperback, BLEED};
use super::{language_arguments, literal, Composition, TEMPLATE};
use crate::page_kind::ChapterKind;
use crate::page_style::DropCap;

const COVER: &str = include_str!("cover.typ");
const COVER_PICTURE: &str = "front.png";
const MM_PER_INCH: f64 = 25.4;

impl Composition {
    /// The inside pages of `book` with `inside` inches of margin at the spine.
    pub(in crate::export) fn paperback(book: &Paperback, inside: f64) -> Self {
        let publication = &book.publication;
        let (width, height) = book.trim.inches();
        let mut composition = Self::from_source(format!(
            "#let paperback = (inside: {inside}in, author: {})\n{TEMPLATE}",
            optional(publication.author.as_deref()),
        ));
        // German writes every noun with a capital letter.
        composition.keeps_names = !publication.language.starts_with("de");
        composition.open_book(publication, (width * MM_PER_INCH, height * MM_PER_INCH), "");
        composition.copyright_page(book);
        let pages = publication.manuscript.chapters();
        let story_end = pages
            .iter()
            .rposition(|page| page.kind().tells_story())
            .map_or(0, |last| last + 1);
        // The words of the book's own copyright page are on the one just written.
        let is_set = |kind| kind != ChapterKind::Copyright;
        composition.pages(publication, true, |index, kind| {
            index < story_end && is_set(kind)
        });
        composition.back_page(book.after_story.as_ref());
        composition.pages(publication, true, |index, kind| {
            index >= story_end && is_set(kind)
        });
        composition.back_page(book.last.as_ref());
        composition
    }

    /// The cover of `book` when its inside has `pages`.
    pub(in crate::export) fn paperback_cover(book: &Paperback, pages: usize) -> Self {
        let publication = &book.publication;
        let (width, height) = book.trim.inches();
        let [red, green, blue] = book.cover.ground;
        let mut composition = Self::from_source(COVER.to_owned());
        composition.source.push_str(&format!(
            "\n#cover(title: {}, author: {}, font: {}{}, width: {width}in, height: {height}in, \
             spine: {}in, bleed: {BLEED}in, ground: rgb({red}, {green}, {blue}), ink: {}, \
             has-spine-words: {}, picture: {})\n",
            literal(&publication.title),
            optional(publication.author.as_deref()),
            literal(publication.settings.body_font.family()),
            language_arguments(&publication.language),
            spine(pages, book.paper),
            ink(book.cover.ground),
            has_spine_words(pages),
            literal(COVER_PICTURE),
        ));
        composition
            .pictures
            .push((COVER_PICTURE, book.cover.picture.clone()));
        composition
    }

    /// The back of the title page: what the author wrote on the copyright page of the
    /// book, then the lines of `book`. The page is there without either, so that the
    /// first page after it is on the right.
    fn copyright_page(&mut self, book: &Paperback) {
        let lines: Vec<String> = book.copyright.iter().map(|line| literal(line)).collect();
        self.source
            .push_str(&format!("\n#copyright-page({})[\n", lines.join(", ")));
        let manuscript = &book.publication.manuscript;
        for page in manuscript.chapters() {
            if page.kind() == ChapterKind::Copyright {
                self.body(page, manuscript.alignment(), DropCap::Off);
            }
        }
        self.source.push_str("]\n");
    }

    fn back_page(&mut self, page: Option<&BackPage>) {
        let Some(BackPage { title, lines }) = page else {
            return;
        };
        let lines: String = lines
            .iter()
            .map(|line| format!(", {}", literal(line)))
            .collect();
        self.source.push_str(&format!(
            "\n#back-page({}{lines})\n",
            optional(title.as_deref())
        ));
    }
}

/// `text` as an argument, or `none`.
fn optional(text: Option<&str>) -> String {
    text.map_or_else(|| "none".to_owned(), literal)
}

/// The colour of words on `ground`: the one of black and white that stands out more.
fn ink([red, green, blue]: [u8; 3]) -> &'static str {
    let light = 299 * u32::from(red) + 587 * u32::from(green) + 114 * u32::from(blue);
    if light > 128_000 {
        "black"
    } else {
        "white"
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::paperback::tests::paperback;
    use super::super::super::printed::tests::{heading, publication, rich_book};
    use super::*;

    /// The calls after the template, one for each page.
    fn calls(composition: &Composition) -> Vec<&str> {
        let (_, book) = composition.source().split_once("#show: book.with").unwrap();
        let starts = [
            "#front",
            "#part",
            "#chapter",
            "#copyright-page",
            "#back-page",
        ];
        book.lines()
            .filter(|line| starts.iter().any(|start| line.starts_with(start)))
            .collect()
    }

    #[test]
    fn the_review_stands_after_the_story_and_the_other_books_at_the_end() {
        let mut publication = publication(&[
            (ChapterKind::Copyright, heading(None, None), "Mio.\n"),
            (ChapterKind::Chapter, heading(Some("Uno"), None), "Testo.\n"),
            (
                ChapterKind::Acknowledgments,
                heading(None, Some("Grazie")),
                "A te.\n",
            ),
        ]);
        publication.author = None;
        let mut book = paperback(publication);
        let page = |title: Option<&str>, line: &str| {
            Some(BackPage {
                title: title.map(str::to_owned),
                lines: vec![line.to_owned()],
            })
        };
        book.after_story = page(None, "Scrivi due righe.");
        book.last = page(Some("Altri libri"), "Il faro");
        let composition = Composition::paperback(&book, 0.625);
        assert_eq!(
            calls(&composition),
            [
                "#copyright-page(\"ISBN 9788800000007\")[",
                "#chapter(\"Uno\", \"Uno\", none, starts: true)",
                "#back-page(none, \"Scrivi due righe.\")",
                "#chapter(\"Grazie\", none, \"Grazie\")",
                "#back-page(\"Altri libri\", \"Il faro\")",
            ]
        );
        assert!(composition
            .source()
            .starts_with("#let paperback = (inside: 0.625in, author: none)\n"));
        assert_eq!(composition.source().matches("Mio").count(), 1);
    }

    #[test]
    fn a_story_with_no_page_before_it_starts_the_count_too() {
        let book = paperback(publication(&[(
            ChapterKind::Chapter,
            heading(Some("Uno"), None),
            "Testo.\n",
        )]));
        let composition = Composition::paperback(&book, 0.625);
        assert_eq!(
            calls(&composition)[1],
            "#chapter(\"Uno\", \"Uno\", none, starts: true)"
        );
    }

    #[test]
    fn the_cover_has_words_on_the_spine_only_where_they_fit() {
        let book = paperback(rich_book());
        let has = |pages| {
            Composition::paperback_cover(&book, pages)
                .source()
                .contains("has-spine-words: true")
        };
        assert_eq!((has(60), has(100)), (false, true));
    }

    #[test]
    fn the_words_stand_out_from_the_colour_of_the_spine() {
        assert_eq!(
            (ink([250, 240, 200]), ink([10, 20, 90])),
            ("black", "white")
        );
    }
}
