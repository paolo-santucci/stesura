//! Reads the XML of Final Draft. Only the text and what each paragraph is count: the
//! settings of the application and the reports of a production are not read.

use super::super::docx::xml::{for_each_child, Element, Node};
use super::super::notices::{Notice, Notices};
use super::super::ImportError;
use crate::document::model::{
    Block, Body, LineEnding, Paragraph, ParagraphStyle, ScriptElement, SectionMark, TitleField,
};
use crate::document::script::{content_of, Leaf, LeafMarks};

type Characters = Vec<(LeafMarks, char)>;

/// The screenplay in `bytes`.
///
/// # Errors
/// [`ImportError::Damaged`] and [`ImportError::TooLarge`].
pub(super) fn read(bytes: &[u8], notices: &mut Notices) -> Result<Body, ImportError> {
    let (mut title, mut script) = (None, None);
    for_each_child(bytes, None, |part| {
        match part.name.as_str() {
            "Content" => script = Some(part),
            "TitlePage" => title = part.child("Content").cloned(),
            _ => {}
        }
        Ok(())
    })?;
    let script = script.ok_or(ImportError::Damaged)?;
    let mut lines = title.map_or_else(Vec::new, |title| title_page(&title));
    paragraphs(&script, notices, &mut lines);
    let blocks = lines.into_iter().map(|(element, characters)| {
        let leaves = characters
            .into_iter()
            .map(|(marks, c)| (marks, Leaf::Char(c)));
        let style = ParagraphStyle::Script(element);
        let paragraph = Paragraph::new(style, content_of(leaves.collect())?)?;
        Ok(Block::Paragraph(paragraph))
    });
    let blocks: crate::Result<Vec<Block>> = blocks.collect();
    let blocks = blocks.map_err(|_| ImportError::Damaged)?;
    if blocks.is_empty() {
        return Err(ImportError::Empty);
    }
    Body::new(SectionMark::Unmarked, blocks, LineEnding::Newline)
        .and_then(Body::of_script)
        .map_err(|_| ImportError::Damaged)
}

/// The lines of the title page. Final Draft only says where each stands: the first in
/// the middle is the title, what says "by" comes next and the name after it; the
/// contact is on the left and the draft on the right.
fn title_page(content: &Element) -> Vec<(ScriptElement, Characters)> {
    let mut found: Vec<(TitleField, Characters)> = Vec::new();
    let mut middle = TitleField::Title;
    for own in content.elements().filter(|own| own.name == "Paragraph") {
        let characters = one_line(characters(own));
        if characters.is_empty() {
            continue;
        }
        let words: String = characters.iter().map(|(_, c)| c).collect();
        let field = match own.attribute("Alignment") {
            Some("Center") => {
                let is_credit = words
                    .to_lowercase()
                    .split_whitespace()
                    .any(|w| w == "by" || w == "di");
                let field = match middle {
                    TitleField::Credit if !is_credit => TitleField::Author,
                    field => field,
                };
                middle = match field {
                    TitleField::Title => TitleField::Credit,
                    TitleField::Credit => TitleField::Author,
                    _ => TitleField::Source,
                };
                field
            }
            Some("Right") => TitleField::Draft,
            _ => TitleField::Contact,
        };
        found.push((field, characters));
    }
    // The fields are together, in the order of the title page.
    let place = |field: &TitleField| TitleField::ALL.iter().position(|own| own == field);
    found.sort_by_key(|(field, _)| place(field));
    let element = |(field, characters)| (ScriptElement::Title(field), characters);
    found.into_iter().map(element).collect()
}

/// Adds the paragraphs directly in `content`, and those of speeches side by side, to
/// `lines`.
fn paragraphs(
    content: &Element,
    notices: &mut Notices,
    lines: &mut Vec<(ScriptElement, Characters)>,
) {
    for own in content.elements().filter(|own| own.name == "Paragraph") {
        for inner in own.elements() {
            match inner.name.as_str() {
                "DualDialogue" => paragraphs(inner, notices, lines),
                "ScriptNote" => notices.add(Notice::Comments),
                _ => {}
            }
        }
        let characters = characters(own);
        if characters.is_empty() && own.child("DualDialogue").is_some() {
            continue;
        }
        let is_centred = own.attribute("Alignment") == Some("Center");
        let element = match own.attribute("Type").unwrap_or_default() {
            "Scene Heading" => ScriptElement::SceneHeading(SectionMark::Unmarked),
            "Character" => ScriptElement::Character,
            "Parenthetical" => ScriptElement::Parenthetical,
            "Dialogue" | "Singing" | "Lyrics" => ScriptElement::Dialogue,
            "Transition" => ScriptElement::Transition,
            "Shot" => ScriptElement::Shot,
            "New Act" | "End of Act" => ScriptElement::Centered,
            _ if is_centred => ScriptElement::Centered,
            _ => ScriptElement::Action,
        };
        if own.attribute("StartsNewPage") == Some("Yes") && !lines.is_empty() {
            lines.push((ScriptElement::PageBreak, Vec::new()));
        }
        if element != ScriptElement::Action {
            let mut characters = one_line(characters);
            // Final Draft shows these in capitals, however they were typed.
            if matches!(
                element,
                ScriptElement::SceneHeading(_) | ScriptElement::Transition | ScriptElement::Shot
            ) {
                let capitals = characters
                    .into_iter()
                    .flat_map(|(marks, c)| c.to_uppercase().map(move |capital| (marks, capital)));
                characters = capitals.collect();
            }
            lines.push((element, characters));
            continue;
        }
        let mut next = ScriptElement::Action;
        for line in characters.split(|(_, c)| *c == '\n') {
            lines.push((next, line.to_vec()));
            next = if line.is_empty() {
                ScriptElement::Action
            } else {
                ScriptElement::ActionLine
            };
        }
    }
}

