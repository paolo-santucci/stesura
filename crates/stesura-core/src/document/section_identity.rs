//! Identity assignment for the sections of one chapter (FR-09, FR-12, FR-13).
//!
//! A section is the stretch of a chapter between two breaks. Its identity is
//! data on the section ([`SectionMark`]), never a node of the body. This module
//! decides when a section needs a new identity and returns the edited body with
//! the list of what was assigned. It performs no I/O and reads no clock: the
//! caller supplies the identifiers, so the result is deterministic and testable.
//!
//! The text save calls [`assign`] for the chapter being saved and for no other
//! (MR-08), so a duplicate in an untouched chapter stays as the file says.

use super::book::BookDocument;
use super::model::{Block, Body, SectionId, SectionMark};
use std::collections::HashSet;
use uuid::Uuid;

/// One identity handed out by [`assign`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SectionAssignment {
    /// The identifier now stored on the section.
    pub new: SectionId,
    /// The identifier the section carried before, when it was a later duplicate
    /// and the caller must copy that section's data under `new`; `None` for a
    /// bare section that had no identity.
    pub copied_from: Option<SectionId>,
}

/// Gives a fresh [`SectionId`] to every section of `body` that needs one.
///
/// - A chapter with at least one break gives every `Unmarked` section an
///   identifier (FR-09), and a screenplay every scene. A chapter that is a single section without a mark stays
///   as it is.
/// - A marked section whose identifier already occurs earlier in book order gets
///   a new one and `copied_from = Some(old)` (FR-12), unless `defer_duplicates`
///   is set (FR-13): then the duplicate keeps its identifier and only bare
///   sections are marked.
///
/// "Earlier in book order" means a section of a chapter that precedes `chapter`
/// in `book`, or an earlier section of `body` itself; the first occurrence keeps
/// its identifier. If `chapter` is not in `book`, every chapter of `book`
/// precedes it. The copy of `body` already in `book` is not consulted.
///
/// `next_id` is called exactly once per returned assignment, in reading order.
/// It must return identifiers that occur nowhere in the book. The function is
/// idempotent: a second call on its own output (with the book updated or not)
/// returns no assignments.
///
/// # Panics
///
/// Never in practice: only section marks change, so rebuilding the body cannot
/// break the invariants `body` already satisfied.
#[allow(dead_code)] // Called by the text save added in a later M4 task.
pub(crate) fn assign(
    book: &BookDocument,
    chapter: Uuid,
    body: Body,
    defer_duplicates: bool,
    next_id: &mut dyn FnMut() -> SectionId,
) -> (Body, Vec<SectionAssignment>) {
    // Identifiers that occur before this chapter: the first holder keeps them.
    let mut seen: HashSet<SectionId> = HashSet::new();
    for earlier in book.chapters().take_while(|other| other.id() != chapter) {
        for mark in earlier.body().sections() {
            if let SectionMark::Marked(id) = mark {
                seen.insert(id);
            }
        }
    }

    let has_breaks = body
        .blocks()
        .iter()
        .any(|block| matches!(block, Block::SectionBreak(_)));
    let is_scene = |index: usize| has_breaks || index > 0;
    let mut marks: Vec<SectionMark> = Vec::new();
    let mut assignments: Vec<SectionAssignment> = Vec::new();
    for (index, mark) in body.sections().enumerate() {
        match mark {
            SectionMark::Unmarked if is_scene(index) => {
                let new = next_id();
                assignments.push(SectionAssignment {
                    new,
                    copied_from: None,
                });
                marks.push(SectionMark::Marked(new));
            }
            SectionMark::Marked(old) if !seen.insert(old) && !defer_duplicates => {
                let new = next_id();
                assignments.push(SectionAssignment {
                    new,
                    copied_from: Some(old),
                });
                marks.push(SectionMark::Marked(new));
            }
            SectionMark::Unmarked | SectionMark::Marked(_) => marks.push(mark),
        }
    }
    if assignments.is_empty() {
        return (body, assignments);
    }

    // Rebuild with the new marks: the first mark opens the chapter, each later
    // mark replaces the mark of the matching break in reading order.
    let mut later_marks = marks.iter().skip(1);
    let blocks: Vec<Block> = body
        .blocks()
        .iter()
        .map(|block| match block.opens() {
            Some(_) => block.opening(
                *later_marks
                    .next()
                    .expect("one mark per opening, counted by Body::sections"),
            ),
            None => block.clone(),
        })
        .collect();
    let rebuilt = Body::new(marks[0], blocks, body.ending())
        .expect("changing section marks keeps a valid body");
    (rebuilt, assignments)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::model::{ChapterDocument, Inline, LineEnding, Paragraph, ParagraphStyle};

    fn prose(text: &str) -> Block {
        Block::Paragraph(
            Paragraph::new(ParagraphStyle::Body, vec![Inline::Text(text.to_owned())]).unwrap(),
        )
    }

    fn body(first: SectionMark, blocks: Vec<Block>) -> Body {
        Body::new(first, blocks, LineEnding::None).unwrap()
    }

    fn brk(mark: SectionMark) -> Block {
        Block::SectionBreak(mark)
    }

    fn marked(id: SectionId) -> SectionMark {
        SectionMark::Marked(id)
    }

    fn chapter(id: Uuid, body: Body) -> ChapterDocument {
        ChapterDocument::new(id, None, body)
    }

    /// A book of the given chapters; duplicates are kept as the loader keeps them.
    fn book(chapters: Vec<ChapterDocument>) -> BookDocument {
        BookDocument::from_chapters_keeping_duplicates(chapters)
    }

    /// Counts calls and hands out ids from a prepared list.
    struct Ids {
        pool: Vec<SectionId>,
        calls: usize,
    }

    impl Ids {
        fn new() -> Self {
            Self {
                pool: (0..8).map(|_| SectionId::new()).collect(),
                calls: 0,
            }
        }

        fn next(&mut self) -> SectionId {
            let id = self.pool[self.calls];
            self.calls += 1;
            id
        }
    }

    fn run(
        book: &BookDocument,
        chapter: Uuid,
        body: Body,
        defer: bool,
        ids: &mut Ids,
    ) -> (Body, Vec<SectionAssignment>) {
        assign(book, chapter, body, defer, &mut || ids.next())
    }

    #[test]
    fn sole_unmarked_section_is_unchanged() {
        let cid = Uuid::new_v4();
        let sole = body(SectionMark::Unmarked, vec![prose("a")]);
        let book = book(vec![chapter(cid, sole.clone())]);
        let mut ids = Ids::new();
        let (out, assigned) = run(&book, cid, sole.clone(), false, &mut ids);
        assert_eq!(out, sole);
        assert!(assigned.is_empty());
        assert_eq!(ids.calls, 0);
    }

    #[test]
    fn one_break_without_markers_marks_both_sections() {
        let cid = Uuid::new_v4();
        let bare = body(
            SectionMark::Unmarked,
            vec![prose("a"), brk(SectionMark::Unmarked), prose("b")],
        );
        let book = book(vec![chapter(cid, bare.clone())]);
        let mut ids = Ids::new();
        let (out, assigned) = run(&book, cid, bare, false, &mut ids);
        let (first, second) = (ids.pool[0], ids.pool[1]);
        assert_eq!(out.first_section(), marked(first));
        assert_eq!(out.blocks()[1], brk(marked(second)));
        assert_eq!(out.blocks()[0], prose("a"));
        assert_eq!(out.blocks()[2], prose("b"));
        assert_eq!(
            assigned,
            vec![
                SectionAssignment {
                    new: first,
                    copied_from: None
                },
                SectionAssignment {
                    new: second,
                    copied_from: None
                },
            ]
        );
        assert_eq!(ids.calls, assigned.len());
    }

    #[test]
    fn consecutive_breaks_mark_every_section() {
        let cid = Uuid::new_v4();
        let bare = body(
            SectionMark::Unmarked,
            vec![
                prose("a"),
                brk(SectionMark::Unmarked),
                brk(SectionMark::Unmarked),
            ],
        );
        let book = book(vec![chapter(cid, bare.clone())]);
        let mut ids = Ids::new();
        let (out, assigned) = run(&book, cid, bare, false, &mut ids);
        assert_eq!(assigned.len(), 3);
        let sections: Vec<SectionMark> = out.sections().collect();
        assert!(sections
            .iter()
            .all(|mark| matches!(mark, SectionMark::Marked(_))));
        assert_eq!(out.blocks().len(), 3);
    }

    #[test]
    fn marked_sections_are_kept_and_only_bare_ones_marked() {
        let cid = Uuid::new_v4();
        let kept = SectionId::new();
        let mixed = body(
            marked(kept),
            vec![prose("a"), brk(SectionMark::Unmarked), prose("b")],
        );
        let book = book(vec![chapter(cid, mixed.clone())]);
        let mut ids = Ids::new();
        let (out, assigned) = run(&book, cid, mixed, false, &mut ids);
        assert_eq!(out.first_section(), marked(kept));
        assert_eq!(assigned.len(), 1);
        assert_eq!(assigned[0].copied_from, None);
        assert_eq!(out.blocks()[1], brk(marked(assigned[0].new)));
    }

    #[test]
    fn later_duplicate_gets_a_new_id_and_names_its_origin() {
        let (first_cid, second_cid) = (Uuid::new_v4(), Uuid::new_v4());
        let shared = SectionId::new();
        let one = body(marked(shared), vec![prose("a")]);
        let two = body(marked(shared), vec![prose("b")]);
        let book = book(vec![
            chapter(first_cid, one),
            chapter(second_cid, two.clone()),
        ]);
        let mut ids = Ids::new();
        let (out, assigned) = run(&book, second_cid, two, false, &mut ids);
        let new = ids.pool[0];
        assert_eq!(out.first_section(), marked(new));
        assert_eq!(
            assigned,
            vec![SectionAssignment {
                new,
                copied_from: Some(shared)
            }]
        );
    }

    #[test]
    fn first_holder_keeps_a_duplicated_id() {
        let (first_cid, second_cid) = (Uuid::new_v4(), Uuid::new_v4());
        let shared = SectionId::new();
        let one = body(marked(shared), vec![prose("a")]);
        let two = body(marked(shared), vec![prose("b")]);
        let book = book(vec![
            chapter(first_cid, one.clone()),
            chapter(second_cid, two),
        ]);
        let mut ids = Ids::new();
        let (out, assigned) = run(&book, first_cid, one.clone(), false, &mut ids);
        assert_eq!(out, one);
        assert!(assigned.is_empty());
    }

    #[test]
    fn duplicate_inside_one_chapter_reassigns_the_later_section() {
        let cid = Uuid::new_v4();
        let shared = SectionId::new();
        let twice = body(
            marked(shared),
            vec![prose("a"), brk(marked(shared)), prose("b")],
        );
        let book = book(vec![chapter(cid, twice.clone())]);
        let mut ids = Ids::new();
        let (out, assigned) = run(&book, cid, twice, false, &mut ids);
        assert_eq!(out.first_section(), marked(shared));
        assert_eq!(out.blocks()[1], brk(marked(ids.pool[0])));
        assert_eq!(assigned[0].copied_from, Some(shared));
    }

    #[test]
    fn deferral_keeps_the_duplicate_but_still_marks_bare_sections() {
        let (first_cid, second_cid) = (Uuid::new_v4(), Uuid::new_v4());
        let shared = SectionId::new();
        let one = body(marked(shared), vec![prose("a")]);
        let two = body(
            marked(shared),
            vec![prose("b"), brk(SectionMark::Unmarked), prose("c")],
        );
        let book = book(vec![
            chapter(first_cid, one),
            chapter(second_cid, two.clone()),
        ]);
        let mut ids = Ids::new();
        let (out, assigned) = run(&book, second_cid, two, true, &mut ids);
        assert_eq!(out.first_section(), marked(shared));
        assert_eq!(out.blocks()[1], brk(marked(ids.pool[0])));
        assert_eq!(
            assigned,
            vec![SectionAssignment {
                new: ids.pool[0],
                copied_from: None
            }]
        );
    }

    #[test]
    fn second_call_on_its_own_output_assigns_nothing() {
        let (first_cid, second_cid) = (Uuid::new_v4(), Uuid::new_v4());
        let shared = SectionId::new();
        let one = body(marked(shared), vec![prose("a")]);
        let two = body(
            marked(shared),
            vec![prose("b"), brk(SectionMark::Unmarked), prose("c")],
        );
        let book = book(vec![
            chapter(first_cid, one.clone()),
            chapter(second_cid, two.clone()),
        ]);
        let mut ids = Ids::new();
        let (out, first_run) = run(&book, second_cid, two, false, &mut ids);
        assert_eq!(first_run.len(), 2);
        let calls = ids.calls;
        let updated = book_with(&book, second_cid, out.clone());
        let (again, second_run) = run(&updated, second_cid, out.clone(), false, &mut ids);
        assert_eq!(again, out);
        assert!(second_run.is_empty());
        assert_eq!(ids.calls, calls);
    }

    fn book_with(book: &BookDocument, id: Uuid, body: Body) -> BookDocument {
        let chapters = book
            .chapters()
            .map(|c| {
                if c.id() == id {
                    chapter(id, body.clone())
                } else {
                    c.clone()
                }
            })
            .collect();
        BookDocument::from_chapters_keeping_duplicates(chapters)
    }

    #[test]
    fn duplicate_in_another_chapter_is_untouched_when_a_different_chapter_is_assigned() {
        let (first_cid, second_cid) = (Uuid::new_v4(), Uuid::new_v4());
        let shared = SectionId::new();
        let one = body(
            SectionMark::Unmarked,
            vec![prose("a"), brk(SectionMark::Unmarked), prose("b")],
        );
        let other = body(marked(shared), vec![prose("d")]);
        let book = book(vec![
            chapter(first_cid, one.clone()),
            chapter(second_cid, other),
        ]);
        let mut ids = Ids::new();
        let (out, assigned) = run(&book, first_cid, one, false, &mut ids);
        assert_eq!(assigned.len(), 2);
        assert!(assigned.iter().all(|a| a.copied_from.is_none()));
        assert!(out.sections().all(|m| m != marked(shared)));
    }

    #[test]
    fn closure_runs_once_per_assignment_and_ending_is_kept() {
        let cid = Uuid::new_v4();
        let shared = SectionId::new();
        let source = Body::new(
            marked(shared),
            vec![
                prose("a"),
                brk(SectionMark::Unmarked),
                prose("b"),
                brk(marked(shared)),
            ],
            LineEnding::Newline,
        )
        .unwrap();
        let book = book(vec![chapter(cid, source.clone())]);
        let mut ids = Ids::new();
        let (out, assigned) = run(&book, cid, source, false, &mut ids);
        assert_eq!(assigned.len(), 2);
        assert_eq!(ids.calls, assigned.len());
        assert_eq!(out.ending(), LineEnding::Newline);
    }

    #[test]
    fn marker_only_chapter_stays_marker_only() {
        let cid = Uuid::new_v4();
        let id = SectionId::new();
        let only = body(marked(id), vec![]);
        let book = book(vec![chapter(cid, only.clone())]);
        let mut ids = Ids::new();
        let (out, assigned) = run(&book, cid, only.clone(), false, &mut ids);
        assert_eq!(out, only);
        assert!(assigned.is_empty());
    }
}
