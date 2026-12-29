//! A Word document: the text for an editor who changes and comments it (EXP-01).
//!
//! Every look is a named style, so the reader of the file changes a style and not
//! each paragraph. Chapters are headings, which Word lists in its navigation, and
//! footnotes are footnotes of Word. The sheet is that of an office printer and the
//! lines are open, because the file is for work: the page of the book is the PDF.

use super::archive::Archive;
use super::printed::{contents, pages, Page, Piece, Run};
use super::process::ExportError;
use super::publication::Publication;
use super::xml::escape;
use crate::document::model::Alignment;
use crate::document::model::Mark;
use crate::page_kind::{ChapterKind, PageGroup};

#[cfg(feature = "more-exports")]
pub(super) mod manuscript;

const HEAD: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n";
/// The namespace of the text, declared as `w`.
const TEXT: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
const RELATIONS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const PACKAGE: &str = "http://schemas.openxmlformats.org/package/2006";
const DOCUMENT_TYPE: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml";
/// An inch, in the twentieths of a point that Word counts in.
const INCH: u32 = 1440;

/// The bytes of the document of `publication`, made at `created` (RFC 3339, in UTC).
///
/// # Errors
/// [`ExportError::Working`] when the archive cannot be made.
pub(super) fn write(publication: &Publication, created: &str) -> Result<Vec<u8>, ExportError> {
    let pages = pages(publication);
    let mut text = Text::new(BOOK);
    if publication.has_title_page {
        text.paragraph("Title", "", &words(&publication.title));
        if let Some(author) = &publication.author {
            text.paragraph("Author", "", &words(author));
        }
    }
    for (index, page) in pages.iter().enumerate() {
        text.page(index, page, &pages);
    }
    package(
        publication,
        created,
        &document(publication, &text.body),
        &styles(
            &STYLES,
            publication.settings.body_font.family(),
            &publication.language_tag(),
            360,
        ),
        &text.footnotes,
        ("footer", &footer()),
    )
}

/// The archive of a `document` with its `styles`, its `notes` and what stands at the
/// `edge` of its pages: the name of that part, header or footer, and its text. The
/// document refers to the edge as `rId4`.
///
/// # Errors
/// [`ExportError::Working`] when the archive cannot be made.
fn package(
    publication: &Publication,
    created: &str,
    document: &str,
    styles: &str,
    notes: &str,
    (edge, edge_text): (&str, &str),
) -> Result<Vec<u8>, ExportError> {
    let parts = ["styles", "settings", "footnotes", edge];
    let mut archive = Archive::new();
    for (name, content) in [
        ("[Content_Types].xml", content_types(&parts).as_str()),
        ("_rels/.rels", &package_relations()),
        ("docProps/core.xml", &properties(publication, created)),
        ("word/_rels/document.xml.rels", &document_relations(&parts)),
        ("word/document.xml", document),
        ("word/styles.xml", styles),
        ("word/settings.xml", &settings()),
        ("word/footnotes.xml", &footnotes(notes)),
        (&format!("word/{edge}.xml"), edge_text),
    ] {
        archive.add(name, format!("{HEAD}{content}").as_bytes())?;
    }
    archive.finish()
}

/// What a document draws in its own way.
struct Look {
    /// The mark between two scenes.
    scene_break: &'static str,
    /// The property that takes the indent of its style away from a paragraph in the
    /// middle or on the right; empty where the style has none.
    unindented: &'static str,
    /// The style of an empty paragraph that keeps the heading of a page lower. The
    /// space before a paragraph would not do: LibreOffice drops it at the top of a page.
    above_heading: Option<&'static str>,
}

const BOOK: Look = Look {
    scene_break: "* * *",
    unindented: "",
    above_heading: None,
};

/// The text of the document while it is written.
struct Text {
    look: Look,
    body: String,
    footnotes: String,
}

impl Text {
    fn new(look: Look) -> Self {
        Self {
            look,
            body: String::new(),
            footnotes: String::new(),
        }
    }

    /// Adds a paragraph of `style`; `properties` are those of its own, `content` its
    /// runs.
    fn paragraph(&mut self, style: &str, properties: &str, content: &str) {
        self.body.push_str(&format!(
            "<w:p><w:pPr><w:pStyle w:val=\"{style}\"/>{properties}</w:pPr>{content}</w:p>\n"
        ));
    }

