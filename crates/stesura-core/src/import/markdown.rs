//! Markdown as other programs write it.
//!
//! A paragraph that is in the dialect of Stesura (docs/FILE-FORMAT.md) is taken as it
//! is, so a chapter file comes back whole. The others are read as CommonMark, with the
//! footnotes, tables and strikethrough that are common beside it.

use super::notices::Notice;
use super::plain_text::decode;
use super::source::{
    add_styled, joined_cells, note_words, notes_of, trimmed, words_of, Line, Look, Piece, Source,
    Text,
};
use super::ImportError;
use crate::document::model::{Block, Inline, Mark, ParagraphStyle, SectionMark, UnknownBlock};
use crate::document::styled::{Glyph, Styled};
use crate::document::FootnoteWords;
use crate::markdown::parse_body;
use pulldown_cmark::{CodeBlockKind, Event, HeadingLevel, LinkType, Options, Parser, Tag, TagEnd};
use std::collections::HashMap;
use std::ops::Range;

fn options() -> Options {
    Options::ENABLE_FOOTNOTES
        | Options::ENABLE_TABLES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_YAML_STYLE_METADATA_BLOCKS
}

/// Reads a Markdown file.
///
/// # Errors
/// [`ImportError::NotText`].
pub(super) fn read(bytes: &[u8]) -> Result<Source, ImportError> {
    let (text, is_guessed) = decode(bytes)?;
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    let mut notes = Reader::new(&text, HashMap::new());
    notes.run();
    // The notes stand after the text that refers to them, so they are read first.
    let mut reader = Reader::new(&text, notes.notes);
    reader.run();
    if is_guessed {
        reader.source.notices.add(Notice::OldEncoding);
    }
    Ok(reader.source)
}

/// The state of one pass over the events of the parser.
struct Reader<'a> {
    text: &'a str,
    source: Source,
    /// The words of the notes: those known before this pass, then those of this pass.
    known: HashMap<String, FootnoteWords>,
    notes: HashMap<String, FootnoteWords>,
    /// The paragraph being read.
    lines: Vec<Line>,
    marks: Vec<Mark>,
    /// The number of the next item of each open list; `None` in a list of bullets.
    lists: Vec<Option<u64>>,
    /// What the next paragraph starts with.
    bullet: Option<String>,
    /// The cells of the row being read.
    cells: Vec<Line>,
    /// Where the pieces of the open note start, and its name.
    note: Option<(usize, String)>,
    /// Pictures open now: their description is not text.
    pictures: usize,
    /// Whether the header of the file is being read, whose text is no Markdown.
    is_header: bool,
    /// The text of the open header, or of a block of tags.
    raw: String,
}

impl<'a> Reader<'a> {
    fn new(text: &'a str, known: HashMap<String, FootnoteWords>) -> Self {
        Self {
            text,
            source: Source::default(),
            known,
            notes: HashMap::new(),
            lines: vec![Line::new()],
            marks: Vec::new(),
            lists: Vec::new(),
            bullet: None,
            cells: Vec::new(),
            note: None,
            pictures: 0,
            is_header: false,
            raw: String::new(),
        }
    }

    fn run(&mut self) {
        let mut events = Parser::new_ext(self.text, options()).into_offset_iter();
        // How many blocks are open around the event: only a paragraph of the text
        // itself can be in the dialect of Stesura.
        let mut depth = 0_usize;
        while let Some((event, range)) = events.next() {
            match &event {
                Event::Start(tag) => {
                    if depth == 0 {
                        if let Some(piece) = self.own_block(tag, &range) {
                            self.source.pieces.extend(piece);
                            // Its events say the same again.
                            let mut open = 1;
                            while open > 0 {
                                match events.next() {
                                    Some((Event::Start(_), _)) => open += 1,
                                    Some((Event::End(_), _)) => open -= 1,
                                    Some(_) => {}
                                    None => return,
                                }
                            }
                            continue;
                        }
                    }
                    depth += 1;
                }
                Event::End(_) => depth = depth.saturating_sub(1),
                _ => {}
            }
            self.event(event, &range);
        }
        self.end_paragraph();
    }

