//! What a paragraph shows, and where each character of the text is in it.
//!
//! The text on a page is not the text of the book, letter for letter: a
//! placeholder shows its reminder, a scene break its asterisks, a word can take a
//! hyphen and the words of an input method are not in the book yet. A
//! [`Paragraph`] is what the paragraph is made of, to know whether it changed; a
//! [`Display`] is the string given to Pango, with the byte where each character of
//! the book starts.

use std::ops::Range;

use gettextrs::gettext;
use stesura_core::manuscript::{
    BlockKind, ChapterLayout, Footnote, InlineAtom, MarkRun, PageSketch, ParagraphStyle,
    PlaceholderId, ProseSetting, ScriptElement,
};
use stesura_core::page_kind::ChapterKind;
use stesura_core::page_style::initial;

use crate::ui::buffer_render::{chip_text, SCENE_BREAK_MARK};
use crate::ui::page_stand_in::{NoteKey, NoteLook, StandIn};

/// Where Pango can divide a word, with a hyphen that shows only there.
const SOFT_HYPHEN: char = '\u{ad}';
/// No line starts after it.
const WORD_JOINER: char = '\u{2060}';
/// The space at each side of the words on a placeholder.
const CHIP_PADDING: char = '\u{2009}';
/// Stands before the words of a line beside the large initial, as wide as it. A
/// letter, so that the line never breaks after it.
const BESIDE_INITIAL: char = 'x';

/// Ends a line in the middle of a paragraph of a screenplay.
const LINE_END: char = '\u{2028}';
/// An empty cell before a line of a screenplay. No line ends there.
const CELL: char = '\u{a0}';

/// How the lines of a paragraph are set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Setting {
    /// A paragraph of prose.
    Prose(ProseSetting),
    /// A line of verse.
    Verse,
    /// A line of a LitRPG box.
    Litrpg { first: bool, last: bool },
    /// The ornament between two scenes.
    SceneBreak,
    /// A block kept as it is in the file.
    Kept,
    /// A paragraph of a screenplay.
    Script(ScriptElement),
}

/// A placeholder in a paragraph.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Chip {
    /// Its character in the paragraph.
    pub(super) at: usize,
    pub(super) id: PlaceholderId,
    pub(super) reminder: String,
}

/// The number of a footnote in a paragraph.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Numeral {
    /// Its character in the paragraph.
    pub(super) at: usize,
    pub(super) number: usize,
}

/// The words of an input method that are not in the text yet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Preedit {
    /// The character before which they show.
    pub(super) at: usize,
    pub(super) text: String,
    /// The caret in them, in characters.
    pub(super) cursor: usize,
}

/// The sketch of a section, on the page in the place of its text or under it
/// (OUT-08), or the words in the place of an empty page. It is no part of the text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Sketch {
    pub(super) key: NoteKey,
    pub(super) look: NoteLook,
    pub(super) text: String,
    /// The section has no text yet: the sketch stands on its empty line.
    pub(super) is_blank: bool,
}

impl From<&PageSketch> for Sketch {
    fn from(sketch: &PageSketch) -> Self {
        Self {
            key: NoteKey::Section(sketch.section),
            look: NoteLook::Sketch,
            text: sketch.text.clone(),
            is_blank: sketch.is_blank,
        }
    }
}

impl From<&StandIn> for Sketch {
    fn from(own: &StandIn) -> Self {
        Self {
            key: NoteKey::Page(own.page),
            look: own.look,
            text: own.text.clone(),
            is_blank: true,
        }
    }
}

/// One paragraph of a chapter. Every offset counts characters from its start, so
/// a paragraph that only moved is equal to what it was.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Paragraph {
    pub(super) text: String,
    pub(super) setting: Setting,
    pub(super) marks: Vec<MarkRun>,
    /// Text kept as it is in the file.
    pub(super) kept: Vec<Range<usize>>,
    pub(super) chips: Vec<Chip>,
    pub(super) numerals: Vec<Numeral>,
    /// Places in the text that show nothing.
    pub(super) hidden: Vec<usize>,
    pub(super) preedit: Option<Preedit>,
    /// The sketch of the section that ends here.
    pub(super) sketch: Option<Sketch>,
    /// Characters at the start that can be drawn as the large initial of the chapter,
    /// with the quotation marks before the letter (EDT-04).
    pub(super) initial: Option<usize>,
}

