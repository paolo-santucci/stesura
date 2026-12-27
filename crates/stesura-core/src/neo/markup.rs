//! The page markup of NEO: a list of `<p>` with a few classes, read into plain
//! records.
//!
//! The reader accepts any text. What it does not know loses its tag and keeps its
//! words, and [`Page::lossy`] says so.

use std::borrow::Cow;

/// How a paragraph is set.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Look {
    #[default]
    Prose,
    Flush,
    /// A line of poetry; neighbours are one stanza.
    Poetry,
    /// A line of a LitRPG box; neighbours are one box. Its spaces count.
    Box,
    /// The `***` between two sections.
    Break,
    /// The stand-in of a section that is not written: it shows the sketch.
    Ghost,
}

/// The marks of a run.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Marks {
    pub(super) strong: bool,
    pub(super) emphasis: bool,
    pub(super) underline: bool,
    pub(super) strike: bool,
    pub(super) script: Option<Script>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Script {
    Sub,
    Super,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Run {
    Text(String, Marks),
    /// The flag of a placeholder, with the name of its note.
    Flag(String, Marks),
    /// A footnote and its text.
    Footnote(String),
    LineBreak,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct SourceParagraph {
    pub(super) look: Look,
    /// One of `left`, `center`, `right` and `justify`.
    pub(super) align: Option<&'static str>,
    /// The section note this paragraph names.
    pub(super) section: Option<String>,
    pub(super) runs: Vec<Run>,
}

impl SourceParagraph {
    /// The words of the paragraph, a space for whatever is not text.
    pub(super) fn text(&self) -> String {
        let mut text = String::new();
        for run in &self.runs {
            match run {
                Run::Text(words, _) => text.push_str(words),
                Run::Flag(..) | Run::Footnote(_) | Run::LineBreak => text.push(' '),
            }
        }
        text
    }

    pub(super) fn is_blank(&self) -> bool {
        self.text().trim().is_empty() && !self.has_marks()
    }

    /// Whether the paragraph holds a placeholder or a footnote.
    pub(super) fn has_marks(&self) -> bool {
        let is_mark = |run: &Run| matches!(run, Run::Flag(..) | Run::Footnote(_));
        self.runs.iter().any(is_mark)
    }
}

/// A page as read.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Page {
    pub(super) paragraphs: Vec<SourceParagraph>,
    /// The page has something this reader has no record for, such as a picture.
    pub(super) lossy: bool,
}

/// Reads a page.
pub(super) fn read(html: &str) -> Page {
    let mut reader = Reader::default();
    let mut rest = html;
    // Each turn takes one tag or the text up to the next one.
    while !rest.is_empty() {
        if let Some((tag, after)) = tag(rest) {
            reader.tag(&tag);
            rest = after;
            continue;
        }
        // A `<` that opens no tag is text, so at least one character goes.
        let first = rest.chars().next().map_or(1, char::len_utf8);
        let end = rest[first..].find('<').map_or(rest.len(), |at| first + at);
        reader.text(&decoded(&rest[..end]));
        rest = &rest[end..];
    }
    reader.close_paragraph();
    for paragraph in &mut reader.page.paragraphs {
        if paragraph.look == Look::Break && paragraph.text().trim() != "***" {
            // The author wrote over the break: it is a paragraph now.
            paragraph.look = Look::Prose;
        }
        if paragraph.look != Look::Box {
            heal_spaces(paragraph);
        }
    }
    reader.page
}

struct Tag<'a> {
    name: String,
    closing: bool,
    attributes: Vec<(String, Cow<'a, str>)>,
}

impl Tag<'_> {
    fn attribute(&self, name: &str) -> Option<&str> {
        let found = self.attributes.iter().find(|(key, _)| key == name);
        found.map(|(_, value)| value.as_ref())
    }

    fn has_class(&self, class: &str) -> bool {
        self.attribute("class")
            .is_some_and(|classes| classes.split_ascii_whitespace().any(|name| name == class))
    }
}

