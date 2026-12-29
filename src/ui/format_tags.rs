//! Tag table of the Manuscript page (FR-23, FR-24, FR-28, FR-42, FR-43).
//!
//! Two halves with one seam. [`tag_spans`] is a pure function: it maps a
//! GTK-free [`ChapterLayout`] to `(range, tag name)` pairs in the chapter's
//! scalar offsets, and is tested without GTK. [`build_tag_table`] creates the
//! `GtkTextTag`s those names refer to. Every metric is an em multiple of the
//! body size (bible 4.3) scaled by the zoom, and every colour and padding is
//! read from [`PageTheme`]; this file holds no colour literal.
//!
//! `PageTheme` carries colours and sheet paddings but no font size, so the body
//! size in pixels (`type.body.size`, 17 px by default) is an input of
//! [`TagMetrics`], supplied by the caller from the font setting.

use gtk::glib::translate::IntoGlib;
use gtk::pango;
use gtk::prelude::*;
use stesura_core::fonts::MONO_FAMILY;
use stesura_core::manuscript::{
    Alignment, BlockKind, BlockLayout, ChapterLayout, Mark, ParagraphStyle,
};

use super::chapter_heads::head_reserve;
use super::page_theme::{
    clamp_zoom, search_hit_look, selection_colour, PageTheme, BOX_EDGE, BOX_EM, BOX_LINE_EM,
    BOX_MARGIN_EM, BOX_PAD_X, BOX_PAD_Y,
};

/// Tag of a body paragraph that opens a chapter or a scene: no indent.
pub(super) const INDENT_NONE: &str = "indent-none";
/// Tag of any other body paragraph: first-line indent of `type.body.indent`.
pub(super) const INDENT: &str = "indent";
/// Tag of a flush paragraph: no indent.
pub(super) const FLUSH: &str = "flush";
/// Tag of a stanza line: `type.poetry.inset` on both sides, no indent,
/// not justified.
pub(super) const POETRY: &str = "poetry";
/// Tag of a line of a LitRPG box: the letters of `type.mono`, no indent, not justified.
pub(super) const LITRPG: &str = "litrpg";
/// Tags of the first line of a box, which has the space over the frame; of a first
/// line at the top of a chapter, where the paper has room for it already; of the last
/// line, with the space under the frame; and of a last line at the end of a chapter,
/// where the view keeps that space (`EndSpace::Box`). Every box has one of each pair.
pub(super) const LITRPG_FIRST: &str = "litrpg-first";
pub(super) const LITRPG_TOP: &str = "litrpg-top";
pub(super) const LITRPG_LAST: &str = "litrpg-last";
pub(super) const LITRPG_END: &str = "litrpg-end";
/// Tag of a paragraph in the middle, no indent: one of a dedication or an epigraph, or
/// one the author centred.
pub(super) const CENTRED: &str = "centred";
/// Tag of a paragraph at the right edge, no indent.
pub(super) const RIGHT: &str = "right";
/// Tag of a paragraph whose lines are as long as their words, beside the tag of its
/// indent. A justified paragraph has none: the view justifies its text.
pub(super) const RAGGED: &str = "ragged";
/// Tag of the scene break paragraph.
pub(super) const SCENE_BREAK: &str = "scene-break";
/// Tag of an unknown inline: read-only text.
pub(super) const KEPT_INLINE: &str = "kept-inline";
/// Tag of the space above the first paragraph of a chapter, applied by the
/// buffer renderer at chapter boundaries (the layout does not name it).
pub(super) const CHAPTER_GAP: &str = "chapter-gap";
/// Tag of an emphasised run.
pub(super) const ITALIC: &str = "italic";
/// Tag of a strong run.
pub(super) const BOLD: &str = "bold";
/// Tag of an underlined run.
pub(super) const UNDERLINE: &str = "underline";
/// Tag of a struck run.
pub(super) const STRIKE: &str = "strike";
/// Tag of a misspelled word (`mark.spelling`). It belongs to `page_spelling` and
/// never comes from a layout.
pub(super) const SPELLING: &str = "spelling";

/// Tag of the sentence a voice is reading, in the colour of a selection. It belongs to
/// `read_aloud` and never comes from a layout.
pub(super) const READING: &str = "reading";

/// Tags of the hits of a search and of the hit the author is at
/// (`mark.search-hit`). They belong to `find_marks` and never come from a layout.
pub(super) const SEARCH_HIT: &str = "search-hit";
pub(super) const SEARCH_CURRENT: &str = "search-current";

