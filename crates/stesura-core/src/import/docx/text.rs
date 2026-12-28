//! The paragraphs and tables of a Word document as pieces.

use super::super::notices::{Notice, Notices};
use super::super::source::{
    add_styled, joined_cells, notes_of, plain_line, trimmed, words_of, Line, Look, Piece, Text,
};
use super::super::{ImportError, LARGEST_TEXT};
use super::numbering::Numbering;
use super::styles::{Letters, Purpose, Setting, Styles};
use super::xml::Element;
use crate::document::model::Mark;
use crate::document::styled::{Glyph, Styled};
use crate::document::FootnoteWords;
use std::collections::HashMap;

/// The words of the notes, by the identifier their references have.
#[derive(Debug, Default)]
pub(super) struct Notes {
    pub(super) footnotes: HashMap<String, FootnoteWords>,
    pub(super) endnotes: HashMap<String, FootnoteWords>,
}

/// A field: text Word computes from an instruction, such as a link or a list of the
/// chapters.
#[derive(Debug, Default)]
struct Field {
    instruction: String,
    /// Whether the instruction is over and the text after it is to be read.
    is_shown: bool,
}

/// The first word of the instruction of a field.
fn field_name(instruction: &str) -> String {
    let name = instruction.split_whitespace().next().unwrap_or_default();
    name.to_ascii_uppercase()
}

/// A paragraph being read.
struct Flow {
    /// The letters of its style.
    letters: Letters,
    /// Its lines, in a group for each page it is on.
    pages: Vec<Vec<Line>>,
    /// The text boxes that hang on it.
    boxes: Vec<Piece>,
    /// Whether it has something that is not carried over: it is no empty line then.
    has_more: bool,
    has_rule: bool,
    /// What was already noticed about it, for that which Word cuts at random.
    noticed: Vec<Notice>,
}

impl Flow {
    fn line(&mut self) -> &mut Line {
        if self.pages.is_empty() {
            self.pages.push(Vec::new());
        }
        let last = self.pages.len() - 1;
        let page = &mut self.pages[last];
        if page.is_empty() {
            page.push(Line::new());
        }
        let last = page.len() - 1;
        &mut page[last]
    }

    fn end_line(&mut self) {
        self.line();
        if let Some(page) = self.pages.last_mut() {
            page.push(Line::new());
        }
    }

    fn end_page(&mut self) {
        self.line();
        self.pages.push(Vec::new());
    }
}

pub(super) struct TextReader {
    styles: Styles,
    numbering: Numbering,
    pub(super) notes: Notes,
    pub(super) pieces: Vec<Piece>,
    pub(super) notices: Notices,
    /// The pieces of the text, by their place, that stand for a table or a list.
    pub(super) replaced: Vec<usize>,
    /// Whether the pieces being read stand apart from the text.
    is_apart: bool,
    /// The open fields. One can go on over many paragraphs.
    fields: Vec<Field>,
    /// Whether the last paragraph was one of a list of contents.
    is_in_contents: bool,
    /// How many letters and paragraphs may still come.
    left: u64,
}

impl TextReader {
    pub(super) fn new(styles: Styles, numbering: Numbering) -> Self {
        Self {
            styles,
            numbering,
            notes: Notes::default(),
            pieces: Vec::new(),
            notices: Notices::default(),
            replaced: Vec::new(),
            is_apart: false,
            fields: Vec::new(),
            is_in_contents: false,
            left: LARGEST_TEXT,
        }
    }

    /// Whether a list of contents was left open, so that text after it was not read.
    pub(super) fn is_cut_short(&self) -> bool {
        !self.is_shown()
    }

    fn spend(&mut self, count: usize) -> Result<(), ImportError> {
        let left = self.left.checked_sub(count as u64);
        self.left = left.ok_or(ImportError::TooLarge)?;
        Ok(())
    }

    /// The pieces of the blocks inside `element`, which stands apart from the text: a
    /// note, a cell or a text box.
    pub(super) fn apart(&mut self, element: &Element) -> Result<Vec<Piece>, ImportError> {
        let pieces = std::mem::take(&mut self.pieces);
        let fields = std::mem::take(&mut self.fields);
        let was_apart = std::mem::replace(&mut self.is_apart, true);
        let read = self.blocks(element);
        self.is_apart = was_apart;
        self.fields = fields;
        let apart = std::mem::replace(&mut self.pieces, pieces);
        read.map(|()| apart)
    }

    fn blocks(&mut self, element: &Element) -> Result<(), ImportError> {
        element.elements().try_for_each(|child| self.block(child))
    }

