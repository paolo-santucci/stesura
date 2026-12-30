//! Sets paragraphs in lines with Pango, in page units.
//!
//! The lines are measured at zoom 1 and drawn at any zoom, so a page always holds
//! the same text. Positions are Pango units: the page engine counts in whole
//! numbers, and a line is not a whole number of pixels high.

use std::ops::Range;

use gtk::pango;
use stesura_core::fonts::{MONO_FAMILY, SCRIPT_FAMILY};
use stesura_core::layout::{hyphenation, HyphenationLanguage};
use stesura_core::manuscript::{Alignment, Footnote, Mark, ScriptElement};
use stesura_core::page_style::{DropCap, ScriptStyle};
use stesura_core::screenplay::layout::{Remark, ScriptRow, NUMBER_LINE, TOP_LINES};

use super::display::{Display, Paragraph, Setting, Sketch};
use super::geometry::PageSize;
use crate::ui::chapter_heads::{head_attributes, head_reserve, HEAD_ABOVE_EM, HEAD_BELOW_EM};
use crate::ui::chapter_label::Heading;
use crate::ui::footnote_list::word_attributes;
use crate::ui::format_tags::{BODY_INDENT_EM, POETRY_INSET_EM, SCENE_BREAK_SPACE_EM};
use crate::ui::page_stand_in::NoteLook;
use crate::ui::page_theme::{
    Color, PageTheme, BODY_LINE_HEIGHT, BOX_EDGE, BOX_EM, BOX_LINE_EM, BOX_MARGIN_EM, BOX_PAD_X,
    BOX_PAD_Y, NOTE_EM, NOTE_INDENT_EM, NOTE_LINE_EM, NOTE_NUMBER_EM, NUMERAL_EM, NUMERAL_RISE_EM,
};

/// Page units as Pango units.
pub(super) fn units(value: f64) -> i32 {
    (value * f64::from(pango::SCALE)).round() as i32
}

/// Pango units as page units.
pub(super) fn pixels(value: i32) -> f64 {
    f64::from(value) / f64::from(pango::SCALE)
}

/// One line of a set paragraph.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct SetLine {
    /// Its characters, from the start of the paragraph; the last line has the
    /// line break too.
    pub(super) source: Range<usize>,
    /// Its height, with `above` and what is left below it.
    pub(super) height: i32,
    /// Empty space over the line.
    pub(super) above: i32,
    /// Its top in the layout of the paragraph.
    pub(super) top: i32,
    /// Height of the line itself.
    pub(super) box_height: i32,
    /// Where the text begins, for a line of a screenplay or one beside the initial of
    /// another paragraph: nothing of it is before.
    pub(super) left: i32,
}

/// A paragraph in lines.
#[derive(Clone, Debug)]
pub(super) struct SetParagraph {
    pub(super) paragraph: Paragraph,
    pub(super) display: Display,
    pub(super) layout: pango::Layout,
    pub(super) lines: Vec<SetLine>,
    /// Left edge of the layout from that of the text.
    pub(super) inset: f64,
    /// Space between the last line and the sketch under it.
    sketch_gap: i32,
    /// The large initial, drawn beside the first lines.
    pub(super) initial: Option<Initial>,
    /// What it was set for.
    pub(super) flow: Flow,
    /// The lines beside the initial that it leaves to the next paragraph.
    pub(super) left_beside: Option<Beside>,
}

/// Lines beside the large initial of a paragraph before, still without text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Beside {
    /// The room they leave free, as [`Initial::room`].
    room: Room,
    /// How many they are, one at least.
    lines: usize,
}

/// What the setting of a paragraph takes from the paragraphs around it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Flow {
    /// The lines beside an initial that the paragraph before left.
    pub(super) beside: Option<Beside>,
    /// The next paragraph takes the lines beside the initial that this one leaves.
    /// Without one they stay empty, and what follows starts under the initial.
    pub(super) goes_on: bool,
}

