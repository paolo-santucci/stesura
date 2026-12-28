//! Fills the buffer from layouts and retags it (M6D-12, M6D-13).
//!
//! Two halves with one seam. The planner ([`plan_book`], [`chapter_tags`]) is
//! GTK-free: it turns the [`ChapterLayout`]s of a book into the pieces to write
//! (text runs and child anchors, one anchor per U+FFFC of the projection, so
//! buffer offsets equal core offsets) and the tags to apply, all in book scalar
//! offsets. [`fill`] and [`retag`] execute that plan on the buffer of a
//! [`gtk::TextView`] (the widgets of the anchors need the view).
//!
//! Each of the two functions sets and clears the applying guard itself, in a
//! visible block with no early return between the two, so that the edit bridge
//! ignores the signals these writes emit. The registry is borrowed one
//! statement at a time and never across a buffer write. Colours come from the
//! page stylesheet through the classes `page-ornament`, `page-muted`,
//! `page-kept-block` and `page-placeholder`; this file holds no colour literal.

mod apply;

pub(crate) use apply::{apply, ApplyRequest};

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ops::Range;

use gettextrs::gettext;
use gtk::accessible::Property as AccessibleProperty;
use gtk::prelude::*;
use stesura_core::manuscript::{Alignment, BlockKind, ChapterLayout, InlineAtom, PlaceholderId};
use stesura_core::page_kind::ChapterKind;
use uuid::Uuid;

use super::chapter_registry::{ChapterRegistry, ChapterView};
use super::footnote_marks;
use super::format_tags::{
    tag_spans, TagSpan, BOLD, CENTRED, CHAPTER_GAP, FLUSH, INDENT, INDENT_NONE, ITALIC,
    KEPT_INLINE, LITRPG, LITRPG_END, LITRPG_FIRST, LITRPG_LAST, LITRPG_TOP, POETRY, RAGGED, RIGHT,
    SCENE_BREAK, STRIKE, UNDERLINE,
};

/// Every tag name [`retag`] owns: it clears these over its region and applies
/// them again from the layout.
const OWNED_TAGS: [&str; 19] = [
    INDENT_NONE,
    INDENT,
    FLUSH,
    CENTRED,
    RIGHT,
    RAGGED,
    POETRY,
    LITRPG,
    LITRPG_FIRST,
    LITRPG_TOP,
    LITRPG_LAST,
    LITRPG_END,
    SCENE_BREAK,
    KEPT_INLINE,
    CHAPTER_GAP,
    ITALIC,
    BOLD,
    UNDERLINE,
    STRIKE,
];

/// The mark of a scene break (bible §4.3 `type.scene-break`): plain asterisks,
/// which every font has.
pub(super) const SCENE_BREAK_MARK: &str = "* * *";

/// What one U+FFFC of the projection is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum AnchorKind {
    /// A scene break: a centred ornament label.
    SceneBreak,
    /// A block the model keeps as in the file: a focusable read-only widget.
    KeptBlock,
    /// A placeholder: a control with the author's reminder, which opens it.
    Placeholder { id: PlaceholderId, reminder: String },
    /// A footnote: a control with its number, which opens it.
    Footnote,
    /// An anchor: a child anchor with no widget.
    Anchor,
}

/// One thing to write into the buffer, in order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Piece {
    /// A run of text; never empty, never an anchor's U+FFFC.
    Text(String),
    /// One child anchor, which reads as one U+FFFC.
    Anchor(AnchorKind),
}

/// The writes and tags of one chapter, in book offsets.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct ChapterPlan {
    pub(super) chapter: Uuid,
    pub(super) title: Option<String>,
    pub(super) kind: ChapterKind,
    pub(super) alignment: Alignment,
    /// Book offset of the chapter's first scalar.
    pub(super) start: usize,
    /// The chapter's scalars, without the separator after it.
    pub(super) len: usize,
    /// The pieces to write; every chapter but the last ends with the
    /// separator "\n", which the chapter owns in the plan.
    pub(super) pieces: Vec<Piece>,
    pub(super) tags: Vec<TagSpan>,
}