/// `type.body.indent`, in em.
pub(super) const BODY_INDENT_EM: f64 = 2.0;
/// `type.poetry.inset` per side, in em.
pub(super) const POETRY_INSET_EM: f64 = 2.5;
/// `type.scene-break` space above and below, in em.
pub(super) const SCENE_BREAK_SPACE_EM: f64 = 1.5;

/// A tag to apply over a range of a chapter's scalars.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct TagSpan {
    /// Scalar offsets in the chapter text. A block range may be empty (an
    /// empty paragraph); the caller extends it over the separator it owns.
    pub(super) range: std::ops::Range<usize>,
    /// One of the tag name constants of this module.
    pub(super) name: &'static str,
}

/// The tag of `block`, one of the blocks of `layout`, that says how its lines are set;
/// `None` for a widget.
fn paragraph_tag(layout: &ChapterLayout, block: &BlockLayout) -> Option<&'static str> {
    if let Some(setting) = layout.prose_setting(block) {
        return Some(match setting.alignment {
            Alignment::Center => CENTRED,
            Alignment::Right => RIGHT,
            Alignment::Left | Alignment::Justify if setting.is_indented => INDENT,
            _ if block.kind == BlockKind::Paragraph(ParagraphStyle::Flush) => FLUSH,
            _ => INDENT_NONE,
        });
    }
    match block.kind {
        BlockKind::StanzaLine { .. } => Some(POETRY),
        BlockKind::BoxLine { .. } => Some(LITRPG),
        BlockKind::SceneBreak => Some(SCENE_BREAK),
        BlockKind::Paragraph(ParagraphStyle::Script(_)) => Some(FLUSH),
        BlockKind::Paragraph(_) | BlockKind::Kept => None,
    }
}

/// The tags of `layout`: the paragraph tags of each block, one span per mark of
/// every mark run, then the kept inlines. Offsets are the layout's own.
///
/// An unknown block gets no paragraph tag: it is a widget on a child anchor
/// (M6D-13), not styled text.
#[must_use]
pub(super) fn tag_spans(layout: &ChapterLayout) -> Vec<TagSpan> {
    let mut spans = Vec::new();
    let last_index = layout.blocks.len().saturating_sub(1);
    for (index, block) in layout.blocks.iter().enumerate() {
        let Some(name) = paragraph_tag(layout, block) else {
            continue;
        };
        spans.push(TagSpan {
            range: block.range.clone(),
            name,
        });
        let setting = layout.prose_setting(block);
        if setting.is_some_and(|setting| setting.alignment == Alignment::Left) {
            spans.push(TagSpan {
                range: block.range.clone(),
                name: RAGGED,
            });
        }
        if let BlockKind::BoxLine { first, last } = block.kind {
            let over = if index == 0 { LITRPG_TOP } else { LITRPG_FIRST };
            let under = if index == last_index {
                LITRPG_END
            } else {
                LITRPG_LAST
            };
            let ends = [(first, over), (last, under)];
            spans.extend(
                ends.into_iter()
                    .filter(|(is_end, _)| *is_end)
                    .map(|(_, name)| TagSpan {
                        range: block.range.clone(),
                        name,
                    }),
            );
        }
    }
    // Fixed order, so that equal layouts give equal output.
    let mark_tags = [
        (Mark::Emphasis, ITALIC),
        (Mark::Strong, BOLD),
        (Mark::Underline, UNDERLINE),
        (Mark::Strike, STRIKE),
    ];
    for run in &layout.marks {
        for (mark, name) in mark_tags {
            if run.marks.contains(mark) {
                spans.push(TagSpan {
                    range: run.range.clone(),
                    name,
                });
            }
        }
    }
    for range in &layout.kept_inlines {
        spans.push(TagSpan {
            range: range.clone(),
            name: KEPT_INLINE,
        });
    }
    spans
}

/// Where the paragraph of `iter` stands, as its tags show it; `None` in verse, in a box,
/// at a scene break and in an empty last paragraph, which has no character for a tag.
pub(super) fn alignment_at(iter: &gtk::TextIter) -> Option<Alignment> {
    let mut start = *iter;
    start.set_line_offset(0);
    let table = iter.buffer().tag_table();
    let has = |name| table.lookup(name).is_some_and(|tag| start.has_tag(&tag));
    let edges = [
        (CENTRED, Alignment::Center),
        (RIGHT, Alignment::Right),
        (RAGGED, Alignment::Left),
        (INDENT, Alignment::Justify),
        (INDENT_NONE, Alignment::Justify),
        (FLUSH, Alignment::Justify),
    ];
    let edge = edges.into_iter().find(|(name, _)| has(name));
    edge.map(|(_, alignment)| alignment)
}

