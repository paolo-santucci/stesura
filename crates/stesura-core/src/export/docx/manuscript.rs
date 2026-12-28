//! The Word document of Manuscript Format (EXP-03).
//!
//! The title page is a section without a header, and the story the next one, whose
//! numbers start at 1. A short story is one section whose first page has no header.

use super::{
    package, styles, words, Look, Style, Text, FOOTNOTE_TEXT, GAME_BOX, INCH, KEPT, RELATIONS, TEXT,
};
use crate::export::manuscript_format::{is_kept, ManuscriptFormat};
use crate::export::printed::pages;
use crate::export::process::ExportError;
use crate::export::xml::escape;

const LOOK: Look = Look {
    scene_break: "#",
    unindented: "<w:ind w:firstLine=\"0\"/>",
    above_heading: Some("AboveHeading"),
};
const HEADING: &str = "<w:keepNext/><w:spacing w:after=\"480\"/><w:jc w:val=\"center\"/>";
const INDENTED: &str = "<w:ind w:firstLine=\"720\"/>";

const STYLES: [Style; 17] = [
    style(
        "Contact",
        "Contact",
        "<w:spacing w:line=\"240\" w:lineRule=\"auto\"/>",
    ),
    style("Title", "Title", "<w:jc w:val=\"center\"/>"),
    style("Byline", "Byline", "<w:spacing w:after=\"480\"/><w:jc w:val=\"center\"/>"),
    style(
        "Heading1",
        "heading 1",
        "<w:keepNext/><w:spacing w:after=\"480\"/><w:jc w:val=\"center\"/><w:outlineLvl w:val=\"0\"/>",
    ),
    style(
        "Heading2",
        "heading 2",
        "<w:keepNext/><w:spacing w:after=\"480\"/><w:jc w:val=\"center\"/><w:outlineLvl w:val=\"1\"/>",
    ),
    style("FrontHeading", "Front Heading", HEADING),
    // A third of the way down the page.
    style("AboveHeading", "Above Heading", "<w:keepNext/><w:spacing w:line=\"4300\" w:lineRule=\"exact\"/>"),
    style("BodyText", "Body Text", INDENTED),
    style("FirstParagraph", "First Paragraph", INDENTED),
    style("Centred", "Centred", "<w:jc w:val=\"center\"/>"),
    style("Verse", "Verse", "<w:ind w:left=\"720\" w:right=\"720\"/>"),
    style("SceneBreak", "Scene Break", "<w:keepNext/><w:jc w:val=\"center\"/>"),
    style("End", "End", "<w:spacing w:before=\"480\"/><w:jc w:val=\"center\"/>"),
    style("Header", "header", "<w:spacing w:line=\"240\" w:lineRule=\"auto\"/><w:jc w:val=\"right\"/>"),
    GAME_BOX,
    KEPT,
    FOOTNOTE_TEXT,
];

const fn style(id: &'static str, name: &'static str, paragraph: &'static str) -> Style {
    Style {
        id,
        name,
        paragraph,
        letters: "",
    }
}

/// The bytes of the document of `manuscript`, made at `created` (RFC 3339, in UTC).
///
/// # Errors
/// [`ExportError::Working`] when the archive cannot be made.
pub(in crate::export) fn write(
    manuscript: &ManuscriptFormat,
    created: &str,
) -> Result<Vec<u8>, ExportError> {
    let publication = &manuscript.publication;
    let (width, height) = publication.office_sheet();
    let is_short = manuscript.short_story().is_some();
    let mut text = Text::new(LOOK);
    title_page(&mut text, manuscript, (width, height));
    let sheet = |more: &str| {
        format!(
            "<w:sectPr>{more}<w:pgSz w:w=\"{width}\" w:h=\"{height}\"/>\
             <w:pgMar w:top=\"{INCH}\" w:right=\"{INCH}\" w:bottom=\"{INCH}\" w:left=\"{INCH}\" \
             w:header=\"720\" w:footer=\"720\" w:gutter=\"0\"/>",
        )
    };
    if !is_short {
        text.body.push_str(&format!(
            "<w:p><w:pPr><w:pStyle w:val=\"Contact\"/>{}</w:sectPr></w:pPr></w:p>\n",
            sheet("")
        ));
    }
    let pages: Vec<_> = pages(publication)
        .into_iter()
        .filter(|page| is_kept(page.kind))
        .collect();
    for (index, page) in pages.iter().enumerate() {
        if is_short {
            for piece in &page.pieces {
                text.piece(page.kind, piece, "");
            }
        } else {
            text.page(index, page, &pages);
        }
    }
    if let Some(end) = &manuscript.end {
        text.paragraph("End", "", &words(end));
    }
    // The header is the fourth part of the package.
    let story = sheet("<w:headerReference w:type=\"default\" r:id=\"rId4\"/>");
    let numbers = if is_short {
        "<w:pgNumType w:start=\"1\"/><w:titlePg/>"
    } else {
        "<w:pgNumType w:start=\"1\"/>"
    };
    let document = format!(
        "<w:document xmlns:w=\"{TEXT}\" xmlns:r=\"{RELATIONS}\"><w:body>\n{}\
         {story}{numbers}</w:sectPr></w:body></w:document>",
        text.body
    );
    let styles = styles(
        &STYLES,
        manuscript.font.word_family(),
        &publication.language_tag(),
        2 * 240,
    );
    package(
        publication,
        created,
        &document,
        &styles,
        &text.footnotes,
        ("header", &header(&manuscript.header())),
    )
}

