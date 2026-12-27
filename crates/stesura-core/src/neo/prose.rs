//! The text of NEO as bodies of Stesura.
//!
//! What a page of NEO shows is kept: the paragraphs and their looks, the marks, the
//! sections with their sketches, the placeholders and the footnotes. After the
//! conversion the text is read back from its Markdown and compared with the source,
//! letter by letter, so a page that did not arrive whole says so
//! ([`Converted::exact`]).

use super::identity::Identities;
use super::markup::{Look, Marks, Page, Run, Script, SourceParagraph};
use crate::document::model::{
    Block, Body, Inline, LineEnding, Mark, ParagraphStyle, PlaceholderId, SectionId, SectionMark,
    SpanAttributes, UnknownBlock,
};
use crate::document::styled::{paragraph, spanned_paragraph, stanza, Glyph, Styled};
use crate::document::SectionNote;
use crate::markdown::{footnote_source, parse_body, parse_item_body, serialise_body};
use std::collections::{BTreeMap, BTreeSet};

/// The sketch NEO keeps for a section.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct SourceSketch {
    pub(super) id: String,
    pub(super) text: String,
    pub(super) dismissed: bool,
}

/// The notes of the placeholders of a book, and which ones a page has shown.
#[derive(Clone, Debug, Default)]
pub(super) struct Reminders {
    pub(super) texts: BTreeMap<String, String>,
    /// The chapter each one belongs to, by its name in NEO.
    pub(super) chapters: BTreeMap<String, String>,
    pub(super) placed: BTreeSet<String>,
}

/// A page as Stesura keeps it.
#[derive(Clone, Debug)]
pub(super) struct Converted {
    pub(super) body: Body,
    pub(super) sections: Vec<SectionNote>,
    /// Whether everything on the page has its counterpart here.
    pub(super) exact: bool,
}

/// Converts the text of a chapter with the `sketches` of its sections.
pub(super) fn chapter(
    page: &Page,
    sketches: &[SourceSketch],
    ids: &mut Identities,
    reminders: &mut Reminders,
) -> Converted {
    let mut writer = Writer {
        ids,
        reminders,
        exact: !page.lossy,
    };
    let mut blocks = Vec::new();
    let mut first_section = SectionMark::Unmarked;
    let mut sections = Vec::new();
    for (index, section) in arranged(&page.paragraphs, sketches).into_iter().enumerate() {
        let mark = match section.sketch {
            Some(sketch) => {
                let id = SectionId::from_uuid(writer.ids.claim("section", &sketch.id));
                if !sketch.text.trim().is_empty() || sketch.dismissed {
                    sections.push(SectionNote {
                        id,
                        card: plain_item(&sketch.text),
                        dismissed: sketch.dismissed,
                    });
                }
                SectionMark::Marked(id)
            }
            None => SectionMark::Unmarked,
        };
        if index == 0 {
            first_section = mark;
        } else {
            blocks.push(Block::SectionBreak(mark));
        }
        blocks.extend(writer.blocks(&section.paragraphs));
    }
    let (body, whole) = finished(first_section, blocks);
    let written = page.paragraphs.iter().filter(|p| is_written(p));
    let exact = writer.exact && whole && same_letters(written, &body);
    Converted {
        body,
        sections,
        exact,
    }
}

/// Converts a text that is not a chapter: a note or a Darling. Its breaks stay as
/// text and it has no section of its own.
pub(super) fn item(page: &Page, ids: &mut Identities, reminders: &mut Reminders) -> (Body, bool) {
    let converted = chapter(page, &[], ids, reminders);
    let body = parse_item_body(&serialise_body(&converted.body));
    (body, converted.exact)
}

/// The body of a note written as plain text, one paragraph per line.
pub(super) fn plain_item(text: &str) -> Body {
    let lines = text.trim().split('\n').map(|line| {
        let kept = |c: &char| !matches!(c, '\r' | '\0' | '\u{FFFC}');
        let line: String = line.chars().filter(kept).collect();
        let content = match line.trim() {
            "" => Vec::new(),
            words => vec![Inline::Text(words.to_owned())],
        };
        crate::document::model::Paragraph::new(ParagraphStyle::Body, content).map(Block::Paragraph)
    });
    let blocks = lines.filter_map(Result::ok).collect();
    let (body, _) = finished(SectionMark::Unmarked, blocks);
    parse_item_body(&serialise_body(&body))
}