/// The highest line a tag can ask for, in pixels: GTK takes the number for a multiple of
/// the font, and as pixels where the style of the view has a length, as that of the page.
const TAG_LINE_HEIGHT_MAX: f64 = 10.0;

/// The height of a line of a LitRPG box, lower than that of the view: what a tag can ask
/// for, and the rest as space above and below the line.
#[derive(Clone, Copy, Debug, PartialEq)]
struct BoxLine {
    height: f64,
    around: i32,
}

/// The pixel metrics of the tags: the body size times the zoom is one em.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct TagMetrics {
    /// `type.body.size` in pixels at zoom 1.0.
    body_px: f64,
    /// The page zoom, clamped to 50 %..200 %.
    zoom: f64,
}

impl TagMetrics {
    /// Metrics for a body of `body_px` pixels at `zoom` (clamped like the page
    /// stylesheet's zoom rule).
    pub(super) fn new(body_px: f64, zoom: f64) -> Self {
        Self {
            body_px,
            zoom: clamp_zoom(zoom),
        }
    }

    fn em(self) -> f64 {
        self.body_px * self.zoom
    }

    /// First-line indent of a body paragraph.
    pub(super) fn indent_px(self) -> f64 {
        BODY_INDENT_EM * self.em()
    }

    /// Left and right inset of a stanza line.
    pub(super) fn poetry_inset_px(self) -> f64 {
        POETRY_INSET_EM * self.em()
    }

    /// How a line of a LitRPG box gets its height.
    fn box_line(self) -> BoxLine {
        let height = BOX_LINE_EM * self.em();
        let around = ((height - TAG_LINE_HEIGHT_MAX) / 2.0).ceil().max(0.0);
        BoxLine {
            height: height - 2.0 * around,
            around: around as i32,
        }
    }

    /// Space between the frame of a LitRPG box and the ends of its text.
    pub(super) fn box_pad_px(self) -> f64 {
        (BOX_PAD_Y + BOX_EDGE) * self.zoom
    }

    /// Space between the text around a box and the ends of its text.
    pub(super) fn box_space_px(self) -> f64 {
        BOX_MARGIN_EM * self.em() + self.box_pad_px()
    }

    /// Space above and below a scene break.
    pub(super) fn scene_break_space_px(self) -> f64 {
        SCENE_BREAK_SPACE_EM * self.em()
    }

    /// Space above the first paragraph of a chapter after the first: the
    /// bottom padding of the sheet before, the desk between the two, and the
    /// top padding and the chapter head space of this one. The sheet geometry
    /// reaches this far but for the desk (FR-18).
    pub(super) fn chapter_gap_px(self, theme: &PageTheme) -> f64 {
        (f64::from(theme.pad_top + theme.pad_bottom + theme.page_gap) + head_reserve(self.body_px))
            * self.zoom
    }
}

/// Side margins of the stanza tag for a view whose column margins are `left`
/// and `right`: the margin of the view plus the stanza inset, because a tag
/// margin replaces the view's margin instead of adding to it.
pub(super) fn poetry_margins(metrics: TagMetrics, left: i32, right: i32) -> (i32, i32) {
    let inset = metrics.poetry_inset_px().round() as i32;
    (left + inset, right + inset)
}

/// The space that belongs to the height of the line at `iter`, above it and below it: a
/// line of a LitRPG box has some, and it stays when something takes the place of its tag.
pub(super) fn line_space(iter: &gtk::TextIter) -> i32 {
    let mut start = *iter;
    start.set_line_offset(0);
    let tag = iter.buffer().tag_table().lookup(LITRPG);
    tag.filter(|tag| start.has_tag(tag))
        .map_or(0, |tag| tag.pixels_above_lines())
}

/// Side margins of the lines of a LitRPG box, whose frame is as wide as the column.
pub(super) fn box_margins(metrics: TagMetrics, left: i32, right: i32) -> (i32, i32) {
    let inset = (BOX_PAD_X * metrics.zoom).round() as i32;
    (left + inset, right + inset)
}

