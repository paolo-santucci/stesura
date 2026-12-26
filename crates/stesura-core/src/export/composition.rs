//! The Typst source of a book.
//!
//! The text of the author reaches Typst only inside string literals, so no
//! character of it can be read as markup or code. The look of the pages is in
//! `book.typ`; this module only says what each piece of the book is.
//!
//! What only the author should see never gets here (EXP-02, NOT-02): notes and
//! Darlings are not part of a chapter, and placeholders and anchors are skipped.

use crate::document::model::{Block, Body, ChapterDocument, Inline, Mark, ParagraphStyle};
use crate::manuscript::Manuscript;
use crate::page_format::PageFormat;
use crate::page_kind::{ChapterKind, PageGroup};
use std::sync::Arc;

/// The functions the generated source calls.
const TEMPLATE: &str = include_str!("book.typ");

/// How a page is announced, in the words of the caller: the core translates
/// nothing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChapterHeading {
    /// The entry in the outline of the PDF and in the Contents, such as
    /// "Chapter 3 – The Ferry". `None` for a page that has none.
    pub bookmark: Option<String>,
    /// The line above the title, such as "Chapter Three", when the page has one.
    pub number: Option<String>,
    /// The title, when the page has one.
    pub title: Option<String>,
}

/// A whole book, ready for Typst.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Composition {
    source: String,
    kept: usize,
}

impl Composition {
    /// Composes the chapters of `manuscript` in book order.
    ///
    /// * `title`: the title of the book, for the title page and the metadata.
    /// * `language`: a language tag such as `it-IT`, which decides hyphenation;
    ///   one that Typst could not read is left out.
    /// * `format`: the size of the pages.
    /// * `headings`: one per chapter, in the same order. A chapter past the end
    ///   of the list is a programming error of the caller, seen in debug builds;
    ///   its text is never left out.
    #[must_use]
    pub fn new(
        manuscript: &Manuscript,
        title: &str,
        language: &str,
        format: PageFormat,
        headings: &[ChapterHeading],
    ) -> Self {
        debug_assert_eq!(manuscript.chapters().len(), headings.len());
        let (width, height) = format.size_mm();
        let mut composition = Self {
            source: format!(
                "{TEMPLATE}\n#show: book.with(title: {}, width: {width}mm, height: {height}mm",
                literal(title)
            ),
            kept: 0,
        };
        if let Some((lang, region)) = typst_language(language) {
            composition.source.push_str(&format!(
                ", lang: {}, region: {}",
                literal(&lang),
                region.map_or_else(|| "none".to_owned(), |region| literal(&region)),
            ));
        }
        composition.source.push_str(")\n");
        let headings = headings.iter().map(Some).chain(std::iter::repeat(None));
        // The pages at the front of the book have no number; the first one after
        // them starts the count, and a Part holds the chapters after it.
        let pages = manuscript.chapters().iter();
        let in_front = |page: &&Arc<ChapterDocument>| page.kind().group() == PageGroup::Front;
        let front = pages.clone().take_while(in_front).count();
        let mut in_part = false;
        for ((index, chapter), heading) in pages.enumerate().zip(headings) {
            let kind = chapter.kind();
            in_part = match kind {
                ChapterKind::Part => true,
                ChapterKind::Chapter | ChapterKind::UnnumberedChapter => in_part,
                _ => false,
            };
            let function = match kind {
                _ if index < front => "front",
                ChapterKind::Part => "part",
                _ => "chapter",
            };
            let mut options = String::new();
            if in_part && kind != ChapterKind::Part {
                options.push_str(", level: 2");
            }
            if index == front && front > 0 {
                options.push_str(", starts: true");
            }
            composition.open_page(function, heading, &options);
            if kind == ChapterKind::Contents {
                composition.source.push_str("#contents()\n");
            }
            let is_centred = matches!(kind, ChapterKind::Dedication | ChapterKind::Epigraph);
            if is_centred {
                composition.source.push_str("#centred[\n");
            }
            composition.body(chapter.body());
            if is_centred {
                composition.source.push_str("]\n");
            }
        }
        composition
    }