/// The large initial of a chapter, set on its own.
#[derive(Clone, Debug)]
pub(super) struct Initial {
    pub(super) layout: pango::Layout,
    /// Top of its layout from that of the paragraph, in page units.
    pub(super) top: f64,
    /// Characters of the paragraph it shows.
    pub(super) shown: usize,
    /// The room the lines beside it leave free, as high as a line of the text.
    pub(super) room: Room,
}

/// The place beside the text that a large initial takes in one line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Room {
    pub(super) width: i32,
    /// From the baseline of the line, as the box of a shape is.
    top: i32,
    height: i32,
}

impl SetParagraph {
    /// Top of the sketch on the page, from the top of the last line.
    pub(super) fn sketch_top(&self) -> f64 {
        let last = self.lines.last().map_or(0, |line| line.box_height);
        match &self.paragraph.sketch {
            Some(sketch) if !sketch.is_blank => pixels(last + self.sketch_gap),
            _ => 0.0,
        }
    }

    /// The height of its letters, where those of the text are `body` high.
    pub(super) fn letter_height(&self, body: f64) -> f64 {
        match self.paragraph.setting {
            Setting::Litrpg { .. } => BOX_EM * body,
            _ => body,
        }
    }

    /// Characters of the paragraph with the line break that ends it.
    pub(super) fn len(&self) -> usize {
        self.display.len() + 1
    }

    /// The horizontal place of the caret at character `at`, in page units.
    pub(super) fn caret_x(&self, at: usize) -> f64 {
        let byte = i32::try_from(self.display.caret(at)).unwrap_or(i32::MAX);
        let (strong, _) = self.layout.cursor_pos(byte);
        self.inset + pixels(strong.x())
    }

    /// The right edge of what line `line` shows, in page units.
    pub(super) fn right_edge(&self, line: usize) -> f64 {
        let edges = self.byte_spans(line, &(0..self.display.text.len()));
        let left = self.lines.get(line).map_or(0, |line| line.left);
        let left = self.inset + pixels(left);
        edges.iter().map(|edge| edge.1).fold(left, f64::max)
    }

    /// The place between two characters nearest to `x` in line `line`.
    pub(super) fn place_at(&self, line: usize, x: f64) -> usize {
        let Some(set) = self.lines.get(line) else {
            return self.display.len();
        };
        let middle = set.top + set.box_height / 2;
        let (_, byte, trailing) = self.layout.xy_to_index(units(x - self.inset), middle);
        let byte = usize::try_from(byte).unwrap_or(0);
        let trailing = usize::try_from(trailing).unwrap_or(0);
        let shown = &self.display.text;
        let past: usize = shown[byte..]
            .chars()
            .take(trailing)
            .map(char::len_utf8)
            .sum();
        self.display.nearest(byte + past)
    }

    /// The left and right edges of the parts of line `line` that show the
    /// characters `range`, in page units.
    pub(super) fn spans(&self, line: usize, range: &Range<usize>) -> Vec<(f64, f64)> {
        self.byte_spans(line, &self.display.bytes(range))
    }

    /// The same for bytes of the shown text.
    pub(super) fn byte_spans(&self, line: usize, bytes: &Range<usize>) -> Vec<(f64, f64)> {
        let set = i32::try_from(line)
            .ok()
            .and_then(|line| self.layout.line_readonly(line));
        let Some(set) = set else {
            return Vec::new();
        };
        let first = usize::try_from(set.start_index()).unwrap_or(0);
        let last = first + usize::try_from(set.length()).unwrap_or(0);
        let (from, to) = (bytes.start.max(first), bytes.end.min(last));
        if from >= to {
            return Vec::new();
        }
        let left = self.lines.get(line).map_or(0, |line| line.left);
        // The ranges are from the left edge of the layout, alignment included.
        set.x_ranges(from as i32, to as i32)
            .as_chunks::<2>()
            .0
            .iter()
            .map(|[from, to]| (*from.max(&left), *to))
            .filter(|(from, to)| from < to)
            .map(|(from, to)| (self.inset + pixels(from), self.inset + pixels(to)))
            .collect()
    }
}

