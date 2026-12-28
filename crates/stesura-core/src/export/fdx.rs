//! A screenplay as a Final Draft file, version 1 of its XML (SCR-06).

use super::xml::escape;
use crate::document::model::{Body, ScriptElement, TitleField};
use crate::screenplay::printed::{printed, runs, LeafMarks, PrintedParagraph};

/// The XML of the screenplay `body`, without notes and placeholders.
pub(super) fn write(body: &Body) -> String {
    let paragraphs = printed(body);
    let title = paragraphs
        .iter()
        .take_while(|own| own.element.is_title())
        .count();
    let (title, script) = paragraphs.split_at(title);
    let mut xml = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"no\"?>\n\
         <FinalDraft DocumentType=\"Script\" Template=\"No\" Version=\"1\">\n  <Content>\n",
    );
    content(script, &mut xml);
    xml.push_str("  </Content>\n");
    if !title.is_empty() {
        xml.push_str("  <TitlePage>\n    <Content>\n");
        for own in title {
            let alignment = match own.element {
                ScriptElement::Title(TitleField::Contact) => "Left",
                ScriptElement::Title(TitleField::Draft) => "Right",
                _ => "Center",
            };
            let attributes = format!("Alignment=\"{alignment}\"");
            paragraph(&attributes, &[own], &mut xml);
        }
        xml.push_str("    </Content>\n  </TitlePage>\n");
    }
    xml.push_str("</FinalDraft>\n");
    xml
}

fn content(script: &[PrintedParagraph], xml: &mut String) {
    let mut starts_page = false;
    let mut next = 0;
    // Goes from paragraph to paragraph; the lines of one action are one paragraph.
    while let Some(own) = script.get(next) {
        next += 1;
        let (kind, centred) = match own.element {
            ScriptElement::PageBreak => {
                starts_page = true;
                continue;
            }
            ScriptElement::SceneHeading(_) => ("Scene Heading", false),
            ScriptElement::Character => ("Character", false),
            ScriptElement::Parenthetical => ("Parenthetical", false),
            ScriptElement::Dialogue => ("Dialogue", false),
            ScriptElement::Transition => ("Transition", false),
            ScriptElement::Shot => ("Shot", false),
            ScriptElement::Centered => ("Action", true),
            _ => ("Action", false),
        };
        let mut lines = vec![own];
        while let Some(line) = script
            .get(next)
            .filter(|line| line.element == ScriptElement::ActionLine)
        {
            lines.push(line);
            next += 1;
        }
        let mut attributes = format!("Type=\"{kind}\"");
        if centred {
            attributes.push_str(" Alignment=\"Center\"");
        }
        if std::mem::take(&mut starts_page) {
            attributes.push_str(" StartsNewPage=\"Yes\"");
        }
        paragraph(&attributes, &lines, xml);
    }
}

/// Adds a paragraph with these `lines` to `xml`.
fn paragraph(attributes: &str, lines: &[&PrintedParagraph], xml: &mut String) {
    xml.push_str(&format!("    <Paragraph {attributes}>\n"));
    let mut characters = lines[0].characters.clone();
    for line in &lines[1..] {
        characters.push((LeafMarks::default(), '\n'));
        characters.extend(line.characters.iter().copied());
    }
    for (marks, text) in runs(&characters) {
        let styles = [
            (marks.strong, "Bold"),
            (marks.emphasis, "Italic"),
            (marks.underline, "Underline"),
        ];
        let styles = styles.iter().filter(|(has, _)| *has).map(|(_, name)| *name);
        let style = styles.collect::<Vec<_>>().join("+");
        let style = match style.as_str() {
            "" => String::new(),
            style => format!(" Style=\"{style}\""),
        };
        xml.push_str(&format!("      <Text{style}>{}</Text>\n", escape(&text)));
    }
    if characters.is_empty() {
        xml.push_str("      <Text></Text>\n");
    }
    xml.push_str("    </Paragraph>\n");
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fountain;

    #[test]
    fn every_element_has_its_paragraph() {
        let source = "Title: **A & B**\nContact: Elio\n\nINT. A - DAY\n\nOne.\n_Two._\n\nELIO\n\
                      (beat)\nGo [[a note]]*now*.\n\n===\n\n> THE END <\n\nCUT TO:\n";
        let xml = write(&fountain::parse(source));
        let lines: Vec<&str> = xml.lines().map(str::trim).collect();
        assert_eq!(
            lines[2..lines.len() - 1],
            [
                "<Content>",
                "<Paragraph Type=\"Scene Heading\">",
                "<Text>INT. A - DAY</Text>",
                "</Paragraph>",
                "<Paragraph Type=\"Action\">",
                "<Text>One.",
                "</Text>",
                "<Text Style=\"Underline\">Two.</Text>",
                "</Paragraph>",
                "<Paragraph Type=\"Character\">",
                "<Text>ELIO</Text>",
                "</Paragraph>",
                "<Paragraph Type=\"Parenthetical\">",
                "<Text>(beat)</Text>",
                "</Paragraph>",
                "<Paragraph Type=\"Dialogue\">",
                "<Text>Go </Text>",
                "<Text Style=\"Italic\">now</Text>",
                "<Text>.</Text>",
                "</Paragraph>",
                "<Paragraph Type=\"Action\" Alignment=\"Center\" StartsNewPage=\"Yes\">",
                "<Text>THE END</Text>",
                "</Paragraph>",
                "<Paragraph Type=\"Transition\">",
                "<Text>CUT TO:</Text>",
                "</Paragraph>",
                "</Content>",
                "<TitlePage>",
                "<Content>",
                "<Paragraph Alignment=\"Center\">",
                "<Text Style=\"Bold\">A &amp; B</Text>",
                "</Paragraph>",
                "<Paragraph Alignment=\"Left\">",
                "<Text>Elio</Text>",
                "</Paragraph>",
                "</Content>",
                "</TitlePage>",
            ]
        );
    }
}
