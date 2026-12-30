//! The Typst source of a book.
//!
//! The text of the author reaches Typst only inside string literals, so no
//! character of it can be read as markup or code. The look of the pages is in
//! `book.typ`; this module only says what each piece of the book is.
//!
//! What only the author should see never gets here (EXP-02, NOT-02): notes and
//! Darlings are not part of a chapter, and placeholders and anchors are skipped.

use super::printed::{is_held, stands_in_part};
use super::publication::{ChapterHeading, Publication};
use crate::document::model::{Alignment, Block, ChapterDocument, Inline, Mark, ParagraphStyle};
use crate::page_kind::{ChapterKind, PageGroup};
use crate::page_style::{initial, BodyFont, DropCap};
use std::sync::Arc;

#[cfg(feature = "more-exports")]
mod manuscript;
mod names;
mod paperback;
mod pieces;

/// The functions the generated source calls.
const TEMPLATE: &str = include_str!("book.typ");
/// What stands before [`TEMPLATE`] in every book but a paperback.
const NO_PAPERBACK: &str = "#let paperback = none\n";

/// A whole book, ready for Typst.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Composition {
    source: String,
    kept: usize,
    /// The body font is one of the computer, not one Stesura carries.
    has_installed_font: bool,
    /// Whether a word with a capital letter is never divided (EXP-06).
    keeps_names: bool,
    /// Pictures the source names, beside it while the compiler runs.
    pictures: Vec<(&'static str, Vec<u8>)>,
}

impl Composition {
    /// Composes the pages of `publication` in book order. A language that Typst
    /// could not read is left out, and one it knows decides hyphenation.
    #[must_use]
    pub fn new(publication: &Publication) -> Self {
        let (width, height) = publication.settings.format.size_mm();
        let mut composition = Self::from_source(format!("{NO_PAPERBACK}{TEMPLATE}"));
        let extra = if publication.has_title_page {
            ""
        } else {
            ", title-page: false"
        };
        composition.open_book(publication, (width, height), extra);
        composition.pages(publication, false, |_, _| true);
        composition
    }

    /// A composition that starts with `source` and has no page yet.
    pub(super) fn from_source(source: String) -> Self {
        Self {
            source,
            kept: 0,
            has_installed_font: false,
            keeps_names: false,
            pictures: Vec::new(),
        }
    }

    /// Calls the function of [`TEMPLATE`] that sets the pages, `width` by `height`
    /// millimetres; `extra` are more arguments, each after a comma.
    fn open_book(&mut self, publication: &Publication, (width, height): (f64, f64), extra: &str) {
        self.has_installed_font = matches!(publication.settings.body_font, BodyFont::Installed(_));
        self.source.push_str(&format!(
            "\n#show: book.with(title: {}, width: {width}mm, height: {height}mm, font: {}{}{extra})\n",
            literal(&publication.title),
            literal(publication.settings.body_font.family()),
            language_arguments(&publication.language),
        ));
    }

    /// Adds the pages of `publication` whose place and kind `is_set` takes. `is_in_front`
    /// says that a page without a number that is not one of them comes first, so that
    /// the first page of the story starts the count.
    fn pages(
        &mut self,
        publication: &Publication,
        is_in_front: bool,
        is_set: impl Fn(usize, ChapterKind) -> bool,
    ) {
        let Publication {
            manuscript,
            headings,
            settings,
            has_title_page,
            ..
        } = publication;
        debug_assert_eq!(manuscript.chapters().len(), headings.len());
        let headings = headings.iter().map(Some).chain(std::iter::repeat(None));
        // The pages at the front of the book have no number; the first one after
        // them starts the count, and a Part holds the chapters after it.
        let pages = manuscript.chapters().iter();
        let in_front = |page: &&Arc<ChapterDocument>| page.kind().group() == PageGroup::Front;
        let front = pages.clone().take_while(in_front).count();
        let mut in_part = false;
        for ((index, chapter), heading) in pages.enumerate().zip(headings) {
            let kind = chapter.kind();
            in_part = stands_in_part(kind, in_part);
            if !is_set(index, kind) {
                continue;
            }
            let function = match kind {
                _ if index < front => "front",
                ChapterKind::Part => "part",
                _ => "chapter",
            };
            let mut options = String::new();
            if in_part && is_held(kind) {
                options.push_str(", level: 2");
            }
            if index == front && (front > 0 || is_in_front) {
                options.push_str(", starts: true");
            }
            // Without a title page there is no sheet to leave.
            if index == 0 && !has_title_page && function != "front" {
                options.push_str(", breaks: false");
            }
            let heading = heading.map(|heading| heading.styled(settings.headings));
            self.open_page(function, heading.as_ref(), &options);
            if kind == ChapterKind::Contents {
                self.source.push_str("#contents()\n");
            }
            let is_centred = kind.is_centred();
            if is_centred {
                self.source.push_str("#centred[\n");
            }
            // The initial opens the pages of the story; the others are too short for it.
            let has_initial = kind.tells_story();
            let drop_cap = if has_initial {
                settings.drop_cap
            } else {
                DropCap::Off
            };
            self.body(chapter, manuscript.alignment(), drop_cap);
            if is_centred {
                self.source.push_str("]\n");
            }
        }
    }