/// The write plan of the whole book.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct BookPlan {
    pub(super) chapters: Vec<ChapterPlan>,
    /// Scalars of the buffer once the plan is written: the chapters plus one
    /// separator between neighbours.
    pub(super) total_len: usize,
}

impl BookPlan {
    /// Book offsets of every child anchor, in order.
    #[cfg(test)]
    #[must_use]
    pub(super) fn anchor_offsets(&self) -> Vec<usize> {
        let mut offsets = Vec::new();
        let mut at = 0;
        for piece in self.chapters.iter().flat_map(|chapter| &chapter.pieces) {
            match piece {
                Piece::Text(text) => at += text.chars().count(),
                Piece::Anchor(_) => {
                    offsets.push(at);
                    at += 1;
                }
            }
        }
        offsets
    }
}

/// The pieces of the scalars `source` of one chapter: its text split at every
/// U+FFFC that stands for an atomic place. A U+FFFC inside an unknown inline is text, because the
/// read-only text must be kept verbatim.
fn chapter_pieces(layout: &ChapterLayout, source: Range<usize>) -> Vec<Piece> {
    let mut kinds: HashMap<usize, AnchorKind> = HashMap::new();
    for block in &layout.blocks {
        match block.kind {
            BlockKind::SceneBreak => {
                kinds.insert(block.range.start, AnchorKind::SceneBreak);
            }
            BlockKind::Kept => {
                kinds.insert(block.range.start, AnchorKind::KeptBlock);
            }
            BlockKind::Paragraph(_) | BlockKind::StanzaLine { .. } | BlockKind::BoxLine { .. } => {}
        }
    }
    for atom in &layout.atoms {
        match atom {
            InlineAtom::Placeholder { id, at, reminder } => {
                let (id, reminder) = (*id, reminder.clone());
                kinds.insert(*at, AnchorKind::Placeholder { id, reminder });
            }
            InlineAtom::Anchor { at } => {
                kinds.insert(*at, AnchorKind::Anchor);
            }
            InlineAtom::Footnote { at } => {
                kinds.insert(*at, AnchorKind::Footnote);
            }
        }
    }
    let mut pieces = Vec::new();
    let mut run = String::new();
    let scalars = layout.text.chars().enumerate();
    // Walk every scalar once; a run of text ends at each U+FFFC that has a kind.
    for (offset, scalar) in scalars.skip(source.start).take(source.len()) {
        let atomic = scalar == '\u{FFFC}'
            && (kinds.contains_key(&offset)
                || !layout.kept_inlines.iter().any(|r| r.contains(&offset)));
        if !atomic {
            run.push(scalar);
            continue;
        }
        if !run.is_empty() {
            pieces.push(Piece::Text(std::mem::take(&mut run)));
        }
        // A U+FFFC the layout does not name is still an atomic place.
        let kind = kinds.remove(&offset).unwrap_or(AnchorKind::Anchor);
        pieces.push(Piece::Anchor(kind));
    }
    if !run.is_empty() {
        pieces.push(Piece::Text(run));
    }
    pieces
}

/// The tags of one chapter in book offsets, given the chapter's first offset
/// and the length of the whole buffer.
///
/// A paragraph tag also covers the newline that ends the paragraph (the
/// in-chapter separator, or the one between chapters), because GTK reads the
/// paragraph properties at the first character of the paragraph and an empty
/// paragraph is only that newline. Mark and kept-inline tags cover their text
/// only. The first paragraph of every chapter but the first gets
/// [`CHAPTER_GAP`].
#[must_use]
pub(super) fn chapter_tags(layout: &ChapterLayout, start: usize, total_len: usize) -> Vec<TagSpan> {
    let mut tags = Vec::new();
    for span in tag_spans(layout) {
        let styled_text_only =
            matches!(span.name, ITALIC | BOLD | UNDERLINE | STRIKE | KEPT_INLINE);
        let end = start + span.range.end;
        tags.push(TagSpan {
            range: start + span.range.start..if styled_text_only {
                end
            } else {
                (end + 1).min(total_len)
            },
            name: span.name,
        });
    }
    if start > 0 {
        let first = layout
            .blocks
            .first()
            .map_or(0..0, |block| block.range.clone());
        tags.push(TagSpan {
            range: start + first.start..(start + first.end + 1).min(total_len),
            name: CHAPTER_GAP,
        });
    }
    tags
}

