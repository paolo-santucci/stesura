//! The lines and the pages of a screenplay (SCR-01).
//!
//! A screenplay is typed: twelve-point Courier has ten characters to the inch and six
//! lines to the inch, so a US Letter page is a grid of characters and no font has to
//! be measured. The text starts an inch and a half from the left edge and ends an inch
//! from the others.
//!
//! What a page may not separate: a heading and the start of its scene, a name and its
//! speech, a transition and the end of the text before it, and fewer than two lines of
//! a paragraph from the rest. A speech that goes on over the page says so at its foot,
//! and names its speaker again on the next.

mod breaks;
mod groups;

use std::ops::Range;

use crate::document::model::{ScriptElement, TitleField};
use crate::document::script::speaker;
use crate::page_style::ScriptStyle;
use breaks::{columns, lines_in};
use groups::{rows_kept, GroupRow};

/// Characters to the inch.
pub const COLUMNS_PER_INCH: usize = 10;
/// Lines to the inch.
pub const LINES_PER_INCH: usize = 6;
/// Characters from one edge of the text to the other: six inches.
pub const PAGE_COLUMNS: usize = 60;
/// Lines of text on a page: nine inches.
pub const PAGE_LINES: usize = 54;
/// The left edge of the text, in characters from that of the paper.
pub const LEFT_COLUMNS: usize = 15;
/// The first line of the text, in lines from the top of the paper.
pub const TOP_LINES: usize = 6;
/// The line of the page number, from the top of the paper.
pub const NUMBER_LINE: usize = 3;

/// The words at the foot of a page in the middle of a speech.
pub const MORE: &str = "(MORE)";
/// The words after the name of who goes on speaking.
pub const CONTINUED: &str = "(CONT’D)";

/// The line of the title on the title page.
const TITLE_LINE: usize = 16;
/// The lines of the title page over the margin at its foot, which is wider than that of
/// the other pages.
const TITLE_PAGE_LINES: usize = PAGE_LINES - 6;
/// Characters that have the middle of the sheet in their middle: the left margin is half an
/// inch wider than the right one.
const SHEET_COLUMNS: usize = PAGE_COLUMNS - 5;
/// Characters between the two corners at the foot of the title page.
const CORNER_COLUMNS: usize = 29;

/// Where the lines of an element stand between the edges of the text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Alignment {
    Left,
    Center,
    Right,
}

/// The measure of an element, in characters from the left edge of the text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Measure {
    pub column: usize,
    pub width: usize,
    pub alignment: Alignment,
}

impl Measure {
    const fn new(column: usize, width: usize, alignment: Alignment) -> Self {
        Self {
            column,
            width,
            alignment,
        }
    }

    /// The measure of `element`.
    #[must_use]
    pub fn of(element: ScriptElement) -> Self {
        match element {
            ScriptElement::SceneHeading(_)
            | ScriptElement::Action
            | ScriptElement::ActionLine
            | ScriptElement::Shot
            | ScriptElement::PageBreak => Self::new(0, PAGE_COLUMNS, Alignment::Left),
            ScriptElement::Character => Self::new(22, 38, Alignment::Left),
            ScriptElement::Parenthetical => Self::new(16, 25, Alignment::Left),
            ScriptElement::Dialogue => Self::new(10, 35, Alignment::Left),
            ScriptElement::Transition => Self::new(0, PAGE_COLUMNS, Alignment::Right),
            ScriptElement::Title(TitleField::Contact) => {
                Self::new(0, CORNER_COLUMNS, Alignment::Left)
            }
            ScriptElement::Title(TitleField::Draft) => Self::new(
                PAGE_COLUMNS - CORNER_COLUMNS,
                CORNER_COLUMNS,
                Alignment::Right,
            ),
            ScriptElement::Title(_) => Self::new(0, SHEET_COLUMNS, Alignment::Center),
            ScriptElement::Centered => Self::new(0, PAGE_COLUMNS, Alignment::Center),
        }
    }

    /// The column where a line of `columns` characters starts.
    #[must_use]
    pub fn start(self, columns: usize) -> usize {
        let free = self.width.saturating_sub(columns);
        self.column
            + match self.alignment {
                Alignment::Left => 0,
                Alignment::Center => free / 2,
                Alignment::Right => free,
            }
    }
}

/// A paragraph to lay out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScriptParagraph {
    pub element: ScriptElement,
    pub text: String,
    /// Columns that the page adds before the character at each place, in order: the
    /// words on a placeholder, or those of an input method. None in an export.
    pub wider: Vec<(usize, usize)>,
}

impl ScriptParagraph {
    #[must_use]
    pub fn new(element: ScriptElement, text: impl Into<String>) -> Self {
        Self {
            element,
            text: text.into(),
            wider: Vec::new(),
        }
    }
}