impl Paragraph {
    /// A paragraph of plain text.
    pub(super) fn plain(text: impl Into<String>, setting: Setting) -> Self {
        Self {
            text: text.into(),
            setting,
            marks: Vec::new(),
            kept: Vec::new(),
            chips: Vec::new(),
            numerals: Vec::new(),
            hidden: Vec::new(),
            preedit: None,
            sketch: None,
            initial: None,
        }
    }

    /// Whether its first lines can stand beside the initial of a paragraph before:
    /// prose that starts at the left. A sketch in the place of the text cannot.
    pub(super) fn stands_beside(&self) -> bool {
        let is_covered = self.sketch.as_ref().is_some_and(|sketch| sketch.is_blank);
        matches!(self.setting, Setting::Prose(prose) if prose.alignment.takes_indent())
            && !is_covered
    }
}

/// The part of `range` inside `block`, counted from the start of the block.
fn within(range: &Range<usize>, block: &Range<usize>) -> Option<Range<usize>> {
    let start = range.start.max(block.start);
    let end = range.end.min(block.end);
    (start < end).then(|| start - block.start..end - block.start)
}

/// The paragraphs of a chapter; `preedit` is placed in the chapter, and `sketches`
/// are those of its sections. `stand_in` is there only while the page is empty, and
/// `footnotes` are all those of the chapter.
pub(super) fn paragraphs(
    layout: &ChapterLayout,
    preedit: Option<&Preedit>,
    sketches: &[PageSketch],
    stand_in: Option<&StandIn>,
    footnotes: &[Footnote],
) -> Vec<Paragraph> {
    // One for each mark of a footnote in the layout, in the same order.
    let mut footnotes = footnotes.iter();
    let mut scalars = layout.text.chars();
    // Until the first paragraph of prose, the only one that can have the initial, on
    // a page of the story.
    let mut opens_story = layout.kind.tells_story() && layout.kind != ChapterKind::Screenplay;
    let mut taken = 0;
    let mut found = Vec::with_capacity(layout.blocks.len());
    // The lists of a layout are in text order, like the blocks: each block takes
    // its part from the front, so the walk is linear in the chapter.
    let (mut marks, mut kept) = (&layout.marks[..], &layout.kept_inlines[..]);
    let mut atoms = &layout.atoms[..];
    for block in &layout.blocks {
        let range = &block.range;
        scalars.by_ref().take(range.start - taken).for_each(drop);
        let text: String = scalars.by_ref().take(range.len()).collect();
        taken = range.end;
        let prose = layout.prose_setting(block);
        let setting = match (prose, &block.kind) {
            (Some(prose), _) => Setting::Prose(prose),
            (None, BlockKind::StanzaLine { .. }) => Setting::Verse,
            (None, BlockKind::BoxLine { first, last }) => Setting::Litrpg {
                first: *first,
                last: *last,
            },
            (None, BlockKind::SceneBreak) => Setting::SceneBreak,
            (None, BlockKind::Paragraph(ParagraphStyle::Script(element))) => {
                Setting::Script(*element)
            }
            (None, BlockKind::Paragraph(_) | BlockKind::Kept) => Setting::Kept,
        };
        let mut paragraph = Paragraph::plain(text, setting);
        while let Some((run, rest)) = marks.split_first() {
            if run.range.start >= range.end {
                break;
            }
            paragraph
                .marks
                .extend(within(&run.range, range).map(|range| MarkRun {
                    range,
                    marks: run.marks,
                }));
            if run.range.end > range.end {
                break;
            }
            marks = rest;
        }
        while let Some((run, rest)) = kept.split_first() {
            if run.start >= range.end {
                break;
            }
            paragraph.kept.extend(within(run, range));
            if run.end > range.end {
                break;
            }
            kept = rest;
        }
        while let Some((atom, rest)) = atoms.split_first() {
            let (InlineAtom::Placeholder { at, .. }
            | InlineAtom::Anchor { at }
            | InlineAtom::Footnote { at }) = atom;
            if *at >= range.end {
                break;
            }
            match atom {
                InlineAtom::Placeholder { id, at, reminder } => paragraph.chips.push(Chip {
                    at: at - range.start,
                    id: *id,
                    reminder: reminder.clone(),
                }),
                InlineAtom::Anchor { at } => paragraph.hidden.push(at - range.start),
                InlineAtom::Footnote { at } => {
                    paragraph
                        .numerals
                        .extend(footnotes.next().map(|own| Numeral {
                            at: at - range.start,
                            number: own.number,
                        }));
                }
            }
            atoms = rest;
        }
        // The caret at the end of a paragraph is before its line break.
        paragraph.preedit = preedit
            .filter(|preedit| range.start <= preedit.at && preedit.at <= range.end)
            .map(|preedit| Preedit {
                at: preedit.at - range.start,
                ..preedit.clone()
            });
        // A section ends where one of its paragraphs does.
        let sketch = sketches.iter().find(|sketch| sketch.end == range.end);
        paragraph.sketch = sketch.map(Sketch::from).or(stand_in.map(Sketch::from));
        if let Some(prose) = prose.filter(|_| opens_story && !paragraph.text.is_empty()) {
            opens_story = false;
            // The lines beside an initial start at it: not where they stand in the
            // middle or at the right.
            if prose.alignment.takes_indent() {
                paragraph.initial = initial_of(&paragraph);
            }
            if paragraph.initial.is_some() {
                paragraph.setting = Setting::Prose(ProseSetting {
                    is_indented: false,
                    ..prose
                });
            }
        }
        found.push(paragraph);
    }
    found
}