    /// Reads a paragraph, a table, or something around them.
    ///
    /// # Errors
    /// [`ImportError::TooLarge`].
    pub(super) fn block(&mut self, element: &Element) -> Result<(), ImportError> {
        match element.name.as_str() {
            "p" => self.paragraph(element),
            "tbl" => self.table(element),
            "sdt" => {
                let gallery = element
                    .child("sdtPr")
                    .and_then(|properties| properties.child("docPartObj"))
                    .and_then(|part| part.child("docPartGallery"));
                if gallery.and_then(Element::val) == Some("Table of Contents") {
                    self.notices.add(Notice::Contents);
                    return Ok(());
                }
                element
                    .child("sdtContent")
                    .map_or(Ok(()), |content| self.blocks(content))
            }
            "ins" | "moveTo" => {
                self.notices.add(Notice::TrackedChanges);
                self.blocks(element)
            }
            "del" | "moveFrom" => {
                self.notices.add(Notice::TrackedChanges);
                Ok(())
            }
            "customXml" | "smartTag" => self.blocks(element),
            "AlternateContent" => alternative(element).map_or(Ok(()), |chosen| self.blocks(chosen)),
            "oMath" | "oMathPara" => {
                self.notices.add(Notice::Formulas);
                Ok(())
            }
            // Another document inside this one.
            "altChunk" => {
                self.notices.add(Notice::Pictures);
                Ok(())
            }
            _ => Ok(()),
        }
    }

    fn paragraph(&mut self, element: &Element) -> Result<(), ImportError> {
        self.spend(1)?;
        let properties = element.child("pPr");
        let name = properties
            .and_then(|p| p.child("pStyle"))
            .and_then(Element::val);
        let style = self.styles.paragraph(name);
        let setting = Setting::of(properties).over(style.setting);
        let level = setting.level.filter(|level| *level > 0);
        let is_contents = style.purpose == Some(Purpose::Contents);
        if level.is_some() && !is_contents {
            // A field that was left open must not hide the rest of the book.
            self.fields.clear();
        }
        let mut flow = Flow {
            letters: style.letters,
            pages: Vec::new(),
            boxes: Vec::new(),
            has_more: !self.is_shown(),
            has_rule: false,
            noticed: Vec::new(),
        };
        let was_in_contents = self.is_in_contents;
        let before = is_contents.then(|| self.notices.clone());
        self.inlines(element, &mut flow, false)?;
        // An instruction ends in the paragraph it starts in; one that does not is
        // damaged, and the text after it is text.
        while self
            .fields
            .last()
            .is_some_and(|f| !f.is_shown && field_name(&f.instruction) != "TOC")
        {
            self.fields.pop();
        }
        if let Some(before) = before {
            self.notices = before;
            self.is_in_contents = true;
            if !was_in_contents {
                self.notices.add(Notice::Contents);
            }
            return Ok(());
        }
        let numbering = properties
            .and_then(|p| p.child("numPr"))
            .or(style.numbering.as_ref());
        if flow.pages.is_empty() {
            // A heading can be a number alone.
            flow.pages.push(Vec::new());
        }
        let mut marker = numbering.and_then(|numbering| self.numbering.next(numbering));
        if setting.starts_page == Some(true) {
            self.pieces.push(Piece::PageBreak);
        }
        let is_empty = flow
            .pages
            .iter()
            .flatten()
            .all(|line| trimmed(line.clone()).is_empty());
        if !is_empty {
            self.is_in_contents = false;
        }
        // A line drawn below or above an empty paragraph divides the scenes.
        if is_empty && (flow.has_rule || setting.has_border == Some(true)) {
            self.pieces.push(Piece::Break);
        } else if is_empty && flow.pages.len() < 2 && !flow.has_more && level.is_none() {
            self.pieces.push(Piece::Blank);
        }
        for (index, lines) in flow.pages.into_iter().enumerate() {
            if index > 0 {
                self.pieces.push(Piece::PageBreak);
            }
            let has_words = lines.iter().any(|line| !trimmed(line.clone()).is_empty());
            if let (Some(level), true) = (level, has_words || marker.is_some()) {
                self.heading(level, lines, marker.take());
            } else if has_words && style.purpose == Some(Purpose::Title) {
                self.pieces.push(Piece::Title(plain(&lines)));
                self.notes_below(&lines);
            } else if has_words {
                let look = match style.purpose {
                    Some(Purpose::Verse) => Look::Verse,
                    Some(Purpose::Flush) => Look::Flush,
                    _ => Look::Prose,
                };
                let lines = self.marked(lines, marker.take());
                let text = Text::new(look, setting.align.flatten(), lines);
                self.pieces.extend(text.map(Piece::Text));
            }
        }
        self.pieces.append(&mut flow.boxes);
        let section = properties.and_then(|p| p.child("sectPr"));
        let starts = section.map(|s| s.child("type").and_then(Element::val));
        if starts.is_some_and(|kind| kind != Some("continuous")) {
            self.pieces.push(Piece::PageBreak);
        }
        Ok(())
    }