    /// The block at `range` when Stesura reads all of it: `Some(None)` for a marker,
    /// which is no text.
    fn own_block(&self, tag: &Tag, range: &Range<usize>) -> Option<Option<Piece>> {
        let source = self.text[range.clone()].trim_end();
        if let Tag::CodeBlock(CodeBlockKind::Fenced(name)) = tag {
            if name.trim() != "litrpg" {
                return None;
            }
            // A box the codec does not read as one stays as it is written.
            let block = match parse_body(source).blocks() {
                [block] => block.clone(),
                _ => Block::Unknown(UnknownBlock::new(source.to_owned())),
            };
            return Some(Some(Piece::Block(block)));
        }
        if *tag != Tag::Paragraph {
            return None;
        }
        // Lines cut at a width are one paragraph; those of a stanza stay.
        let is_verse = source.lines().all(|line| line.starts_with("| "));
        let has_break = source.contains("  \n") || source.contains("\\\n");
        let source = if is_verse || has_break {
            source.to_owned()
        } else {
            source.lines().map(str::trim).collect::<Vec<_>>().join(" ")
        };
        let body = parse_body(&source);
        match body.blocks() {
            [] => (body.first_section() != SectionMark::Unmarked).then_some(None),
            [block] if is_ours(block) => Some(Some(Piece::Block(block.clone()))),
            _ => None,
        }
    }

    fn event(&mut self, event: Event, range: &Range<usize>) {
        match event {
            Event::Start(tag) => self.start(tag, range),
            Event::End(tag) => self.end(tag, range),
            Event::Text(words) if self.is_header => self.raw.push_str(&words),
            Event::Text(words) | Event::Code(words) => self.words(&words),
            Event::SoftBreak => self.words(" "),
            Event::HardBreak => self.lines.push(Line::new()),
            Event::Rule => {
                self.end_paragraph();
                self.source.pieces.push(Piece::Break);
            }
            Event::FootnoteReference(name) => {
                let words = self.known.get(name.as_ref()).cloned().unwrap_or_default();
                self.last_line().push(Styled {
                    glyph: Glyph::Footnote(words),
                    marks: Vec::new(),
                });
            }
            Event::Html(tags) => self.raw.push_str(&tags),
            Event::InlineHtml(tag) => {
                let name = tag.trim_start_matches('<').to_ascii_lowercase();
                if name.starts_with("br") {
                    self.lines.push(Line::new());
                } else {
                    self.source.notices.add(Notice::Tags);
                }
            }
            // Not switched on: the parser gives them as text.
            Event::InlineMath(_) | Event::DisplayMath(_) | Event::TaskListMarker(_) => {}
        }
    }

    fn start(&mut self, tag: Tag, range: &Range<usize>) {
        match tag {
            Tag::Emphasis => self.marks.push(Mark::Emphasis),
            Tag::Strong => self.marks.push(Mark::Strong),
            // One tilde is a sign like the others in Stesura; two are the mark.
            Tag::Strikethrough if !self.text[range.clone()].starts_with("~~") => self.words("~"),
            Tag::Strikethrough => self.marks.push(Mark::Strike),
            Tag::Link { link_type, .. } => {
                if !matches!(link_type, LinkType::Autolink | LinkType::Email) {
                    self.source.notices.add(Notice::Links);
                }
            }
            Tag::Image { .. } => {
                self.pictures += 1;
                self.source.notices.add(Notice::Pictures);
            }
            Tag::List(first) => {
                self.end_paragraph();
                if self.lists.is_empty() {
                    self.source.notices.add(Notice::Lists);
                    self.source.replaced.push(self.source.pieces.len());
                }
                self.lists.push(first);
            }
            Tag::Item => {
                self.end_paragraph();
                self.bullet = Some(match self.lists.last_mut() {
                    Some(Some(number)) => {
                        let bullet = format!("{number}. ");
                        *number += 1;
                        bullet
                    }
                    // A dialogue can be written with hyphens: they stay.
                    _ if self.text[range.clone()].starts_with('-') => "- ".to_owned(),
                    _ => "• ".to_owned(),
                });
            }
            Tag::Table(_) => {
                self.end_paragraph();
                self.source.notices.add(Notice::Tables);
                self.source.replaced.push(self.source.pieces.len());
            }
            Tag::FootnoteDefinition(name) => {
                self.end_paragraph();
                self.note = Some((self.source.pieces.len(), name.to_string()));
            }
            Tag::MetadataBlock(_) => self.is_header = true,
            _ => self.end_paragraph(),
        }
    }

