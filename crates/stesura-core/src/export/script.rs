//! A screenplay as a PDF, a Fountain file and a Final Draft file (SCR-06).

use std::ops::Range;

use super::composition::{literal, typst_language, Composition};
use super::process::{publish, CancelFlag, ExportError};
use super::{fdx, Destination};
use crate::document::model::Body;
use crate::fountain;
use crate::page_style::ScriptStyle;
use crate::screenplay::layout::{
    ScriptPages, ScriptParagraph, LEFT_COLUMNS, NUMBER_LINE, PAGE_COLUMNS, TOP_LINES,
};
use crate::screenplay::printed::{printed, runs, LeafMarks, PrintedParagraph};

/// The functions the generated source calls.
const TEMPLATE: &str = include_str!("script.typ");

/// A screenplay ready to leave the book.
#[derive(Clone, Debug)]
pub struct ScriptPublication {
    /// The title and the name in the properties of the file. The title page is a part
    /// of the screenplay.
    pub title: String,
    pub author: Option<String>,
    /// A language tag such as `it-IT`.
    pub language: String,
    pub body: Body,
    pub style: ScriptStyle,
}

/// A screenplay format that needs no compiler.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScriptFormat {
    Fountain,
    FinalDraft,
}

impl ScriptFormat {
    /// Every format, in the order the author sees them.
    pub const ALL: [Self; 2] = [Self::Fountain, Self::FinalDraft];

    /// The ending of a file name, without its dot.
    #[must_use]
    pub fn extension(self) -> &'static str {
        match self {
            Self::Fountain => "fountain",
            Self::FinalDraft => "fdx",
        }
    }

    /// The type of the file, for a file chooser.
    #[must_use]
    pub fn media_type(self) -> &'static str {
        match self {
            Self::Fountain => "text/plain",
            Self::FinalDraft => "application/xml",
        }
    }

    /// Writes `script` to `destination` and returns the size in bytes. Blocks until the
    /// file is durable.
    ///
    /// # Errors
    /// [`ExportError::Cancelled`], [`ExportError::DestinationExists`] and
    /// [`ExportError::Destination`]; the destination is then as it was.
    pub fn export(
        self,
        script: &ScriptPublication,
        destination: &Destination,
        cancel: &CancelFlag,
    ) -> Result<usize, ExportError> {
        let text = match self {
            Self::Fountain => fountain::published(&script.body),
            Self::FinalDraft => fdx::write(&script.body),
        };
        publish(text.as_bytes(), destination, cancel)?;
        Ok(text.len())
    }
}

impl Composition {
    /// Composes the pages of `script`: the lines of
    /// [`ScriptPages`], each at its place.
    #[must_use]
    pub fn of_script(script: &ScriptPublication) -> Self {
        let paragraphs = printed(&script.body);
        let texts: Vec<ScriptParagraph> = paragraphs
            .iter()
            .map(|own| ScriptParagraph::new(own.element, own.text()))
            .collect();
        let pages = ScriptPages::new(&texts, script.style);
        let mut source = format!(
            "{TEMPLATE}\n#show: script.with(title: {}, author: {}",
            literal(&script.title),
            optional(script.author.as_deref()),
        );
        if let Some((lang, region)) = typst_language(&script.language) {
            source.push_str(&format!(
                ", lang: {}, region: {}",
                literal(&lang),
                optional(region.as_deref()),
            ));
        }
        source.push_str(")\n");
        let (mut rows, mut remarks) = (
            pages.rows().iter().peekable(),
            pages.remarks().iter().peekable(),
        );
        for page in 0..pages.sheet_count() {
            if page > 0 {
                source.push_str("#pagebreak()\n");
            }
            // The first page of a screenplay has no number.
            if let Some(number) = pages.number_of(page).filter(|number| *number > 1) {
                let number = format!("{number}.");
                let column = LEFT_COLUMNS + PAGE_COLUMNS - number.len();
                source.push_str(&row(column, NUMBER_LINE, &literal(&number)));
            }
            while let Some(own) = rows.next_if(|row| row.page == page) {
                let paragraph = &paragraphs[own.paragraph];
                let is_heading = paragraph.element.is_heading();
                let line = line(paragraph, &own.source, is_heading, script.style);
                let (column, at) = (LEFT_COLUMNS + own.column, TOP_LINES + own.row);
                // What a page only holds the place of, such as a page break.
                if line.is_empty() {
                    continue;
                }
                if is_heading && own.source.start == 0 {
                    let name = literal(texts[own.paragraph].text.trim());
                    source.push_str(&format!("#scene({column}, {at}, {name}, {line})\n"));
                } else {
                    source.push_str(&row(column, at, &line));
                }
            }
            while let Some(own) = remarks.next_if(|remark| remark.page == page) {
                let (column, at) = (LEFT_COLUMNS + own.column, TOP_LINES + own.row);
                source.push_str(&row(column, at, &literal(&own.text)));
            }
        }
        Self::from_source(source)
    }
}