    /// The Typst source.
    pub(super) fn source(&self) -> &str {
        &self.source
    }

    /// The pictures the source names, each with its file name.
    pub(super) fn pictures(&self) -> &[(&'static str, Vec<u8>)] {
        &self.pictures
    }

    /// How many passages this build does not understand and prints as they are
    /// in the file.
    #[must_use]
    pub fn kept_passages(&self) -> usize {
        self.kept
    }

    /// Whether the body font is one the author installed, whose files the compiler has to
    /// be told of.
    pub(super) fn has_installed_font(&self) -> bool {
        self.has_installed_font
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

    fn body(&mut self, chapter: &ChapterDocument, book: Alignment, drop_cap: DropCap) {
        // True until the first paragraph of the chapter or scene is written:
        // that one has no indent (bible 4.3, `type.body.indent`).
        let mut opens = true;
        // The initial until the first paragraph of prose of the chapter, which is
        // the only one that can have it (EDT-04).
        let mut drop_cap = drop_cap;
        let mut blocks = chapter.body().blocks().iter().peekable();
        while let Some(block) = blocks.next() {
            match block {
                Block::Paragraph(paragraph) => {
                    let content = self.inlines(paragraph.content());
                    // A paragraph with nothing to print takes no space.
                    if content.is_empty() {
                        continue;
                    }
                    let alignment = paragraph.style().alignment_on(chapter.kind(), book);
                    // Lines in the middle or at the right edge have no place for one.
                    let opening = if alignment.takes_indent() {
                        opening(paragraph.content(), alignment, drop_cap, self.keeps_names)
                    } else {
                        None
                    };
                    drop_cap = DropCap::Off;
                    let is_flush = opens || paragraph.style() == ParagraphStyle::Flush;
                    // A centred page says so once, around all its text.
                    let usual = ParagraphStyle::Flush.alignment_on(chapter.kind(), book);
                    let style = if is_flush || !alignment.takes_indent() {
                        "flush"
                    } else {
                        "prose"
                    };
                    let stands = if alignment == usual {
                        String::new()
                    } else {
                        format!("(to: \"{}\")", alignment.word())
                    };
                    opens = false;
                    let Some(opening) = opening else {
                        self.source
                            .push_str(&format!("#{style}{stands}[{content}]\n"));
                        continue;
                    };
                    self.source.push_str(&opening);
                    // The next paragraphs take the lines beside the initial that this
                    // one leaves, each one at least.
                    let mut followers = 1;
                    while followers < DropCap::LINES {
                        let follower = blocks.next_if(|block| {
                            matches!(block, Block::Paragraph(next)
                                if next.style().alignment_on(chapter.kind(), book).takes_indent())
                        });
                        let Some(Block::Paragraph(next)) = follower else {
                            break;
                        };
                        // For its count of what is kept as in the file, too.
                        if self.inlines(next.content()).is_empty() {
                            continue;
                        }
                        followers += 1;
                        self.source.push_str(&format!(
                            ", (to: \"{}\", indent: {}, words: ({},))",
                            next.style().alignment_on(chapter.kind(), book).word(),
                            next.style() != ParagraphStyle::Flush,
                            word_calls(next.content(), 0, self.keeps_names).join(", "),
                        ));
                    }
                    self.source.push_str(")\n");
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
                Block::Litrpg(boxed) => {
                    self.source
                        .push_str(&format!("#litrpg({})\n", literal(boxed.text())));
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
                Inline::Text(text) if self.keeps_names => markup.push_str(&names::whole(text)),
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
                Inline::Footnote(words) => markup.push_str(&footnote(words)),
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

/// The start of the call that sets a paragraph with a large initial, to which the
/// paragraphs after it and the closing bracket are added; `None` without an initial,
/// and when the paragraph opens with something that cannot be one.
fn opening(
    content: &[Inline],
    alignment: Alignment,
    drop_cap: DropCap,
    keeps_names: bool,
) -> Option<String> {
    let family = drop_cap.family()?;
    let text = pieces::printed_text(content);
    let (before, letter) = initial(&text)?;
    let taken = before.chars().count() + letter.chars().count();
    Some(format!(
        "#opening({}, {:.2}em, {}, (to: \"{}\", indent: false, words: ({},))",
        literal(family),
        drop_cap.overhang(letter),
        literal(&text[..before.len() + letter.len()]),
        alignment.word(),
        word_calls(content, taken, keeps_names).join(", "),
    ))
}

/// The words of `content` without its first `taken` characters, each as a pair for
/// Typst: its letters and the space after it.
fn word_calls(content: &[Inline], taken: usize, keeps_names: bool) -> Vec<String> {
    let words = pieces::words(content, taken);
    let pair = |word: &pieces::Word| {
        let letters = match &word.letters {
            name if keeps_names && names::is_name(name) => format!("#name[{name}]"),
            letters => letters.clone(),
        };
        format!("([{letters}], [{}])", word.space)
    };
    words.iter().map(pair).collect()
}

/// The call that sets a footnote with the content `words`. One without words is set
/// too: it has a number on the page of the author, and the others count after it.
fn footnote(words: &[Inline]) -> String {
    let mut content = String::new();
    pieces::each_run(words, &mut Vec::new(), &mut |run, marks| {
        // A footnote holds no footnote.
        if let pieces::Run::Text(text) = run {
            content.push_str(&pieces::marked(text, marks));
        }
    });
    format!("#footnote[{content}]")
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
pub(super) fn literal(text: &str) -> String {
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

/// The arguments of a template that say the language of `tag`, each after a comma. None
/// for a language that Typst cannot read.
fn language_arguments(tag: &str) -> String {
    let Some((lang, region)) = typst_language(tag) else {
        return String::new();
    };
    let region = region.map_or_else(|| "none".to_owned(), |region| literal(&region));
    format!(", lang: {}, region: {region}", literal(&lang))
}

/// The language and the region of a tag as Typst takes them: two or three ASCII
/// letters, and two for the region. `None` when the tag has no such language.
pub(super) fn typst_language(tag: &str) -> Option<(String, Option<String>)> {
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
    use crate::manuscript::Manuscript;
    use crate::markdown::parse_body;
    use crate::page_format::PageFormat;
    use crate::page_style::{BodyFont, HeadingStyle, PageSettings};
    use uuid::Uuid;

    /// The defaults without the initial, which has tests of its own.
    fn plain() -> PageSettings {
        PageSettings {
            drop_cap: DropCap::Off,
            ..PageSettings::default()
        }
    }

    /// The pages of a book with these settings, titled `title`.
    fn publication(
        chapters: Vec<ChapterDocument>,
        title: &str,
        language: &str,
        settings: PageSettings,
        headings: Vec<ChapterHeading>,
    ) -> Publication {
        Publication {
            id: Uuid::nil(),
            title: title.to_owned(),
            author: None,
            language: language.to_owned(),
            manuscript: Manuscript::new(chapters).unwrap(),
            headings,
            settings,
            has_title_page: true,
        }
    }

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
        Composition::new(&publication(chapters, title, language, plain(), headings))
    }

    /// What was generated after the template.
    fn generated(composition: &Composition) -> &str {
        let book = composition.source().strip_prefix(NO_PAPERBACK).unwrap();
        book.strip_prefix(TEMPLATE).unwrap().trim()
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
             font: \"Gelasio\", lang: \"it\", region: \"IT\")\n\n\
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
    fn a_paragraph_says_where_it_stands_when_the_others_do_not() {
        let mut book = crate::export::printed::tests::left_book();
        book.settings.drop_cap = DropCap::Off;
        let composition = Composition::new(&book);
        let calls: Vec<&str> = generated(&composition).lines().collect();
        assert!(
            calls.contains(&"#flush(to: \"right\")[#\"Bea.\"]"),
            "{calls:?}"
        );
        assert!(calls.contains(&"#flush[#\"Ada.\"]"), "{calls:?}");
        assert_eq!(
            calls[calls.len() - 5..],
            [
                "#flush(to: \"left\")[#\"Uno.\"]",
                "#prose(to: \"left\")[#\"Due.\"]",
                "#flush[#\"Tre.\"]",
                "#prose[#\"Quattro.\"]",
                "#flush(to: \"right\")[#\"Cinque.\"]",
            ]
        );
    }

    #[test]
    fn a_large_initial_follows_the_lines_beside_it() {
        let mut book = crate::export::printed::tests::left_book();
        book.settings.drop_cap = DropCap::Off;
        assert!(Composition::new(&book).source().contains("(to: \"left\")"));
        book.settings.drop_cap = DropCap::Literary;
        let source = Composition::new(&book).source().to_owned();
        assert!(source.contains("#opening("), "{source}");
        assert!(source.contains(", (to: \"left\", "), "{source}");
        // Lines in the middle leave no room beside a letter.
        book.manuscript = book.manuscript.aligned(Alignment::Center);
        assert!(!Composition::new(&book).source().contains("#opening("));
    }

    #[test]
    fn a_box_is_literal_text_in_the_fixed_width_letters() {
        let source = "Uno.\n\n``` litrpg\n  HP: *10*\n\n\"MP\\\"\n```\n\nDue.";
        let composition = compose("Il ponte", "it", &[source]);
        let calls: Vec<&str> = generated(&composition).lines().rev().take(3).collect();
        assert_eq!(
            calls,
            [
                "#prose[#\"Due.\"]",
                r##"#litrpg("  HP: *10*\u{a}\u{a}\"MP\\\"")"##,
                "#flush[#\"Uno.\"]",
            ]
        );
        assert_eq!(composition.kept_passages(), 0);
        assert!(TEMPLATE.contains(&format!("font: (\"{}\"", crate::fonts::MONO_FAMILY)));
    }

    #[test]
    fn a_title_is_shown_under_the_number_and_in_the_bookmark() {
        let chapter = ChapterDocument::new(Uuid::new_v4(), None, parse_body("Testo."));
        let composition = Composition::new(&publication(
            vec![chapter],
            "Libro",
            "it",
            PageSettings {
                format: PageFormat::In6x9,
                body_font: BodyFont::SourceSerif,
                ..plain()
            },
            vec![ChapterHeading {
                bookmark: Some("Capitolo 1 – Il \"via\"".to_owned()),
                number: Some("Capitolo uno".to_owned()),
                title: Some("Il \"via\"".to_owned()),
            }],
        ));
        assert!(generated(&composition)
            .contains(r#"width: 152.4mm, height: 228.6mm, font: "Source Serif 4""#));
        assert!(generated(&composition)
            .contains(r#"#chapter("Capitolo 1 – Il \"via\"", "Capitolo uno", "Il \"via\"")"#));
    }

    /// A book of one page per kind, each with its kind as heading and text.
    pub(in crate::export) fn compose_kinds(
        kinds: &[ChapterKind],
        settings: &PageSettings,
    ) -> Composition {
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
        Composition::new(&publication(pages, "Libro", "it", *settings, headings))
    }

    #[test]
    fn each_kind_of_page_has_its_own_opening() {
        use ChapterKind::*;
        let kinds = [
            Dedication,
            Contents,
            Prologue,
            Part,
            Chapter,
            UnnumberedChapter,
            Epilogue,
            Acknowledgments,
            Epigraph,
        ];
        let composition = compose_kinds(&kinds, &plain());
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

    /// The generated source of one chapter, titled "Il traghetto", with `settings`.
    fn with(settings: PageSettings, body: &str) -> String {
        let chapter = ChapterDocument::new(Uuid::new_v4(), None, parse_body(body));
        let heading = ChapterHeading {
            bookmark: Some("Capitolo 1 – Il traghetto".to_owned()),
            number: Some("Capitolo uno".to_owned()),
            title: Some("Il traghetto".to_owned()),
        };
        let book = publication(vec![chapter], "Libro", "it", settings, vec![heading]);
        generated(&Composition::new(&book)).to_owned()
    }

    #[test]
    fn a_chapter_alone_starts_on_the_first_sheet() {
        let chapter = ChapterDocument::new(Uuid::new_v4(), None, parse_body("Testo."));
        let heading = ChapterHeading::default();
        let mut chapter = publication(vec![chapter], "Uno", "it", plain(), vec![heading]);
        chapter.has_title_page = false;
        let composition = Composition::new(&chapter);
        let source = generated(&composition);
        assert!(source.contains(", title-page: false)"), "{source}");
        assert!(
            source.contains("#chapter(none, none, none, breaks: false)"),
            "{source}"
        );
    }

    #[test]
    fn a_heading_can_be_the_title_alone() {
        let settings = PageSettings {
            headings: HeadingStyle::TitleOnly,
            ..plain()
        };
        assert!(
            with(settings, "Testo.").contains(r#"#chapter("Il traghetto", none, "Il traghetto")"#)
        );
        assert!(with(plain(), "Testo.")
            .contains(r#"#chapter("Capitolo 1 – Il traghetto", "Capitolo uno", "Il traghetto")"#));
    }

    #[test]
    fn the_first_paragraph_of_prose_alone_has_the_initial() {
        let source = with(
            PageSettings::default(),
            "| Un verso\n\n«Era *not*te fonda.\n\nDopo.\n\n***\n\nAncora.\n",
        );
        assert!(
            source.contains(
                "#verse([#\"Un verso\"])\n\
                 #opening(\"Libre Bodoni\", 0.00em, \"«E\", \
                 (to: \"justify\", indent: false, words: (([#\"ra\"], [#\" \"]), ([#emph[#\"not\"]#\"te\"], [#\" \"]), ([#\"fonda.\"], []),)), \
                 (to: \"justify\", indent: true, words: (([#\"Dopo.\"], []),)))\n#scene-break()\n#flush[#\"Ancora.\"]"
            ),
            "{source}"
        );
    }

    #[test]
    fn the_paragraphs_that_can_stand_beside_the_initial_go_with_it() {
        let set = |body| with(PageSettings::default(), body);
        // The initial and two lines more: the fourth paragraph is never beside it.
        let source = set("Uno.\n\nDue.\n\nTre.\n\nQuattro.\n");
        let (opening, after) = source.split_once("\n#prose").expect("a paragraph under it");
        assert_eq!(opening.matches("indent: true").count(), 2, "{source}");
        assert_eq!(after, "[#\"Quattro.\"]");
        // What is not prose ends them.
        let source = set("Uno.\n\n| Due\n\nTre.\n");
        assert!(!source.contains("indent: true"), "{source}");
        assert!(source.ends_with("#prose[#\"Tre.\"]"), "{source}");
    }

    #[test]
    fn only_the_pages_of_the_story_have_the_initial() {
        let has_initial = |kind| {
            let composition = compose_kinds(&[kind], &PageSettings::default());
            generated(&composition).contains("#opening(")
        };
        for kind in ChapterKind::ALL {
            assert_eq!(has_initial(kind), kind.tells_story(), "{kind:?}");
        }
    }

    #[test]
    fn a_chapter_that_opens_with_a_dash_has_no_initial() {
        let source = with(PageSettings::default(), "— Vieni?\n\nDisse.\n");
        assert!(!source.contains("#opening("), "{source}");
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
    fn a_footnote_is_set_where_its_number_stands() {
        let source = "Prima^[vedi *ivi* \\[1\\]]. *Poi^[b]*^[].\n\n| Un verso^[c]\n";
        let composition = compose("Libro", "it", &[source]);
        let generated = generated(&composition);
        assert!(
            generated.contains(
                "#flush[#\"Prima\"#footnote[#\"vedi \"#emph[#\"ivi\"]#\" [1]\"]#\". \"\
                 #emph[#\"Poi\"#footnote[#\"b\"]]#footnote[]#\".\"]\n\
                 #verse([#\"Un verso\"#footnote[#\"c\"]])"
            ),
            "{generated}"
        );
        assert_eq!(composition.kept_passages(), 0);
    }

    #[test]
    fn beside_the_initial_a_footnote_stays_with_its_word() {
        let set = |body| with(PageSettings::default(), body);
        let source = set("Era^[a] *notte^[b]*, ^[c] sì.\n");
        assert!(
            source.contains(
                "0.00em, \"E\", (to: \"justify\", indent: false, words: (([#\"ra\"#footnote[#\"a\"]], [#\" \"]), \
                 ([#emph[#\"notte\"]#emph[#footnote[#\"b\"]]#\",\"], [#\" \"]), \
                 ([#footnote[#\"c\"]], [#\" \"]), ([#\"sì.\"], []),)))"
            ),
            "{source}"
        );
        // The number would come before the letter it stands after.
        assert!(!set("^[a]Era.\n").contains("#opening("));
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