    /// Adds the page at `index` of `pages`: its heading and its text, on a new sheet.
    fn page(&mut self, index: usize, page: &Page, pages: &[Page]) {
        // The first paragraph starts the sheet, whichever it is.
        let mut opening = "<w:pageBreakBefore/>";
        if let Some(style) = self.look.above_heading {
            self.paragraph(style, opening, "");
            opening = "";
        }
        let lines = [&page.heading.number, &page.heading.title];
        let lines: Vec<String> = lines
            .into_iter()
            .flatten()
            .map(|line| words(line))
            .collect();
        if !lines.is_empty() {
            let style = match page.kind.group() {
                PageGroup::Front => "FrontHeading",
                _ if page.is_in_part => "Heading2",
                _ => "Heading1",
            };
            let content = format!(
                "<w:bookmarkStart w:id=\"{index}\" w:name=\"{}\"/>{}<w:bookmarkEnd w:id=\"{index}\"/>",
                bookmark(index),
                lines.join("<w:r><w:br/></w:r>")
            );
            self.paragraph(style, opening, &content);
            opening = "";
        }
        if page.kind == ChapterKind::Contents {
            self.contents(pages, opening);
            opening = "";
        }
        for piece in &page.pieces {
            self.piece(page.kind, piece, opening);
            opening = "";
        }
    }

    /// Adds the Contents as a field that Word can make again. Its entries are there
    /// already, so nobody has to; they have no page numbers, which only a program
    /// that lays the text out could know.
    fn contents(&mut self, pages: &[Page], opening: &str) {
        let entries = contents(pages);
        let last = entries.len().saturating_sub(1);
        for (index, entry) in entries.iter().enumerate() {
            let begin = if index == 0 {
                "<w:r><w:fldChar w:fldCharType=\"begin\"/></w:r>\
                 <w:r><w:instrText xml:space=\"preserve\"> TOC \\o \"1-2\" \\n \\h \\z </w:instrText></w:r>\
                 <w:r><w:fldChar w:fldCharType=\"separate\"/></w:r>"
            } else {
                ""
            };
            let end = if index == last {
                "<w:r><w:fldChar w:fldCharType=\"end\"/></w:r>"
            } else {
                ""
            };
            let link = format!(
                "{begin}<w:hyperlink w:anchor=\"{}\" w:history=\"1\">{}</w:hyperlink>{end}",
                bookmark(entry.page),
                words(entry.text)
            );
            let style = if entry.is_nested { "TOC2" } else { "TOC1" };
            self.paragraph(style, if index == 0 { opening } else { "" }, &link);
        }
    }

    fn piece(&mut self, kind: ChapterKind, piece: &Piece, opening: &str) {
        match piece {
            Piece::Paragraph {
                is_indented,
                alignment,
                runs,
                ..
            } => {
                let style = if kind.is_centred() {
                    "Centred"
                } else if *is_indented {
                    "BodyText"
                } else {
                    "FirstParagraph"
                };
                let unindented = match alignment {
                    Some(Alignment::Center | Alignment::Right) => self.look.unindented,
                    _ => "",
                };
                let alignment = alignment.map_or("", |alignment| match alignment {
                    Alignment::Left => "<w:jc w:val=\"left\"/>",
                    Alignment::Center => "<w:jc w:val=\"center\"/>",
                    Alignment::Right => "<w:jc w:val=\"right\"/>",
                    Alignment::Justify => "<w:jc w:val=\"both\"/>",
                });
                let content = self.runs(runs, &mut Vec::new());
                self.paragraph(
                    style,
                    &format!("{opening}{unindented}{alignment}"),
                    &content,
                );
            }
            Piece::Verse(lines) => {
                let lines: Vec<String> = lines
                    .iter()
                    .map(|line| self.runs(line, &mut Vec::new()))
                    .collect();
                self.paragraph("Verse", opening, &lines.join("<w:r><w:br/></w:r>"));
            }
            Piece::SceneBreak => {
                self.paragraph("SceneBreak", opening, &words(self.look.scene_break))
            }
            Piece::GameBox(lines) => self.paragraph("LitRPG", opening, &broken(lines)),
            Piece::Kept(lines) => self.paragraph("Kept", opening, &broken(lines)),
        }
    }

