//! Sets paragraphs in lines with Pango, in page units.
//!
//! The lines are measured at zoom 1 and drawn at any zoom, so a page always holds
//! the same text. Positions are Pango units: the page engine counts in whole
//! numbers, and a line is not a whole number of pixels high.

use std::ops::Range;

use gtk::pango;
use stesura_core::layout::{hyphenation, HyphenationLanguage};
use stesura_core::manuscript::Mark;

use super::display::{Display, Paragraph, Setting, Sketch};
use super::geometry::PageSize;
use crate::ui::chapter_heads::{head_attributes, head_reserve, HEAD_ABOVE_EM, HEAD_BELOW_EM};
use crate::ui::chapter_label::Heading;
use crate::ui::format_tags::{BODY_INDENT_EM, POETRY_INSET_EM, SCENE_BREAK_SPACE_EM};
use crate::ui::page_stand_in::NoteLook;
use crate::ui::page_theme::{Color, PageTheme, BODY_FONTS, BODY_LINE_HEIGHT, BODY_SIZE_PX};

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
}

impl SetParagraph {
    /// Top of the sketch on the page, from the top of the last line.
    pub(super) fn sketch_top(&self) -> f64 {
        let last = self.lines.last().map_or(0, |line| line.box_height);
        match &self.paragraph.sketch {
            Some(sketch) if !sketch.is_blank => pixels(last) + SKETCH_GAP,
            _ => 0.0,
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
        edges.iter().map(|edge| edge.1).fold(self.inset, f64::max)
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
        // The ranges are from the left edge of the layout, alignment included.
        set.x_ranges(from as i32, to as i32)
            .as_chunks::<2>()
            .0
            .iter()
            .map(|[from, to]| (self.inset + pixels(*from), self.inset + pixels(*to)))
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

/// Width at the right of a sketch under the text, for the button that closes it.
pub(super) const DISMISS_WIDTH: f64 = 6.0 * BODY_SIZE_PX;
/// Space between the text and the sketch under it, as on the continuous page.
const SKETCH_GAP: f64 = 0.5 * BODY_SIZE_PX;
/// Lines of the longest sketch on a page: with a chapter head and a line of text it
/// takes less than the page. The Structure view and MARGIN have all of it.
const SKETCH_LINES: usize = 10;

/// The font of the text, `size` page units high.
fn font(size: f64) -> pango::FontDescription {
    let mut font = pango::FontDescription::new();
    font.set_family(BODY_FONTS);
    font.set_absolute_size(size * f64::from(pango::SCALE));
    font
}

impl Typesetter {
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
        let metrics = self.context.metrics(Some(&font(BODY_SIZE_PX)), None);
        pixels(metrics.ascent() + metrics.descent())
    }

    /// Takes sheets of the size of `page`; what is already set keeps the old one.
    pub(super) fn set_page(&mut self, page: PageSize) {
        self.page = page;
    }

    /// Takes the colours of `theme`; what is already set keeps the old ones.
    pub(super) fn set_theme(&mut self, theme: PageTheme) {
        self.theme = theme;
    }

    /// The text of a chapter head, set at zoom 1.
    pub(super) fn head_attributes(&self, heading: &Heading) -> pango::AttrList {
        let attributes = head_attributes(heading, self.theme.ink_muted, BODY_SIZE_PX);
        attributes.insert(pango::AttrFontDesc::new(&font(BODY_SIZE_PX)));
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
        layout.set_attributes(Some(&self.head_attributes(heading)));
        let space = units((HEAD_ABOVE_EM + HEAD_BELOW_EM) * BODY_SIZE_PX);
        (space + layout.size().1).min(self.body() / 2)
    }

    /// The text of a page number, centred on the page.
    pub(super) fn page_number(&self, number: usize) -> pango::Layout {
        let layout = pango::Layout::new(&self.context);
        layout.set_font_description(Some(&font(NUMBER_SIZE_EM * BODY_SIZE_PX)));
        layout.set_text(&number.to_string());
        layout.set_width(units(self.page.body_width()));
        layout.set_alignment(pango::Alignment::Center);
        layout
    }

    /// The look of a sketch, set at zoom 1.
    pub(super) fn sketch_attributes(&self, look: NoteLook) -> pango::AttrList {
        let list = pango::AttrList::new();
        list.insert(pango::AttrFontDesc::new(&font(BODY_SIZE_PX)));
        if look != NoteLook::Contents {
            list.insert(pango::AttrInt::new_style(pango::Style::Italic));
        }
        list.insert(ink(self.theme.ink_muted));
        let line_height = units(BODY_LINE_HEIGHT * BODY_SIZE_PX);
        list.insert(pango::AttrInt::new_line_height_absolute(line_height));
        list
    }

    /// The width a sketch has on the page.
    pub(super) fn sketch_width(&self, is_blank: bool) -> f64 {
        let side = if is_blank { 0.0 } else { DISMISS_WIDTH };
        self.page.body_width() - side
    }

    /// The lines of Contents that a page holds under the highest head
    /// ([`Typesetter::head_space`] takes half of it at most).
    fn contents_lines(&self) -> usize {
        let one_title = units(head_reserve(BODY_SIZE_PX));
        let room = self.body() - one_title.min(self.body() / 2);
        let lines = room / units(BODY_LINE_HEIGHT * BODY_SIZE_PX);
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

    /// Sets `paragraph` in lines.
    pub(super) fn set(&self, paragraph: Paragraph) -> SetParagraph {
        let justified = matches!(paragraph.setting, Setting::Flush | Setting::Indented);
        let hyphens = match self.language.filter(|_| justified) {
            Some(language) => hyphenation(&paragraph.text, language),
            None => Vec::new(),
        };
        let display = Display::new(&paragraph, &hyphens);
        let em = BODY_SIZE_PX;
        let inset = match paragraph.setting {
            Setting::Verse => POETRY_INSET_EM * em,
            _ => 0.0,
        };
        let layout = pango::Layout::new(&self.context);
        layout.set_font_description(Some(&font(em)));
        layout.set_wrap(pango::WrapMode::WordChar);
        layout.set_width(units(self.page.body_width() - 2.0 * inset));
        layout.set_justify(justified);
        match paragraph.setting {
            Setting::Indented => layout.set_indent(units(BODY_INDENT_EM * em)),
            Setting::SceneBreak | Setting::Centred => {
                layout.set_alignment(pango::Alignment::Center);
            }
            _ => {}
        }
        layout.set_text(&display.text);
        layout.set_attributes(Some(&self.attributes(&paragraph, &display)));

        let around = match paragraph.setting {
            Setting::SceneBreak => units(SCENE_BREAK_SPACE_EM * em),
            _ => 0,
        };
        let mut lines = lines_of(&layout, &display, around);
        if let (Some(sketch), Some(last)) = (&paragraph.sketch, lines.last_mut()) {
            let (_, height) = self.sketch_words(sketch);
            last.height += if sketch.is_blank {
                (height - last.box_height).max(0)
            } else {
                height + units(SKETCH_GAP)
            };
        }
        SetParagraph {
            paragraph,
            display,
            layout,
            lines,
            inset,
        }
    }

    fn attributes(&self, paragraph: &Paragraph, display: &Display) -> pango::AttrList {
        let list = pango::AttrList::new();
        let line_height = units(BODY_LINE_HEIGHT * BODY_SIZE_PX);
        list.insert(pango::AttrInt::new_line_height_absolute(line_height));
        let over = |mut attribute: pango::Attribute, bytes: Range<usize>| {
            attribute.set_start_index(u32::try_from(bytes.start).unwrap_or(u32::MAX));
            attribute.set_end_index(u32::try_from(bytes.end).unwrap_or(u32::MAX));
            list.insert(attribute);
        };
        match paragraph.setting {
            Setting::SceneBreak => list.insert(ink(self.theme.ornament)),
            Setting::Kept => list.insert(ink(self.theme.ink_muted)),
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
        if let Some(bytes) = display.composed() {
            let line = pango::AttrInt::new_underline(pango::Underline::Single);
            over(line.into(), bytes);
        }
        list
    }
}

/// Size of a page number, in em of the text.
const NUMBER_SIZE_EM: f64 = 0.75;

/// The lines of `layout`, with `around` empty space over the first and under the
/// last. Together they hold every character of the paragraph and its line break.
fn lines_of(layout: &pango::Layout, display: &Display, around: i32) -> Vec<SetLine> {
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
        });
        if !iter.next_line() {
            break;
        }
    }
    if let Some(first) = lines.first_mut() {
        first.source.start = 0;
        first.above = around;
        first.height += around;
    }
    if let Some(last) = lines.last_mut() {
        last.height += around;
    }
    lines
}