    /// The Typst source.
    pub(super) fn source(&self) -> &str {
        &self.source
    }

    /// How many passages this build does not understand and prints as they are
    /// in the file.
    #[must_use]
    pub fn kept_passages(&self) -> usize {
        self.kept
    }

    /// Calls the `function` of the template that starts a page.
    fn open_page(&mut self, function: &str, heading: Option<&ChapterHeading>, options: &str) {
        let Some(heading) = heading else {
            self.source.push_str("\n#pagebreak()\n");
            return;
        };
        let [bookmark, number, title] = [&heading.bookmark, &heading.number, &heading.title]
            .map(|text| text.as_deref().map_or_else(|| "none".to_owned(), literal));
        self.source.push_str(&format!(
            "\n#{function}({bookmark}, {number}, {title}{options})\n",
        ));
    }

    fn body(&mut self, body: &Body) {
        // True until the first paragraph of the chapter or scene is written:
        // that one has no indent (bible 4.3, `type.body.indent`).
        let mut opens = true;
        for block in body.blocks() {
            match block {
                Block::Paragraph(paragraph) => {
                    let content = self.inlines(paragraph.content());
                    // A paragraph with nothing to print takes no space.
                    if content.is_empty() {
                        continue;
                    }
                    let style = if opens || paragraph.style() == ParagraphStyle::Flush {
                        "flush"
                    } else {
                        "prose"
                    };
                    self.source.push_str(&format!("#{style}[{content}]\n"));
                    opens = false;
                }
                Block::Verse(verse) => {
                    let lines: Vec<String> = verse
                        .lines()
                        .iter()
                        .map(|line| self.inlines(line))
                        .filter(|line| !line.is_empty())
                        .map(|line| format!("[{line}]"))
                        .collect();
                    if lines.is_empty() {
                        continue;
                    }
                    self.source
                        .push_str(&format!("#verse({})\n", lines.join(", ")));
                    opens = false;
                }
                Block::SectionBreak(_) => {
                    self.source.push_str("#scene-break()\n");
                    opens = true;
                }
                Block::Unknown(unknown) => {
                    self.kept += 1;
                    let lines: Vec<String> =
                        unknown.raw().trim_end().lines().map(literal).collect();
                    self.source
                        .push_str(&format!("#kept({})\n", lines.join(", ")));
                    opens = false;
                }
            }
        }
    }

    /// The content of a paragraph or of a line of verse, as Typst markup made of
    /// calls and string literals only. Empty when nothing of it is printed.
    fn inlines(&mut self, content: &[Inline]) -> String {
        let mut markup = String::new();
        for inline in content {
            match inline {
                Inline::Text(text) => {
                    markup.push('#');
                    markup.push_str(&literal(text));
                }
                Inline::Marked(mark, children) => {
                    let children = self.inlines(children);
                    if !children.is_empty() {
                        markup.push_str(&format!("#{}[{children}]", function(*mark)));
                    }
                }
                Inline::Span(_, children) => markup.push_str(&self.inlines(children)),
                Inline::Placeholder { .. } | Inline::Anchor(_) => {}
                Inline::Unknown(unknown) => {
                    self.kept += 1;
                    markup.push('#');
                    markup.push_str(&literal(unknown.raw()));
                }
            }
        }
        markup
    }
}

/// The Typst function that draws `mark`.
fn function(mark: Mark) -> &'static str {
    match mark {
        Mark::Emphasis => "emph",
        Mark::Strong => "strong",
        Mark::Underline => "underline",
        Mark::Strike => "strike",
    }
}

/// `text` as a Typst string literal that reads back as exactly `text`.
fn literal(text: &str) -> String {
    let mut quoted = String::with_capacity(text.len() + 2);
    quoted.push('"');
    for character in text.chars() {
        match character {
            '"' | '\\' => {
                quoted.push('\\');
                quoted.push(character);
            }
            // Line ends and other controls, by number.
            _ if character.is_control() => {
                quoted.push_str(&format!("\\u{{{:x}}}", u32::from(character)));
            }
            _ => quoted.push(character),
        }
    }
    quoted.push('"');
    quoted
}