    /// `runs` as runs of Word, which do not hold each other: each carries all the
    /// `marks` around it.
    fn runs(&mut self, runs: &[Run], marks: &mut Vec<Mark>) -> String {
        let mut content = String::new();
        for run in runs {
            match run {
                Run::Text(text) | Run::Kept(text) => content.push_str(&marked(text, marks)),
                Run::Marked(mark, children) => {
                    marks.push(*mark);
                    content.push_str(&self.runs(children, marks));
                    marks.pop();
                }
                Run::Footnote { number, words } => {
                    content.push_str(&format!(
                        "<w:r><w:rPr><w:rStyle w:val=\"FootnoteReference\"/></w:rPr>\
                         <w:footnoteReference w:id=\"{number}\"/></w:r>"
                    ));
                    // The words are a text of their own, without the marks here.
                    let words = self.runs(words, &mut Vec::new());
                    self.footnotes.push_str(&format!(
                        "<w:footnote w:id=\"{number}\"><w:p><w:pPr><w:pStyle w:val=\"FootnoteText\"/></w:pPr>\
                         <w:r><w:rPr><w:rStyle w:val=\"FootnoteReference\"/></w:rPr><w:footnoteRef/></w:r>\
                         <w:r><w:t xml:space=\"preserve\"> </w:t></w:r>{words}</w:p></w:footnote>\n"
                    ));
                }
            }
        }
        content
    }
}

/// The name of the place where the page at `index` starts.
fn bookmark(index: usize) -> String {
    format!("page_{}", index + 1)
}

/// `text` as a run without marks.
fn words(text: &str) -> String {
    marked(text, &[])
}

/// `lines` as one paragraph, which keeps a box in one piece.
fn broken(lines: &[String]) -> String {
    let lines: Vec<String> = lines.iter().map(|line| words(line)).collect();
    lines.join("<w:r><w:br/></w:r>")
}

/// `text` as a run with `marks`. A tab is an element in Word.
fn marked(text: &str, marks: &[Mark]) -> String {
    // The schema wants the properties in this order.
    let order = [
        (Mark::Strong, "<w:b/>"),
        (Mark::Emphasis, "<w:i/>"),
        (Mark::Strike, "<w:strike/>"),
        (Mark::Underline, "<w:u w:val=\"single\"/>"),
    ];
    let properties: String = order
        .iter()
        .filter(|(mark, _)| marks.contains(mark))
        .map(|(_, property)| *property)
        .collect();
    let properties = if properties.is_empty() {
        properties
    } else {
        format!("<w:rPr>{properties}</w:rPr>")
    };
    let parts: Vec<String> = text
        .split('\t')
        .map(|part| {
            if part.is_empty() {
                return String::new();
            }
            format!("<w:t xml:space=\"preserve\">{}</w:t>", escape(part))
        })
        .collect();
    format!("<w:r>{properties}{}</w:r>", parts.join("<w:tab/>"))
}

fn content_types(parts: &[&str]) -> String {
    let part = |name: &str, kind: &str| {
        format!(
            "<Override PartName=\"/word/{name}.xml\" ContentType=\"{DOCUMENT_TYPE}.{kind}+xml\"/>"
        )
    };
    let parts: String = parts.iter().map(|name| part(name, name)).collect();
    format!(
        "<Types xmlns=\"{PACKAGE}/content-types\">\
         <Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/>\
         <Default Extension=\"xml\" ContentType=\"application/xml\"/>\
         {}{parts}\
         <Override PartName=\"/docProps/core.xml\" ContentType=\"application/vnd.openxmlformats-package.core-properties+xml\"/>\
         </Types>",
        part("document", "document.main"),
    )
}

fn package_relations() -> String {
    format!(
        "<Relationships xmlns=\"{PACKAGE}/relationships\">\
         <Relationship Id=\"rId1\" Type=\"{RELATIONS}/officeDocument\" Target=\"word/document.xml\"/>\
         <Relationship Id=\"rId2\" Type=\"{PACKAGE}/relationships/metadata/core-properties\" Target=\"docProps/core.xml\"/>\
         </Relationships>"
    )
}

