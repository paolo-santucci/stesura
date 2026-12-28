//! Reading Fountain into the paragraphs of a screenplay.

use super::inline::{self, ends_escaped, trimmed};
use super::line::{
    is_capitals, is_heading, is_parenthetical, is_transition, opens_title_page, title_entry,
    title_field,
};
use super::note::{note_element, scene_heading};
use crate::document::model::{
    Block, Body, LineEnding, Paragraph, ParagraphStyle, ScriptElement, SectionMark, UnknownBlock,
};

/// The body `source` spells. Every text is one: what is not understood is kept as it is.
///
/// Two or more blank lines between two paragraphs that need one are taken for one, and
/// from the third on each two are an empty line of action.
///
/// # Panics
///
/// Never in practice: the paragraphs are built from lines, so they hold no character
/// that a paragraph refuses.
#[must_use]
pub fn parse(source: &str) -> Body {
    let source = source.strip_prefix('\u{FEFF}').unwrap_or(source);
    let source = source.replace("\r\n", "\n").replace('\r', "\n");
    let text = source.strip_suffix('\n').unwrap_or(&source);
    let lines: Vec<&str> = text.split('\n').collect();
    let mut reader = Reader {
        lines: &lines,
        at: 0,
        blocks: Vec::new(),
    };
    if opens_title_page(lines[0]) {
        reader.title_page();
    }
    reader.script();
    let body = Body::new(SectionMark::Unmarked, reader.blocks, LineEnding::Newline);
    // Two placeholders can only share an identity in a text that was edited by hand.
    body.and_then(Body::of_script)
        .unwrap_or_else(|_| parse_without_identities(&source))
}

/// The body with every note as a new placeholder.
fn parse_without_identities(source: &str) -> Body {
    let fresh = source.replace("[[#", "[[\\#");
    if fresh == source {
        // Nothing is left that could repeat, so the text is kept whole.
        let raw = Block::Unknown(UnknownBlock::new(fresh));
        return Body::new(SectionMark::Unmarked, vec![raw], LineEnding::Newline)
            .expect("one unknown block is a body");
    }
    parse(&fresh)
}

/// Whether the source of an unknown block is an entry of the title page.
pub(crate) fn is_title_entry(raw: &str) -> bool {
    let is_sound = !holds_reserved(raw);
    is_sound && title_entry(raw.split('\n').next().unwrap_or(raw)).is_some()
}

/// Reads the lines from the first to the last.
struct Reader<'a> {
    lines: &'a [&'a str],
    /// The line to read next.
    at: usize,
    blocks: Vec<Block>,
}