/// The text of a body for counting and comparing: a space for whatever is not text,
/// and the words of a box and of a raised or lowered letter without their marks.
pub(super) fn words_of(body: &Body) -> String {
    let mut text = String::new();
    for block in body.blocks() {
        match block {
            Block::Paragraph(paragraph) => add_words(paragraph.content(), &mut 0, &mut text),
            Block::Verse(verse) => {
                for line in verse.lines() {
                    add_words(line, &mut 0, &mut text);
                    text.push('\n');
                }
            }
            Block::SectionBreak(_) => {}
            Block::Unknown(unknown) if unknown.raw() == "***" => {}
            Block::Unknown(unknown) => match unknown.raw().strip_prefix("```") {
                // A box: its lines as they are, without the two fences.
                Some(source) => {
                    let lines = source.split_once('\n').map_or("", |(_, lines)| lines);
                    text.push_str(lines.rsplit_once('\n').map_or("", |(lines, _)| lines));
                }
                None => add_source_words(unknown.raw(), &mut 0, &mut text),
            },
        }
        text.push('\n');
    }
    text
}

/// How many placeholders a body has.
pub(super) fn placeholders_in(body: &Body) -> usize {
    let of_block = |block: &Block| match block {
        Block::Paragraph(paragraph) => placeholders_among(paragraph.content()),
        Block::Verse(verse) => verse.lines().iter().map(|l| placeholders_among(l)).sum(),
        Block::SectionBreak(_) | Block::Unknown(_) => 0,
    };
    body.blocks().iter().map(of_block).sum()
}

fn placeholders_among(content: &[Inline]) -> usize {
    let of_inline = |inline: &Inline| match inline {
        Inline::Placeholder { .. } => 1,
        Inline::Marked(_, children) | Inline::Span(_, children) => placeholders_among(children),
        Inline::Text(_) | Inline::Anchor(_) | Inline::Unknown(_) => 0,
    };
    content.iter().map(of_inline).sum()
}

/// Adds the words of `content`. `depth` tells how many brackets of a footnote are
/// open: the parser gives its two ends apart from the text between them.
fn add_words(content: &[Inline], depth: &mut usize, text: &mut String) {
    for inline in content {
        match inline {
            Inline::Text(words) if *depth == 0 => text.push_str(words),
            Inline::Text(_) => {}
            Inline::Marked(_, children) | Inline::Span(_, children) => {
                add_words(children, depth, text);
            }
            Inline::Placeholder { .. } | Inline::Anchor(_) => text.push(' '),
            Inline::Unknown(unknown) => add_source_words(unknown.raw(), depth, text),
        }
    }
}

/// The words of source that has no node: footnotes and placeholders are left out.
fn add_source_words(raw: &str, depth: &mut usize, text: &mut String) {
    let mut chars = raw.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' => {
                let escaped = chars.next();
                text.extend(escaped.filter(|_| *depth == 0));
            }
            '^' if chars.peek() == Some(&'[') && *depth == 0 => {
                chars.next();
                *depth = 1;
                text.push(' ');
            }
            '[' if *depth > 0 => *depth += 1,
            ']' if *depth > 0 => *depth -= 1,
            // The attributes of a span whose text holds such source.
            ']' if chars.peek() == Some(&'{') => while chars.next().is_some_and(|c| c != '}') {},
            '~' | '^' | '[' | ']' => {}
            c if *depth == 0 => text.push(c),
            _ => {}
        }
    }
}

/// One section of a page: the paragraphs the author wrote and the sketch it has.
struct Section<'a> {
    sketch: Option<&'a SourceSketch>,
    paragraphs: Vec<&'a SourceParagraph>,
}