/// Gives the tags of `table` the colours of `theme` and the sizes of `metrics`, so
/// that a table in use follows the look and the zoom. The side margins of a stanza are not set here: they
/// depend on the width of the view too ([`poetry_margins`]).
pub(super) fn apply_metrics(table: &gtk::TextTagTable, theme: &PageTheme, metrics: TagMetrics) {
    let px = |value: f64| value.round() as i32;
    for (name, colour) in [
        (SCENE_BREAK, theme.ornament),
        (KEPT_INLINE, theme.ink_muted),
    ] {
        if let Some(tag) = table.lookup(name) {
            tag.set_foreground_rgba(Some(&colour.rgba()));
        }
    }
    if let Some(tag) = table.lookup(SPELLING) {
        tag.set_underline_rgba(Some(&theme.spelling.rgba()));
    }
    if let Some(tag) = table.lookup(INDENT) {
        tag.set_indent(px(metrics.indent_px()));
    }
    if let Some(tag) = table.lookup(SCENE_BREAK) {
        tag.set_pixels_above_lines(px(metrics.scene_break_space_px()));
        tag.set_pixels_below_lines(px(metrics.scene_break_space_px()));
    }
    let line = metrics.box_line();
    if let Some(tag) = table.lookup(LITRPG) {
        tag.set_line_height(line.height as f32);
        tag.set_pixels_above_lines(line.around);
        tag.set_pixels_below_lines(line.around);
        tag.set_pixels_inside_wrap(2 * line.around);
    }
    if let Some(tag) = table.lookup(LITRPG_FIRST) {
        tag.set_pixels_above_lines(px(metrics.box_space_px()) + line.around);
    }
    if let Some(tag) = table.lookup(LITRPG_LAST) {
        tag.set_pixels_below_lines(px(metrics.box_space_px()) + line.around);
    }
    if let Some(tag) = table.lookup(CHAPTER_GAP) {
        tag.set_pixels_above_lines(px(metrics.chapter_gap_px(theme)));
    }
}

/// Gives the sentence being read and the hits of a search in `table` the colours of `theme` and of the system
/// accent, which can change while the table is in use.
pub(super) fn apply_search_look(table: &gtk::TextTagTable, theme: &PageTheme) {
    if let Some(tag) = table.lookup(READING) {
        tag.set_background_rgba(Some(&selection_colour(theme, true)));
    }
    for (name, current) in [(SEARCH_HIT, false), (SEARCH_CURRENT, true)] {
        if let Some(tag) = table.lookup(name) {
            let look = search_hit_look(theme, current);
            tag.set_background_rgba(Some(&look.background));
            tag.set_foreground_rgba(look.ink.as_ref());
        }
    }
}