fn row(column: usize, row: usize, content: &str) -> String {
    format!("#row({column}, {row}, {content})\n")
}

fn optional(text: Option<&str>) -> String {
    text.map_or_else(|| "none".to_owned(), literal)
}

/// The characters `range` of `paragraph` as a Typst expression, without the space that
/// ends the line; empty when nothing is left.
fn line(
    paragraph: &PrintedParagraph,
    range: &Range<usize>,
    is_heading: bool,
    style: ScriptStyle,
) -> String {
    let characters = &paragraph.characters[range.clone()];
    let end = characters.iter().rposition(|(_, c)| !c.is_whitespace());
    let characters = &characters[..end.map_or(0, |end| end + 1)];
    let shown = runs(characters).into_iter().map(|(marks, text)| {
        let marks = LeafMarks {
            strong: marks.strong || is_heading,
            underline: marks.underline || is_heading && style.underlines_headings,
            ..marks
        };
        let mut shown = literal(&text);
        for (has, function) in [
            (marks.strong, "strong"),
            (marks.emphasis, "emph"),
            (marks.underline, "underline"),
        ] {
            if has {
                shown = format!("{function}({shown})");
            }
        }
        shown
    });
    shown.collect::<Vec<_>>().join(" + ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::export::Typst;

    const SOURCE: &str = "Title: _**NIGHT FERRY**_\nAuthor: E. Marini\n\n\
        INT. \"A\" - DAY\n\nHe *waits* [[a note]]here.\n\nELIO\nGo.\n\n===\n\nDark.\n";

    fn publication(source: &str) -> ScriptPublication {
        ScriptPublication {
            title: "Night Ferry".to_owned(),
            author: Some("E. Marini".to_owned()),
            language: "en-GB".to_owned(),
            body: fountain::parse(source),
            style: ScriptStyle::default(),
        }
    }

    #[test]
    fn each_line_has_the_place_that_the_layout_gives_it() {
        let composed = Composition::of_script(&publication(SOURCE));
        let body = composed.source().split_once("region: \"GB\")\n");
        let (_, body) = body.expect("the language is known");
        assert_eq!(
            body,
            "#row(39, 22, underline(strong(\"NIGHT FERRY\")))\n\
             #row(40, 25, \"E. Marini\")\n\
             #pagebreak()\n\
             #scene(15, 6, \"INT. \\\"A\\\" - DAY\", strong(\"INT. \\\"A\\\" - DAY\"))\n\
             #row(15, 8, \"He \" + emph(\"waits\") + \" here.\")\n\
             #row(37, 10, \"ELIO\")\n\
             #row(25, 11, \"Go.\")\n\
             #pagebreak()\n\
             #row(73, 3, \"2.\")\n\
             #row(15, 6, \"Dark.\")\n"
        );
    }

    #[test]
    fn headings_are_underlined_when_the_author_wants_it() {
        let mut script = publication("INT. A - DAY\n");
        script.style.underlines_headings = true;
        let composed = Composition::of_script(&script);
        assert!(composed
            .source()
            .contains("underline(strong(\"INT. A - DAY\"))"));
    }

    #[test]
    fn the_files_have_no_notes_and_no_placeholders() {
        let folder = tempfile::tempdir().expect("a folder");
        for format in ScriptFormat::ALL {
            let path = folder.path().join(format!("a.{}", format.extension()));
            let destination = Destination::chosen(path.clone());
            let script = publication(SOURCE);
            let size = format.export(&script, &destination, &CancelFlag::default());
            let written = std::fs::read_to_string(&path).expect("the file is there");
            assert_eq!(size.expect("it is written"), written.len());
            assert!(!written.contains("a note"), "{format:?}");
            assert!(written.contains("NIGHT FERRY"), "{format:?}");
        }
    }

    #[test]
    fn the_pdf_has_a_page_for_each_page_of_the_layout() {
        let Some(typst) = Typst::find() else {
            eprintln!("skipped: no Typst compiler");
            return;
        };
        let composed = Composition::of_script(&publication(SOURCE));
        let pages = typst.render_pages(&composed, 1, 5, &CancelFlag::default());
        let pages = pages.expect("Typst takes the source");
        assert_eq!((pages.total, pages.pages.len()), (3, 3));
    }
}