/// Whether the paragraph is text of the author: not a break and not the stand-in of
/// a section.
fn is_written(paragraph: &SourceParagraph) -> bool {
    !matches!(paragraph.look, Look::Break | Look::Ghost)
}

/// The sections of a page as NEO arranges them: a section has the first sketch one of
/// its paragraphs names, and a sketch no paragraph names stands before the next one
/// that has a place, or at the end.
fn arranged<'a>(
    paragraphs: &'a [SourceParagraph],
    sketches: &'a [SourceSketch],
) -> Vec<Section<'a>> {
    let mut placed = BTreeSet::new();
    let mut sections: Vec<Section> = Vec::new();
    for part in paragraphs.split(|paragraph| paragraph.look == Look::Break) {
        let mut names = part.iter().filter_map(|p| p.section.as_deref());
        let sketch = names.find_map(|name| {
            let is_free =
                |(at, sketch): &(usize, &SourceSketch)| sketch.id == name && !placed.contains(at);
            let (at, sketch) = sketches.iter().enumerate().find(is_free)?;
            placed.insert(at);
            Some(sketch)
        });
        sections.push(Section {
            sketch,
            paragraphs: part.iter().filter(|p| is_written(p)).collect(),
        });
    }
    for (index, sketch) in sketches.iter().enumerate() {
        if placed.contains(&index) || sketch.text.trim().is_empty() {
            continue;
        }
        let next = sketches[index + 1..].iter().find_map(|later| {
            sections
                .iter()
                .position(|section| section.sketch.is_some_and(|has| has.id == later.id))
        });
        let section = Section {
            sketch: Some(sketch),
            paragraphs: Vec::new(),
        };
        sections.insert(next.unwrap_or(sections.len()), section);
    }
    sections
}

/// The body of `blocks`; one empty paragraph when there is nothing. `false` when the
/// blocks make no body, which the letters of the page then show as well.
fn finished(first_section: SectionMark, mut blocks: Vec<Block>) -> (Body, bool) {
    if blocks.is_empty() && first_section == SectionMark::Unmarked {
        return (parse_body(""), true);
    }
    // The parser reads an empty first paragraph and no paragraph alike; the shorter
    // one is what the editor writes.
    if let [Block::Paragraph(only)] = blocks.as_slice() {
        if only.content().is_empty() && first_section != SectionMark::Unmarked {
            blocks.clear();
        }
    }
    match Body::new(first_section, blocks, LineEnding::None) {
        // Read back, so that the letters compared are those on disk.
        Ok(body) => (parse_body(&serialise_body(&body)), true),
        Err(_) => (parse_body(""), false),
    }
}

fn same_letters<'a>(written: impl Iterator<Item = &'a SourceParagraph>, body: &Body) -> bool {
    let source = written.map(SourceParagraph::text).collect::<String>();
    // The signs around a raised or lowered letter can be read as text at one end only.
    let letters = |c: &char| !c.is_whitespace() && !matches!(c, '^' | '~');
    source
        .chars()
        .filter(letters)
        .eq(words_of(body).chars().filter(letters))
}

struct Writer<'a> {
    ids: &'a mut Identities,
    reminders: &'a mut Reminders,
    exact: bool,
}