fn document_relations(parts: &[&str]) -> String {
    let relations: String = (1..)
        .zip(parts)
        .map(|(number, part)| {
            format!("<Relationship Id=\"rId{number}\" Type=\"{RELATIONS}/{part}\" Target=\"{part}.xml\"/>")
        })
        .collect();
    format!("<Relationships xmlns=\"{PACKAGE}/relationships\">{relations}</Relationships>")
}

fn properties(publication: &Publication, created: &str) -> String {
    let author = publication
        .author
        .as_deref()
        .map_or_else(String::new, |author| {
            format!("<dc:creator>{}</dc:creator>", escape(author))
        });
    format!(
        "<cp:coreProperties xmlns:cp=\"{PACKAGE}/metadata/core-properties\" \
         xmlns:dc=\"http://purl.org/dc/elements/1.1/\" xmlns:dcterms=\"http://purl.org/dc/terms/\" \
         xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\">\
         <dc:title>{}</dc:title>{author}<dc:language>{}</dc:language>\
         <dcterms:created xsi:type=\"dcterms:W3CDTF\">{created}</dcterms:created>\
         <dcterms:modified xsi:type=\"dcterms:W3CDTF\">{created}</dcterms:modified>\
         </cp:coreProperties>",
        escape(&publication.title),
        publication.language_tag(),
    )
}

/// The document around its `body`. The sheet is Letter for the languages of the
/// United States and Canada, else A4, with the margins of one inch.
fn document(publication: &Publication, body: &str) -> String {
    let (width, height) = publication.office_sheet();
    // The title page has no number, and the sheet after it is page 1.
    let title_page = if publication.has_title_page {
        "<w:pgNumType w:start=\"0\"/><w:titlePg/>"
    } else {
        ""
    };
    format!(
        "<w:document xmlns:w=\"{TEXT}\" xmlns:r=\"{RELATIONS}\"><w:body>\n{body}\
         <w:sectPr><w:footerReference w:type=\"default\" r:id=\"rId4\"/>\
         <w:pgSz w:w=\"{width}\" w:h=\"{height}\"/>\
         <w:pgMar w:top=\"{INCH}\" w:right=\"{INCH}\" w:bottom=\"{INCH}\" w:left=\"{INCH}\" w:header=\"720\" w:footer=\"720\" w:gutter=\"0\"/>\
         {title_page}</w:sectPr></w:body></w:document>"
    )
}

fn settings() -> String {
    // The version keeps Word out of its compatibility mode.
    format!(
        "<w:settings xmlns:w=\"{TEXT}\">\
         <w:footnotePr><w:footnote w:id=\"-1\"/><w:footnote w:id=\"0\"/></w:footnotePr>\
         <w:compat><w:compatSetting w:name=\"compatibilityMode\" w:uri=\"http://schemas.microsoft.com/office/word\" w:val=\"15\"/></w:compat>\
         </w:settings>"
    )
}

fn footnotes(notes: &str) -> String {
    format!(
        "<w:footnotes xmlns:w=\"{TEXT}\">\
         <w:footnote w:type=\"separator\" w:id=\"-1\"><w:p><w:r><w:separator/></w:r></w:p></w:footnote>\
         <w:footnote w:type=\"continuationSeparator\" w:id=\"0\"><w:p><w:r><w:continuationSeparator/></w:r></w:p></w:footnote>\n\
         {notes}</w:footnotes>"
    )
}

/// The number of the page, in the middle.
fn footer() -> String {
    format!(
        "<w:ftr xmlns:w=\"{TEXT}\"><w:p><w:pPr><w:pStyle w:val=\"Footer\"/></w:pPr>\
         <w:r><w:fldChar w:fldCharType=\"begin\"/></w:r>\
         <w:r><w:instrText xml:space=\"preserve\"> PAGE </w:instrText></w:r>\
         <w:r><w:fldChar w:fldCharType=\"separate\"/></w:r><w:r><w:t>1</w:t></w:r>\
         <w:r><w:fldChar w:fldCharType=\"end\"/></w:r></w:p></w:ftr>"
    )
}

/// A style of paragraphs, of which the names that Word knows are in English in every
/// language.
struct Style {
    id: &'static str,
    name: &'static str,
    /// The properties of the paragraph, in the order of the schema.
    paragraph: &'static str,
    /// Those of its letters.
    letters: &'static str,
}