/// Plans the whole buffer: the pieces and tags of every chapter, in order, with
/// one separator between neighbouring chapters.
#[must_use]
pub(super) fn plan_book(layouts: &[ChapterLayout]) -> BookPlan {
    let lengths: Vec<usize> = layouts.iter().map(|l| l.text.chars().count()).collect();
    let total_len = lengths.iter().sum::<usize>() + layouts.len().saturating_sub(1);
    let mut chapters = Vec::with_capacity(layouts.len());
    let mut start = 0;
    for (index, layout) in layouts.iter().enumerate() {
        let mut pieces = chapter_pieces(layout, 0..lengths[index]);
        if index + 1 < layouts.len() {
            pieces.push(Piece::Text("\n".to_owned()));
        }
        chapters.push(ChapterPlan {
            chapter: layout.chapter,
            title: layout.title.clone(),
            kind: layout.kind,
            alignment: layout.alignment,
            start,
            len: lengths[index],
            pieces,
            tags: chapter_tags(layout, start, total_len),
        });
        start += lengths[index] + 1;
    }
    BookPlan {
        chapters,
        total_len,
    }
}

/// Where the renderer writes. The target holds handles, not state of its own:
/// the applying guard and the registry belong to the book editor.
pub(super) struct RenderTarget<'a> {
    /// The view of the continuous buffer; the widgets of anchors live on it.
    pub(super) view: &'a gtk::TextView,
    /// True while a render function writes; the edit bridge returns at once.
    pub(super) applying: &'a Cell<bool>,
    pub(super) registry: &'a RefCell<ChapterRegistry>,
}

/// Letters of a reminder that its mark shows; the popover has the rest.
const CHIP_CHARS: usize = 32;

/// The words on the mark of a placeholder: its reminder, shortened, or what it
/// is when it has none. A widget in the text cannot shorten its own label,
/// because the text gives it all the width it asks for.
pub(super) fn chip_text(reminder: &str) -> String {
    if reminder.trim().is_empty() {
        return gettext("Placeholder");
    }
    shortened(reminder, CHIP_CHARS)
}

/// `text`, or its first words and an ellipsis where it has more than `limit` letters.
pub(super) fn shortened(text: &str, limit: usize) -> String {
    if text.chars().count() <= limit {
        return text.to_owned();
    }
    let start: String = text.chars().take(limit.saturating_sub(1)).collect();
    // At a space, unless the first word alone is longer than that.
    let whole_words = start.rfind(' ').map_or(&*start, |space| &start[..space]);
    format!("{}…", whole_words.trim_end())
}

/// The mark of placeholder `id` in the text. A click or Enter opens it.
fn placeholder_chip(id: PlaceholderId, reminder: &str) -> gtk::Widget {
    let chip = gtk::Button::builder()
        .label(chip_text(reminder))
        .can_shrink(false)
        .action_name("win.edit-placeholder")
        .action_target(&id.uuid().to_string().to_variant())
        .build();
    chip.add_css_class("page-placeholder");
    let name = gettext("Placeholder: {note}").replace("{note}", reminder);
    chip.update_property(&[AccessibleProperty::Label(&name)]);
    chip.upcast()
}