/// How many characters `paragraph` opens with that can be its large initial. None
/// while an input method composes among them.
fn initial_of(paragraph: &Paragraph) -> Option<usize> {
    let (before, letter) = initial(&paragraph.text)?;
    let taken = before.chars().count() + letter.chars().count();
    let composes = paragraph.preedit.as_ref().is_some_and(|p| p.at < taken);
    (!composes).then_some(taken)
}

/// The words on a placeholder.
fn chip_words(chip: &Chip) -> String {
    // One mark is on one line.
    chip_text(&chip.reminder).replace(char::is_whitespace, "\u{a0}")
}

/// The columns that `paragraph` of a screenplay takes for character `at`, when the
/// screen shows more than the character.
pub(super) fn shown_columns(paragraph: &Paragraph, at: usize) -> Option<usize> {
    if paragraph.setting == Setting::Kept {
        return Some(gettext("Kept as in the file").chars().count());
    }
    if let Some(chip) = paragraph.chips.iter().find(|chip| chip.at == at) {
        return Some(chip_words(chip).chars().count() + 2);
    }
    let numeral = paragraph.numerals.iter().find(|own| own.at == at)?;
    Some(numeral.number.to_string().len())
}

/// The string Pango sets for a paragraph.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Display {
    pub(super) text: String,
    /// The byte where each character of the paragraph starts, and the end.
    starts: Vec<usize>,
    /// The bytes of the words of the input method, and of the caret in them.
    preedit: Option<(Range<usize>, usize)>,
    /// The byte of each [`BESIDE_INITIAL`].
    beside: Vec<usize>,
    /// The bytes before the first character of each line of a screenplay.
    leads: Vec<Range<usize>>,
}

/// Where a line of a screenplay starts: at which character and in which column.
pub(super) type LineStart = (usize, usize);

impl Display {
    /// The string of `paragraph` of a screenplay, whose lines start at `lines`.
    pub(super) fn typed(paragraph: &Paragraph, lines: &[LineStart]) -> Self {
        Self::build(paragraph, &[], &[], lines)
    }

    /// The string of `paragraph`, with a place to divide a word before each
    /// character of `hyphens`. The lines that start at the characters `beside` stand
    /// beside the large initial.
    pub(super) fn new(paragraph: &Paragraph, hyphens: &[usize], beside: &[usize]) -> Self {
        Self::build(paragraph, hyphens, beside, &[])
    }

