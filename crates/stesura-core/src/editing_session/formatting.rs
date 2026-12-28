//! Session-level formatting commands (M6D-11): toggling a mark and setting a
//! block look over a range.
//!
//! A format edit never changes the visible text. It is recorded in memory only,
//! as its own closed history entry, and the next flush writes it: it never calls
//! storage (FR-44). The chapter-document work (nesting of marks, joining
//! paragraphs into a stanza) lives in `document/format.rs`; this module resolves
//! the request to chapter ranges, applies the results to the live manuscript and
//! records the history entry.

use super::history::Step;
use super::{ChangeReport, EditOutcome, EditingSession};
use crate::document::model::{Alignment, ChapterDocument, ParagraphStyle};
use crate::manuscript::{ChapterChange, Mark, Position};
use crate::{Error, Result};
use std::ops::Range;
use std::sync::Arc;

/// The look of a text block (FR-43).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlockLook {
    /// Ordinary body prose, with a first-line indent.
    Body,
    /// Prose without first-line indent.
    Flush,
    /// A stanza: one line per paragraph, inset on both sides.
    Poetry,
    /// A LitRPG box: literal lines, one per paragraph.
    Litrpg,
}

/// A formatting command over a range of the continuous text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FormatRequest {
    /// On when any typed scalar in the range lacks the mark, off otherwise.
    ToggleMark {
        /// Start of the range.
        start: Position,
        /// End of the range, exclusive.
        end: Position,
        /// The mark to toggle.
        mark: Mark,
    },
    /// Every text block the range touches takes the look. Poetry joins the touched
    /// paragraphs and stanzas of one chapter into one stanza, one line per paragraph;
    /// Litrpg joins them into one box in the same way, without their marks. Body and
    /// Flush turn every touched line of a stanza or a box into a paragraph of that style.
    /// An empty range touches the block that holds it.
    SetLook {
        /// Start of the range.
        start: Position,
        /// End of the range, exclusive.
        end: Position,
        /// The look to apply.
        look: BlockLook,
    },
    /// Every paragraph of prose the range touches stands as `alignment`, whatever the
    /// book has. The alignment of the book itself is no choice of the paragraph, so it
    /// takes an earlier one away (EDT-05). Stanzas, LitRPG boxes and scene breaks stay as
    /// they are. An empty range touches the paragraph that holds it.
    Align {
        /// Start of the range.
        start: Position,
        /// End of the range, exclusive.
        end: Position,
        /// Where the lines stand.
        alignment: Alignment,
    },
}

/// A chapter of the live manuscript, the chapter that replaces it and the range
/// of its text that was restyled.
type Replacement = (Arc<ChapterDocument>, ChapterDocument, Range<usize>);