/// The widget of an anchor, or `None` for an anchor with no widget.
fn anchor_widget(kind: &AnchorKind) -> Option<gtk::Widget> {
    let label = match kind {
        AnchorKind::Anchor => return None,
        AnchorKind::SceneBreak => {
            let label = gtk::Label::new(Some(SCENE_BREAK_MARK));
            label.add_css_class("page-ornament");
            label.set_halign(gtk::Align::Center);
            label
        }
        AnchorKind::KeptBlock => {
            let label = gtk::Label::new(Some(&gettext("Kept as in the file")));
            label.add_css_class("page-muted");
            label.add_css_class("page-kept-block");
            label.set_focusable(true);
            label.update_property(&[AccessibleProperty::Description(&gettext("Read-only"))]);
            label
        }
        AnchorKind::Placeholder { id, reminder } => {
            return Some(placeholder_chip(*id, reminder));
        }
        AnchorKind::Footnote => return Some(footnote_marks::mark().upcast()),
    };
    Some(label.upcast())
}

/// Writes `pieces` at `at`, which ends after them. Every way into the buffer
/// goes through here, so that no anchor is ever written as a bare U+FFFC, which
/// shows nothing. Without a `view` the anchors get no widget.
fn insert_pieces(
    buffer: &gtk::TextBuffer,
    view: Option<&gtk::TextView>,
    at: &mut gtk::TextIter,
    pieces: &[Piece],
) {
    for piece in pieces {
        match piece {
            Piece::Text(text) => buffer.insert(at, text),
            Piece::Anchor(kind) => {
                let anchor = buffer.create_child_anchor(at);
                if let (Some(view), Some(widget)) = (view, anchor_widget(kind)) {
                    view.add_child_at_anchor(&widget, &anchor);
                }
            }
        }
    }
}

/// The iterator at scalar `offset` of `buffer`; past the end it is the end.
fn iter_at(buffer: &gtk::TextBuffer, offset: usize) -> gtk::TextIter {
    buffer.iter_at_offset(i32::try_from(offset).unwrap_or(i32::MAX))
}

/// Replaces the buffer with the book described by `layouts`: text, one child
/// anchor per U+FFFC, tags, one start mark per chapter and one registry view
/// per chapter. Afterwards `get_slice` of the buffer equals the projection text.
///
/// The applying guard is set before the first write and cleared after the last;
/// the writes are one irreversible action, so the buffer's own undo stack never
/// holds the fill. The caller places the caret.
///
/// Marks of an earlier fill are deleted. Chapters that were in the registry but
/// are not in `layouts` keep their registry entry (the registry drops them when
/// it follows the structural report).
pub(super) fn fill(target: &RenderTarget<'_>, layouts: &[ChapterLayout]) {
    let plan = plan_book(layouts);
    let buffer = target.view.buffer();
    // Marks of an earlier fill, read one statement at a time.
    let mut stale_marks = Vec::new();
    for chapter in &plan.chapters {
        let mark = target
            .registry
            .borrow()
            .view(chapter.chapter)
            .map(|view| view.start.clone());
        stale_marks.extend(mark);
    }
    let mut views = Vec::with_capacity(plan.chapters.len());

    target.applying.set(true);
    buffer.begin_irreversible_action();
    buffer.delete(&mut buffer.start_iter(), &mut buffer.end_iter());
    for mark in &stale_marks {
        buffer.delete_mark(mark);
    }
    for chapter in &plan.chapters {
        // Left gravity: text typed at the chapter start stays after the mark.
        let start = buffer.create_mark(None, &buffer.end_iter(), true);
        let mut end = buffer.end_iter();
        insert_pieces(&buffer, Some(target.view), &mut end, &chapter.pieces);
        views.push((
            chapter.chapter,
            ChapterView {
                start,
                head: gtk::Label::new(chapter.title.as_deref()),
                title: chapter.title.clone(),
                kind: chapter.kind,
                alignment: chapter.alignment,
            },
        ));
    }
    // Tags last: their offsets are book offsets, valid once everything is written.
    for span in plan.chapters.iter().flat_map(|chapter| &chapter.tags) {
        if span.range.start < span.range.end {
            buffer.apply_tag_by_name(
                span.name,
                &iter_at(&buffer, span.range.start),
                &iter_at(&buffer, span.range.end),
            );
        }
    }
    for (chapter, view) in views {
        target.registry.borrow_mut().insert_view(chapter, view);
    }
    buffer.end_irreversible_action();
    target.applying.set(false);
}