    /// Adds a heading. The number Word gives it is a line of its own, because it says
    /// what the heading is: "Chapter 1".
    fn heading(&mut self, level: u8, lines: Vec<Line>, marker: Option<(String, bool)>) {
        let marker = marker.map(|(marker, _)| marker.trim().to_owned());
        let is_word = |marker: &String| marker.chars().any(char::is_alphanumeric);
        let mut words: Vec<String> = marker.filter(is_word).into_iter().collect();
        words.extend(plain(&lines));
        if !words.is_empty() {
            self.pieces.push(Piece::Heading(level, words));
        }
        self.notes_below(&lines);
    }

    /// Adds the notes of a title after it.
    fn notes_below(&mut self, lines: &[Line]) {
        for note in notes_of(lines) {
            self.notices.add(Notice::TitleNotes);
            self.pieces.push(Piece::Text(note));
        }
    }

    /// `lines` with the marker of their list, which is no text in Word.
    fn marked(&mut self, mut lines: Vec<Line>, marker: Option<(String, bool)>) -> Vec<Line> {
        let Some((marker, is_new)) = marker.filter(|(marker, _)| !marker.trim().is_empty()) else {
            return lines;
        };
        if is_new {
            self.notices.add(Notice::Lists);
        }
        self.replace_next();
        let mut first = Line::new();
        add_styled(&mut first, &marker, &[]);
        if let Some(line) = lines.first_mut() {
            first.append(line);
            *line = first;
        }
        lines
    }

    /// Remembers that the next piece stands for a table or a list.
    fn replace_next(&mut self) {
        if !self.is_apart {
            self.replaced.push(self.pieces.len());
        }
    }

    /// Reads a table. One with a column only is a frame around text.
    fn table(&mut self, table: &Element) -> Result<(), ImportError> {
        self.is_in_contents = false;
        let mut rows = Vec::new();
        inside(table, "tr", &mut rows);
        let mut read: Vec<Vec<Vec<Piece>>> = Vec::new();
        for row in rows {
            if row
                .child("trPr")
                .is_some_and(|properties| properties.child("del").is_some())
            {
                self.notices.add(Notice::TrackedChanges);
                continue;
            }
            let mut cells = Vec::new();
            inside(row, "tc", &mut cells);
            let cells = cells.into_iter().map(|cell| self.apart(cell));
            read.push(cells.collect::<Result<_, _>>()?);
        }
        if read.iter().all(|row| row.len() < 2) {
            self.pieces.extend(read.into_iter().flatten().flatten());
            return Ok(());
        }
        self.notices.add(Notice::Tables);
        self.replace_next();
        for row in read {
            let cells = row.into_iter().map(|cell| {
                let lines = cell.into_iter().flat_map(|piece| match piece {
                    Piece::Text(text) => text.lines,
                    Piece::Heading(_, lines) | Piece::Title(lines) => {
                        let lines = lines.iter();
                        lines.map(|line| plain_line(line)).collect()
                    }
                    _ => Vec::new(),
                });
                let mut cell = Line::new();
                for line in lines {
                    if !cell.is_empty() {
                        add_styled(&mut cell, " ", &[]);
                    }
                    cell.extend(line);
                }
                cell
            });
            let row = joined_cells(cells.collect());
            let text = Text::new(Look::Flush, None, vec![row]);
            self.pieces.extend(text.map(Piece::Text));
        }
        Ok(())
    }

    /// Whether the text is no instruction and in no list of contents.
    fn is_shown(&self) -> bool {
        self.fields.iter().all(|field| field.is_shown)
    }

    /// Notices something of `flow` once.
    fn notice_once(&mut self, flow: &mut Flow, notice: Notice) {
        if !flow.noticed.contains(&notice) {
            flow.noticed.push(notice);
            self.notices.add(notice);
        }
    }