/// The language and the region of a tag as Typst takes them: two or three ASCII
/// letters, and two for the region. `None` when the tag has no such language.
fn typst_language(tag: &str) -> Option<(String, Option<String>)> {
    let letters = |part: &str| part.bytes().all(|byte| byte.is_ascii_alphabetic());
    let mut parts = tag.split(['-', '_']);
    let lang = parts
        .next()
        .filter(|lang| (2..=3).contains(&lang.len()) && letters(lang))?;
    // A script (four letters) may stand before the region.
    let region = parts.find(|part| part.len() == 2 && letters(part));
    Some((
        lang.to_ascii_lowercase(),
        region.map(str::to_ascii_uppercase),
    ))
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::markdown::parse_body;
    use uuid::Uuid;

    /// A book with one chapter per source; every chapter is named by its place.
    pub(in crate::export) fn compose(title: &str, language: &str, bodies: &[&str]) -> Composition {
        let chapters = bodies
            .iter()
            .map(|source| ChapterDocument::new(Uuid::new_v4(), None, parse_body(source)))
            .collect();
        let headings: Vec<ChapterHeading> = (1..=bodies.len())
            .map(|number| ChapterHeading {
                bookmark: Some(format!("Capitolo {number}")),
                number: Some(format!("Capitolo {number}")),
                title: None,
            })
            .collect();
        Composition::new(
            &Manuscript::new(chapters).unwrap(),
            title,
            language,
            PageFormat::default(),
            &headings,
        )
    }

    /// What was generated after the template.
    fn generated(composition: &Composition) -> &str {
        composition.source().strip_prefix(TEMPLATE).unwrap().trim()
    }

    #[test]
    fn each_piece_of_a_chapter_is_one_call() {
        let composition = compose(
            "Il ponte",
            "it-IT",
            &["Uno *due* **tre**.\n\nQuattro.\n\n***\n\nCinque.\n\n| Sei\n| sette\n"],
        );
        assert_eq!(
            generated(&composition),
            "#show: book.with(title: \"Il ponte\", width: 135mm, height: 215mm, \
             lang: \"it\", region: \"IT\")\n\n\
             #chapter(\"Capitolo 1\", \"Capitolo 1\", none)\n\
             #flush[#\"Uno \"#emph[#\"due\"]#\" \"#strong[#\"tre\"]#\".\"]\n\
             #prose[#\"Quattro.\"]\n\
             #scene-break()\n\
             #flush[#\"Cinque.\"]\n\
             #verse([#\"Sei\"], [#\"sette\"])"
        );
        assert_eq!(composition.kept_passages(), 0);
    }

    #[test]
    fn a_title_is_shown_under_the_number_and_in_the_bookmark() {
        let chapter = ChapterDocument::new(Uuid::new_v4(), None, parse_body("Testo."));
        let composition = Composition::new(
            &Manuscript::new(vec![chapter]).unwrap(),
            "Libro",
            "it",
            PageFormat::In6x9,
            &[ChapterHeading {
                bookmark: Some("Capitolo 1 – Il \"via\"".to_owned()),
                number: Some("Capitolo uno".to_owned()),
                title: Some("Il \"via\"".to_owned()),
            }],
        );
        assert!(generated(&composition).contains("width: 152.4mm, height: 228.6mm"));
        assert!(generated(&composition)
            .contains(r#"#chapter("Capitolo 1 – Il \"via\"", "Capitolo uno", "Il \"via\"")"#));
    }

    /// A book of one page per kind, each with its kind as heading and text.
    pub(in crate::export) fn compose_kinds(kinds: &[ChapterKind]) -> Composition {
        let mut pages = Vec::new();
        let mut headings = Vec::new();
        for kind in kinds {
            let is_contents = *kind == ChapterKind::Contents;
            let body = parse_body(if is_contents { "" } else { "Testo." });
            pages.push(ChapterDocument::new(Uuid::new_v4(), None, body).of_kind(*kind));
            headings.push(ChapterHeading {
                bookmark: Some(kind.key().to_owned()),
                number: None,
                title: Some(kind.key().to_owned()),
            });
        }
        let book = Manuscript::new(pages).unwrap();
        Composition::new(&book, "Libro", "it", PageFormat::default(), &headings)
    }

    #[test]
    fn each_kind_of_page_has_its_own_opening() {
        use ChapterKind::*;
        let composition = compose_kinds(&[
            Dedication,
            Contents,
            Prologue,
            Part,
            Chapter,
            UnnumberedChapter,
            Epilogue,
            Acknowledgments,
            Epigraph,
        ]);
        let calls: Vec<&str> = generated(&composition)
            .lines()
            .filter(|line| !line.contains("Testo") && line.starts_with('#'))
            .skip(1)
            .collect();
        assert_eq!(
            calls,
            [
                "#front(\"dedication\", none, \"dedication\")",
                "#centred[",
                "#front(\"contents\", none, \"contents\")",
                "#contents()",
                "#chapter(\"prologue\", none, \"prologue\", starts: true)",
                "#part(\"part\", none, \"part\")",
                "#chapter(\"chapter\", none, \"chapter\", level: 2)",
                "#chapter(\"unnumbered-chapter\", none, \"unnumbered-chapter\", level: 2)",
                "#chapter(\"epilogue\", none, \"epilogue\")",
                "#chapter(\"acknowledgments\", none, \"acknowledgments\")",
                "#chapter(\"epigraph\", none, \"epigraph\")",
                "#centred[",
            ]
        );
    }

    #[test]
    fn marks_only_the_author_sees_are_left_out() {
        let id = Uuid::new_v4();
        let composition = compose(
            "Libro",
            "it",
            &[&format!(
                "Prima[chi parla?]{{#p-{id} .placeholder}}.\n\n[solo un segno]{{#p-{} .placeholder}}\n\nDopo.\n",
                Uuid::new_v4()
            )],
        );
        let source = generated(&composition);
        assert!(!source.contains("chi parla"), "{source}");
        assert!(!source.contains("solo un segno"), "{source}");
        assert!(!source.contains(&id.to_string()), "{source}");
        assert!(source.contains("#flush[#\"Prima\"#\".\"]\n#prose[#\"Dopo.\"]"));
    }

    #[test]
    fn content_this_build_does_not_know_is_printed_and_counted() {
        let composition = compose("Libro", "it", &["Vedi [qui](https://a.it).\n\n> citato\n"]);
        let source = generated(&composition);
        assert!(source.contains("[qui](https://a.it)"), "{source}");
        assert!(source.contains("#kept(\"> citato\")"), "{source}");
        assert_eq!(composition.kept_passages(), 2);
    }

    #[test]
    fn a_literal_escapes_what_would_end_it() {
        assert_eq!(literal(r#"a"b\c"#), r#""a\"b\\c""#);
        assert_eq!(literal("a\nb\t\0"), r#""a\u{a}b\u{9}\u{0}""#);
        assert_eq!(literal("#eval(1) 🌱 é"), "\"#eval(1) 🌱 é\"");
    }

    #[test]
    fn only_a_language_typst_can_read_is_passed_on() {
        let pair =
            |lang: &str, region: Option<&str>| Some((lang.to_owned(), region.map(str::to_owned)));
        assert_eq!(typst_language("it-IT"), pair("it", Some("IT")));
        assert_eq!(typst_language("EN_us"), pair("en", Some("US")));
        assert_eq!(typst_language("zh-Hant-TW"), pair("zh", Some("TW")));
        assert_eq!(typst_language("es-419"), pair("es", None));
        assert_eq!(typst_language("fil"), pair("fil", None));
        for unreadable in ["", "i", "italiano", "1t-IT", "\"-IT"] {
            assert_eq!(typst_language(unreadable), None, "{unreadable}");
        }
    }
}