impl Writer<'_> {
    /// The blocks of the paragraphs of one section.
    fn blocks(&mut self, paragraphs: &[&SourceParagraph]) -> Vec<Block> {
        let mut blocks = Vec::new();
        // Neighbours of one group are one stanza, one box, or paragraphs.
        let group = |p: &SourceParagraph| match p.look {
            // A stanza has no alignment, so an aligned line is a paragraph.
            Look::Poetry if p.align.is_none() => Look::Poetry,
            Look::Box => Look::Box,
            _ => Look::Prose,
        };
        for run in paragraphs.chunk_by(|a, b| group(a) == group(b)) {
            match group(run[0]) {
                Look::Poetry => self.stanzas(run, &mut blocks),
                Look::Box => blocks.push(self.litrpg_box(run)),
                _ => run.iter().for_each(|p| self.prose(p, &mut blocks)),
            }
        }
        blocks
    }

    /// A paragraph; a line break in it starts another one without an indent, which
    /// looks the same.
    fn prose(&mut self, source: &SourceParagraph, blocks: &mut Vec<Block>) {
        if source.is_blank() {
            blocks.extend(paragraph(ParagraphStyle::Body, Vec::new()).map(Block::Paragraph));
            return;
        }
        for (index, line) in self.lines(source).into_iter().enumerate() {
            let align = source.align.map(|align| format!(".{align}"));
            let built = match align.and_then(SpanAttributes::new) {
                Some(attributes) => spanned_paragraph(attributes, line),
                None if index > 0 || source.look == Look::Flush => {
                    paragraph(ParagraphStyle::Flush, line)
                }
                None => paragraph(ParagraphStyle::Body, line),
            };
            match built {
                Ok(paragraph) => blocks.push(Block::Paragraph(paragraph)),
                Err(_) => self.exact = false,
            }
        }
    }

    /// The stanzas of neighbouring lines of poetry; an empty line ends one.
    fn stanzas(&mut self, run: &[&SourceParagraph], blocks: &mut Vec<Block>) {
        let mut lines = Vec::new();
        for source in run {
            lines.extend(self.lines(source));
        }
        for group in lines.split(|line| is_blank(line)) {
            if group.is_empty() {
                continue;
            }
            match stanza(group.iter().cloned().map(set_in).collect()) {
                Ok(verse) => blocks.push(Block::Verse(verse)),
                Err(_) => self.exact = false,
            }
        }
    }

    /// The lines of a box as they are, in a code block (FILE-FORMAT.md).
    fn litrpg_box(&mut self, run: &[&SourceParagraph]) -> Block {
        let mut lines = Vec::new();
        for source in run {
            let mut line = String::new();
            for piece in &source.runs {
                match piece {
                    Run::Text(words, marks) => {
                        self.exact &= *marks == Marks::default();
                        line.push_str(words);
                    }
                    Run::LineBreak => lines.push(std::mem::take(&mut line)),
                    Run::Flag(..) | Run::Footnote(_) => self.exact = false,
                }
            }
            lines.push(line);
        }
        let ticks = |line: &String| line.chars().take_while(|c| *c == '`').count();
        let longest = lines.iter().map(ticks).max().unwrap_or(0);
        let fence = "`".repeat(if longest < 3 { 3 } else { longest + 1 });
        let text = lines.join("\n");
        Block::Unknown(UnknownBlock::new(format!(
            "{fence} litrpg\n{text}\n{fence}"
        )))
    }

    /// The lines of a paragraph, cut at its line breaks.
    fn lines(&mut self, source: &SourceParagraph) -> Vec<Vec<Styled>> {
        let mut lines = vec![Vec::new()];
        for run in &source.runs {
            let piece = match run {
                Run::LineBreak => {
                    lines.push(Vec::new());
                    continue;
                }
                Run::Text(words, marks) => self.text(words, *marks),
                Run::Flag(name, marks) => vec![self.placeholder(name, *marks)],
                Run::Footnote(note) => vec![Styled {
                    glyph: Glyph::Source(footnote_source(note)),
                    marks: Vec::new(),
                }],
            };
            if let Some(line) = lines.last_mut() {
                line.extend(piece);
            }
        }
        lines
    }

    fn text(&mut self, words: &str, marks: Marks) -> Vec<Styled> {
        if let Some(script) = marks.script {
            // The marks of Pandoc; Stesura shows them as they are.
            if words.chars().all(char::is_alphanumeric) {
                let mark = match script {
                    Script::Sub => '~',
                    Script::Super => '^',
                };
                return vec![Styled {
                    glyph: Glyph::Source(format!("{mark}{words}{mark}")),
                    marks: marks_of(marks),
                }];
            }
            self.exact = false;
        }
        let styled = |c| Styled {
            glyph: Glyph::Char(c),
            marks: marks_of(marks),
        };
        words.chars().map(styled).collect()
    }

    fn placeholder(&mut self, name: &str, marks: Marks) -> Styled {
        self.reminders.placed.insert(name.to_owned());
        let text = self.reminders.texts.get(name).map_or("", String::as_str);
        let reminder = one_line(text);
        Styled {
            glyph: Glyph::Placeholder {
                id: PlaceholderId::from_uuid(self.ids.claim("placeholder", name)),
                reminder: reminder.into_boxed_str(),
            },
            marks: marks_of(marks),
        }
    }
}