/// A LitRPG box.
const GAME_BOX: Style = Style {
    id: "LitRPG",
    name: "LitRPG",
    paragraph: "<w:keepLines/><w:pBdr><w:top w:val=\"single\" w:sz=\"4\" w:space=\"6\" w:color=\"808080\"/>\
         <w:left w:val=\"single\" w:sz=\"4\" w:space=\"6\" w:color=\"808080\"/>\
         <w:bottom w:val=\"single\" w:sz=\"4\" w:space=\"6\" w:color=\"808080\"/>\
         <w:right w:val=\"single\" w:sz=\"4\" w:space=\"6\" w:color=\"808080\"/></w:pBdr>\
         <w:shd w:val=\"clear\" w:color=\"auto\" w:fill=\"F2F2F2\"/>\
         <w:spacing w:before=\"240\" w:after=\"240\" w:line=\"240\" w:lineRule=\"auto\"/>",
    letters: "<w:rFonts w:ascii=\"Courier New\" w:hAnsi=\"Courier New\" w:cs=\"Courier New\"/><w:noProof/><w:sz w:val=\"20\"/>",
};

/// Source that Stesura does not understand.
const KEPT: Style = Style {
    id: "Kept",
    name: "Source Text",
    paragraph: "<w:spacing w:before=\"240\" w:after=\"240\"/>",
    letters: "",
};

/// The words of a footnote.
const FOOTNOTE_TEXT: Style = Style {
    id: "FootnoteText",
    name: "footnote text",
    paragraph: "<w:spacing w:line=\"240\" w:lineRule=\"auto\"/>",
    letters: "<w:sz w:val=\"20\"/>",
};

const STYLES: [Style; 16] = [
    Style {
        id: "Title",
        name: "Title",
        paragraph: "<w:spacing w:before=\"4800\" w:after=\"480\"/><w:jc w:val=\"center\"/>",
        letters: "<w:sz w:val=\"52\"/>",
    },
    Style {
        id: "Author",
        name: "Author",
        paragraph: "<w:jc w:val=\"center\"/>",
        letters: "<w:sz w:val=\"28\"/>",
    },
    Style {
        id: "Heading1",
        name: "heading 1",
        paragraph: "<w:keepNext/><w:spacing w:before=\"1200\" w:after=\"720\"/><w:jc w:val=\"center\"/><w:outlineLvl w:val=\"0\"/>",
        letters: "<w:sz w:val=\"36\"/>",
    },
    Style {
        id: "Heading2",
        name: "heading 2",
        paragraph: "<w:keepNext/><w:spacing w:before=\"1200\" w:after=\"720\"/><w:jc w:val=\"center\"/><w:outlineLvl w:val=\"1\"/>",
        letters: "<w:sz w:val=\"36\"/>",
    },
    Style {
        id: "FrontHeading",
        name: "Front Heading",
        paragraph: "<w:keepNext/><w:spacing w:before=\"1200\" w:after=\"720\"/><w:jc w:val=\"center\"/>",
        letters: "<w:sz w:val=\"36\"/>",
    },
    Style {
        id: "TOC1",
        name: "toc 1",
        paragraph: "<w:spacing w:before=\"120\"/>",
        letters: "",
    },
    Style {
        id: "TOC2",
        name: "toc 2",
        paragraph: "<w:ind w:left=\"360\"/>",
        letters: "",
    },
    Style {
        id: "BodyText",
        name: "Body Text",
        paragraph: "<w:ind w:firstLine=\"360\"/><w:jc w:val=\"both\"/>",
        letters: "",
    },
    Style {
        id: "FirstParagraph",
        name: "First Paragraph",
        paragraph: "<w:jc w:val=\"both\"/>",
        letters: "",
    },
    Style {
        id: "Centred",
        name: "Centred",
        paragraph: "<w:jc w:val=\"center\"/>",
        letters: "",
    },
    Style {
        id: "Verse",
        name: "Verse",
        paragraph: "<w:spacing w:before=\"240\" w:after=\"240\"/><w:ind w:left=\"720\" w:right=\"720\"/>",
        letters: "",
    },
    Style {
        id: "SceneBreak",
        name: "Scene Break",
        paragraph: "<w:keepNext/><w:spacing w:before=\"240\" w:after=\"240\"/><w:jc w:val=\"center\"/>",
        letters: "",
    },
    GAME_BOX,
    KEPT,
    FOOTNOTE_TEXT,
    Style {
        id: "Footer",
        name: "footer",
        paragraph: "<w:spacing w:line=\"240\" w:lineRule=\"auto\"/><w:jc w:val=\"center\"/>",
        letters: "<w:sz w:val=\"20\"/>",
    },
];