/// Creates the tag table. The colours of `theme` and the sizes of `metrics` come from
/// [`apply_metrics`], which also changes a table in use.
pub(super) fn build_tag_table(theme: &PageTheme, metrics: TagMetrics) -> gtk::TextTagTable {
    let table = gtk::TextTagTable::new();
    let px = |value: f64| value.round() as i32;

    // A tag margin REPLACES the margin of the text view, it does not add to it,
    // and the view's margins are what centre the column in the sheet. So only
    // the stanza tag sets a side margin (kept in step with the view by
    // `poetry_margins`); every other paragraph tag leaves both unset, which
    // keeps the view's column margin. Retagging from a stanza to another
    // paragraph removes the stanza tag, so no stale margin remains.
    let paragraph = |name: &str| gtk::TextTag::builder().name(name).indent(0).build();
    table.add(&paragraph(INDENT_NONE));
    table.add(&paragraph(FLUSH));
    table.add(&gtk::TextTag::builder().name(INDENT).build());
    table.add(
        &gtk::TextTag::builder()
            .name(CENTRED)
            .indent(0)
            .justification(gtk::Justification::Center)
            .build(),
    );
    table.add(
        &gtk::TextTag::builder()
            .name(RIGHT)
            .indent(0)
            .justification(gtk::Justification::Right)
            .build(),
    );
    table.add(
        &gtk::TextTag::builder()
            .name(RAGGED)
            .justification(gtk::Justification::Left)
            .build(),
    );
    table.add(
        &gtk::TextTag::builder()
            .name(POETRY)
            .indent(0)
            // The view justifies its text; verse keeps its own line lengths.
            .justification(gtk::Justification::Left)
            .left_margin(px(metrics.poetry_inset_px()))
            .right_margin(px(metrics.poetry_inset_px()))
            .build(),
    );
    table.add(
        &gtk::TextTag::builder()
            .name(LITRPG)
            .family(MONO_FAMILY)
            .scale(BOX_EM)
            .indent(0)
            // Columns of values stay where their spaces set them.
            .justification(gtk::Justification::Left)
            .build(),
    );
    for name in [LITRPG_FIRST, LITRPG_TOP, LITRPG_LAST, LITRPG_END] {
        table.add(&gtk::TextTag::builder().name(name).build());
    }
    table.add(
        &gtk::TextTag::builder()
            .name(SCENE_BREAK)
            .indent(0)
            .justification(gtk::Justification::Center)
            .build(),
    );
    table.add(&gtk::TextTag::builder().name(CHAPTER_GAP).build());
    // Marks are shown by weight, slant and decoration, never by colour alone.
    table.add(
        &gtk::TextTag::builder()
            .name(BOLD)
            .weight(pango::Weight::Bold.into_glib())
            .build(),
    );
    table.add(
        &gtk::TextTag::builder()
            .name(ITALIC)
            .style(pango::Style::Italic)
            .build(),
    );
    table.add(
        &gtk::TextTag::builder()
            .name(UNDERLINE)
            .underline(pango::Underline::Single)
            .build(),
    );
    table.add(
        &gtk::TextTag::builder()
            .name(STRIKE)
            .strikethrough(true)
            .build(),
    );
    table.add(
        &gtk::TextTag::builder()
            .name(KEPT_INLINE)
            .editable(false)
            .build(),
    );
    // Over every colour of the text, the hit the author is at over the others.
    for name in [READING, SEARCH_HIT, SEARCH_CURRENT] {
        table.add(&gtk::TextTag::builder().name(name).build());
    }
    apply_search_look(&table, theme);
    // Last, so that its line shows also on underlined text.
    table.add(
        &gtk::TextTag::builder()
            .name(SPELLING)
            .underline(pango::Underline::Error)
            .build(),
    );
    apply_metrics(&table, theme, metrics);
    table
}

#[cfg(test)]
mod tests {
    use super::*;
    use stesura_core::manuscript::{MarkRun, MarkSet};
    use stesura_core::page_kind::ChapterKind;
    use uuid::Uuid;

    fn block(range: std::ops::Range<usize>, kind: BlockKind, opens_section: bool) -> BlockLayout {
        BlockLayout {
            range,
            kind,
            opens_section,
        }
    }

    fn layout(blocks: Vec<BlockLayout>, marks: Vec<MarkRun>) -> ChapterLayout {
        ChapterLayout {
            alignment: Alignment::default(),
            chapter: Uuid::nil(),
            kind: ChapterKind::Chapter,
            title: None,
            text: String::new(),
            blocks,
            marks,
            kept_inlines: Vec::new(),
            atoms: Vec::new(),
        }
    }

    fn sample() -> ChapterLayout {
        layout(
            vec![
                block(0..10, BlockKind::Paragraph(ParagraphStyle::Body), true),
                block(11..20, BlockKind::Paragraph(ParagraphStyle::Body), false),
                block(21..30, BlockKind::Paragraph(ParagraphStyle::Flush), false),
                block(
                    31..40,
                    BlockKind::StanzaLine {
                        first: true,
                        last: true,
                    },
                    false,
                ),
                block(41..42, BlockKind::SceneBreak, false),
            ],
            vec![MarkRun {
                range: 0..5,
                marks: MarkSet::of(&[Mark::Strong]),
            }],
        )
    }

    fn span(range: std::ops::Range<usize>, name: &'static str) -> TagSpan {
        TagSpan { range, name }
    }

    #[test]
    fn blocks_and_marks_map_to_the_named_tags() {
        assert_eq!(
            tag_spans(&sample()),
            vec![
                span(0..10, INDENT_NONE),
                span(11..20, INDENT),
                span(21..30, FLUSH),
                span(31..40, POETRY),
                span(41..42, SCENE_BREAK),
                span(0..5, BOLD),
            ]
        );
    }