/// One line on its page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScriptRow {
    /// The paragraph, by its place in the list.
    pub paragraph: usize,
    /// Its characters in the paragraph, with the space that ends the line.
    pub source: Range<usize>,
    /// Zero-based, the title page included.
    pub page: usize,
    /// Zero-based from the first line of the text.
    pub row: usize,
    /// The first character, from the left edge of the text.
    pub column: usize,
}

/// Words the layout adds to the text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Remark {
    pub page: usize,
    pub row: usize,
    pub column: usize,
    pub text: String,
    /// The paragraph whose first line it ends, when it stands beside the text.
    pub beside: Option<usize>,
}

/// The pages of a screenplay.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ScriptPages {
    rows: Vec<ScriptRow>,
    remarks: Vec<Remark>,
    has_title_page: bool,
    page_count: usize,
}

/// A paragraph in lines, before it has a page.
struct Broken<'a> {
    element: ScriptElement,
    text: &'a str,
    lines: Vec<Range<usize>>,
    /// Columns of each line, without the space at its end.
    widths: Vec<usize>,
    /// What stands after the first line.
    is_continued: bool,
}

impl Broken<'_> {
    /// The name of who speaks, as it stands at the head of a page where the speech goes
    /// on: with what follows it, such as `(V.O.)`.
    fn name_continued(&self) -> String {
        let name = self.text.trim();
        if says_continued(name) {
            name.to_owned()
        } else {
            format!("{name} {CONTINUED}")
        }
    }
}

/// Whether the author wrote that the speaker goes on.
fn says_continued(name: &str) -> bool {
    name.to_uppercase().contains("(CONT")
}

/// Where the next line goes.
#[derive(Clone, Copy, Debug, Default)]
struct Pen {
    page: usize,
    row: usize,
}

impl Pen {
    fn turn(&mut self) {
        self.page += 1;
        self.row = 0;
    }

    /// Lines left on the page.
    fn left(self) -> usize {
        PAGE_LINES.saturating_sub(self.row)
    }
}

impl ScriptPages {
    /// The pages of `paragraphs`, which are a whole screenplay.
    #[must_use]
    pub fn new(paragraphs: &[ScriptParagraph], style: ScriptStyle) -> Self {
        let broken = broken(paragraphs, style);
        let title = paragraphs
            .iter()
            .take_while(|paragraph| paragraph.element.is_title())
            .count();
        let mut pages = Self {
            has_title_page: title > 0,
            ..Self::default()
        };
        pages.place_title(&broken[..title]);
        let mut pen = Pen {
            page: usize::from(title > 0),
            row: 0,
        };
        let mut next = title;
        // Goes from group to group: a speech is one, and so is every other paragraph.
        while next < broken.len() {
            let end = group_end(&broken, next);
            pages.place_group(&broken, next..end, &mut pen);
            next = end;
        }
        pages.page_count = pen.page + 1;
        if title > 0 && title == broken.len() {
            pages.page_count = 1;
        }
        pages
    }

    /// The lines, in the order of the text.
    #[must_use]
    pub fn rows(&self) -> &[ScriptRow] {
        &self.rows
    }

    /// The words that are not in the text.
    #[must_use]
    pub fn remarks(&self) -> &[Remark] {
        &self.remarks
    }

    #[must_use]
    pub fn has_title_page(&self) -> bool {
        self.has_title_page
    }

    /// Every page, the title page included.
    #[must_use]
    pub fn sheet_count(&self) -> usize {
        self.page_count
    }

    /// The pages of the script, which the title page is not one of.
    #[must_use]
    pub fn page_count(&self) -> usize {
        (self.page_count - usize::from(self.has_title_page)).max(1)
    }

    /// The number of the sheet `page`; `None` for the title page.
    #[must_use]
    pub fn number_of(&self, page: usize) -> Option<usize> {
        (page + 1)
            .checked_sub(usize::from(self.has_title_page))
            .filter(|number| *number > 0)
    }

    /// The first line of `paragraph`.
    #[must_use]
    pub fn first_row(&self, paragraph: usize) -> Option<&ScriptRow> {
        let index = self.rows.partition_point(|row| row.paragraph < paragraph);
        self.rows
            .get(index)
            .filter(|row| row.paragraph == paragraph)
    }

    fn put(&mut self, broken: &Broken<'_>, paragraph: usize, line: usize, pen: Pen) {
        let measure = Measure::of(broken.element);
        let column = measure.start(broken.widths[line]);
        self.rows.push(ScriptRow {
            paragraph,
            source: broken.lines[line].clone(),
            page: pen.page,
            row: pen.row,
            column,
        });
        if broken.is_continued && line == 0 {
            self.remarks.push(Remark {
                page: pen.page,
                row: pen.row,
                column: column + broken.widths[0] + 1,
                text: CONTINUED.to_owned(),
                beside: Some(paragraph),
            });
        }
    }

