//! What the readers of the file formats hand over: the pieces of a text in order,
//! before anything is decided about chapters.

use super::notices::Notices;
use crate::document::model::{Block, Mark};
use crate::document::styled::{Glyph, Styled};
use crate::document::{FootnoteRun, FootnoteWords};

/// One line of text; every character with its marks.
pub(super) type Line = Vec<Styled>;

/// How the paragraphs of a text are set.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Look {
    #[default]
    Prose,
    Flush,
    /// A line of poetry; neighbours are one stanza.
    Verse,
}

/// An alignment that differs from the one of the book.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Align {
    Center,
    Right,
}

/// A paragraph, cut at its line breaks. It has something to read.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Text {
    pub(super) look: Look,
    pub(super) align: Option<Align>,
    pub(super) lines: Vec<Line>,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Piece {
    /// A heading of a level, the smallest number the highest, with its lines.
    Heading(u8, Vec<String>),
    /// The title of the whole document.
    Title(Vec<String>),
    Text(Text),
    /// A block that was written in the dialect of Stesura.
    Block(Block),
    /// A scene break the author wrote.
    Break,
    /// An empty line between two paragraphs, where the format has such a thing.
    Blank,
    PageBreak,
}

/// A document as read.
#[derive(Clone, Debug, Default)]
pub(super) struct Source {
    pub(super) title: Option<String>,
    pub(super) author: Option<String>,
    pub(super) pieces: Vec<Piece>,
    pub(super) notices: Notices,
    /// The pieces, by their place, that stand for a table or a list.
    pub(super) replaced: Vec<usize>,
}

/// Adds `text` with `marks` to `line`. White space of any kind is a space, and what
/// the model reserves or cannot be seen is left out.
pub(super) fn add_styled(line: &mut Line, text: &str, marks: &[Mark]) {
    let kept = text.chars().filter_map(|c| match c {
        '\t' | '\n' | '\r' | '\u{2028}' | '\u{2029}' => Some(' '),
        // The soft hyphen and the byte order mark show nothing.
        '\u{FFFC}' | '\u{FEFF}' | '\u{AD}' => None,
        c if c.is_control() => None,
        c => Some(c),
    });
    line.extend(kept.map(|c| Styled {
        glyph: Glyph::Char(c),
        marks: marks.to_vec(),
    }));
}

pub(super) fn plain_line(text: &str) -> Line {
    let mut line = Line::new();
    add_styled(&mut line, text, &[]);
    trimmed(line)
}

fn is_space(styled: &Styled) -> bool {
    matches!(styled.glyph, Glyph::Char(c) if c.is_whitespace())
}

/// `line` without the space at its ends.
pub(super) fn trimmed(mut line: Line) -> Line {
    while line.last().is_some_and(is_space) {
        line.pop();
    }
    let start = line.iter().take_while(|styled| is_space(styled)).count();
    line.drain(..start);
    line
}

/// The letters of a line; a mark such as a footnote is none.
pub(super) fn words_of(line: &[Styled]) -> String {
    let letters = line.iter().filter_map(|styled| match styled.glyph {
        Glyph::Char(c) => Some(c),
        _ => None,
    });
    letters.collect()
}

impl Text {
    /// A paragraph of `lines`, those without anything left out; `None` when none is left.
    pub(super) fn new(look: Look, align: Option<Align>, lines: Vec<Line>) -> Option<Self> {
        let lines: Vec<Line> = lines.into_iter().map(trimmed).collect();
        let lines: Vec<Line> = lines.into_iter().filter(|line| !line.is_empty()).collect();
        (!lines.is_empty()).then_some(Self { look, align, lines })
    }

    /// The text when it is one line of letters only: a heading that was not marked as
    /// one looks like that.
    pub(super) fn single_line(&self) -> Option<String> {
        let [line] = self.lines.as_slice() else {
            return None;
        };
        let words = words_of(line);
        (words.chars().count() == line.len()).then_some(words)
    }
}

/// The cells of a row of a table as one line.
pub(super) fn joined_cells(cells: Vec<Line>) -> Line {
    let mut row = Line::new();
    for cell in cells
        .into_iter()
        .map(trimmed)
        .filter(|cell| !cell.is_empty())
    {
        if !row.is_empty() {
            add_styled(&mut row, " | ", &[]);
        }
        row.extend(cell);
    }
    row
}

/// The words of the notes in the lines of a title, which cannot have any: a paragraph
/// for each note.
pub(super) fn notes_of(lines: &[Line]) -> Vec<Text> {
    let words = lines
        .iter()
        .flatten()
        .filter_map(|styled| match &styled.glyph {
            Glyph::Footnote(words) => Some(words),
            _ => None,
        });
    let paragraph = |words: &FootnoteWords| {
        let mut line = Line::new();
        for run in &words.0 {
            add_styled(&mut line, &run.text, &run.marks);
        }
        Text::new(Look::Prose, None, vec![line])
    };
    words.filter_map(paragraph).collect()
}

/// The words of a note, which is one paragraph here.
pub(super) fn note_words(pieces: impl Iterator<Item = Piece>) -> FootnoteWords {
    let mut runs: Vec<FootnoteRun> = Vec::new();
    let mut add = |c: char, marks: &[Mark]| match runs.last_mut() {
        Some(run) if run.marks == marks => run.text.push(c),
        _ => runs.push(FootnoteRun {
            text: c.into(),
            marks: marks.to_vec(),
        }),
    };
    for piece in pieces {
        let lines = match piece {
            Piece::Text(text) => text.lines,
            Piece::Heading(_, lines) | Piece::Title(lines) => {
                lines.iter().map(|line| plain_line(line)).collect()
            }
            _ => continue,
        };
        for styled in lines.iter().flat_map(|line| line.iter()) {
            if let Glyph::Char(c) = styled.glyph {
                add(c, &styled.marks);
            }
        }
        add(' ', &[]);
    }
    FootnoteWords(runs)
}