/// What the setting of a paragraph depends on, but for the paragraph.
pub(super) struct Typesetter {
    context: pango::Context,
    theme: PageTheme,
    page: PageSize,
    language: Option<HyphenationLanguage>,
}

/// `colour` as a Pango attribute for the text.
fn ink(colour: Color) -> pango::Attribute {
    let channel = |value: u8| u16::from(value) * 257;
    pango::AttrColor::new_foreground(channel(colour.r), channel(colour.g), channel(colour.b)).into()
}

/// Width at the right of a sketch under the text, for the button that closes it, in
/// em of the text.
const DISMISS_WIDTH_EM: f64 = 6.0;
/// Space between the text and the sketch under it, as on the continuous page.
const SKETCH_GAP_EM: f64 = 0.5;
/// Lines of the longest sketch on a page: with a chapter head and a line of text it
/// takes less than the page. The Structure view and MARGIN have all of it.
const SKETCH_LINES: usize = 10;

impl Typesetter {
    /// The font of the text, `size` page units high.
    fn font(&self, size: f64) -> pango::FontDescription {
        let mut font = pango::FontDescription::new();
        if self.page.script.is_some() {
            font.set_family(&format!("{SCRIPT_FAMILY}, {MONO_FAMILY}, monospace"));
        } else {
            font.set_family(&self.theme.font_families());
        }
        font.set_absolute_size(size * f64::from(pango::SCALE));
        font
    }

    /// Sets text on `page` with the fonts of `context`; `language` is the tag of
    /// the book's language.
    pub(super) fn new(
        context: pango::Context,
        theme: PageTheme,
        page: PageSize,
        language: &str,
    ) -> Self {
        // The lines are drawn at any zoom: whole pixels at zoom 1 mean nothing.
        context.set_round_glyph_positions(false);
        context.set_language(Some(&pango::Language::from_string(language)));
        Self {
            context,
            theme,
            page,
            language: stesura_core::layout::language(language),
        }
    }

    /// The page the text is set on.
    pub(super) fn page(&self) -> PageSize {
        self.page
    }

    /// Height of the text of a page.
    pub(super) fn body(&self) -> i32 {
        units(self.page.body_height())
    }

    /// Height of the letters of the text, from the top of the highest to the bottom
    /// of the lowest, in page units.
    pub(super) fn letter_height(&self) -> f64 {
        let metrics = self.context.metrics(Some(&self.font(self.em())), None);
        pixels(metrics.ascent() + metrics.descent())
    }

    /// Takes the look of `theme` and sheets of the size of `page`; what is already set
    /// keeps the old ones.
    pub(super) fn set_look(&mut self, theme: PageTheme, page: PageSize) {
        self.theme = theme;
        self.page = page;
    }

    fn sketch_gap(&self) -> i32 {
        units(SKETCH_GAP_EM * self.theme.body_px)
    }

    /// The text of a chapter head in `ink`, set at zoom 1.
    pub(super) fn head_attributes(&self, heading: &Heading, ink: Color) -> pango::AttrList {
        let attributes = head_attributes(heading, ink, self.theme.body_px);
        attributes.insert(pango::AttrFontDesc::new(&self.font(self.theme.body_px)));
        attributes
    }

    /// The space `heading` takes over the first line of its chapter: 4 em, the
    /// head with every line of its title, and 2 em. Half a page at most, so that a
    /// very long title leaves room for the text.
    pub(super) fn head_space(&self, heading: &Heading) -> i32 {
        let layout = pango::Layout::new(&self.context);
        layout.set_text(&heading.text());
        layout.set_width(units(self.page.body_width()));
        layout.set_wrap(pango::WrapMode::WordChar);
        layout.set_attributes(Some(&self.head_attributes(heading, self.theme.ink_muted)));
        let space = units((HEAD_ABOVE_EM + HEAD_BELOW_EM) * self.theme.body_px);
        (space + layout.size().1).min(self.body() / 2)
    }