    fn end(&mut self, tag: TagEnd, range: &Range<usize>) {
        match tag {
            TagEnd::Strikethrough if !self.text[range.clone()].starts_with("~~") => {
                self.words("~");
            }
            TagEnd::Emphasis | TagEnd::Strong | TagEnd::Strikethrough => {
                self.marks.pop();
            }
            TagEnd::Link => {}
            TagEnd::Image => self.pictures = self.pictures.saturating_sub(1),
            TagEnd::Heading(level) => {
                let lines = std::mem::replace(&mut self.lines, vec![Line::new()]);
                let words = lines.iter().map(|line| words_of(line).trim().to_owned());
                let words: Vec<String> = words.filter(|line| !line.is_empty()).collect();
                if !words.is_empty() {
                    self.source
                        .pieces
                        .push(Piece::Heading(number_of(level), words));
                }
                for note in notes_of(&lines) {
                    self.source.notices.add(Notice::TitleNotes);
                    self.source.pieces.push(Piece::Text(note));
                }
            }
            TagEnd::List(_) => {
                self.end_paragraph();
                self.lists.pop();
            }
            TagEnd::TableCell => {
                let lines = std::mem::replace(&mut self.lines, vec![Line::new()]);
                self.cells.push(lines.concat());
            }
            TagEnd::TableHead | TagEnd::TableRow => {
                self.lines = vec![joined_cells(std::mem::take(&mut self.cells))];
                self.end_text(Look::Flush);
            }
            TagEnd::FootnoteDefinition => {
                self.end_paragraph();
                if let Some((start, name)) = self.note.take() {
                    let pieces = self.source.pieces.drain(start..);
                    let words = note_words(pieces);
                    self.notes.entry(name).or_insert(words);
                }
            }
            TagEnd::MetadataBlock(_) => {
                self.is_header = false;
                let header = std::mem::take(&mut self.raw);
                self.source.title = header_value(&header, "title");
                self.source.author = header_value(&header, "author");
            }
            TagEnd::HtmlBlock => {
                let words = without_tags(&std::mem::take(&mut self.raw));
                self.source.notices.add(Notice::Tags);
                self.words(&words);
                self.end_paragraph();
            }
            TagEnd::CodeBlock => {
                self.end_text(Look::Flush);
            }
            _ => self.end_paragraph(),
        }
    }

    fn last_line(&mut self) -> &mut Line {
        if self.lines.is_empty() {
            self.lines.push(Line::new());
        }
        let last = self.lines.len() - 1;
        &mut self.lines[last]
    }

    fn words(&mut self, words: &str) {
        if self.pictures > 0 {
            return;
        }
        let marks = self.marks.clone();
        for (index, line) in words.split('\n').enumerate() {
            if index > 0 {
                self.lines.push(Line::new());
            }
            add_styled(self.last_line(), line, &marks);
        }
    }

    fn end_paragraph(&mut self) {
        self.end_text(Look::Prose);
    }

    fn end_text(&mut self, look: Look) {
        let mut lines = std::mem::replace(&mut self.lines, vec![Line::new()]);
        if lines.iter().all(|line| trimmed(line.clone()).is_empty()) {
            return;
        }
        if let Some(bullet) = self.bullet.take() {
            let mut first = Line::new();
            add_styled(&mut first, &bullet, &[]);
            first.append(&mut lines[0]);
            lines[0] = first;
        }
        let text = Text::new(look, None, lines);
        self.source.pieces.extend(text.map(Piece::Text));
    }
}