/// The `styles` of a document in `font` and `language`, whose lines are `line` high: 240
/// is one line, 480 two.
fn styles(styles: &[Style], font: &str, language: &str, line: u32) -> String {
    let font = escape(font);
    let styles: String = styles
        .iter()
        .map(|style| {
            format!(
                "<w:style w:type=\"paragraph\"{} w:styleId=\"{}\"><w:name w:val=\"{}\"/>\
                 <w:basedOn w:val=\"Normal\"/><w:qFormat/>\
                 <w:pPr>{}</w:pPr><w:rPr>{}</w:rPr></w:style>\n",
                if is_built_in(style.name) {
                    ""
                } else {
                    " w:customStyle=\"1\""
                },
                style.id,
                style.name,
                style.paragraph,
                style.letters,
            )
        })
        .collect();
    format!(
        "<w:styles xmlns:w=\"{TEXT}\"><w:docDefaults><w:rPrDefault><w:rPr>\
         <w:rFonts w:ascii=\"{font}\" w:hAnsi=\"{font}\" w:eastAsia=\"{font}\" w:cs=\"{font}\"/>\
         <w:sz w:val=\"24\"/><w:szCs w:val=\"24\"/><w:lang w:val=\"{language}\"/>\
         </w:rPr></w:rPrDefault><w:pPrDefault><w:pPr>\
         <w:spacing w:before=\"0\" w:after=\"0\" w:line=\"{line}\" w:lineRule=\"auto\"/>\
         </w:pPr></w:pPrDefault></w:docDefaults>\n\
         <w:style w:type=\"paragraph\" w:default=\"1\" w:styleId=\"Normal\"><w:name w:val=\"Normal\"/><w:qFormat/></w:style>\n\
         {styles}\
         <w:style w:type=\"character\" w:styleId=\"FootnoteReference\"><w:name w:val=\"footnote reference\"/>\
         <w:rPr><w:vertAlign w:val=\"superscript\"/></w:rPr></w:style></w:styles>"
    )
}

/// Whether Word has a style of this name.
fn is_built_in(name: &str) -> bool {
    matches!(name, "Title" | "Body Text") || name.starts_with(|first: char| first.is_lowercase())
}

#[cfg(test)]
mod tests {
    use super::super::archive::files;
    use super::super::printed::tests::*;
    use super::*;

    const CREATED: &str = "2026-12-27T20:00:00Z";

    fn part(book: &Publication, name: &str) -> String {
        let bytes = write(book, CREATED).unwrap();
        let found = files(&bytes).into_iter().find(|file| file.0 == name);
        String::from_utf8(found.unwrap_or_else(|| panic!("no {name}")).1).unwrap()
    }

    #[track_caller]
    fn assert_holds(text: &str, parts: &[&str]) {
        for part in parts {
            assert!(text.contains(part), "{part}\nin\n{text}");
        }
    }