    /// The number of a page and the top of it from that of the text: centred under the
    /// text, or over it on the right in a screenplay.
    pub(super) fn page_number(&self, number: usize) -> (pango::Layout, f64) {
        if self.page.script.is_some() {
            let layout = self.typed(&format!("{number}."));
            layout.set_width(units(self.page.body_width()));
            layout.set_alignment(pango::Alignment::Right);
            let above = (TOP_LINES - NUMBER_LINE) as f64 * self.line_height();
            return (layout, -above);
        }
        let layout = pango::Layout::new(&self.context);
        layout.set_font_description(Some(&self.font(NUMBER_SIZE_EM * self.theme.body_px)));
        layout.set_text(&number.to_string());
        layout.set_width(units(self.page.body_width()));
        layout.set_alignment(pango::Alignment::Center);
        let height = pixels(layout.size().1);
        let top = self.page.body_height() + (self.page.ends.1 - height) / 2.0;
        (layout, top)
    }

    /// The number and the words of `footnote`, for the list after the last line of its
    /// chapter.
    pub(super) fn footnote(&self, footnote: &Footnote) -> (pango::Layout, pango::Layout) {
        let em = self.theme.body_px;
        let set = |text: &str, look: pango::AttrList, width: f64| {
            let layout = pango::Layout::new(&self.context);
            layout.set_font_description(Some(&self.font(NOTE_EM * em)));
            layout.set_wrap(pango::WrapMode::WordChar);
            layout.set_width(units(width));
            layout.set_text(text);
            look.insert(pango::AttrInt::new_line_height_absolute(units(
                NOTE_LINE_EM * em,
            )));
            layout.set_attributes(Some(&look));
            layout
        };
        let number = footnote.number.to_string();
        let number = set(&number, pango::AttrList::new(), NOTE_NUMBER_EM * em);
        number.set_alignment(pango::Alignment::Right);
        let words = set(
            &footnote.words.text(),
            word_attributes(&footnote.words),
            self.page.body_width() - NOTE_INDENT_EM * em,
        );
        (number, words)
    }

    /// The size of the text, in page units.
    pub(super) fn em(&self) -> f64 {
        match self.page.script {
            // Twelve points: as high as a line.
            Some(_) => self.page.cell().1,
            None => self.theme.body_px,
        }
    }

    /// Height of a line of the text, in page units.
    pub(super) fn line_height(&self) -> f64 {
        match self.page.script {
            Some(_) => self.page.cell().1,
            None => BODY_LINE_HEIGHT * self.theme.body_px,
        }
    }

    /// The style of the screenplay that is set; `None` for a book.
    pub(super) fn script(&self) -> Option<ScriptStyle> {
        self.page.script
    }

    /// Sets a paragraph of a screenplay in the lines `rows`.
    pub(super) fn set_typed(&self, paragraph: Paragraph, rows: &[ScriptRow]) -> SetParagraph {
        let starts: Vec<(usize, usize)> = rows
            .iter()
            .map(|row| (row.source.start, row.column))
            .collect();
        let display = Display::typed(&paragraph, &starts);
        let layout = pango::Layout::new(&self.context);
        layout.set_font_description(Some(&self.font(self.em())));
        layout.set_text(&display.text);
        layout.set_attributes(Some(&self.attributes(&paragraph, &display, None)));
        let mut lines = lines_of(&layout, &display, (0, 0));
        let cell = self.page.cell().0;
        for (line, row) in lines.iter_mut().zip(rows) {
            line.left = units(row.column as f64 * cell);
        }
        SetParagraph {
            paragraph,
            display,
            layout,
            lines,
            inset: 0.0,
            sketch_gap: 0,
            initial: None,
            flow: Flow::default(),
            left_beside: None,
        }
    }

    /// Words on the page of a screenplay that are not in its text.
    pub(super) fn typed(&self, text: &str) -> pango::Layout {
        let layout = pango::Layout::new(&self.context);
        layout.set_font_description(Some(&self.font(self.em())));
        layout.set_text(text);
        let look = pango::AttrList::new();
        let height = units(self.line_height());
        look.insert(pango::AttrInt::new_line_height_absolute(height));
        layout.set_attributes(Some(&look));
        layout
    }