    fn build(
        paragraph: &Paragraph,
        hyphens: &[usize],
        beside: &[usize],
        lines: &[LineStart],
    ) -> Self {
        // In a screenplay every character is as wide as the others.
        let padding = if lines.is_empty() { CHIP_PADDING } else { CELL };
        let mut lines = lines.iter().peekable();
        let mut shown = Self {
            text: String::with_capacity(paragraph.text.len() + 2 * hyphens.len()),
            starts: Vec::with_capacity(paragraph.text.len() + 1),
            preedit: None,
            beside: Vec::with_capacity(beside.len()),
            leads: Vec::new(),
        };
        let mut hyphens = hyphens.iter().peekable();
        let mut chips = paragraph.chips.iter().peekable();
        let mut numerals = paragraph.numerals.iter().peekable();
        for (at, scalar) in paragraph.text.chars().enumerate() {
            if hyphens.next_if(|place| **place == at).is_some() {
                shown.text.push(SOFT_HYPHEN);
            }
            if beside.contains(&at) {
                shown.beside.push(shown.text.len());
                shown.text.push(BESIDE_INITIAL);
            }
            if let Some((_, column)) = lines.next_if(|line| line.0 == at) {
                shown.lead(*column);
            }
            shown.compose(paragraph, at);
            shown.starts.push(shown.text.len());
            if let Some(chip) = chips.next_if(|chip| chip.at == at) {
                shown.text.push(padding);
                shown.text.push_str(&chip_words(chip));
                shown.text.push(padding);
            } else if let Some(own) = numerals.next_if(|own| own.at == at) {
                // A number stays on the line of its word.
                shown.text.push(WORD_JOINER);
                shown.text.push_str(&own.number.to_string());
            } else if paragraph.setting == Setting::SceneBreak {
                shown.text.push_str(SCENE_BREAK_MARK);
            } else if paragraph.setting == Setting::Kept {
                shown.text.push_str(&gettext("Kept as in the file"));
            } else if !paragraph.hidden.contains(&at) {
                let is_typed = matches!(paragraph.setting, Setting::Script(_));
                shown.text.push(match scalar {
                    '\t' if is_typed => ' ',
                    scalar => scalar,
                });
            }
        }
        // An empty paragraph has a line too.
        for (_, column) in lines {
            shown.lead(*column);
        }
        if paragraph.text.is_empty() && !beside.is_empty() {
            shown.beside.push(shown.text.len());
            shown.text.push(BESIDE_INITIAL);
        }
        shown.compose(paragraph, shown.starts.len());
        shown.starts.push(shown.text.len());
        shown
    }

    /// Starts a line of a screenplay in `column`.
    fn lead(&mut self, column: usize) {
        let start = self.text.len();
        if start > 0 {
            self.text.push(LINE_END);
        }
        self.text.extend(std::iter::repeat_n(CELL, column));
        self.leads.push(start..self.text.len());
    }

    /// The parts of `bytes` that are not the empty cells before a line.
    pub(super) fn inked(&self, bytes: Range<usize>) -> Vec<Range<usize>> {
        let mut parts = Vec::new();
        let mut start = bytes.start;
        for lead in &self.leads {
            if lead.start >= bytes.end {
                break;
            }
            if lead.start > start {
                parts.push(start..lead.start);
            }
            start = start.max(lead.end);
        }
        if start < bytes.end {
            parts.push(start..bytes.end);
        }
        parts
    }

    /// Adds the words of the input method when they are before character `at`.
    fn compose(&mut self, paragraph: &Paragraph, at: usize) {
        let Some(preedit) = paragraph.preedit.as_ref().filter(|p| p.at == at) else {
            return;
        };
        let start = self.text.len();
        self.text.push_str(&preedit.text);
        let caret: usize = preedit
            .text
            .chars()
            .take(preedit.cursor)
            .map(char::len_utf8)
            .sum();
        self.preedit = Some((start..self.text.len(), start + caret));
    }