fn number_of(level: HeadingLevel) -> u8 {
    match level {
        HeadingLevel::H1 => 1,
        HeadingLevel::H2 => 2,
        HeadingLevel::H3 => 3,
        HeadingLevel::H4 => 4,
        HeadingLevel::H5 => 5,
        HeadingLevel::H6 => 6,
    }
}

/// Whether `block` is read whole by Stesura and has something CommonMark has not: a
/// stanza, a paragraph without indent or aligned, underlined text, a placeholder or a
/// note inside the text.
fn is_ours(block: &Block) -> bool {
    /// Whether all of `content` is understood; `special` tells what it found.
    fn understood(content: &[Inline], special: &mut bool) -> bool {
        content.iter().all(|inline| match inline {
            Inline::Text(_) => true,
            Inline::Unknown(_) => false,
            Inline::Marked(mark, children) => {
                *special |= *mark == Mark::Underline;
                understood(children, special)
            }
            Inline::Span(_, children) => {
                *special = true;
                understood(children, special)
            }
            Inline::Placeholder { .. } | Inline::Anchor(_) | Inline::Footnote(_) => {
                *special = true;
                true
            }
        })
    }
    match block {
        Block::Paragraph(paragraph) => {
            let mut special = paragraph.style() == ParagraphStyle::Flush;
            understood(paragraph.content(), &mut special) && special
        }
        Block::Verse(verse) => {
            let mut special = true;
            verse
                .lines()
                .iter()
                .all(|line| understood(line, &mut special))
        }
        Block::SectionBreak(_) | Block::Litrpg(_) | Block::Unknown(_) => false,
    }
}

/// The value of `key` in the YAML header of a file, when it is written on its line.
fn header_value(header: &str, key: &str) -> Option<String> {
    let value = header.lines().find_map(|line| {
        let (name, value) = line.split_once(':')?;
        (name.trim_end() == key).then(|| value.trim())
    })?;
    for quote in ['"', '\''] {
        let inside = value
            .strip_prefix(quote)
            .and_then(|v| v.strip_suffix(quote));
        if let Some(inside) = inside {
            return Some(inside.replace(&format!("\\{quote}"), &quote.to_string()));
        }
    }
    // A list or a block goes on in the lines below.
    let is_plain = !value.is_empty() && !value.starts_with(['[', '{', '|', '>', '&', '*']);
    is_plain.then(|| value.to_owned())
}

/// `html` without its tags and comments.
fn without_tags(html: &str) -> String {
    let mut words = String::new();
    let mut rest = html;
    // From tag to tag: the text before each one stays.
    while let Some(start) = rest.find('<') {
        words.push_str(&rest[..start]);
        rest = &rest[start..];
        let end = if rest.starts_with("<!--") { "-->" } else { ">" };
        rest = rest.find(end).map_or("", |at| &rest[at + end.len()..]);
    }
    words.push_str(rest);
    words
}

#[cfg(test)]
mod tests {
    use super::super::conversion::body;
    use super::super::division::Spacing;
    use super::*;
    use crate::markdown::serialise_body;

    /// The text of a Markdown file as Stesura writes it; headings as `<level> words`.
    fn converted(markdown: &str) -> String {
        let source = read(markdown.as_bytes()).unwrap();
        let pieces = source.pieces.into_iter().map(|piece| match piece {
            Piece::Heading(level, lines) => {
                let line =
                    super::super::source::plain_line(&format!("{level}: {}", lines.join("/")));
                Piece::Text(Text::new(Look::Prose, None, vec![line]).unwrap())
            }
            piece => piece,
        });
        serialise_body(&body(pieces.collect(), Spacing::Rare))
    }

    fn notices(markdown: &str) -> Vec<(Notice, usize)> {
        read(markdown.as_bytes()).unwrap().notices.iter().collect()
    }