    /// The place of `remark` on its page.
    pub(super) fn place_of(&self, remark: &Remark) -> (f64, f64) {
        let (cell, line) = self.page.cell();
        (remark.column as f64 * cell, remark.row as f64 * line)
    }

    /// The look of a sketch, set at zoom 1.
    pub(super) fn sketch_attributes(&self, look: NoteLook) -> pango::AttrList {
        let list = pango::AttrList::new();
        list.insert(pango::AttrFontDesc::new(&self.font(self.theme.body_px)));
        if look != NoteLook::Contents {
            list.insert(pango::AttrInt::new_style(pango::Style::Italic));
        }
        list.insert(ink(self.theme.ink_muted));
        let line_height = units(BODY_LINE_HEIGHT * self.theme.body_px);
        list.insert(pango::AttrInt::new_line_height_absolute(line_height));
        list
    }

    /// The width a sketch has on the page.
    pub(super) fn sketch_width(&self, is_blank: bool) -> f64 {
        let side = if is_blank {
            0.0
        } else {
            DISMISS_WIDTH_EM * self.theme.body_px
        };
        self.page.body_width() - side
    }

    /// The lines of Contents that a page holds under the highest head
    /// ([`Typesetter::head_space`] takes half of it at most).
    fn contents_lines(&self) -> usize {
        let one_title = units(head_reserve(self.theme.body_px));
        let room = self.body() - one_title.min(self.body() / 2);
        let lines = room / units(BODY_LINE_HEIGHT * self.theme.body_px);
        usize::try_from(lines).unwrap_or(1).max(1)
    }

    /// The words of `sketch` that the page shows, cut at a word after
    /// [`SKETCH_LINES`] lines, or after a page of Contents, and their height.
    pub(super) fn sketch_words(&self, sketch: &Sketch) -> (String, i32) {
        let layout = pango::Layout::new(&self.context);
        layout.set_wrap(pango::WrapMode::WordChar);
        layout.set_width(units(self.sketch_width(sketch.is_blank)));
        layout.set_attributes(Some(&self.sketch_attributes(sketch.look)));
        let mut words = sketch.text.clone();
        layout.set_text(&words);
        // The mark of the cut can need a line of its own: ends when all fits.
        let most = match sketch.look {
            NoteLook::Contents => self.contents_lines(),
            NoteLook::Sketch | NoteLook::Prompt => SKETCH_LINES,
        };
        while let Some(line) = i32::try_from(most)
            .ok()
            .and_then(|line| layout.line_readonly(line))
        {
            words.truncate(usize::try_from(line.start_index()).unwrap_or(0));
            let kept = words.trim_end().trim_end_matches('…');
            let kept = kept.rfind(char::is_whitespace).unwrap_or(0);
            words.truncate(kept);
            words.push('…');
            layout.set_text(&words);
        }
        (words, layout.size().1)
    }