/// `text` on one line, without the characters the model reserves.
pub(super) fn one_line(text: &str) -> String {
    let kept = |c: &char| !matches!(c, '\0' | '\u{FFFC}');
    let text: String = text.chars().filter(kept).collect();
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn marks_of(marks: Marks) -> Vec<Mark> {
    [
        (marks.strong, Mark::Strong),
        (marks.emphasis, Mark::Emphasis),
        (marks.underline, Mark::Underline),
        (marks.strike, Mark::Strike),
    ]
    .into_iter()
    .filter_map(|(on, mark)| on.then_some(mark))
    .collect()
}

fn is_blank(line: &[Styled]) -> bool {
    line.iter()
        .all(|styled| matches!(styled.glyph, Glyph::Char(c) if c.is_whitespace()))
}

/// A line of poetry whose first spaces do not break: a line of a stanza never starts
/// with a plain one.
fn set_in(mut line: Vec<Styled>) -> Vec<Styled> {
    for styled in &mut line {
        let Glyph::Char(c @ (' ' | '\t' | '\u{A0}')) = &mut styled.glyph else {
            break;
        };
        *c = '\u{A0}';
        // Emphasis that starts with such a space cannot always be read back.
        styled.marks.clear();
    }
    line
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manuscript::count_words;
    use crate::neo::markup::read;

    fn sketch(id: &str, text: &str) -> SourceSketch {
        SourceSketch {
            id: id.into(),
            text: text.into(),
            dismissed: false,
        }
    }

    /// The Markdown of a page, checked for its letters and its words.
    fn markdown(html: &str) -> String {
        let page = read(html);
        let converted = chapter(
            &page,
            &[],
            &mut Identities::new("book-a"),
            &mut Reminders::default(),
        );
        assert!(converted.exact, "{html}");
        let source: Vec<String> = page.paragraphs.iter().map(SourceParagraph::text).collect();
        assert_eq!(
            count_words(&source.join("\n")),
            count_words(&words_of(&converted.body)),
            "{html}"
        );
        serialise_body(&converted.body)
    }

    #[test]
    fn every_look_has_its_spelling() {
        for (html, expected) in [
            ("", ""),
            ("<p><br></p>", ""),
            ("<p>Elisa <i>arrivò</i>.</p><p>Poi <b>no</b>.</p>", "Elisa *arrivò*.\n\nPoi **no**."),
            ("<p>a</p><p><br></p><p>b</p>", "a\n\n\n\nb"),
            ("<p class=\"flush\">Uno</p>", "[Uno]{.flush}"),
            ("<p style=\"text-align:center\">Uno <b>due</b></p>", "[Uno **due**]{.center}"),
            (
                "<p class=\"poetry\"><i>Il fiume</i></p><p class=\"poetry\"><i>  non risponde</i></p>\
                 <p class=\"poetry\"><br></p><p class=\"poetry\"><i>mai</i></p>",
                "| *Il fiume*\n| \u{A0}\u{A0}*non risponde*\n\n| *mai*",
            ),
            ("<p>uno<br>due</p>", "uno\n\n[due]{.flush}"),
            (
                "<p class=\"litrpg\">[HP   10]</p><p class=\"litrpg\"><br></p><p class=\"litrpg\">*x*</p>",
                "``` litrpg\n[HP   10]\n\n*x*\n```",
            ),
            (
                "<p class=\"litrpg\">```` a</p>",
                "````` litrpg\n```` a\n`````",
            ),
            (
                "<p>Uno<span class=\"fn\" data-note=\"Vedi [2] a p. 3\">\u{200B}</span>, due.</p>",
                "Uno^[Vedi \\[2\\] a p. 3], due.",
            ),
            ("<p>H<sub>2</sub>O e m<sup>2</sup></p>", "H~2~O e m^2^"),
            ("<p># non un titolo</p><p>- no</p>", "\\# non un titolo\n\n\\- no"),
        ] {
            assert_eq!(markdown(html), expected, "{html}");
        }
    }

    #[test]
    fn a_footnote_in_an_aligned_paragraph_arrives() {
        assert_eq!(
            markdown(
                "<p style=\"text-align:right\">Uno<span class=\"fn\" data-note=\"due\"></span></p>"
            ),
            "[Uno^[due]]{.right}"
        );
    }

    #[test]
    fn sections_keep_their_sketches_and_the_unwritten_ones_their_place() {
        let page = read(
            "<p>Uno</p><p class=\"scene-break\">***</p><p data-sec-id=\"b\">Due</p>\
             <p class=\"scene-break\" data-sec-brk=\"c\">***</p>\
             <p class=\"ghost\" data-sec-id=\"c\">vecchio testo</p>",
        );
        let sketches = [
            sketch("a", "Prima"),
            sketch("b", "Il ponte\nLa notte"),
            sketch("c", "La fuga"),
            sketch("d", "La fine"),
            sketch("e", " "),
        ];
        let mut ids = Identities::new("book-a");
        let converted = chapter(&page, &sketches, &mut ids, &mut Reminders::default());

        let ids = Identities::new("book-a");
        let mark = |name| format!("[]{{#s-{}}}", ids.of("section", name));
        assert_eq!(
            serialise_body(&converted.body),
            format!(
                "Uno\n\n***\n\n{}\n\n***\n\n{}\n\nDue\n\n***\n\n{}\n\n***\n\n{}",
                mark("a"),
                mark("b"),
                mark("c"),
                mark("d")
            )
        );
        assert!(converted.exact);
        let cards: Vec<String> = converted
            .sections
            .iter()
            .map(|section| serialise_body(&section.card))
            .collect();
        assert_eq!(
            cards,
            ["Prima", "Il ponte\n\nLa notte", "La fuga", "La fine"]
        );
    }

    #[test]
    fn a_placeholder_takes_its_note_and_a_copy_gets_an_identity_of_its_own() {
        let flag = "<span class=\"ph-mark\" data-sid=\"st-1\">⚑</span>";
        let page = read(&format!("<p>Qui {flag} e <i>qui {flag}</i></p>"));
        let mut reminders = Reminders::default();
        reminders
            .texts
            .insert("st-1".into(), "Che ora?\nIl [treno]".into());
        let mut ids = Identities::new("book-a");
        let converted = chapter(&page, &[], &mut ids, &mut reminders);
        let first = Identities::new("book-a").of("placeholder", "st-1");
        let source = serialise_body(&converted.body);
        assert!(source.starts_with(&format!(
            "Qui [Che ora? Il \\[treno\\]]{{#p-{first} .placeholder}} e *qui [Che ora?"
        )));
        assert_eq!(source.matches(&first.to_string()).count(), 1);
        assert!(converted.exact && reminders.placed.contains("st-1"));
    }

    #[test]
    fn a_page_that_loses_something_says_so() {
        for html in [
            "<p>a<img src=x>b</p>",
            "<p>x<sup>due parole</sup></p>",
            "<p class=\"litrpg\"><b>a</b></p>",
        ] {
            let mut ids = Identities::new("book-a");
            let page = read(html);
            let converted = chapter(&page, &[], &mut ids, &mut Reminders::default());
            assert!(!converted.exact, "{html}");
            assert!(same_letters(page.paragraphs.iter(), &converted.body));
        }
    }

    #[test]
    fn a_note_keeps_its_breaks_as_text() {
        let page = read("<p>a</p><p class=\"scene-break\">***</p><p>b</p>");
        let mut ids = Identities::new("book-a");
        let (body, exact) = item(&page, &mut ids, &mut Reminders::default());
        assert!(exact);
        assert_eq!(serialise_body(&body), "a\n\n***\n\nb");
        assert_eq!(plain_item(" "), parse_body(""));
    }
}