    /// The title in the middle, with the credit and the name under it; the contact at
    /// the foot on the left and the draft on the right.
    fn place_title(&mut self, title: &[Broken<'_>]) {
        let lines_of = |field| {
            let own = title
                .iter()
                .filter(move |line| line.element == ScriptElement::Title(field));
            own.map(|line| line.lines.len()).sum::<usize>()
        };
        let mut row = TITLE_LINE;
        let mut feet = [TitleField::Contact, TitleField::Draft]
            .map(|field| TITLE_PAGE_LINES.saturating_sub(lines_of(field)));
        let mut before = None;
        for (index, broken) in title.iter().enumerate() {
            let ScriptElement::Title(field) = broken.element else {
                continue;
            };
            let place = match field {
                TitleField::Contact => &mut feet[0],
                TitleField::Draft => &mut feet[1],
                _ => {
                    row += match before {
                        Some(before) if before != field => gap_after(before),
                        _ => 0,
                    };
                    before = Some(field);
                    &mut row
                }
            };
            for line in 0..broken.lines.len() {
                let pen = Pen {
                    page: 0,
                    row: (*place).min(PAGE_LINES - 1),
                };
                self.put(broken, index, line, pen);
                *place += 1;
            }
        }
    }

    fn place_group(&mut self, all: &[Broken<'_>], group: Range<usize>, pen: &mut Pen) {
        let first = &all[group.start];
        if first.element == ScriptElement::PageBreak {
            // It is seen on screen only, so it can stand on the margin.
            self.put(first, group.start, 0, *pen);
            pen.turn();
            return;
        }
        let gap = |pen: Pen| {
            let joins = group.start > 0 && first.element.joins(all[group.start - 1].element);
            usize::from(pen.row > 0 && !joins)
        };
        if pen.row > 0 && gap(*pen) + groups::opening(all, group.clone()) > pen.left() {
            pen.turn();
        }
        pen.row += gap(*pen);
        let rows: Vec<GroupRow> = groups::rows(all, group.clone());
        let tail = groups::tail(all, group.end);
        let is_speech = first.element == ScriptElement::Character;
        let mut placed = 0;
        // Under the name of a speech that goes on, the page is empty too.
        // Fills page after page until the rest of the group is on one.
        while placed < rows.len() {
            let rest = &rows[placed..];
            let count = if rest.len() + tail <= pen.left() {
                rest.len()
            } else {
                rows_kept(rest, pen.left(), is_speech, pen.row <= 1)
            };
            for own in &rest[..count] {
                self.put(&all[own.paragraph], own.paragraph, own.line, *pen);
                pen.row += 1;
            }
            placed += count;
            if placed == rows.len() {
                break;
            }
            if is_speech && count > 0 {
                self.remark(MORE, *pen);
            }
            pen.turn();
            if is_speech && placed > 0 {
                self.remark(&first.name_continued(), *pen);
                pen.row += 1;
            }
        }
    }

    fn remark(&mut self, text: &str, pen: Pen) {
        self.remarks.push(Remark {
            page: pen.page,
            row: pen.row,
            column: Measure::of(ScriptElement::Character).column,
            text: text.to_owned(),
            beside: None,
        });
    }
}

/// Lines from the end of `field` to the next one in the middle of the title page.
fn gap_after(field: TitleField) -> usize {
    match field {
        TitleField::Title => 2,
        TitleField::Credit => 1,
        _ => 3,
    }
}

/// The paragraph after the group that starts at `start`.
fn group_end(all: &[Broken<'_>], start: usize) -> usize {
    if all[start].element != ScriptElement::Character {
        return start + 1;
    }
    let speech = all[start + 1..]
        .iter()
        .take_while(|broken| broken.element.is_speech());
    start + 1 + speech.count()
}

/// The paragraphs in lines, each with what stands after its name.
fn broken(paragraphs: &[ScriptParagraph], style: ScriptStyle) -> Vec<Broken<'_>> {
    let mut last_speaker: Option<&str> = None;
    let mut found = Vec::with_capacity(paragraphs.len());
    for paragraph in paragraphs {
        let measure = Measure::of(paragraph.element);
        let mut is_continued = false;
        match paragraph.element {
            // Another scene, and the speeches begin again.
            ScriptElement::SceneHeading(_) => last_speaker = None,
            ScriptElement::Character => {
                let name = speaker(&paragraph.text);
                is_continued = style.marks_continued
                    && !name.is_empty()
                    && last_speaker == Some(name)
                    && !says_continued(&paragraph.text);
                last_speaker = Some(name);
            }
            _ => {}
        }
        let lines = lines_in(&paragraph.text, &paragraph.wider, measure.width);
        let widths = lines
            .iter()
            .map(|line| columns(&paragraph.text, &paragraph.wider, line))
            .collect();
        found.push(Broken {
            element: paragraph.element,
            text: &paragraph.text,
            lines,
            widths,
            is_continued,
        });
    }
    found
}

#[cfg(test)]
mod tests;