    /// The bytes that stand for the initial at the start of each line beside it.
    pub(super) fn beside(&self) -> impl Iterator<Item = Range<usize>> + '_ {
        let wide = BESIDE_INITIAL.len_utf8();
        self.beside.iter().map(move |at| *at..*at + wide)
    }

    /// Characters of the paragraph.
    pub(super) fn len(&self) -> usize {
        self.starts.len() - 1
    }

    /// The byte where character `at` starts; the end for one past the last.
    pub(super) fn byte(&self, at: usize) -> usize {
        self.starts[at.min(self.len())]
    }

    /// The bytes that show the characters `range`.
    pub(super) fn bytes(&self, range: &Range<usize>) -> Range<usize> {
        self.byte(range.start)..self.byte(range.end)
    }

    /// The byte of the caret at character `at`: in the words of the input method
    /// while it composes there.
    pub(super) fn caret(&self, at: usize) -> usize {
        match &self.preedit {
            Some((words, caret)) if words.end == self.byte(at) => *caret,
            _ => self.byte(at),
        }
    }

    /// The bytes of the words of the input method.
    pub(super) fn composed(&self) -> Option<Range<usize>> {
        self.preedit.as_ref().map(|(words, _)| words.clone())
    }

    /// The first character that starts at `byte` or after it.
    pub(super) fn character_from(&self, byte: usize) -> usize {
        self.starts
            .partition_point(|start| *start < byte)
            .min(self.len())
    }

    /// The place between two characters nearest to `byte`: a point inside what one
    /// character shows goes to the nearer end.
    pub(super) fn nearest(&self, byte: usize) -> usize {
        let after = self.character_from(byte);
        if self.leads.iter().any(|lead| lead.contains(&byte)) {
            return after;
        }
        let Some(before) = after.checked_sub(1).filter(|_| self.byte(after) != byte) else {
            return after;
        };
        let start = self.byte(before);
        // What follows a letter and belongs to none is past it.
        let letter = self.text[start..].chars().next().map_or(0, char::len_utf8);
        let is_letter = self.text[start + letter..].starts_with(SOFT_HYPHEN)
            || self.beside.contains(&(start + letter))
            || self.composed().is_some_and(|words| words.start <= byte);
        if is_letter || byte - start > (self.byte(after) - start) / 2 {
            after
        } else {
            before
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use stesura_core::manuscript::{Alignment, BlockLayout, Mark, MarkSet};
    use uuid::Uuid;

    fn prose(is_indented: bool) -> Setting {
        Setting::Prose(ProseSetting {
            alignment: Alignment::Justify,
            is_indented,
        })
    }

    fn plain(text: &str) -> Paragraph {
        Paragraph::plain(text, prose(false))
    }

    fn chip(at: usize, reminder: &str) -> Chip {
        Chip {
            at,
            id: PlaceholderId::from_uuid(Uuid::nil()),
            reminder: reminder.to_owned(),
        }
    }

    #[test]
    fn a_line_of_a_screenplay_starts_in_its_column() {
        let element = Setting::Script(ScriptElement::Dialogue);
        let paragraph = Paragraph::plain("one two", element);
        let shown = Display::typed(&paragraph, &[(0, 2), (4, 1)]);
        assert_eq!(shown.text, "\u{a0}\u{a0}one \u{2028}\u{a0}two");
        // In the empty cells the caret goes to the letter after them.
        assert_eq!(
            (shown.byte(0), shown.nearest(0), shown.nearest(8)),
            (4, 0, 4)
        );
        let inked = shown.inked(shown.bytes(&(0..7)));
        assert_eq!(inked, [4..8, 13..16]);
        let empty = Display::typed(&Paragraph::plain("", element), &[(0, 2)]);
        assert_eq!((empty.text.as_str(), empty.caret(0)), ("\u{a0}\u{a0}", 4));
    }

    #[test]
    fn plain_text_is_itself() {
        let shown = Display::new(&plain("aè🌱b"), &[], &[]);
        assert_eq!(shown.text, "aè🌱b");
        assert_eq!((shown.len(), shown.byte(2), shown.byte(9)), (4, 3, 8));
        for at in 0..=4 {
            assert_eq!(shown.nearest(shown.byte(at)), at);
            assert_eq!(shown.character_from(shown.byte(at)), at);
        }
    }

    #[test]
    fn a_hyphen_belongs_to_no_character() {
        let shown = Display::new(&plain("perché"), &[3], &[]);
        assert_eq!(shown.text, "per\u{ad}ché");
        assert_eq!(shown.byte(3), 5, "the caret is after the hyphen");
        assert_eq!(shown.nearest(3), 3, "the end of the first line");
        assert_eq!(shown.nearest(2), 2);
    }

    #[test]
    fn a_placeholder_shows_its_reminder_as_one_character() {
        let mut paragraph = plain("a\u{fffc}b");
        paragraph.chips = vec![chip(1, "the name")];
        let shown = Display::new(&paragraph, &[], &[]);
        assert_eq!(shown.text, "a\u{2009}the\u{a0}name\u{2009}b");
        let end = shown.byte(2);
        assert_eq!(shown.nearest(4), 1);
        assert_eq!(shown.nearest(end - 3), 2);
        assert_eq!(shown.character_from(4), 2);
    }

    #[test]
    fn the_words_of_an_input_method_show_before_the_caret_character() {
        let mut paragraph = plain("ab");
        paragraph.preedit = Some(Preedit {
            at: 1,
            text: "にほ".to_owned(),
            cursor: 1,
        });
        let shown = Display::new(&paragraph, &[], &[]);
        assert_eq!(shown.text, "aにほb");
        assert_eq!((shown.byte(1), shown.caret(1)), (7, 4));
        assert_eq!((shown.caret(0), shown.caret(2)), (0, 8));
        assert_eq!(shown.composed(), Some(1..7));
        assert_eq!(shown.nearest(4), 1);
        paragraph.preedit.as_mut().expect("composing").at = 2;
        let shown = Display::new(&paragraph, &[], &[]);
        assert_eq!(shown.text, "abにほ");
        assert_eq!((shown.byte(2), shown.caret(2)), (8, 5));
    }

    #[test]
    fn an_anchor_shows_nothing() {
        let mut paragraph = plain("a\u{fffc}b");
        paragraph.hidden = vec![1];
        let shown = Display::new(&paragraph, &[], &[]);
        assert_eq!(shown.text, "ab");
        assert_eq!((shown.byte(1), shown.byte(2), shown.byte(3)), (1, 1, 2));
    }

    #[test]
    fn a_line_beside_the_initial_starts_after_its_room() {
        let shown = Display::new(&plain("The ferry left"), &[6], &[4, 6]);
        assert_eq!(shown.text, "The xfe\u{ad}xrry left");
        let room: Vec<_> = shown.beside().collect();
        assert_eq!(room, [4..5, 9..10]);
        for at in [4, 6] {
            assert_eq!(shown.nearest(shown.byte(at)), at);
            assert_eq!(shown.character_from(shown.byte(at)), at);
        }
        assert_eq!(shown.character_from(4), 4, "the room belongs to its line");
        assert_eq!(shown.nearest(4), 4);
    }

    #[test]
    fn an_empty_paragraph_beside_the_initial_has_the_caret_after_its_room() {
        let mut paragraph = plain("");
        let shown = Display::new(&paragraph, &[], &[0]);
        assert_eq!((shown.text.as_str(), shown.len()), ("x", 0));
        assert_eq!(
            (shown.caret(0), shown.nearest(0), shown.nearest(1)),
            (1, 0, 0)
        );
        paragraph.preedit = Some(Preedit {
            at: 0,
            text: "e".to_owned(),
            cursor: 1,
        });
        let shown = Display::new(&paragraph, &[], &[0]);
        assert_eq!((shown.text.as_str(), shown.caret(0)), ("xe", 2));
    }

    #[test]
    fn only_prose_at_the_left_stands_beside_an_initial() {
        assert!(plain("One").stands_beside());
        assert!(plain("").stands_beside());
        for setting in [Setting::SceneBreak, Setting::Verse, Setting::Kept] {
            assert!(!Paragraph::plain("One", setting).stands_beside());
        }
        let centred = Setting::Prose(ProseSetting {
            alignment: Alignment::Center,
            is_indented: false,
        });
        assert!(!Paragraph::plain("One", centred).stands_beside());
    }

    /// The initials of the paragraphs of a page with `texts`, all of prose.
    fn initials(
        kind: ChapterKind,
        texts: &[&str],
        preedit: Option<&Preedit>,
    ) -> Vec<Option<usize>> {
        let mut at = 0;
        let blocks = texts.iter().map(|text| {
            let range = at..at + text.chars().count();
            at = range.end + 1;
            BlockLayout {
                range,
                kind: BlockKind::Paragraph(ParagraphStyle::Body),
                opens_section: false,
            }
        });
        let layout = ChapterLayout {
            alignment: Alignment::default(),
            chapter: Uuid::nil(),
            title: None,
            kind,
            blocks: blocks.collect(),
            text: texts.join("\n"),
            marks: Vec::new(),
            kept_inlines: std::iter::empty().collect(),
            atoms: Vec::new(),
        };
        let found = paragraphs(&layout, preedit, &[], None, &[]);
        found.iter().map(|paragraph| paragraph.initial).collect()
    }

    #[test]
    fn only_the_first_prose_of_a_chapter_has_an_initial() {
        assert_eq!(
            initials(ChapterKind::Chapter, &["One", "Two"], None),
            [Some(1), None]
        );
        assert_eq!(
            initials(ChapterKind::Chapter, &["", "«Two»"], None),
            [None, Some(2)]
        );
        assert_eq!(
            initials(ChapterKind::Chapter, &["E\u{300} so"], None),
            [Some(2)]
        );
        assert_eq!(
            initials(ChapterKind::Chapter, &["— One", "Two"], None),
            [None, None]
        );
        let composing = |at| Preedit {
            at,
            text: "e".to_owned(),
            cursor: 1,
        };
        assert_eq!(
            initials(ChapterKind::Chapter, &["One"], Some(&composing(0))),
            [None]
        );
        assert_eq!(
            initials(ChapterKind::Chapter, &["One"], Some(&composing(1))),
            [Some(1)]
        );
    }

    #[test]
    fn a_page_outside_the_story_has_no_initial() {
        for kind in ChapterKind::ALL {
            let expected = kind.tells_story().then_some(1);
            assert_eq!(initials(kind, &["One"], None), [expected], "{kind:?}");
        }
    }

    #[test]
    fn each_paragraph_takes_its_part_of_the_chapter() {
        let block = |range, opens_section| BlockLayout {
            range,
            kind: BlockKind::Paragraph(ParagraphStyle::Body),
            opens_section,
        };
        let strong = MarkSet::default().with(Mark::Strong);
        let layout = ChapterLayout {
            alignment: Alignment::default(),
            chapter: Uuid::nil(),
            kind: ChapterKind::Chapter,
            title: None,
            text: "one\n\ntwè \u{fffc}".to_owned(),
            blocks: vec![block(0..3, true), block(4..4, false), block(5..10, false)],
            marks: vec![
                MarkRun {
                    range: 1..3,
                    marks: strong,
                },
                MarkRun {
                    range: 5..7,
                    marks: strong,
                },
            ],
            kept_inlines: std::iter::once(7..8).collect(),
            atoms: vec![InlineAtom::Placeholder {
                id: PlaceholderId::from_uuid(Uuid::nil()),
                at: 9,
                reminder: "x".to_owned(),
            }],
        };
        let preedit = Preedit {
            at: 4,
            text: "e".to_owned(),
            cursor: 1,
        };
        let sketch = PageSketch {
            section: stesura_core::manuscript::SectionId::from_uuid(Uuid::nil()),
            chapter: Uuid::nil(),
            start: 4,
            end: 4,
            is_blank: true,
            text: "later".to_owned(),
        };
        let found = paragraphs(&layout, Some(&preedit), &[sketch], None, &[]);
        let sketched: Vec<bool> = found.iter().map(|p| p.sketch.is_some()).collect();
        assert_eq!(sketched, [false, true, false]);
        assert_eq!(
            found.iter().map(|p| p.text.as_str()).collect::<Vec<_>>(),
            ["one", "", "twè \u{fffc}"]
        );
        assert_eq!(found[0].setting, prose(false));
        assert_eq!(found[1].setting, prose(true));
        assert_eq!(found[0].marks[0].range, 1..3);
        assert_eq!(found[2].marks[0].range, 0..2);
        assert_eq!(found[2].kept.first(), Some(&(2..3)));
        assert_eq!(found[2].chips, [chip(4, "x")]);
        assert_eq!(found[0].preedit, None);
        assert_eq!(found[1].preedit.as_ref().map(|p| p.at), Some(0));
    }

    #[test]
    fn only_prose_that_starts_at_the_left_has_the_initial() {
        let opening = |alignment| {
            let layout = ChapterLayout {
                alignment,
                chapter: Uuid::nil(),
                kind: ChapterKind::Chapter,
                title: None,
                text: "One".to_owned(),
                blocks: vec![BlockLayout {
                    kind: BlockKind::Paragraph(ParagraphStyle::Body),
                    range: 0..3,
                    opens_section: true,
                }],
                marks: Vec::new(),
                kept_inlines: Vec::new(),
                atoms: Vec::new(),
            };
            paragraphs(&layout, None, &[], None, &[])[0].initial
        };
        assert_eq!(opening(Alignment::Justify), Some(1));
        assert_eq!(opening(Alignment::Left), Some(1));
        assert_eq!(opening(Alignment::Center), None);
        assert_eq!(opening(Alignment::Right), None);
    }
}