    /// Sets `paragraph` in lines, the first of them beside the initial of a paragraph
    /// before when `flow` has room there.
    pub(super) fn set(&self, paragraph: Paragraph, flow: Flow) -> SetParagraph {
        let prose = match paragraph.setting {
            Setting::Prose(prose) => Some(prose),
            _ => None,
        };
        let justified = prose.is_some_and(|prose| prose.alignment == Alignment::Justify);
        let mut hyphens = match self.language.filter(|_| justified) {
            Some(language) => hyphenation(&paragraph.text, language),
            None => Vec::new(),
        };
        let initial = self.initial(&paragraph);
        // The room beside the initial, the lines that have it, and those of them that
        // start after the initial itself: all but its own.
        let (room, rows) = match (&initial, flow.beside) {
            (Some(initial), _) => (Some(initial.room), DropCap::LINES),
            (None, Some(beside)) => (Some(beside.room), beside.lines),
            (None, None) => (None, 0),
        };
        let own = usize::from(initial.is_some());
        // The characters where they start; a paragraph without an initial has the first.
        let mut beside = Vec::new();
        if initial.is_none() && rows > 0 {
            beside.push(0);
        }
        let mut display = Display::new(&paragraph, &hyphens, &beside);
        let em = self.theme.body_px;
        let inset = match paragraph.setting {
            Setting::Verse => POETRY_INSET_EM * em,
            Setting::Litrpg { .. } => BOX_PAD_X,
            _ => 0.0,
        };
        let layout = pango::Layout::new(&self.context);
        layout.set_font_description(Some(&self.font(em)));
        layout.set_wrap(pango::WrapMode::WordChar);
        layout.set_width(units(self.page.body_width() - 2.0 * inset));
        layout.set_justify(justified);
        if prose.is_some_and(|prose| prose.is_indented) {
            layout.set_indent(units(BODY_INDENT_EM * em));
        }
        let is_scene_break = paragraph.setting == Setting::SceneBreak;
        match prose.map(|prose| prose.alignment) {
            Some(Alignment::Center) => layout.set_alignment(pango::Alignment::Center),
            Some(Alignment::Right) => layout.set_alignment(pango::Alignment::Right),
            None if is_scene_break => layout.set_alignment(pango::Alignment::Center),
            _ => {}
        }
        layout.set_text(&display.text);
        layout.set_attributes(Some(&self.attributes(&paragraph, &display, room)));
        // Where a line beside the initial starts is known when the line before it is
        // set: each turn finds one start and sets the lines again with room there. No
        // word is divided before that room: Pango would give every letter of the line
        // before it the width of the room. A turn that finds a divided word takes that
        // place to divide it away instead, so the turns come to an end.
        while own + beside.len() < rows {
            let Some(next) = layout.line_readonly((own + beside.len()) as i32) else {
                break;
            };
            let first = usize::try_from(next.start_index()).unwrap_or(0);
            let first = display.character_from(first);
            match hyphens.binary_search(&first) {
                Ok(divided) => {
                    hyphens.remove(divided);
                }
                Err(_) => beside.push(first),
            }
            display = Display::new(&paragraph, &hyphens, &beside);
            layout.set_text(&display.text);
            layout.set_attributes(Some(&self.attributes(&paragraph, &display, room)));
        }

        let around = match paragraph.setting {
            Setting::SceneBreak => (
                units(SCENE_BREAK_SPACE_EM * em),
                units(SCENE_BREAK_SPACE_EM * em),
            ),
            Setting::Litrpg { first, last } => {
                let space = units(BOX_MARGIN_EM * em + BOX_PAD_Y + BOX_EDGE);
                let of = |is_end: bool| if is_end { space } else { 0 };
                (of(first), of(last))
            }
            _ => (0, 0),
        };
        let mut lines = lines_of(&layout, &display, around);
        // A selection does not go over the initial of another paragraph, which is
        // painted before this one.
        if let Some(beside) = flow.beside {
            for line in lines.iter_mut().take(rows) {
                line.left = beside.room.width;
            }
        }
        // The lines beside the initial go to the next paragraph, or stay empty when it
        // cannot stand there.
        let missing = rows.saturating_sub(lines.len());
        let left_beside = room
            .filter(|_| flow.goes_on && missing > 0)
            .map(|room| Beside {
                room,
                lines: missing,
            });
        let under = match (left_beside, lines.last_mut()) {
            (None, Some(last)) => {
                let under = missing as i32 * units(BODY_LINE_HEIGHT * em);
                last.height += under;
                under
            }
            _ => 0,
        };
        if let (Some(sketch), Some(last)) = (&paragraph.sketch, lines.last_mut()) {
            let (_, height) = self.sketch_words(sketch);
            last.height += if sketch.is_blank {
                (height - last.box_height).max(0)
            } else {
                height + self.sketch_gap()
            };
        }
        SetParagraph {
            paragraph,
            display,
            layout,
            lines,
            inset,
            sketch_gap: self.sketch_gap() + under,
            initial,
            flow,
            left_beside,
        }
    }