    /// Reads what is in a paragraph, or in something inside it.
    fn inlines(
        &mut self,
        element: &Element,
        flow: &mut Flow,
        is_link: bool,
    ) -> Result<(), ImportError> {
        // Word cuts one change in many pieces, and a replaced word is a deletion and an
        // insertion: those that touch are counted once.
        let mut is_changing = false;
        for child in element.elements() {
            let is_change = matches!(child.name.as_str(), "ins" | "del" | "moveTo" | "moveFrom");
            if is_change && !is_changing {
                self.notices.add(Notice::TrackedChanges);
            }
            if is_change || child.name == "r" {
                is_changing = is_change;
            }
            match child.name.as_str() {
                "r" => self.run(child, flow, is_link)?,
                "hyperlink" => {
                    // One without an address leads to a place in the document.
                    let has_address = child.attribute("id").is_some();
                    if has_address && self.is_shown() {
                        self.notices.add(Notice::Links);
                    }
                    self.inlines(child, flow, true)?;
                }
                "ins" | "moveTo" => {
                    self.inlines(child, flow, is_link)?;
                }
                "del" | "moveFrom" => {
                    flow.has_more = true;
                }
                "fldSimple" => match field_name(child.attribute("instr").unwrap_or_default()) {
                    name if name == "TOC" => {
                        self.notices.add(Notice::Contents);
                        flow.has_more = true;
                    }
                    _ => self.inlines(child, flow, is_link)?,
                },
                "sdt" | "sdtContent" | "smartTag" | "customXml" | "bdo" | "dir" => {
                    self.inlines(child, flow, is_link)?;
                }
                "AlternateContent" => {
                    if let Some(chosen) = alternative(child) {
                        self.inlines(chosen, flow, is_link)?;
                    }
                }
                "oMath" | "oMathPara" => {
                    self.notices.add(Notice::Formulas);
                    flow.has_more = true;
                }
                _ => {}
            }
        }
        Ok(())
    }

    /// Reads a run: text whose letters look the same.
    fn run(&mut self, run: &Element, flow: &mut Flow, is_link: bool) -> Result<(), ImportError> {
        let properties = run.child("rPr");
        let of = |name| {
            properties
                .and_then(|p| p.child(name))
                .and_then(Element::val)
        };
        let character = self.styles.character(of("rStyle"));
        let mut letters = Letters::of(properties).shown(character, flow.letters);
        if is_link
            || self
                .fields
                .iter()
                .any(|f| field_name(&f.instruction) == "HYPERLINK")
        {
            // The line below a link says that it is one.
            letters.underline = None;
        }
        let is_hidden = letters.hidden == Some(true);
        let has_text = run.child("t").is_some();
        if is_hidden && has_text && self.is_shown() {
            self.notice_once(flow, Notice::HiddenText);
            flow.has_more = true;
        }
        if matches!(of("vertAlign"), Some("superscript" | "subscript")) && has_text && !is_hidden {
            self.notices.add(Notice::RaisedLetters);
        }
        self.content(run, flow, &letters.marks(), is_hidden)
    }