/// The address and the count of the words at the top, the title halfway down.
fn title_page(text: &mut Text, manuscript: &ManuscriptFormat, (width, height): (u32, u32)) {
    /// About the height of a line of an address.
    const LINE: u32 = 276;
    let tab = format!(
        "<w:tabs><w:tab w:val=\"right\" w:pos=\"{}\"/></w:tabs>",
        width - 2 * INCH
    );
    let first = manuscript.contact.first().map_or("", String::as_str);
    let line = format!("{first}\t{}", manuscript.words);
    text.paragraph("Contact", &tab, &words(&line));
    for line in manuscript.contact.iter().skip(1) {
        text.paragraph("Contact", "", &words(line));
    }
    let lines = u32::try_from(manuscript.contact.len().max(1)).unwrap_or(u32::MAX);
    let before = ((height - 2 * INCH) / 2).saturating_sub(lines.saturating_mul(LINE));
    let spacing = format!("<w:spacing w:before=\"{before}\"/>");
    text.paragraph("Title", &spacing, &words(&manuscript.publication.title));
    let byline = manuscript.byline.as_deref().unwrap_or_default();
    text.paragraph("Byline", "", &words(byline));
}

/// The `start` of the header and the number of the page.
fn header(start: &str) -> String {
    format!(
        "<w:hdr xmlns:w=\"{TEXT}\"><w:p><w:pPr><w:pStyle w:val=\"Header\"/></w:pPr>\
         <w:r><w:t xml:space=\"preserve\">{}</w:t></w:r>\
         <w:r><w:fldChar w:fldCharType=\"begin\"/></w:r>\
         <w:r><w:instrText xml:space=\"preserve\"> PAGE </w:instrText></w:r>\
         <w:r><w:fldChar w:fldCharType=\"separate\"/></w:r><w:r><w:t>1</w:t></w:r>\
         <w:r><w:fldChar w:fldCharType=\"end\"/></w:r></w:p></w:hdr>",
        escape(start)
    )
}

#[cfg(test)]
mod tests {
    use super::super::super::archive::files;
    use super::super::super::manuscript_format::tests::{manuscript, short_story};
    use super::super::super::manuscript_format::ManuscriptFont;
    use super::super::super::printed::tests::rich_book;
    use super::*;

    fn part(manuscript: &ManuscriptFormat, name: &str) -> String {
        let bytes = write(manuscript, "2026-12-28T10:00:00Z").unwrap();
        let found = files(&bytes).into_iter().find(|file| file.0 == name);
        String::from_utf8(found.unwrap_or_else(|| panic!("no {name}")).1).unwrap()
    }

    #[test]
    fn the_title_page_has_no_header_and_the_story_starts_at_page_one() {
        let text = part(&manuscript(rich_book()), "word/document.xml");
        let sections: Vec<&str> = text.split("<w:sectPr>").skip(1).collect();
        assert_eq!(sections.len(), 2, "{text}");
        assert!(!sections[0].starts_with("<w:headerReference"));
        assert!(sections[1].contains("headerReference") && sections[1].contains("w:start=\"1\""));
        for present in [
            "Anna &lt;Rossi&gt;</w:t><w:tab/><w:t xml:space=\"preserve\">circa 48.000 parole",
            ">di A. Rossi<",
            "<w:pStyle w:val=\"SceneBreak\"/></w:pPr><w:r><w:t xml:space=\"preserve\">#</w:t>",
            "<w:pStyle w:val=\"End\"/></w:pPr><w:r><w:t xml:space=\"preserve\">FINE</w:t>",
        ] {
            assert!(text.contains(present), "{present}\nin\n{text}");
        }
        for absent in ["Indice", "TOC", "chi parla", "A </w:t>"] {
            assert!(!text.contains(absent), "{absent}\nin\n{text}");
        }
    }

    #[test]
    fn a_short_story_is_one_section_whose_first_page_has_no_header() {
        let text = part(&manuscript(short_story()), "word/document.xml");
        assert_eq!(text.matches("<w:sectPr>").count(), 1);
        assert!(text.contains("<w:titlePg/>") && !text.contains("pageBreakBefore"));
        assert!(!text.contains("Mio."));
    }

    #[test]
    fn the_look_is_that_of_the_manuscript() {
        let mut own = manuscript(rich_book());
        own.font = ManuscriptFont::Courier;
        let styles = part(&own, "word/styles.xml");
        assert!(styles.contains("w:ascii=\"Courier New\"") && styles.contains("w:line=\"480\""));
        let header = part(&own, "word/header.xml");
        assert!(
            header.contains("Rossi / IL PONTE &amp; L'&quot;ACQUA&quot; / </w:t>"),
            "{header}"
        );
        // Every style in the text is one the document defines.
        for used in part(&own, "word/document.xml")
            .split("<w:pStyle w:val=\"")
            .skip(1)
        {
            let id = used.split('"').next().unwrap();
            assert!(styles.contains(&format!("w:styleId=\"{id}\"")), "{id}");
        }
    }
}