    /// The initial of `paragraph` in the size that spans its lines, from the top of the
    /// capitals of the first to the baseline of the last; `None` when it has none or
    /// the author wants none.
    fn initial(&self, paragraph: &Paragraph) -> Option<Initial> {
        let shown = paragraph.initial?;
        let cap = self.theme.drop_cap;
        let letters: String = paragraph.text.chars().take(shown).collect();
        let em = self.theme.body_px;
        let pitches = (DropCap::LINES - 1) as f64 * BODY_LINE_HEIGHT * em;

        let body = self.capital(&self.font(em));
        let mut font = pango::FontDescription::new();
        font.set_family(cap.family()?);
        font.set_absolute_size(units(TRIAL_SIZE).into());
        let trial = f64::from(self.capital(&font).height());
        let height = units(pitches) + body.height();
        let size = TRIAL_SIZE * f64::from(height) / trial.max(1.0);
        font.set_absolute_size(units(size).into());

        let layout = pango::Layout::new(&self.context);
        layout.set_font_description(Some(&font));
        layout.set_text(&letters);
        let width = pixels(layout.size().0);
        let room = width + cap.overhang(&letters) * size + INITIAL_GAP_EM * em;
        // The baseline of the first line of the text, whose height is fixed.
        let line = pango::Layout::new(&self.context);
        line.set_font_description(Some(&self.font(em)));
        line.set_text(CAPITAL);
        let look = pango::AttrList::new();
        look.insert(pango::AttrInt::new_line_height_absolute(units(
            BODY_LINE_HEIGHT * em,
        )));
        line.set_attributes(Some(&look));
        // Measured from the baseline, as the box of a shape is.
        let strut = line.line_readonly(0)?.extents().1;
        Some(Initial {
            top: pixels(line.baseline() - layout.baseline()) + pitches,
            layout,
            shown,
            room: Room {
                width: units(room),
                top: strut.y(),
                height: strut.height(),
            },
        })
    }

    /// The box of the ink of a capital letter in `font`, without its serifs' overshoot
    /// of round letters.
    fn capital(&self, font: &pango::FontDescription) -> pango::Rectangle {
        let layout = pango::Layout::new(&self.context);
        layout.set_font_description(Some(font));
        layout.set_text(CAPITAL);
        layout.extents().0
    }