    #[test]
    fn prose_that_is_not_justified_has_the_tag_of_its_edge() {
        let mut layout = sample();
        layout.alignment = Alignment::Left;
        layout.blocks[1].kind = BlockKind::Paragraph(ParagraphStyle::Aligned(Alignment::Right));
        layout.blocks[2].kind = BlockKind::Paragraph(ParagraphStyle::Aligned(Alignment::Justify));
        layout.marks.clear();
        assert_eq!(
            tag_spans(&layout),
            vec![
                span(0..10, INDENT_NONE),
                span(0..10, RAGGED),
                span(11..20, RIGHT),
                span(21..30, INDENT),
                span(31..40, POETRY),
                span(41..42, SCENE_BREAK),
            ]
        );
    }

    #[test]
    fn a_line_of_a_box_has_only_the_tags_of_a_box_even_where_a_section_opens() {
        let line = |first, last| BlockKind::BoxLine { first, last };
        let blocks = vec![
            block(0..4, line(true, false), true),
            block(5..5, line(false, true), false),
        ];
        assert_eq!(
            tag_spans(&layout(blocks, Vec::new())),
            vec![
                span(0..4, LITRPG),
                span(0..4, LITRPG_TOP),
                span(5..5, LITRPG),
                span(5..5, LITRPG_END),
            ]
        );
    }

    #[test]
    fn every_mark_of_a_run_gets_its_own_span() {
        let all = MarkSet::of(&[Mark::Emphasis, Mark::Strong, Mark::Underline, Mark::Strike]);
        let spans = tag_spans(&layout(
            Vec::new(),
            vec![MarkRun {
                range: 3..9,
                marks: all,
            }],
        ));
        assert_eq!(
            spans,
            vec![
                span(3..9, ITALIC),
                span(3..9, BOLD),
                span(3..9, UNDERLINE),
                span(3..9, STRIKE),
            ]
        );
    }

    #[test]
    fn kept_inlines_and_a_kept_block_are_handled() {
        let mut kept = layout(vec![block(0..4, BlockKind::Kept, false)], Vec::new());
        kept.kept_inlines.push(7..9);
        assert_eq!(tag_spans(&kept), vec![span(7..9, KEPT_INLINE)]);
    }

    #[test]
    fn a_body_paragraph_that_opens_a_section_after_a_break_has_no_indent() {
        let spans = tag_spans(&layout(
            vec![
                block(0..3, BlockKind::SceneBreak, false),
                block(4..9, BlockKind::Paragraph(ParagraphStyle::Body), true),
            ],
            Vec::new(),
        ));
        assert_eq!(spans[1], span(4..9, INDENT_NONE));
    }

    #[test]
    fn metrics_follow_the_body_size_in_em() {
        let metrics = TagMetrics::new(17.0, 1.0);
        assert_eq!(metrics.indent_px(), 34.0);
        assert_eq!(metrics.poetry_inset_px(), 42.5);
        assert_eq!(metrics.scene_break_space_px(), 25.5);
    }

    #[test]
    fn metrics_scale_with_zoom() {
        let metrics = TagMetrics::new(17.0, 1.5);
        assert_eq!(metrics.indent_px(), 51.0);
        assert_eq!(metrics.poetry_inset_px(), 63.75);
    }

    #[test]
    fn zoom_is_clamped_like_the_page_stylesheet() {
        assert_eq!(TagMetrics::new(17.0, 9.0), TagMetrics::new(17.0, 2.0));
        assert_eq!(TagMetrics::new(17.0, f64::NAN), TagMetrics::new(17.0, 1.0));
    }

    #[test]
    fn chapter_gap_is_the_paddings_the_desk_and_the_head_space() {
        let theme = PageTheme::paper();
        let metrics = TagMetrics::new(17.0, 1.0);
        // 70 + 90 pad and 44 of desk, then 4 em + the number (1.5 em) + a 1.6 em title line + 2 em at 17 px.
        let expected = 358.7;
        assert!((metrics.chapter_gap_px(&theme) - expected).abs() < 1e-9);
        let zoomed = TagMetrics::new(17.0, 2.0);
        assert!((zoomed.chapter_gap_px(&theme) - expected * 2.0).abs() < 1e-9);
    }

    #[test]
    fn source_has_no_colour_literal() {
        let source = include_str!("format_tags.rs");
        let production = source
            .split("#[cfg(test)]")
            .next()
            .expect("source has a head");
        assert!(!production.contains("rgb("));
        // `.rgba()` and `foreground_rgba()` are GTK and PageTheme accessors.
        let without_accessors = production.replace(".rgba(", "").replace("_rgba(", "");
        assert!(!without_accessors.contains("rgba("));
        assert!(!production.contains("hsl("));
        assert!(!production.contains("\"#"));
    }
}