impl EditingSession {
    /// Toggles a mark or sets a block look over a range, in memory.
    ///
    /// The visible text is unchanged. The edit is one closed history entry (the
    /// open group is closed first, and nothing joins the entry), the chapters it
    /// changed are written by the next flush, and no storage call is made. The
    /// report lists each changed chapter with `old.len() == new_len` over the
    /// restyled range: the range itself for a mark, the touched blocks for a
    /// look. The caret in the outcome is the end of the range.
    ///
    /// A range across chapters is cut at the chapter edges: each chapter's part
    /// is restyled on its own, the virtual separator is untouched, and the
    /// mark decision is made once over all typed scalars of the range. A look
    /// joins paragraphs per chapter.
    ///
    /// Mark nesting is rebuilt canonically, and marks never start or end on a
    /// space or a tab (see `document/format.rs`).
    ///
    /// Returns [`EditOutcome::Unchanged`], with no history entry and the redo
    /// branch kept, for an empty or all-blank mark range and for a look already
    /// in place.
    ///
    /// # Errors
    ///
    /// Nothing changes on error and the open group stays open.
    ///
    /// - [`Error::InvalidLocation`]: an unknown chapter, a reversed range or an
    ///   offset past the end of a chapter.
    /// - [`Error::ProtectedContent`]: a mark range that covers, starts or ends
    ///   inside an unknown inline, a range that touches an unknown block, or a
    ///   result the codec cannot spell; Poetry over an empty paragraph or a
    ///   paragraph that starts with a space or a tab; Litrpg over a placeholder, an
    ///   anchor or a footnote.
    pub fn format(&mut self, request: FormatRequest) -> Result<EditOutcome> {
        let (start, end) = match request {
            FormatRequest::ToggleMark { start, end, .. }
            | FormatRequest::SetLook { start, end, .. }
            | FormatRequest::Align { start, end, .. } => (start, end),
        };
        let parts = self.chapter_parts(start, end)?;
        let mut replacements: Vec<Replacement> = Vec::new();
        match request {
            FormatRequest::ToggleMark { mark, .. } => {
                // One decision for the whole range: on when any typed scalar lacks the mark.
                let mut states = Vec::new();
                for (chapter, range) in &parts {
                    states.extend(chapter.mark_state(range.clone(), mark)?);
                }
                if states.is_empty() {
                    return Ok(EditOutcome::Unchanged);
                }
                let on = states.contains(&true);
                for (chapter, range) in &parts {
                    if let Some((document, restyled)) =
                        chapter.with_mark(range.clone(), mark, on)?
                    {
                        replacements.push((Arc::clone(chapter), document, restyled));
                    }
                }
            }
            FormatRequest::SetLook { look, .. } => {
                for (chapter, range) in &parts {
                    let changed = match look {
                        BlockLook::Body => {
                            chapter.with_paragraph_style(range.clone(), ParagraphStyle::Body)?
                        }
                        BlockLook::Flush => {
                            chapter.with_paragraph_style(range.clone(), ParagraphStyle::Flush)?
                        }
                        BlockLook::Poetry => chapter.with_stanza(range.clone())?,
                        BlockLook::Litrpg => chapter.with_box(range.clone())?,
                    };
                    if let Some((document, restyled)) = changed {
                        replacements.push((Arc::clone(chapter), document, restyled));
                    }
                }
            }
            FormatRequest::Align { alignment, .. } => {
                for (chapter, range) in &parts {
                    let usual =
                        ParagraphStyle::Body.alignment_on(chapter.kind(), self.live.alignment());
                    let own = (alignment != usual).then_some(alignment);
                    if let Some((document, restyled)) =
                        chapter.with_alignment(range.clone(), own)?
                    {
                        replacements.push((Arc::clone(chapter), document, restyled));
                    }
                }
            }
        }
        if replacements.is_empty() {
            return Ok(EditOutcome::Unchanged);
        }
        let before = self.live.clone();
        let mut changes = Vec::with_capacity(replacements.len());
        for (old, document, restyled) in replacements {
            let document = Arc::new(document);
            self.live.replace_shared(&old, &document);
            changes.push(ChapterChange {
                chapter: document.id(),
                new_len: restyled.len(),
                old: restyled,
            });
        }
        let report = ChangeReport {
            chapters: changes.clone(),
            structure_changed: false,
        };
        let at = self.clock.now().saturating_duration_since(self.origin);
        self.history.record_group(
            vec![Step::Text {
                before,
                after: self.live.clone(),
            }],
            end,
            end,
            changes,
            at,
        );
        self.deletion_run = None;
        self.mark_dirty();
        Ok(EditOutcome::Applied { caret: end, report })
    }