/// The tag at the start of `text` and what follows it; `None` when no tag starts
/// there. A comment and a declaration are tags without a name.
fn tag(text: &str) -> Option<(Tag<'_>, &str)> {
    let inside = text.strip_prefix('<')?;
    let nothing = |rest| {
        let tag = Tag {
            name: String::new(),
            closing: false,
            attributes: Vec::new(),
        };
        Some((tag, rest))
    };
    if let Some(comment) = inside.strip_prefix("!--") {
        return nothing(comment.split_once("-->").map_or("", |(_, rest)| rest));
    }
    if inside.starts_with(['!', '?']) {
        return nothing(inside.split_once('>').map_or("", |(_, rest)| rest));
    }
    let (closing, inside) = match inside.strip_prefix('/') {
        Some(inside) => (true, inside),
        None => (false, inside),
    };
    if !inside.starts_with(|c: char| c.is_ascii_alphabetic()) {
        return None;
    }
    let end = inside.find(|c: char| c.is_ascii_whitespace() || c == '>' || c == '/')?;
    let mut attributes = Vec::new();
    let mut rest = &inside[end..];
    // Each turn takes one attribute; the tag ends at a `>` outside the quotes.
    loop {
        rest = rest.trim_start_matches(|c: char| c.is_ascii_whitespace() || c == '/');
        if let Some(after) = rest.strip_prefix('>') {
            let tag = Tag {
                name: inside[..end].to_ascii_lowercase(),
                closing,
                attributes,
            };
            return Some((tag, after));
        }
        let end = rest.find(|c: char| c.is_ascii_whitespace() || matches!(c, '=' | '>' | '/'))?;
        // A stray `=` is not a name; step over it so that the loop goes on.
        let end = end.max(1);
        let key = rest[..end].to_ascii_lowercase();
        rest = rest[end..].trim_start();
        let Some(value) = rest.strip_prefix('=') else {
            attributes.push((key, Cow::Borrowed("")));
            continue;
        };
        let value = value.trim_start();
        let quote = value.chars().next().filter(|c| matches!(c, '"' | '\''));
        let (value, after) = match quote {
            Some(quote) => value[1..].split_once(quote)?,
            None => value.split_at(value.find(|c: char| c.is_ascii_whitespace() || c == '>')?),
        };
        attributes.push((key, decoded(value)));
        rest = after;
    }
}