    #[test]
    fn each_piece_has_its_style() {
        let text = part(&rich_book(), "word/document.xml");
        assert_holds(
            &text,
            &[
                "<w:pStyle w:val=\"Title\"/></w:pPr><w:r><w:t xml:space=\"preserve\">Il ponte &amp; ",
                "<w:pStyle w:val=\"Author\"/>",
                "<w:pStyle w:val=\"Centred\"/><w:pageBreakBefore/></w:pPr>",
                "<w:pStyle w:val=\"FrontHeading\"/><w:pageBreakBefore/></w:pPr>",
                "<w:pStyle w:val=\"Heading2\"/><w:pageBreakBefore/></w:pPr><w:bookmarkStart w:id=\"4\" w:name=\"page_5\"/>\
                 <w:r><w:t xml:space=\"preserve\">Capitolo uno</w:t></w:r><w:r><w:br/></w:r>\
                 <w:r><w:t xml:space=\"preserve\">A &amp; B</w:t></w:r>",
                "<w:r><w:rPr><w:b/><w:i/></w:rPr><w:t xml:space=\"preserve\">tre</w:t></w:r>",
                "<w:rPr><w:u w:val=\"single\"/></w:rPr>",
                "<w:rPr><w:strike/></w:rPr>",
                "<w:pStyle w:val=\"BodyText\"/></w:pPr><w:r><w:t xml:space=\"preserve\">Due </w:t></w:r>",
                "<w:t xml:space=\"preserve\">&lt;</w:t>",
                "<w:pStyle w:val=\"SceneBreak\"/>",
                "<w:pStyle w:val=\"FirstParagraph\"/><w:jc w:val=\"center\"/></w:pPr>",
                "<w:pStyle w:val=\"Verse\"/>",
                "HP   10</w:t></w:r><w:r><w:br/></w:r><w:r></w:r><w:r><w:br/></w:r>",
                "<w:pStyle w:val=\"Kept\"/>",
            ],
        );
        // Every style in the text is one the document defines.
        let styles = part(&rich_book(), "word/styles.xml");
        for used in text.split("<w:pStyle w:val=\"").skip(1) {
            let id = used.split('"').next().unwrap();
            assert!(styles.contains(&format!("w:styleId=\"{id}\"")), "{id}");
        }
    }

    #[test]
    fn each_footnote_has_its_words_in_the_footnotes() {
        let book = rich_book();
        let text = part(&book, "word/document.xml");
        let notes = part(&book, "word/footnotes.xml");
        for number in 1..=3 {
            let reference = format!("<w:footnoteReference w:id=\"{number}\"/>");
            assert_eq!(text.matches(&reference).count(), 1);
            assert_eq!(
                notes
                    .matches(&format!("<w:footnote w:id=\"{number}\">"))
                    .count(),
                1
            );
        }
        assert_holds(
            &notes,
            &["<w:i/></w:rPr><w:t xml:space=\"preserve\">nota</w:t>"],
        );
    }

    #[test]
    fn the_contents_lead_to_the_headings() {
        let text = part(&rich_book(), "word/document.xml");
        for target in text.split("w:anchor=\"").skip(1) {
            let name = target.split('"').next().unwrap();
            assert!(text.contains(&format!("w:name=\"{name}\"")), "{name}");
        }
        assert_eq!(text.matches("<w:hyperlink").count(), 5);
        assert_eq!(text.matches("w:fldCharType=\"begin\"").count(), 1);
        assert_eq!(text.matches("w:fldCharType=\"end\"").count(), 1);
    }

    #[test]
    fn a_chapter_alone_has_no_title_page() {
        let mut chapter = publication(&[(
            ChapterKind::Chapter,
            heading(Some("Capitolo tre"), None),
            "Uno.\n",
        )]);
        chapter.has_title_page = false;
        chapter.language = "en-US".to_owned();
        let text = part(&chapter, "word/document.xml");
        assert!(
            !text.contains("\"Title\"") && !text.contains("titlePg"),
            "{text}"
        );
        assert_holds(&text, &["<w:pStyle w:val=\"Heading1\"/>", "w:w=\"12240\""]);
    }

    #[test]
    fn the_language_and_the_font_are_those_of_the_book() {
        let styles = part(&rich_book(), "word/styles.xml");
        assert_holds(
            &styles,
            &["<w:lang w:val=\"it-IT\"/>", "w:ascii=\"Gelasio\""],
        );
        assert_holds(
            &part(&rich_book(), "docProps/core.xml"),
            &["<dc:creator>Anna &lt;Rossi&gt;</dc:creator>", CREATED],
        );
    }

    #[test]
    fn no_secret_is_in_any_file() {
        for (name, content) in files(&write(&rich_book(), CREATED).unwrap()) {
            let text = String::from_utf8(content).unwrap();
            assert!(
                !text.contains("chi parla") && !text.contains("0abc"),
                "{name}"
            );
        }
    }

    #[test]
    fn a_tab_is_an_element() {
        assert_eq!(
            words("a\tb"),
            "<w:r><w:t xml:space=\"preserve\">a</w:t><w:tab/><w:t xml:space=\"preserve\">b</w:t></w:r>"
        );
    }
}