/// The characters of a paragraph with their marks; a line break is a line feed.
fn characters(paragraph: &Element) -> Characters {
    let mut found = Vec::new();
    for own in paragraph.elements().filter(|own| own.name == "Text") {
        let style = own.attribute("Style").unwrap_or_default();
        let has = |name| style.split('+').any(|own| own.trim() == name);
        let marks = LeafMarks {
            strong: has("Bold"),
            emphasis: has("Italic"),
            underline: has("Underline"),
        };
        let texts = own.children.iter().filter_map(|child| match child {
            Node::Text(text) => Some(text.as_str()),
            Node::Element(_) => None,
        });
        // What the model reserves or cannot be seen is left out.
        let shown = texts.flat_map(str::chars).filter_map(|c| match c {
            '\n' => Some('\n'),
            '\t' | '\u{2028}' | '\u{2029}' => Some(' '),
            '\u{fffc}' | '\u{feff}' | '\u{ad}' => None,
            c => (!c.is_control()).then_some(c),
        });
        found.extend(shown.map(|c| (marks, c)));
    }
    found
}

/// `characters` on one line, without the space at its ends.
fn one_line(characters: Characters) -> Characters {
    let mut line: Characters = characters
        .into_iter()
        .map(|(marks, c)| (marks, if c == '\n' { ' ' } else { c }))
        .collect();
    while line.last().is_some_and(|(_, c)| c.is_whitespace()) {
        line.pop();
    }
    let start = line.iter().take_while(|(_, c)| c.is_whitespace()).count();
    line.drain(..start);
    line
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fountain;

    fn source(xml: &str) -> (String, Notices) {
        let mut notices = Notices::default();
        let body = read(xml.as_bytes(), &mut notices).unwrap();
        let source = fountain::write(&body, fountain::Identities::Apart);
        (source, notices)
    }

    #[test]
    fn a_file_of_final_draft_is_read() {
        let xml = "<?xml version=\"1.0\"?>\n<FinalDraft DocumentType=\"Script\">\n<Content>\
            <Paragraph Type=\"Scene Heading\" Number=\"1\"><SceneProperties Length=\"1/8\"/>\
            <Text>Int. ferry - night</Text></Paragraph>\
            <Paragraph Type=\"Action\"><ScriptNote ID=\"1\"><Paragraph><Text>why?</Text></Paragraph>\
            </ScriptNote><Text>He </Text><Text Style=\"Bold+Italic\">waits</Text><Text>.</Text></Paragraph>\
            <Paragraph><DualDialogue><Paragraph Type=\"Character\"><Text>ELIO</Text></Paragraph>\
            <Paragraph Type=\"Dialogue\"><Text>Go.</Text></Paragraph></DualDialogue></Paragraph>\
            <Paragraph Type=\"General\"><Text>And so on &amp; on.</Text></Paragraph>\
            </Content><Watermarking/></FinalDraft>";
        let (source, notices) = source(xml);
        assert_eq!(
            source,
            "INT. FERRY - NIGHT\n\nHe ***waits***.\n\nELIO\nGo.\n\nAnd so on & on.\n"
        );
        assert_eq!(notices.iter().collect::<Vec<_>>(), [(Notice::Comments, 1)]);
    }

    #[test]
    fn a_title_page_without_a_credit_has_a_name() {
        let line = |alignment: &str, text: &str| {
            format!("<Paragraph Alignment=\"{alignment}\"><Text>{text}</Text></Paragraph>")
        };
        let xml = format!(
            "<FinalDraft><Content><Paragraph Type=\"Action\"><Text>One.</Text></Paragraph></Content>\
             <TitlePage><Content>{}{}{}{}{}</Content></TitlePage></FinalDraft>",
            line("Center", ""),
            line("Center", "NIGHT FERRY"),
            line("Center", "E. Marini"),
            line("Right", "Second draft"),
            line("Left", "Livorno"),
        );
        assert_eq!(
            source(&xml).0,
            "Title: NIGHT FERRY\nAuthor: E. Marini\nContact: Livorno\nDraft date: Second draft\n\nOne.\n"
        );
    }
}