/// `text` with its character references read. One that is not known stays.
fn decoded(text: &str) -> Cow<'_, str> {
    if !text.contains('&') {
        return Cow::Borrowed(text);
    }
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    // Each turn copies up to the next reference and reads it.
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        // The longest reference read here is `&#x10FFFF;`, so look no further.
        let end = rest.bytes().take(10).position(|byte| byte == b';');
        match end.and_then(|end| Some((end, reference(&rest[1..end])?))) {
            Some((end, c)) => {
                out.push(c);
                rest = &rest[end + 1..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    Cow::Owned(out)
}

fn reference(name: &str) -> Option<char> {
    if let Some(number) = name.strip_prefix('#') {
        let code = match number.strip_prefix(['x', 'X']) {
            Some(hex) => u32::from_str_radix(hex, 16),
            None => number.parse(),
        };
        return char::from_u32(code.ok()?);
    }
    Some(match name {
        "amp" => '&',
        "lt" => '<',
        "gt" => '>',
        "quot" => '"',
        "apos" => '\'',
        "nbsp" => '\u{A0}',
        _ => return None,
    })
}

/// What an open inline tag does to the text in it.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Effect {
    None,
    Strong,
    Emphasis,
    Underline,
    Strike,
    Script(Script),
    /// The tag stands for something: the text in it is only for the screen.
    Hidden,
}

#[derive(Default)]
struct Reader {
    page: Page,
    /// The paragraph being read.
    current: Option<SourceParagraph>,
    /// The open inline tags, the outermost first.
    open: Vec<(String, Effect)>,
    /// How many of them were open before the paragraph.
    outside: usize,
}

impl Reader {
    fn tag(&mut self, tag: &Tag) {
        match tag.name.as_str() {
            "" => {}
            "p" => {
                self.close_paragraph();
                if !tag.closing {
                    self.current = Some(opened(tag));
                    self.outside = self.open.len();
                }
            }
            "br" => self.paragraph().runs.push(Run::LineBreak),
            "div" | "section" | "blockquote" | "ul" | "ol" | "li" | "h1" | "h2" | "h3" | "h4"
            | "h5" | "h6" => {
                self.close_paragraph();
                self.page.lossy |= !matches!(tag.name.as_str(), "div" | "section");
            }
            "img" | "hr" => self.page.lossy = true,
            _ if tag.closing => {
                let found = self.open.iter().rposition(|(name, _)| *name == tag.name);
                if let Some(at) = found.filter(|at| *at >= self.outside) {
                    self.open.remove(at);
                }
            }
            _ => {
                let effect = self.effect(tag);
                self.open.push((tag.name.clone(), effect));
            }
        }
    }

    /// What the inline tag does; a placeholder and a footnote are added here.
    fn effect(&mut self, tag: &Tag) -> Effect {
        match tag.name.as_str() {
            "b" | "strong" => Effect::Strong,
            "i" | "em" => Effect::Emphasis,
            "u" => Effect::Underline,
            "s" | "strike" | "del" => Effect::Strike,
            "sub" => Effect::Script(Script::Sub),
            "sup" => Effect::Script(Script::Super),
            "span" if tag.has_class("ph-mark") => {
                let name = tag.attribute("data-sid").unwrap_or_default().to_owned();
                let marks = self.marks();
                self.paragraph().runs.push(Run::Flag(name, marks));
                Effect::Hidden
            }
            "span" if tag.has_class("fn") => {
                let note = tag.attribute("data-note").unwrap_or_default();
                let note = note.split_whitespace().collect::<Vec<_>>().join(" ");
                if !note.is_empty() {
                    self.paragraph().runs.push(Run::Footnote(note));
                }
                Effect::Hidden
            }
            // The place of an old Darling, which NEO no longer uses.
            "span" if tag.has_class("darling-anchor") => Effect::Hidden,
            "span" => Effect::None,
            _ => {
                self.page.lossy = true;
                Effect::None
            }
        }
    }

    fn marks(&self) -> Marks {
        let mut marks = Marks::default();
        for (_, effect) in &self.open {
            match effect {
                Effect::Strong => marks.strong = true,
                Effect::Emphasis => marks.emphasis = true,
                Effect::Underline => marks.underline = true,
                Effect::Strike => marks.strike = true,
                Effect::Script(script) => marks.script = Some(*script),
                Effect::None | Effect::Hidden => {}
            }
        }
        marks
    }

    fn text(&mut self, text: &str) {
        if self
            .open
            .iter()
            .any(|(_, effect)| *effect == Effect::Hidden)
        {
            return;
        }
        // The line feeds a tool leaves between the paragraphs are not text.
        if self.current.is_none() && text.trim().is_empty() {
            return;
        }
        let marks = self.marks();
        let runs = &mut self.paragraph().runs;
        // The page keeps its white space, so a line feed is a line break.
        for (index, line) in text.split('\n').enumerate() {
            if index > 0 {
                runs.push(Run::LineBreak);
            }
            let line: String = line
                .chars()
                .filter(|c| !matches!(c, '\r' | '\0' | '\u{FFFC}'))
                .collect();
            match runs.last_mut() {
                _ if line.is_empty() => {}
                Some(Run::Text(before, same)) if *same == marks => before.push_str(&line),
                _ => runs.push(Run::Text(line, marks)),
            }
        }
    }

    /// The paragraph being read; text outside every `<p>` makes one.
    fn paragraph(&mut self) -> &mut SourceParagraph {
        if self.current.is_none() {
            self.outside = 0;
        }
        self.current.get_or_insert_with(SourceParagraph::default)
    }

    fn close_paragraph(&mut self) {
        if let Some(mut paragraph) = self.current.take() {
            // The break that holds an empty line open, or ends the last one.
            if paragraph.runs.last() == Some(&Run::LineBreak) {
                paragraph.runs.pop();
            }
            self.page.paragraphs.push(paragraph);
            self.open.truncate(self.outside);
        }
    }
}

/// The empty paragraph that a `<p>` opens.
fn opened(tag: &Tag) -> SourceParagraph {
    let looks = [
        ("scene-break", Look::Break),
        ("ghost", Look::Ghost),
        ("litrpg", Look::Box),
        ("poetry", Look::Poetry),
        ("flush", Look::Flush),
    ];
    let look = looks.into_iter().find(|(class, _)| tag.has_class(class));
    let style = tag.attribute("style").unwrap_or_default();
    // The last declaration of the property counts.
    let align = style.split(';').rev().find_map(|declaration| {
        let (property, value) = declaration.split_once(':')?;
        if !property.trim().eq_ignore_ascii_case("text-align") {
            return None;
        }
        let value = value.trim().to_ascii_lowercase();
        ["left", "center", "right", "justify"]
            .into_iter()
            .find(|known| *known == value)
    });
    SourceParagraph {
        look: look.map_or(Look::Prose, |(_, look)| look),
        align,
        section: tag.attribute("data-sec-id").map(str::to_owned),
        runs: Vec::new(),
    }
}

/// Turns back into plain spaces the no-break spaces an old version of NEO put beside
/// a space or at the edge of a line. One between two words is the author's own.
fn heal_spaces(paragraph: &mut SourceParagraph) {
    // The text of the whole paragraph, because its neighbour can be in another run.
    let mut line: Vec<char> = Vec::new();
    for run in &paragraph.runs {
        match run {
            Run::Text(text, _) => line.extend(text.chars()),
            Run::LineBreak => line.push('\n'),
            Run::Flag(..) | Run::Footnote(_) => line.push('\u{FFFC}'),
        }
    }
    if !line.contains(&'\u{A0}') {
        return;
    }
    let is_open = |index: Option<usize>| {
        index
            .and_then(|index| line.get(index))
            .is_none_or(|c| c.is_whitespace())
    };
    let mut at = 0_usize;
    for run in &mut paragraph.runs {
        let Run::Text(text, _) = run else {
            at += 1;
            continue;
        };
        *text = text
            .chars()
            .map(|c| {
                let planted =
                    c == '\u{A0}' && (is_open(at.checked_sub(1)) || is_open(Some(at + 1)));
                at += 1;
                if planted {
                    ' '
                } else {
                    c
                }
            })
            .collect();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(words: &str) -> Run {
        Run::Text(words.to_owned(), Marks::default())
    }

    fn looks(html: &str) -> Vec<(Look, String)> {
        let page = read(html);
        let of = |p: &SourceParagraph| (p.look, p.text());
        page.paragraphs.iter().map(of).collect()
    }

    #[test]
    fn a_page_is_its_paragraphs_with_their_looks() {
        let html = "<p>Uno &amp; due</p>\n<p class=\"scene-break\">***</p>\
            <p class=\"scene-break\">*** no</p><p class=\"poetry\"><i>verso</i></p>\
            <p class=\"flush\" style=\"text-align: Center;\">tre</p>\
            <p class=\"litrpg\">[HP&nbsp; 10]</p><p class=\"ghost\" data-sec-id=\"s1\">idea</p><p><br></p>";
        assert_eq!(
            looks(html),
            [
                (Look::Prose, "Uno & due".into()),
                (Look::Break, "***".into()),
                (Look::Prose, "*** no".into()),
                (Look::Poetry, "verso".into()),
                (Look::Flush, "tre".into()),
                (Look::Box, "[HP\u{A0} 10]".into()),
                (Look::Ghost, "idea".into()),
                (Look::Prose, String::new()),
            ]
        );
        let page = read(html);
        assert_eq!(page.paragraphs[4].align, Some("center"));
        assert_eq!(page.paragraphs[6].section.as_deref(), Some("s1"));
        assert!(!page.lossy);
    }

    #[test]
    fn marks_placeholders_and_footnotes_are_runs() {
        let html = "<p>A <b>b<i>c</b>d</i><span style=\"color:red\">e</span>\
            <span class=\"ph-mark\" data-sid='st-1' contenteditable=false>⚑</span>\
            <span class=\"fn\" data-note=\"Vedi &quot;Uno&quot; > due\">\u{200B}</span>.<br>f</p>";
        let strong = Marks {
            strong: true,
            ..Marks::default()
        };
        let emphasis = Marks {
            emphasis: true,
            ..Marks::default()
        };
        let both = Marks {
            strong: true,
            ..emphasis
        };
        assert_eq!(
            read(html).paragraphs[0].runs,
            [
                text("A "),
                Run::Text("b".into(), strong),
                Run::Text("c".into(), both),
                Run::Text("d".into(), emphasis),
                text("e"),
                Run::Flag("st-1".into(), Marks::default()),
                Run::Footnote("Vedi \"Uno\" > due".into()),
                text("."),
                Run::LineBreak,
                text("f"),
            ]
        );
    }

    #[test]
    fn a_mark_left_open_ends_with_its_paragraph() {
        let page = read("<p><i>uno</p><p>due</p>");
        assert_eq!(page.paragraphs[1].runs, [text("due")]);
    }

    #[test]
    fn only_the_no_break_spaces_of_the_author_stay() {
        let page = read("<p>&nbsp;5&nbsp;km <i>&nbsp;via&nbsp;</i></p>");
        assert_eq!(page.paragraphs[0].text(), " 5\u{A0}km  via ");
    }

    #[test]
    fn what_is_not_known_keeps_its_words_and_is_reported() {
        let page = read("testo<table><td>cella</td></table><img src=\"x\"> 3 < 4 && <p");
        assert!(page.lossy);
        assert_eq!(page.paragraphs[0].text(), "testocella 3 < 4 && <p");
        for damaged in [
            "<",
            "<p",
            "<p class=\"",
            "<p =>",
            "&#x110000;",
            "<!--",
            "</",
            "<p a=b",
        ] {
            read(damaged);
        }
    }
}