    /// The chapters from `start` to `end` with the range of each one that the
    /// request covers. A range inside one chapter is that chapter's range, empty
    /// or not; across chapters, a chapter's part is empty when the range only
    /// reaches the edge of it, and an empty part is left out.
    ///
    /// The offsets are not checked here: the chapter operations check their range
    /// against the chapter's text.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidLocation`]: a chapter is not in the manuscript or the range
    /// runs backwards across chapters.
    fn chapter_parts(
        &self,
        start: Position,
        end: Position,
    ) -> Result<Vec<(Arc<ChapterDocument>, Range<usize>)>> {
        let chapters = self.live.chapters();
        let first = chapters
            .iter()
            .position(|chapter| chapter.id() == start.chapter)
            .ok_or(Error::InvalidLocation)?;
        let last = chapters
            .iter()
            .position(|chapter| chapter.id() == end.chapter)
            .ok_or(Error::InvalidLocation)?;
        if first > last {
            return Err(Error::InvalidLocation);
        }
        if first == last {
            return Ok(vec![(
                Arc::clone(&chapters[first]),
                start.offset..end.offset,
            )]);
        }
        let mut parts = Vec::new();
        for (index, chapter) in chapters.iter().enumerate().take(last + 1).skip(first) {
            let len = chapter.body().offsets().len();
            let range = if index == first {
                start.offset..len
            } else if index == last {
                0..end.offset
            } else {
                0..len
            };
            // A reversed range (an offset past the end) is not empty: the
            // chapter operation refuses it.
            if range.start != range.end {
                parts.push((Arc::clone(chapter), range));
            }
        }
        Ok(parts)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::model::{Block, Inline, Paragraph, ParagraphStyle};
    use crate::editing_session::{ChapterChange, EditingSession};
    use crate::manuscript::{BlockKind, ChapterLayout, Manuscript, MarkRun, MarkSet};
    use crate::storage::{reset_storage_calls, storage_calls_on_this_thread, Library};
    use crate::Error;
    use std::fs;
    use std::path::PathBuf;
    use uuid::Uuid;

    /// A session on a book with one chapter per source; each source is the
    /// Markdown file of its chapter.
    struct Rig {
        _root: tempfile::TempDir,
        library: Library,
        book: Uuid,
        chapters: Vec<Uuid>,
        files: Vec<PathBuf>,
        session: EditingSession,
    }

    fn rig(sources: &[&str]) -> Rig {
        let root = tempfile::tempdir().unwrap();
        let library = Library::open(root.path()).unwrap();
        let mut book = library.create("Book", "it-IT").unwrap();
        for _ in 1..sources.len() {
            library.append_chapter(&mut book, None, "seed").unwrap();
        }
        let book_id = book.manifest.book.id;
        let chapters: Vec<Uuid> = book.manifest.chapters.iter().map(|c| c.id).collect();
        let files: Vec<PathBuf> = chapters
            .iter()
            .map(|chapter| {
                root.path()
                    .join("books")
                    .join(book_id.to_string())
                    .join("manuscript")
                    .join(format!("{chapter}.md"))
            })
            .collect();
        for (file, source) in files.iter().zip(sources) {
            fs::write(file, source).unwrap();
        }
        let session = EditingSession::open(library.clone(), book_id).unwrap();
        Rig {
            _root: root,
            library,
            book: book_id,
            chapters,
            files,
            session,
        }
    }

    #[test]
    fn a_paragraph_takes_an_alignment_and_gives_it_back_to_the_book() {
        let mut rig = rig(&["uno\n\ndue"]);
        let request = |rig: &Rig, alignment| FormatRequest::Align {
            start: rig.at(0, 1),
            end: rig.at(0, 1),
            alignment,
        };
        let center = request(&rig, Alignment::Center);
        assert!(matches!(
            rig.session.format(center),
            Ok(EditOutcome::Applied { .. })
        ));
        assert!(matches!(
            rig.session.format(center),
            Ok(EditOutcome::Unchanged)
        ));
        rig.session.flush_and_wait().unwrap();
        let file = || fs::read_to_string(&rig.files[0]).unwrap();
        assert_eq!(file(), "[uno]{.center}\n\ndue");
        let justify = request(&rig, Alignment::Justify);
        assert!(matches!(
            rig.session.format(justify),
            Ok(EditOutcome::Applied { .. })
        ));
        rig.session.flush_and_wait().unwrap();
        assert_eq!(file(), "uno\n\ndue");
        rig.session.undo().unwrap();
        rig.session.flush_and_wait().unwrap();
        assert_eq!(file(), "[uno]{.center}\n\ndue");
    }

    #[test]
    fn the_alignment_of_the_book_is_one_undo_step_and_leaves_the_files_alone() {
        use crate::editing_session::StructuralRequest;
        let mut rig = rig(&["uno\n\n[due]{.right}\n\n[tre]{.flush}", "quattro"]);
        let caret = Position {
            chapter: rig.chapters[1],
            offset: 3,
        };
        let request = StructuralRequest::Align {
            caret,
            alignment: Alignment::Left,
        };
        let step = rig.session.execute(request.clone()).unwrap().unwrap();
        assert_eq!(step.caret, caret, "the author stays where they write");
        assert!(rig.session.execute(request).unwrap().is_none());
        let shown = |rig: &Rig| -> Vec<(Alignment, bool)> {
            let layout = rig.session.manuscript().chapter_layout(rig.chapters[0]);
            let layout = layout.unwrap();
            let settings = layout
                .blocks
                .iter()
                .map(|block| layout.prose_setting(block));
            settings
                .map(|set| set.map(|set| (set.alignment, set.is_indented)).unwrap())
                .collect()
        };
        let (right, flush) = ((Alignment::Right, false), (Alignment::Justify, false));
        assert_eq!(shown(&rig), [(Alignment::Left, false), right, flush]);
        assert_eq!(
            fs::read_to_string(&rig.files[0]).unwrap(),
            "uno\n\n[due]{.right}\n\n[tre]{.flush}"
        );
        rig.session.undo().unwrap();
        assert_eq!(shown(&rig), [(Alignment::Justify, false), right, flush]);
        assert!(!rig.session.can_undo());
    }

    impl Rig {
        fn at(&self, chapter: usize, offset: usize) -> Position {
            Position {
                chapter: self.chapters[chapter],
                offset,
            }
        }

        fn toggle(
            &mut self,
            from: (usize, usize),
            to: (usize, usize),
            mark: Mark,
        ) -> Result<EditOutcome> {
            let request = FormatRequest::ToggleMark {
                start: self.at(from.0, from.1),
                end: self.at(to.0, to.1),
                mark,
            };
            self.session.format(request)
        }

        fn look(
            &mut self,
            from: (usize, usize),
            to: (usize, usize),
            look: BlockLook,
        ) -> Result<EditOutcome> {
            let request = FormatRequest::SetLook {
                start: self.at(from.0, from.1),
                end: self.at(to.0, to.1),
                look,
            };
            self.session.format(request)
        }

        fn layout(&self, chapter: usize) -> ChapterLayout {
            self.session
                .manuscript()
                .chapter_layout(self.chapters[chapter])
                .unwrap()
        }

        fn blocks(&self, chapter: usize) -> Vec<Block> {
            self.session.manuscript().chapters()[chapter]
                .body()
                .blocks()
                .to_vec()
        }

        fn text(&self) -> String {
            self.session.manuscript().project().text
        }

        /// How many Undo steps the history holds, by undoing all of them.
        fn undo_all(&mut self) -> usize {
            let mut count = 0;
            while self.session.undo().unwrap().is_some() {
                count += 1;
            }
            count
        }
    }

    fn run(range: std::ops::Range<usize>, marks: &[Mark]) -> MarkRun {
        MarkRun {
            range,
            marks: MarkSet::of(marks),
        }
    }

    fn applied(outcome: Result<EditOutcome>) -> crate::editing_session::ChangeReport {
        match outcome.unwrap() {
            EditOutcome::Applied { report, .. } => report,
            other => panic!("expected an applied format edit, got {other:?}"),
        }
    }

    fn text(value: &str) -> Inline {
        Inline::Text(value.to_owned())
    }

    #[test]
    fn toggling_a_mark_restyles_in_memory_keeps_the_text_and_is_one_undo_step() {
        let mut rig = rig(&["Hello world"]);
        let before = rig.text();
        reset_storage_calls();
        let report = applied(rig.toggle((0, 0), (0, 5), Mark::Strong));
        assert_eq!(storage_calls_on_this_thread(), 0, "memory only");
        assert_eq!(rig.text(), before);
        assert_eq!(rig.layout(0).marks, vec![run(0..5, &[Mark::Strong])]);
        let chapter = rig.chapters[0];
        assert_eq!(
            report.chapters,
            vec![ChapterChange {
                chapter,
                old: 0..5,
                new_len: 5
            }]
        );
        assert!(!report.structure_changed);
        assert_eq!(rig.undo_all(), 1, "one closed history entry");
        assert!(rig.layout(0).marks.is_empty());
        assert_eq!(rig.text(), before);
    }

    #[test]
    fn toggling_twice_turns_the_mark_off_and_a_half_marked_range_turns_on() {
        let mut rig = rig(&["**ab**cd"]);
        // Half bold: the call switches the mark on for the whole range.
        applied(rig.toggle((0, 0), (0, 4), Mark::Strong));
        assert_eq!(rig.layout(0).marks, vec![run(0..4, &[Mark::Strong])]);
        applied(rig.toggle((0, 0), (0, 4), Mark::Strong));
        assert!(rig.layout(0).marks.is_empty());
        assert_eq!(rig.text(), "abcd");
    }

    #[test]
    fn a_range_with_edge_spaces_toggles_off_again() {
        let mut rig = rig(&["a bc d"]);
        applied(rig.toggle((0, 1), (0, 5), Mark::Emphasis));
        assert_eq!(rig.layout(0).marks, vec![run(2..4, &[Mark::Emphasis])]);
        applied(rig.toggle((0, 1), (0, 5), Mark::Emphasis));
        assert!(rig.layout(0).marks.is_empty());
    }

    #[test]
    fn overlapping_marks_nest_canonically_and_the_model_accepts_them() {
        let mut rig = rig(&["hello world"]);
        applied(rig.toggle((0, 0), (0, 5), Mark::Strong));
        applied(rig.toggle((0, 2), (0, 8), Mark::Emphasis));
        let layout = rig.layout(0);
        assert_eq!(
            layout.marks,
            vec![
                run(0..2, &[Mark::Strong]),
                run(2..5, &[Mark::Strong, Mark::Emphasis]),
                run(5..8, &[Mark::Emphasis]),
            ]
        );
        for block in rig.blocks(0) {
            let Block::Paragraph(paragraph) = block else {
                panic!("a paragraph")
            };
            Paragraph::new(paragraph.style(), paragraph.content().to_vec())
                .expect("the model accepts the nesting");
        }
    }

    #[test]
    fn equal_runs_nest_strong_around_emphasis_in_both_orders_and_order_the_rest() {
        for first in [Mark::Strong, Mark::Emphasis] {
            let second = if first == Mark::Strong {
                Mark::Emphasis
            } else {
                Mark::Strong
            };
            let mut rig = rig(&["hello"]);
            applied(rig.toggle((0, 0), (0, 5), first));
            applied(rig.toggle((0, 0), (0, 5), second));
            let Block::Paragraph(paragraph) = &rig.blocks(0)[0] else {
                panic!("a paragraph")
            };
            assert_eq!(
                paragraph.content(),
                [Inline::Marked(
                    Mark::Strong,
                    vec![Inline::Marked(Mark::Emphasis, vec![text("hello")])]
                )]
            );
        }
        let mut rig = rig(&["hello"]);
        for mark in [Mark::Strike, Mark::Underline, Mark::Emphasis, Mark::Strong] {
            applied(rig.toggle((0, 0), (0, 5), mark));
        }
        let Block::Paragraph(paragraph) = &rig.blocks(0)[0] else {
            panic!("a paragraph")
        };
        let Inline::Marked(outer, inner) = &paragraph.content()[0] else {
            panic!("a marked run")
        };
        assert_eq!(*outer, Mark::Strong);
        let Inline::Marked(second, inner) = &inner[0] else {
            panic!("emphasis")
        };
        assert_eq!(*second, Mark::Emphasis);
        let Inline::Marked(third, inner) = &inner[0] else {
            panic!("underline")
        };
        assert_eq!(*third, Mark::Underline);
        assert!(matches!(&inner[0], Inline::Marked(Mark::Strike, _)));
    }

    #[test]
    fn a_mark_never_starts_or_ends_on_a_space_and_removal_keeps_that_rule() {
        let mut rig = rig(&["a b c"]);
        applied(rig.toggle((0, 0), (0, 5), Mark::Strong));
        assert_eq!(rig.layout(0).marks, vec![run(0..5, &[Mark::Strong])]);
        // Removing the mark from the middle word leaves " " edges that cannot keep it.
        applied(rig.toggle((0, 2), (0, 3), Mark::Strong));
        assert_eq!(
            rig.layout(0).marks,
            vec![run(0..1, &[Mark::Strong]), run(4..5, &[Mark::Strong])]
        );
        assert_eq!(rig.text(), "a b c");
    }

    #[test]
    fn an_empty_range_and_a_range_of_spaces_change_nothing_and_record_nothing() {
        let mut rig = rig(&["a  b"]);
        assert!(matches!(
            rig.toggle((0, 1), (0, 1), Mark::Strong).unwrap(),
            EditOutcome::Unchanged
        ));
        assert!(matches!(
            rig.toggle((0, 1), (0, 3), Mark::Strong).unwrap(),
            EditOutcome::Unchanged
        ));
        assert!(!rig.session.can_undo());
        assert!(rig.layout(0).marks.is_empty());
    }

    #[test]
    fn marks_over_unknown_content_and_bad_ranges_are_refused_with_nothing_changed() {
        let mut rig = rig(&["a__x__b\n\n> q\n\nplain", "second"]);
        let text_before = rig.text();
        // Covers, starts inside and ends inside the unknown inline (offsets 1..6).
        for (from, to) in [(0, 7), (0, 3), (3, 7), (1, 6)] {
            let outcome = rig.toggle((0, from), (0, to), Mark::Strong);
            assert!(
                matches!(outcome, Err(Error::ProtectedContent)),
                "{from}..{to}"
            );
        }
        // A range over the unknown block (offset 8) and one across it.
        for (from, to) in [(8, 9), (0, 15)] {
            let outcome = rig.toggle((0, from), (0, to), Mark::Strong);
            assert!(
                matches!(outcome, Err(Error::ProtectedContent)),
                "{from}..{to}"
            );
        }
        let outcome = rig.toggle((0, 10), (1, 3), Mark::Strong);
        assert!(
            outcome.is_ok(),
            "text after the unknown block is formattable"
        );
        let mut rig = self::rig(&["abc"]);
        assert!(matches!(
            rig.toggle((0, 2), (0, 1), Mark::Strong),
            Err(Error::InvalidLocation)
        ));
        assert!(matches!(
            rig.toggle((0, 0), (0, 4), Mark::Strong),
            Err(Error::InvalidLocation)
        ));
        let stranger = Position {
            chapter: Uuid::from_u128(77),
            offset: 0,
        };
        let request = FormatRequest::ToggleMark {
            start: stranger,
            end: stranger,
            mark: Mark::Strong,
        };
        assert!(matches!(
            rig.session.format(request),
            Err(Error::InvalidLocation)
        ));
        assert!(!rig.session.can_undo());
        assert_eq!(rig.text(), "abc");
        assert!(rig.layout(0).marks.is_empty());
        let _ = text_before;
    }

    #[test]
    fn one_toggle_across_three_chapters_marks_each_part_and_one_undo_removes_it() {
        let mut rig = rig(&["one two", "middle", "three four"]);
        let before = rig.text();
        let report = applied(rig.toggle((0, 4), (2, 5), Mark::Emphasis));
        assert_eq!(rig.text(), before);
        assert_eq!(rig.layout(0).marks, vec![run(4..7, &[Mark::Emphasis])]);
        assert_eq!(rig.layout(1).marks, vec![run(0..6, &[Mark::Emphasis])]);
        assert_eq!(rig.layout(2).marks, vec![run(0..5, &[Mark::Emphasis])]);
        let listed: Vec<_> = report
            .chapters
            .iter()
            .map(|c| (c.old.clone(), c.new_len))
            .collect();
        assert_eq!(listed, vec![(4..7, 3), (0..6, 6), (0..5, 5)]);
        assert_eq!(rig.undo_all(), 1);
        for chapter in 0..3 {
            assert!(rig.layout(chapter).marks.is_empty());
        }
        assert_eq!(rig.session.manuscript().chapters().len(), 3);
    }

    #[test]
    fn poetry_makes_one_stanza_of_the_touched_paragraphs_and_one_undo_restores_them() {
        let mut rig = rig(&["one\n\ntwo\n\nthree\n\nfour"]);
        let before = rig.text();
        let originals = rig.blocks(0);
        // Touches "one", "two" and "three" but not "four".
        let report = applied(rig.look((0, 2), (0, 12), BlockLook::Poetry));
        assert_eq!(rig.text(), before);
        let blocks = rig.blocks(0);
        assert_eq!(blocks.len(), 2);
        let Block::Verse(verse) = &blocks[0] else {
            panic!("a stanza")
        };
        assert_eq!(verse.lines().len(), 3);
        assert_eq!(
            report
                .chapters
                .iter()
                .map(|c| (c.old.clone(), c.new_len))
                .collect::<Vec<_>>(),
            vec![(0..13, 13)]
        );
        let kinds: Vec<_> = rig.layout(0).blocks.iter().map(|b| b.kind).collect();
        assert_eq!(kinds.len(), 4);
        assert!(matches!(
            kinds[0],
            BlockKind::StanzaLine {
                first: true,
                last: false
            }
        ));
        assert_eq!(rig.undo_all(), 1);
        assert_eq!(rig.blocks(0), originals);
    }

    #[test]
    fn flush_and_body_set_the_style_and_body_turns_stanza_lines_into_paragraphs() {
        let mut rig = rig(&["| one\n| two\n| three\n\nplain"]);
        // Body over the second line only: the stanza splits around a paragraph.
        applied(rig.look((0, 6), (0, 7), BlockLook::Body));
        let kinds: Vec<_> = rig.layout(0).blocks.iter().map(|b| b.kind).collect();
        assert_eq!(
            kinds,
            vec![
                BlockKind::StanzaLine {
                    first: true,
                    last: true
                },
                BlockKind::Paragraph(ParagraphStyle::Body),
                BlockKind::StanzaLine {
                    first: true,
                    last: true
                },
                BlockKind::Paragraph(ParagraphStyle::Body),
            ]
        );
        assert_eq!(rig.text(), "one\ntwo\nthree\nplain");
        applied(rig.look((0, 14), (0, 14), BlockLook::Flush));
        let kinds: Vec<_> = rig.layout(0).blocks.iter().map(|b| b.kind).collect();
        assert_eq!(kinds[3], BlockKind::Paragraph(ParagraphStyle::Flush));
        assert_eq!(rig.undo_all(), 2);
    }

    #[test]
    fn a_look_already_in_place_is_unchanged_and_records_nothing() {
        let mut rig = rig(&["[one]{.flush}\n\n| a\n| b"]);
        assert!(matches!(
            rig.look((0, 0), (0, 3), BlockLook::Flush).unwrap(),
            EditOutcome::Unchanged
        ));
        assert!(matches!(
            rig.look((0, 4), (0, 7), BlockLook::Poetry).unwrap(),
            EditOutcome::Unchanged
        ));
        assert!(!rig.session.can_undo());
    }

    #[test]
    fn poetry_refuses_an_empty_paragraph_a_leading_space_and_unknown_blocks() {
        // The empty paragraph comes from a typed line break.
        let mut rig = rig(&["one\n\n> q\n\ntwo"]);
        let outcome = rig.look((0, 0), (0, 9), BlockLook::Poetry);
        assert!(
            matches!(outcome, Err(Error::ProtectedContent)),
            "unknown block"
        );
        assert!(!rig.session.can_undo());

        let mut rig = self::rig(&["one\n\ntwo"]);
        let edit = crate::editing_session::TextEdit {
            start: rig.at(0, 4),
            end: rig.at(0, 4),
            text: " ",
            source: crate::editing_session::EditSource::Typing,
        };
        let _ = rig.session.replace(edit).unwrap();
        rig.session.close_group();
        let blocks_before = rig.blocks(0);
        let outcome = rig.look((0, 0), (0, 6), BlockLook::Poetry);
        assert!(
            matches!(outcome, Err(Error::ProtectedContent)),
            "leading space"
        );
        assert_eq!(rig.blocks(0), blocks_before);

        let mut rig = self::rig(&["one"]);
        let newline = crate::editing_session::TextEdit {
            start: rig.at(0, 3),
            end: rig.at(0, 3),
            text: "\n\n",
            source: crate::editing_session::EditSource::Typing,
        };
        let _ = rig.session.replace(newline).unwrap();
        let blocks_before = rig.blocks(0);
        // The caret in the empty paragraph, and a selection that runs into it.
        let outcome = rig.look((0, 4), (0, 4), BlockLook::Poetry);
        assert!(
            matches!(outcome, Err(Error::ProtectedContent)),
            "caret in it"
        );
        let outcome = rig.look((0, 0), (0, 5), BlockLook::Poetry);
        assert!(
            matches!(outcome, Err(Error::ProtectedContent)),
            "selection over it"
        );
        assert_eq!(rig.blocks(0), blocks_before);
        assert_eq!(rig.text(), "one\n\n");
    }

    #[test]
    fn formatted_chapters_flush_reopen_and_keep_their_layout_and_bytes() {
        let mut rig = rig(&["one two three\n\nsecond line\n\nthird", "another chapter"]);
        applied(rig.toggle((0, 0), (0, 3), Mark::Strong));
        applied(rig.toggle((0, 4), (0, 7), Mark::Emphasis));
        applied(rig.look((0, 14), (0, 25), BlockLook::Poetry));
        applied(rig.look((1, 0), (1, 0), BlockLook::Flush));
        applied(rig.toggle((1, 8), (1, 15), Mark::Underline));
        let layouts: Vec<_> = (0..2).map(|chapter| rig.layout(chapter)).collect();
        rig.session.flush_and_wait().unwrap();
        let bytes: Vec<_> = rig
            .files
            .iter()
            .map(|f| fs::read_to_string(f).unwrap())
            .collect();
        assert!(bytes[0].contains("**one**"), "{}", bytes[0]);
        assert!(bytes[1].starts_with("[another"), "{}", bytes[1]);

        let book = rig.library.load(rig.book).unwrap();
        let reopened = Manuscript::from_book(&book).unwrap();
        for (chapter, layout) in layouts.iter().enumerate() {
            let again = reopened.chapter_layout(rig.chapters[chapter]).unwrap();
            assert_eq!(&again, layout);
        }
        let mut second = EditingSession::open(rig.library.clone(), rig.book).unwrap();
        second.flush_and_wait().unwrap();
        let again: Vec<_> = rig
            .files
            .iter()
            .map(|f| fs::read_to_string(f).unwrap())
            .collect();
        assert_eq!(again, bytes, "reopening and flushing keeps the bytes");
    }
}