    #[test]
    fn a_chapter_of_stesura_comes_back_as_it_is() {
        let text = "Elisa arrivò. **Nessuno** la *aspettava*, e il biglietto era [umido]{.underline}.\n\n\
             «*Mai*», disse^[Così, *forse*.] piano \\[a\\].\n\n***\n\n| Il fiume non risponde,\n| la notte nemmeno.\n\n\
             [Il capitano contò i passi.]{.flush}\n\n[Fine]{.center}\n\n``` litrpg\nHP  10\n\n* a *\n```\n\nPoi.";
        assert_eq!(converted(text), text);
        let marked = format!("[]{{#s-0b9f3a4e-6c1d-4a52-9d7e-3f8a1c2b4d5e}}\n\n{text}");
        assert_eq!(converted(&marked), text);
        assert_eq!(notices(&marked), []);
    }

    #[test]
    fn the_markdown_of_others_is_translated() {
        for (theirs, ours) in [
            ("_uno_ __due__ ___tre___", "*uno* **due** ***tre***"),
            ("Una riga\ntagliata\na metà.", "Una riga tagliata a metà."),
            ("Una _riga_\ntagliata.", "Una *riga* tagliata."),
            ("uno  \ndue", "uno\n\n[due]{.flush}"),
            ("uno\\\ndue", "uno\n\n[due]{.flush}"),
            ("a\n\n---\n\nb\n\n* * *\n\nc", "a\n\n***\n\nb\n\n***\n\nc"),
            ("Il [ponte](http://x.y/z) vecchio", "Il ponte vecchio"),
            ("Perch&eacute; `no` ~~mai~~", "Perché no ~~mai~~"),
            ("> Uno\n> due\n>\n> tre", "Uno due\n\ntre"),
            ("- Vieni?\n- No.", "\\- Vieni?\n\n\\- No."),
            ("3. a\n4. b\n   - c", "3\\. a\n\n4\\. b\n\n\\- c"),
            ("* a\n\n  b\n* c", "• a\n\nb\n\n• c"),
            (
                "| a | b |\n|---|---|\n| c | d |",
                "[a | b]{.flush}\n\n[c | d]{.flush}",
            ),
            ("a ![foto](x.png) b", "a  b"),
            ("a<br>b <i>c</i>", "a\n\n[b c]{.flush}"),
            ("<p align=\"center\">Uno</p>\n\nDue", "Uno\n\nDue"),
            ("<!-- nota -->\n\nDue", "Due"),
            (
                "Titolo\n===\n\na\n\n## Sotto *due* ##",
                "1: Titolo\n\na\n\n2: Sotto due",
            ),
            (
                "a[^1] b[^x]\n\n[^1]: Prima *nota*.\n[^x]: Altra\n    riga.",
                "a^[Prima *nota*.] b^[Altra riga.]",
            ),
        ] {
            assert_eq!(converted(theirs), ours, "{theirs}");
        }
    }

    #[test]
    fn what_is_changed_or_left_out_is_counted() {
        let text = "- a\n- b\n\n![x](y)\n\n[a](b) <u>c</u>\n\n|a|b|\n|-|-|\n|c|d|\n\n<http://x.y>";
        let expected = [
            (Notice::Tables, 1),
            (Notice::Lists, 1),
            (Notice::Links, 1),
            (Notice::Pictures, 1),
            (Notice::Tags, 2),
        ];
        assert_eq!(notices(text), expected);
    }

    #[test]
    fn the_header_gives_title_and_author() {
        let of = |header: &str| {
            let source = read(format!("---\n{header}\n---\n\nUno.").as_bytes()).unwrap();
            assert_eq!(source.pieces.len(), 1);
            (source.title, source.author)
        };
        let some = |text: &str| Some(text.to_owned());
        assert_eq!(
            of("title: \"Il \\\"ponte\\\"\"\nauthor: Anna Neri"),
            (some("Il \"ponte\""), some("Anna Neri"))
        );
        assert_eq!(of("author:\n  - Anna\ntitle: [a]"), (None, None));
    }

    #[test]
    fn any_text_is_read_without_a_panic() {
        for text in [
            "",
            "\n\n",
            "[^a]",
            "[^a]: [^a]",
            "- ",
            "|",
            "```",
            "<",
            "<!--",
            "---\n---",
            "~a~ **",
            "#",
            "![",
            "\u{0}",
        ] {
            let _ = read(text.as_bytes());
        }
    }
}