/// `range` with the lines of a LitRPG box right before and after it: a line of a box
/// also has a tag that says whether it is the first or the last one.
fn with_box_neighbours(layout: &ChapterLayout, range: Range<usize>) -> Range<usize> {
    let blocks = &layout.blocks;
    let first = blocks.partition_point(|block| block.range.end < range.start);
    let after = blocks.partition_point(|block| block.range.start <= range.end);
    let is_box = |index: &usize| {
        let block = blocks.get(*index);
        block.is_some_and(|block| matches!(block.kind, BlockKind::BoxLine { .. }))
    };
    let start = first.checked_sub(1).filter(is_box);
    let end = Some(after).filter(is_box);
    start.map_or(range.start, |index| blocks[index].range.start)
        ..end.map_or(range.end, |index| blocks[index].range.end)
}

/// Applies the tags of `layout` again over `range` (scalar offsets in the
/// chapter), never touching the text: the owned tags are cleared over the
/// region, then every tag span that meets it is applied, clipped to it. The
/// region ends one scalar after `range` so that the newline owned by the last
/// paragraph is included.
///
/// Returns `false`, having written nothing and left the guard alone, when the
/// registry has no view for the chapter (the caller refills); `true` otherwise.
pub(super) fn retag(
    target: &RenderTarget<'_>,
    layout: &ChapterLayout,
    range: Range<usize>,
) -> bool {
    let buffer = target.view.buffer();
    let start_mark = target
        .registry
        .borrow()
        .view(layout.chapter)
        .map(|view| view.start.clone());
    let Some(start_mark) = start_mark else {
        return false;
    };
    let start = usize::try_from(buffer.iter_at_mark(&start_mark).offset()).unwrap_or(0);
    let total = usize::try_from(buffer.char_count()).unwrap_or(0);
    let range = with_box_neighbours(layout, range);
    let region = (start + range.start).min(total)..(start + range.end + 1).min(total);
    let tags = chapter_tags(layout, start, total);

    target.applying.set(true);
    for name in OWNED_TAGS {
        buffer.remove_tag_by_name(
            name,
            &iter_at(&buffer, region.start),
            &iter_at(&buffer, region.end),
        );
    }
    for span in &tags {
        let from = span.range.start.max(region.start);
        let to = span.range.end.min(region.end);
        if from < to {
            buffer.apply_tag_by_name(span.name, &iter_at(&buffer, from), &iter_at(&buffer, to));
        }
    }
    target.applying.set(false);
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use stesura_core::editing_session::{EditOutcome, EditingSession};
    use stesura_core::manuscript::{BlockLayout, ParagraphStyle, Position};
    use stesura_core::page_kind::ChapterKind;
    use stesura_core::storage::Library;

    use crate::ui::chapter_registry::ChapterTally;
    use crate::ui::format_tags::{build_tag_table, TagMetrics};
    use crate::ui::page_theme::PageTheme;

    /// A session on a book with one chapter per entry of `prose`.
    struct Rig {
        _root: tempfile::TempDir,
        session: EditingSession,
        chapters: Vec<Uuid>,
    }

    fn rig(prose: &[&str]) -> Rig {
        let root = tempfile::tempdir().unwrap();
        let library = Library::open(root.path()).unwrap();
        let mut book = library.create("Book", "it-IT").unwrap();
        let first = book.manifest.chapters[0].id;
        library.save_chapter(&mut book, first, prose[0]).unwrap();
        for text in &prose[1..] {
            library.append_chapter(&mut book, None, text).unwrap();
        }
        let chapters = book.manifest.chapters.iter().map(|c| c.id).collect();
        let session = EditingSession::open(library, book.manifest.book.id).unwrap();
        Rig {
            _root: root,
            session,
            chapters,
        }
    }

    /// Chapter A holds "ab", a scene break and an empty paragraph; B is empty;
    /// C holds "È🌱".
    fn rig_with_scene_break() -> Rig {
        let mut rig = rig(&["ab\n", "", "È🌱"]);
        let at = Position {
            chapter: rig.chapters[0],
            offset: 3,
        };
        let outcome = rig.session.insert_scene_break(at).unwrap();
        assert!(matches!(outcome, EditOutcome::Applied { .. }));
        rig
    }

    fn layouts(rig: &Rig) -> Vec<ChapterLayout> {
        rig.chapters
            .iter()
            .map(|id| rig.session.manuscript().chapter_layout(*id).unwrap())
            .collect()
    }

    fn fffc_offsets(text: &str) -> Vec<usize> {
        text.chars()
            .enumerate()
            .filter(|(_, c)| *c == '\u{FFFC}')
            .map(|(i, _)| i)
            .collect()
    }

    /// The pieces written in order, read back as the buffer's slice.
    fn written_text(plan: &BookPlan) -> String {
        plan.chapters
            .iter()
            .flat_map(|chapter| &chapter.pieces)
            .map(|piece| match piece {
                Piece::Text(text) => text.as_str(),
                Piece::Anchor(_) => "\u{FFFC}",
            })
            .collect()
    }

    fn hand_layout(text: &str, blocks: Vec<BlockLayout>) -> ChapterLayout {
        ChapterLayout {
            alignment: Alignment::default(),
            chapter: Uuid::nil(),
            kind: ChapterKind::Chapter,
            title: None,
            text: text.to_owned(),
            blocks,
            marks: Vec::new(),
            kept_inlines: Vec::new(),
            atoms: Vec::new(),
        }
    }

    fn block(range: Range<usize>, kind: BlockKind, opens_section: bool) -> BlockLayout {
        BlockLayout {
            range,
            kind,
            opens_section,
        }
    }

    #[test]
    fn plan_of_three_chapters_has_the_projection_length_and_anchor_offsets() {
        let rig = rig_with_scene_break();
        let projection = rig.session.manuscript().project().text;
        let plan = plan_book(&layouts(&rig));

        assert_eq!(plan.total_len, projection.chars().count());
        assert_eq!(written_text(&plan), projection);
        let anchors = plan.anchor_offsets();
        assert!(!anchors.is_empty(), "the fixture must hold a scene break");
        assert_eq!(anchors, fffc_offsets(&projection));
        // Two separators between three chapters.
        let chapter_scalars: usize = plan.chapters.iter().map(|c| c.len).sum();
        assert_eq!(plan.total_len, chapter_scalars + 2);
    }

    #[test]
    fn plan_starts_follow_the_separators() {
        let rig = rig(&["ab", "", "È🌱"]);
        let plan = plan_book(&layouts(&rig));
        let starts: Vec<usize> = plan.chapters.iter().map(|c| c.start).collect();
        assert_eq!(starts, [0, 3, 4]);
    }

    #[test]
    fn a_scene_break_is_an_anchor_of_its_own_kind() {
        let layout = hand_layout(
            "a\n\u{FFFC}\nb",
            vec![
                block(0..1, BlockKind::Paragraph(ParagraphStyle::Body), true),
                block(2..3, BlockKind::SceneBreak, false),
                block(4..5, BlockKind::Paragraph(ParagraphStyle::Body), true),
            ],
        );
        assert_eq!(
            chapter_pieces(&layout, 0..layout.text.chars().count()),
            [
                Piece::Text("a\n".to_owned()),
                Piece::Anchor(AnchorKind::SceneBreak),
                Piece::Text("\nb".to_owned()),
            ]
        );
    }

    #[test]
    fn kept_blocks_placeholders_and_anchors_are_told_apart() {
        let mut layout = hand_layout(
            "\u{FFFC}\nx\u{FFFC}y\u{FFFC}",
            vec![
                block(0..1, BlockKind::Kept, false),
                block(2..6, BlockKind::Paragraph(ParagraphStyle::Body), true),
            ],
        );
        let id = PlaceholderId::new();
        layout.atoms = vec![
            InlineAtom::Placeholder {
                id,
                at: 3,
                reminder: "check".to_owned(),
            },
            InlineAtom::Anchor { at: 5 },
        ];
        let kinds: Vec<AnchorKind> = chapter_pieces(&layout, 0..layout.text.chars().count())
            .into_iter()
            .filter_map(|piece| match piece {
                Piece::Anchor(kind) => Some(kind),
                Piece::Text(_) => None,
            })
            .collect();
        assert_eq!(
            kinds,
            [
                AnchorKind::KeptBlock,
                AnchorKind::Placeholder {
                    id,
                    reminder: "check".to_owned()
                },
                AnchorKind::Anchor
            ]
        );
    }

    #[test]
    fn a_mark_shows_a_short_reminder_whole_and_a_long_one_cut() {
        assert_eq!(chip_text("Check the tide"), "Check the tide");
        let long = "È ".repeat(40);
        let cut = chip_text(&long);
        assert!(cut.ends_with('…') && cut.chars().count() <= CHIP_CHARS);
        // The untranslated word: no catalog is loaded in a unit test.
        assert_eq!(chip_text("  "), "Placeholder");
    }

    #[test]
    fn a_fffc_inside_a_kept_inline_stays_text() {
        let mut layout = hand_layout(
            "a\u{FFFC}b",
            vec![block(
                0..3,
                BlockKind::Paragraph(ParagraphStyle::Body),
                true,
            )],
        );
        layout.kept_inlines = std::iter::once(1..2).collect();
        assert_eq!(
            chapter_pieces(&layout, 0..layout.text.chars().count()),
            [Piece::Text("a\u{FFFC}b".to_owned())]
        );
    }

    #[test]
    fn paragraph_tags_cover_their_newline_and_marks_do_not() {
        // "ab" + separator + "" + separator + "cd": the empty chapter's paragraph
        // is the newline at offset 3.
        let rig = rig(&["ab", "", "cd"]);
        let plan = plan_book(&layouts(&rig));
        let empty = &plan.chapters[1];
        assert!(empty
            .tags
            .iter()
            .any(|t| t.name == INDENT_NONE && t.range == (3..4)));
        let last = &plan.chapters[2];
        assert!(last
            .tags
            .iter()
            .any(|t| t.name == INDENT_NONE && t.range == (4..6)));
    }

    #[test]
    fn the_lines_of_a_box_beside_a_change_are_tagged_again() {
        let line = |range, first, last| block(range, BlockKind::BoxLine { first, last }, false);
        let body = |range| block(range, BlockKind::Paragraph(ParagraphStyle::Body), false);
        // The second line of a box of three became a paragraph.
        let layout = hand_layout(
            "aa\nbb\ncc",
            vec![line(0..2, true, true), body(3..5), line(6..8, true, true)],
        );
        assert_eq!(with_box_neighbours(&layout, 3..5), 0..8);
        let prose = hand_layout("aa\nbb\ncc", vec![body(0..2), body(3..5), body(6..8)]);
        assert_eq!(with_box_neighbours(&prose, 3..5), 3..5);
        // The box at the top of a chapter and at its end has no space of its own there.
        let names: Vec<&str> = tag_spans(&layout).iter().map(|span| span.name).collect();
        assert_eq!(
            names,
            [
                LITRPG,
                LITRPG_TOP,
                LITRPG_LAST,
                INDENT,
                LITRPG,
                LITRPG_FIRST,
                LITRPG_END
            ]
        );
    }

    #[test]
    fn only_a_chapter_after_the_first_gets_the_gap() {
        let rig = rig(&["ab", "cd"]);
        let plan = plan_book(&layouts(&rig));
        let gaps = |chapter: &ChapterPlan| {
            chapter
                .tags
                .iter()
                .filter(|t| t.name == CHAPTER_GAP)
                .count()
        };
        assert_eq!(gaps(&plan.chapters[0]), 0);
        assert_eq!(gaps(&plan.chapters[1]), 1);
    }

    #[test]
    fn production_source_has_no_colour_literal() {
        let source = include_str!("buffer_render.rs");
        let production = source.split("#[cfg(test)]").next().unwrap();
        assert!(!production.contains("rgb"));
        assert!(!production.contains("hsl("));
        assert!(!production.contains("\"#"));
    }

    /// The one test that touches GTK in the unit tests. GTK may be initialised
    /// on one thread only, and every `#[test]` runs on a thread of its own: a
    /// second test calling `gtk::init()` panics ("Attempted to initialize GTK
    /// from two different threads") when a display exists, and can crash the
    /// process when none does. So this test initialises GTK once and calls the
    /// GTK bodies of this module and of `apply` in turn. A host without a
    /// display skips it (the smoke covers both under Xvfb).
    #[test]
    fn the_gtk_halves_run_on_one_thread() {
        if gtk::init().is_err() {
            eprintln!("no display: the GTK halves are skipped");
            return;
        }
        fill_and_retag_on_a_real_buffer();
        apply::tests::the_buffer_and_the_registry_follow_text_and_structural_reports();
    }

    /// The GTK half of the renderer tests, called after GTK was initialised.
    fn fill_and_retag_on_a_real_buffer() {
        let rig = rig_with_scene_break();
        let projection = rig.session.manuscript().project().text;
        let layouts = layouts(&rig);

        let theme = PageTheme::paper();
        let table = build_tag_table(&theme, TagMetrics::new(17.0, 1.0));
        let buffer = gtk::TextBuffer::new(Some(&table));
        let view = gtk::TextView::with_buffer(&buffer);
        let applying = std::rc::Rc::new(Cell::new(false));
        let registry = RefCell::new(ChapterRegistry::new(ChapterTally::from_manuscript(
            rig.session.manuscript(),
        )));
        let target = RenderTarget {
            view: &view,
            applying: &applying,
            registry: &registry,
        };

        // The hook: every change the renderer causes must see the guard set.
        let changes = std::rc::Rc::new(Cell::new(0_usize));
        let unguarded = std::rc::Rc::new(Cell::new(0_usize));
        {
            let (applying, changes, unguarded) =
                (applying.clone(), changes.clone(), unguarded.clone());
            buffer.connect_changed(move |_| {
                changes.set(changes.get() + 1);
                if !applying.get() {
                    unguarded.set(unguarded.get() + 1);
                }
            });
        }

        fill(&target, &layouts);
        let slice = buffer.slice(&buffer.start_iter(), &buffer.end_iter(), true);
        assert_eq!(slice.as_str(), projection);
        assert!(changes.get() > 0, "the fill must change the buffer");
        assert_eq!(unguarded.get(), 0, "every write ran under the guard");
        assert!(!applying.get(), "the guard is cleared after the fill");

        let starts: Vec<i32> = rig
            .chapters
            .iter()
            .map(|id| {
                let mark = registry.borrow().view(*id).unwrap().start.clone();
                buffer.iter_at_mark(&mark).offset()
            })
            .collect();
        let plan = plan_book(&layouts);
        let expected: Vec<i32> = plan.chapters.iter().map(|c| c.start as i32).collect();
        assert_eq!(starts, expected);

        // Retag changes only tags: make the first block flush and retag it.
        let before_changes = changes.get();
        let mut edited = layouts[0].clone();
        edited.blocks[0].kind = BlockKind::Paragraph(ParagraphStyle::Flush);
        assert!(retag(&target, &edited, 0..2));
        let after = buffer.slice(&buffer.start_iter(), &buffer.end_iter(), true);
        assert_eq!(after.as_str(), projection);
        assert_eq!(changes.get(), before_changes, "retag never changes text");
        assert!(!applying.get());
        let flush = table.lookup(FLUSH).unwrap();
        let indent_none = table.lookup(INDENT_NONE).unwrap();
        let first = buffer.start_iter();
        assert!(first.has_tag(&flush));
        assert!(!first.has_tag(&indent_none));
    }
}