impl Reader<'_> {
    fn push(&mut self, element: ScriptElement, source: &str) {
        let content = inline::parse(source);
        let paragraph = Paragraph::new(ParagraphStyle::Script(element), content)
            .or_else(|_| Paragraph::new(ParagraphStyle::Script(element), Vec::new()));
        self.blocks.extend(paragraph.map(Block::Paragraph));
    }

    /// Keeps `count` lines from the present one as they are.
    fn keep(&mut self, count: usize) {
        let raw = self.lines[self.at..self.at + count].join("\n");
        self.blocks.push(Block::Unknown(UnknownBlock::new(raw)));
        self.at += count;
    }

    /// Reads the entries up to the first blank line, which it passes too, or to a line
    /// that is none.
    fn title_page(&mut self) {
        while let Some(line) = self.lines.get(self.at).filter(|line| !line.is_empty()) {
            let Some((key, value)) = title_entry(line) else {
                return;
            };
            // The lines of the value are under the key, moved to the right.
            let under = self.lines[self.at + 1..]
                .iter()
                .take_while(|line| line.starts_with([' ', '\t']))
                .count();
            let lines = &self.lines[self.at..=self.at + under];
            if lines.iter().any(|line| holds_reserved(line)) {
                return;
            }
            let Some(field) = title_field(key) else {
                self.keep(1 + under);
                continue;
            };
            let first = trimmed(value);
            if !first.is_empty() || under == 0 {
                self.push(ScriptElement::Title(field), first);
            }
            for index in self.at + 1..=self.at + under {
                self.push(ScriptElement::Title(field), trimmed(self.lines[index]));
            }
            self.at += 1 + under;
        }
        self.at += 1;
    }

    fn script(&mut self) {
        let mut is_start = true;
        while self.at < self.lines.len() {
            let blank = self.lines[self.at..]
                .iter()
                .take_while(|line| line.trim().is_empty())
                .count();
            self.at += blank;
            let is_end = self.at == self.lines.len();
            // One blank line parts two paragraphs; what is over is an empty one for
            // each two.
            let empty = match (is_start, is_end) {
                (true, true) => blank.div_ceil(2),
                (true, _) | (_, true) => blank / 2,
                _ => blank.saturating_sub(1) / 2,
            };
            for _ in 0..empty {
                self.push(ScriptElement::Action, "");
            }
            is_start = false;
            if !is_end {
                self.paragraph();
            }
        }
    }

    /// Reads from the present line, which is not blank and has a blank one before it,
    /// to the next blank line.
    fn paragraph(&mut self) {
        if let Some(count) = self.kept() {
            self.keep(count);
            return;
        }
        let line = self.lines[self.at];
        self.at += 1;
        let next = self.lines.get(self.at);
        let has_next = next.is_some_and(|next| !next.trim().is_empty());
        let (element, text) = classify(line, has_next);
        self.push(element, text);
        if element == ScriptElement::Character {
            self.speech();
        } else {
            self.lines_after(element);
        }
    }

    /// Reads the lines under a name.
    fn speech(&mut self) {
        while let Some(line) = self.lines.get(self.at) {
            // Two spaces keep a blank line in a speech.
            if line.trim().is_empty() && line.len() < 2 {
                return;
            }
            if holds_reserved(line) {
                self.keep(1);
                continue;
            }
            self.at += 1;
            let noted = note_element(line).filter(|(element, _)| element.is_speech());
            if let Some((element, text)) = noted {
                self.push(element, text);
                continue;
            }
            let text = trimmed(line);
            let element = if is_parenthetical(text) {
                ScriptElement::Parenthetical
            } else {
                ScriptElement::Dialogue
            };
            self.push(element, text);
        }
    }

    /// Reads the lines that follow one of `before` without a blank line.
    fn lines_after(&mut self, before: ScriptElement) {
        let mut before = before;
        while let Some(line) = self.lines.get(self.at) {
            if line.trim().is_empty() {
                return;
            }
            if let Some(count) = self.kept() {
                self.keep(count);
                continue;
            }
            self.at += 1;
            let (element, text) = match line.chars().next() {
                Some('!') => (ScriptElement::Action, &line[1..]),
                _ => match classify(line, false) {
                    // Only what a character at the start says holds here.
                    (ScriptElement::Centered, text) => (ScriptElement::Centered, text),
                    (ScriptElement::PageBreak, text) => (ScriptElement::PageBreak, text),
                    (element, text) if note_element(line).is_some() => (element, text),
                    _ => (ScriptElement::Action, *line),
                },
            };
            let follows = matches!(before, ScriptElement::Action | ScriptElement::ActionLine);
            let element = match element {
                ScriptElement::Action if follows => ScriptElement::ActionLine,
                element => element,
            };
            self.push(element, text);
            before = element;
        }
    }

    /// How many lines from the present one are kept as they are, if it begins something
    /// that a screenplay of Stesura has not.
    fn kept(&self) -> Option<usize> {
        let line = self.lines[self.at];
        let is_break = line.starts_with("===");
        if holds_reserved(line) || line.starts_with('#') || line.starts_with('=') && !is_break {
            return Some(1);
        }
        let rest = &self.lines[self.at..];
        // Looks for the line that ends what this one begins.
        if let Some(inside) = line.strip_prefix("/*") {
            if inside.contains("*/") {
                return inside.trim_end().ends_with("*/").then_some(1);
            }
            let end = rest.iter().skip(1).position(|line| line.contains("*/"))?;
            return Some(end + 2);
        }
        if line.starts_with("[[") && inline::note(line).is_none() {
            let end = rest.iter().skip(1).position(|line| line.contains("]]"))?;
            let is_one = !rest[..end + 1].iter().any(|line| line.is_empty());
            return is_one.then_some(end + 2);
        }
        None
    }
}

/// Whether the line has a character that no text of a book holds.
fn holds_reserved(line: &str) -> bool {
    line.contains(['\0', '\u{FFFC}'])
}

/// What a line with a blank one before it is, and its text. `has_next` tells whether
/// another line follows at once.
fn classify(line: &str, has_next: bool) -> (ScriptElement, &str) {
    if let Some((element, text)) = note_element(line) {
        return (element, text);
    }
    let text = trimmed(line);
    let is_break = text.len() > 2 && text.bytes().all(|byte| byte == b'=');
    if is_break {
        return (ScriptElement::PageBreak, "");
    }
    if let Some(action) = line.strip_prefix('!') {
        return (ScriptElement::Action, action);
    }
    if let Some(name) = text.strip_prefix('@') {
        return (ScriptElement::Character, trimmed(name));
    }
    if let Some(after) = text.strip_prefix('>') {
        return match after.strip_suffix('<').filter(|text| !ends_escaped(text)) {
            Some(centered) => (ScriptElement::Centered, trimmed(centered)),
            None => (ScriptElement::Transition, trimmed(after)),
        };
    }
    let heading = text.strip_prefix('.').filter(|text| !text.starts_with('.'));
    if let Some(heading) = heading {
        return scene_heading(trimmed(heading));
    }
    if is_heading(text) {
        return scene_heading(text);
    }
    if is_transition(text) && !has_next {
        return (ScriptElement::Transition, text);
    }
    if is_capitals(text) && has_next {
        return (ScriptElement::Character, text);
    }
    (ScriptElement::Action, line)
}