    /// Reads what is in a run.
    fn content(
        &mut self,
        run: &Element,
        flow: &mut Flow,
        marks: &[Mark],
        is_hidden: bool,
    ) -> Result<(), ImportError> {
        for child in run.elements() {
            // The marks of a field say what the text between them is.
            match child.name.as_str() {
                "fldChar" => {
                    flow.has_more = true;
                    self.field(child.attribute("fldCharType").unwrap_or_default());
                    continue;
                }
                "instrText" => {
                    if let Some(field) = self.fields.last_mut().filter(|field| !field.is_shown) {
                        field.instruction.push_str(&child.text());
                    }
                    continue;
                }
                "commentReference" => {
                    self.notices.add(Notice::Comments);
                    continue;
                }
                _ if is_hidden => continue,
                _ if !self.is_shown() => {
                    flow.has_more = true;
                    continue;
                }
                _ => {}
            }
            match child.name.as_str() {
                "t" => {
                    let text = child.text();
                    self.spend(text.len())?;
                    add_styled(flow.line(), &text, marks);
                }
                "tab" | "ptab" => add_styled(flow.line(), " ", marks),
                "br" if child.attribute("type") == Some("page") => flow.end_page(),
                "br" | "cr" => {
                    self.spend(1)?;
                    flow.end_line();
                }
                "noBreakHyphen" => add_styled(flow.line(), "\u{2011}", marks),
                "sym" => {
                    let code = child.attribute("char").unwrap_or_default();
                    let sign = u32::from_str_radix(code, 16).ok().and_then(char::from_u32);
                    match sign.filter(|c| !matches!(c, '\u{E000}'..='\u{F8FF}')) {
                        Some(sign) => add_styled(flow.line(), sign.encode_utf8(&mut [0; 4]), marks),
                        None => self.notices.add(Notice::Symbols),
                    }
                }
                "footnoteReference" | "endnoteReference" => self.note(child, flow),
                "drawing" | "pict" | "object" => self.drawing(child, flow)?,
                "AlternateContent" => {
                    if let Some(chosen) = alternative(child) {
                        self.content(chosen, flow, marks, is_hidden)?;
                    }
                }
                "ruby" => {
                    // The small letters above say how to read the word.
                    for base in child
                        .child("rubyBase")
                        .iter()
                        .flat_map(|base| base.elements())
                    {
                        self.content(base, flow, marks, is_hidden)?;
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }

    /// Reads a mark of a field: its begin, the end of its instruction, or its end.
    fn field(&mut self, mark: &str) {
        match mark {
            "begin" => self.fields.push(Field::default()),
            "separate" => {
                let is_outside = self.fields.iter().rev().skip(1).all(|field| field.is_shown);
                let Some(field) = self.fields.last_mut() else {
                    return;
                };
                let name = field_name(&field.instruction);
                field.is_shown = name != "TOC";
                let notice = match name.as_str() {
                    "TOC" => Notice::Contents,
                    // One with this switch leads to a place in the document.
                    "HYPERLINK" if !field.instruction.contains("\\l") => Notice::Links,
                    _ => return,
                };
                if is_outside {
                    // A list of contents can have a heading, which was noticed.
                    if notice == Notice::Links || !self.is_in_contents {
                        self.notices.add(notice);
                    }
                    self.is_in_contents |= notice == Notice::Contents;
                }
            }
            "end" => {
                self.fields.pop();
            }
            _ => {}
        }
    }

    fn note(&mut self, reference: &Element, flow: &mut Flow) {
        let is_endnote = reference.name == "endnoteReference";
        let notes = if is_endnote {
            &self.notes.endnotes
        } else {
            &self.notes.footnotes
        };
        let words = reference.attribute("id").and_then(|id| notes.get(id));
        let Some(words) = words.filter(|words| !words.0.is_empty()).cloned() else {
            return;
        };
        if is_endnote {
            self.notices.add(Notice::Endnotes);
        }
        flow.line().push(Styled {
            glyph: Glyph::Footnote(words),
            marks: Vec::new(),
        });
    }

    /// Reads a drawing: the text of its boxes stays, after the paragraph.
    fn drawing(&mut self, drawing: &Element, flow: &mut Flow) -> Result<(), ImportError> {
        flow.has_more = true;
        if drawing.elements().any(is_rule) {
            flow.has_rule = true;
            return Ok(());
        }
        let mut boxes = Vec::new();
        inside(drawing, "txbxContent", &mut boxes);
        for text in &boxes {
            let pieces = self.apart(text)?;
            // The empty lines of a box divide nothing in the text.
            let has_text = |piece: &Piece| !matches!(piece, Piece::Blank | Piece::PageBreak);
            flow.boxes.extend(pieces.into_iter().filter(has_text));
        }
        if boxes.is_empty() || drawing.holds("blip") || drawing.holds("imagedata") {
            self.notices.add(Notice::Pictures);
        }
        Ok(())
    }
}

/// Whether `shape` is a line across the page: Word says so, LibreOffice draws one.
fn is_rule(shape: &Element) -> bool {
    /// A millimetre in the unit of Word.
    const MILLIMETRE: u64 = 36_000;
    let size = |name| {
        let size = shape.child("extent")?.attribute(name)?;
        size.parse::<u64>().ok()
    };
    let is_thin = || {
        matches!((size("cx"), size("cy")), (Some(width), Some(height))
        if height < MILLIMETRE && width > 10 * MILLIMETRE)
    };
    matches!(shape.attribute("hr"), Some("t" | "true")) || (shape.name == "inline" && is_thin())
}

/// The letters of `lines`, without those that have none.
fn plain(lines: &[Line]) -> Vec<String> {
    let words = lines.iter().map(|line| words_of(line).trim().to_owned());
    words.filter(|line| !line.is_empty()).collect()
}

/// The nearest elements called `name` in `element`; those inside another one are left to it.
fn inside<'a>(element: &'a Element, name: &str, found: &mut Vec<&'a Element>) {
    for child in element.elements() {
        // The same drawing again, for an older Word.
        if child.name == "Fallback" && element.child("Choice").is_some() {
            continue;
        }
        if child.name == name {
            found.push(child);
        } else if child.name != "tbl" {
            inside(child, name, found);
        }
    }
}

/// The content to read where a document offers the same thing in several ways.
fn alternative(element: &Element) -> Option<&Element> {
    element
        .child("Choice")
        .or_else(|| element.child("Fallback"))
}