    /// The look of the text of `paragraph`; `room` is that of the initial it has, or
    /// stands beside.
    fn attributes(
        &self,
        paragraph: &Paragraph,
        display: &Display,
        room: Option<Room>,
    ) -> pango::AttrList {
        let list = pango::AttrList::new();
        let line_height = units(match paragraph.setting {
            Setting::Litrpg { .. } => BOX_LINE_EM * self.theme.body_px,
            _ => self.line_height(),
        });
        list.insert(pango::AttrInt::new_line_height_absolute(line_height));
        let over = |attribute: pango::Attribute, bytes: Range<usize>| {
            // A line under the words does not go on under the empty cells.
            for part in display.inked(bytes) {
                let mut attribute = attribute.clone();
                attribute.set_start_index(u32::try_from(part.start).unwrap_or(u32::MAX));
                attribute.set_end_index(u32::try_from(part.end).unwrap_or(u32::MAX));
                list.insert(attribute);
            }
        };
        match paragraph.setting {
            Setting::SceneBreak => list.insert(ink(self.theme.ornament)),
            Setting::Kept => list.insert(ink(self.theme.ink_muted)),
            Setting::Litrpg { .. } => {
                list.insert(pango::AttrString::new_family(MONO_FAMILY));
                let size = units(BOX_EM * self.theme.body_px);
                list.insert(pango::AttrSize::new_size_absolute(size));
            }
            Setting::Script(ScriptElement::SceneHeading(_)) => {
                let whole = 0..display.text.len();
                let bold = pango::AttrInt::new_weight(pango::Weight::Bold);
                over(bold.into(), whole.clone());
                if self.page.script.is_some_and(|own| own.underlines_headings) {
                    let line = pango::AttrInt::new_underline(pango::Underline::Single);
                    over(line.into(), whole);
                }
            }
            _ => {}
        }
        for run in &paragraph.marks {
            let bytes = display.bytes(&run.range);
            let looks: [(Mark, pango::Attribute); 4] = [
                (
                    Mark::Emphasis,
                    pango::AttrInt::new_style(pango::Style::Italic).into(),
                ),
                (
                    Mark::Strong,
                    pango::AttrInt::new_weight(pango::Weight::Bold).into(),
                ),
                (
                    Mark::Underline,
                    pango::AttrInt::new_underline(pango::Underline::Single).into(),
                ),
                (Mark::Strike, pango::AttrInt::new_strikethrough(true).into()),
            ];
            for (mark, look) in looks {
                if run.marks.contains(mark) {
                    over(look, bytes.clone());
                }
            }
        }
        for range in &paragraph.kept {
            over(ink(self.theme.ink_muted), display.bytes(range));
        }
        for chip in &paragraph.chips {
            let bytes = display.bytes(&(chip.at..chip.at + 1));
            over(ink(self.theme.placeholder.text), bytes);
        }
        for numeral in &paragraph.numerals {
            let bytes = display.bytes(&(numeral.at..numeral.at + 1));
            let em = self.em();
            over(ink(self.theme.ornament), bytes.clone());
            let size = pango::AttrSize::new_size_absolute(units(NUMERAL_EM * em));
            over(size.into(), bytes.clone());
            over(
                pango::AttrInt::new_rise(units(NUMERAL_RISE_EM * em)).into(),
                bytes.clone(),
            );
            // Its own line is low, so that a raised number does not push its line down.
            let height = pango::AttrInt::new_line_height_absolute(units(NUMERAL_EM * em));
            over(height.into(), bytes);
        }
        if let Some(room) = room {
            // The letter of the initial takes the room; the marks before it none.
            let shape = |width| {
                let area = pango::Rectangle::new(0, room.top, width, room.height);
                pango::AttrShape::new(&area, &area).into()
            };
            if let Some(shown) = paragraph.initial {
                let letter = display.byte(shown.saturating_sub(1))..display.byte(shown);
                over(shape(0), 0..letter.start);
                over(shape(room.width), letter);
            }
            for bytes in display.beside() {
                // Pango counts a space before a shape in the width of the line it
                // ends, which would stop short of the margin.
                if display.text[..bytes.start].ends_with(' ') {
                    over(shape(0), bytes.start - 1..bytes.start);
                }
                over(shape(room.width), bytes);
            }
        }
        if let Some(bytes) = display.composed() {
            let line = pango::AttrInt::new_underline(pango::Underline::Single);
            over(line.into(), bytes);
        }
        list
    }
}

/// A flat letter, as high as the capitals of a font.
const CAPITAL: &str = "H";
/// The size at which the font of the initial is measured, to find the one it needs.
const TRIAL_SIZE: f64 = 100.0;
/// Space between the initial and the text beside it, as in the PDF.
const INITIAL_GAP_EM: f64 = 0.35;
/// Size of a page number, in em of the text.
const NUMBER_SIZE_EM: f64 = 0.75;

/// The lines of `layout`, with the empty space `around` over the first and under the
/// last. Together they hold every character of the paragraph and its line break.
fn lines_of(layout: &pango::Layout, display: &Display, around: (i32, i32)) -> Vec<SetLine> {
    let mut lines: Vec<SetLine> = Vec::new();
    let mut iter = layout.iter();
    // Walks the lines from the first; an empty paragraph has one too.
    loop {
        let (top, bottom) = iter.line_yrange();
        let first = iter
            .line_readonly()
            .map_or(0, |line| usize::try_from(line.start_index()).unwrap_or(0));
        // A line that starts inside one character shows its end only.
        let start = display.character_from(first);
        if let Some(last) = lines.last_mut() {
            last.source.end = start;
        }
        lines.push(SetLine {
            source: start..display.len() + 1,
            height: bottom - top,
            above: 0,
            top,
            box_height: bottom - top,
            left: 0,
        });
        if !iter.next_line() {
            break;
        }
    }
    if let Some(first) = lines.first_mut() {
        first.source.start = 0;
        first.above = around.0;
        first.height += around.0;
    }
    if let Some(last) = lines.last_mut() {
        last.height += around.1;
    }
    lines
}
