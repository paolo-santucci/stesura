//! Moving text to the Darlings and back.
//!
//! A cut takes the passage out of the text and puts it in the archive in one
//! history entry that the next flush writes as one journaled change, so there is
//! no moment, in memory or on disk, when the passage is in neither place. The
//! same holds the other way round for a restore.
//!
//! A Darling leaves no mark in the text (ADR-15). Its origin is the chapter, the
//! section and the words on each side of it, and [`home_of`] finds the place
//! again from them. It answers only when the place is certain; otherwise the
//! author chooses, and nothing is ever put back by a guess.
//!
//! A deleted chapter is a Darling too, for its text to be read. The chapter
//! itself waits in the deletion archive of the book with its identity, title and
//! place, and restoring brings that back.

use super::passages::{identifiers, insert_body};
use super::*;
use crate::document::fragment::with_fresh_identifiers;
use crate::document::model::{Body, ChapterDocument, DarlingId, Inline, SectionId, SectionMark};
use crate::document::{CutDate, Darling, DarlingKind, DarlingOrigin, ItemLists};
use crate::markdown::{parse_body, parse_item_body, serialise_body};
use std::ops::Range;

/// How many scalars of the text on each side of a cut its origin keeps.
const CONTEXT: usize = 40;
/// The shortest text on one side that identifies a place by itself.
const LEAST_CONTEXT: usize = 12;

/// What [`EditingSession::restore_darling`] did.
#[derive(Debug, PartialEq, Eq)]
pub enum DarlingRestore {
    /// The Darling is back in the text, and gone from the archive.
    Restored(HistoryStep),
    /// The place it was cut from cannot be told. Nothing changed; the author
    /// chooses a place and the call is repeated with it.
    NeedsPlace,
}

impl EditingSession {
    /// Cuts the text between two positions into the Darlings, dated `cut`. A
    /// selection across chapters gives one Darling per chapter, each with its own
    /// origin, in one history entry. Memory only.
    ///
    /// A selection without a word in it is [`EditOutcome::Unchanged`].
    ///
    /// # Errors
    /// As [`EditingSession::replace`]; nothing changes on error.
    pub fn cut_to_darlings(
        &mut self,
        start: Position,
        end: Position,
        cut: Option<CutDate>,
    ) -> Result<EditOutcome> {
        let items = self.live.items();
        let mut darlings = items.darlings().to_vec();
        let mut order = items.next_darling_order();
        let known = darlings.len();
        for (index, range) in self.chapter_ranges(start, end)? {
            let chapter = &self.live.chapters()[index];
            if let Some(darling) = passage_darling(chapter, range, order, cut)? {
                darlings.push(darling);
                order = order.saturating_add(1);
            }
        }
        if darlings.len() == known {
            return Ok(EditOutcome::Unchanged);
        }
        let mut live = self.live.clone();
        live.set_items(items.with_darlings(darlings)?);
        let outcome = live.replace(start, end, "")?;
        Ok(self.record_carried_edit(live, end, outcome.caret, outcome.changes))
    }

    /// Puts Darling `id` back in the text, as one history entry.
    ///
    /// Without `place`, a deleted chapter comes back where it was, and a passage
    /// where it was cut from when that place can still be told. With `place`, the
    /// text goes there.
    ///
    /// # Errors
    /// [`SessionError::Rejected`] with [`Error::InvalidLocation`] for an unknown
    /// Darling or place and [`Error::ProtectedContent`] for a place inside content
    /// this build does not edit. [`SessionError::Storage`] when bringing back a
    /// chapter fails; nothing changed then.
    pub fn restore_darling(
        &mut self,
        id: DarlingId,
        place: Option<Position>,
    ) -> std::result::Result<DarlingRestore, SessionError> {
        let items = self.live.items();
        let mut darlings = items.darlings().to_vec();
        let index = darlings
            .iter()
            .position(|darling| darling.id == id)
            .ok_or(SessionError::Rejected(Error::InvalidLocation))?;
        let darling = darlings.remove(index);
        let without = items
            .with_darlings(darlings)
            .map_err(SessionError::Rejected)?;
        let place = match (place, darling.kind, &darling.origin) {
            (Some(place), _, _) => Some(place),
            (None, DarlingKind::Chapter, Some(origin)) => {
                return self.restore_chapter(origin.chapter, without);
            }
            (None, DarlingKind::Passage, Some(origin)) => home_of(&self.live, origin),
            (None, _, None) => None,
        };
        let Some(place) = place else {
            return Ok(DarlingRestore::NeedsPlace);
        };
        self.restore_text(&darling, without, place)
            .map(DarlingRestore::Restored)
            .map_err(SessionError::Rejected)
    }

    /// Inserts the text of `darling` at `place`, `without` being the lists after
    /// it left them.
    fn restore_text(
        &mut self,
        darling: &Darling,
        without: ItemLists,
        place: Position,
    ) -> Result<HistoryStep> {
        let passage = text_body(&darling.body);
        let mut live = self.live.clone();
        let passage = with_fresh_identifiers(&passage, &identifiers(&live))?;
        let (caret, change) = insert_body(&mut live, place, &passage)?;
        live.set_items(without);
        let EditOutcome::Applied { caret, report } =
            self.record_carried_edit(live, place, caret, vec![change])
        else {
            return Err(Error::InvalidStructuralEdit);
        };
        Ok(step_of(caret, report.place(), report))
    }

    /// Brings back a deleted chapter from the archive of the book.
    fn restore_chapter(
        &mut self,
        chapter: Uuid,
        without: ItemLists,
    ) -> std::result::Result<DarlingRestore, SessionError> {
        // The chapter first: an interruption between the two writes then leaves the
        // text twice, never only in an archive the author cannot see.
        let steps = vec![
            CompositeStep::Structure(StructuralRequest::Restore { chapter }),
            CompositeStep::Items(without),
        ];
        match self.run_composite(steps) {
            Ok(Some(step)) => Ok(DarlingRestore::Restored(step)),
            // The archive is gone or does not fit the book any more: the text is
            // still here, so the author can put it where it belongs.
            Ok(None) | Err(SessionError::Rejected(_)) => Ok(DarlingRestore::NeedsPlace),
            Err(failure) => Err(failure),
        }
    }

    /// Deletes a chapter and keeps its text in the Darlings, dated `cut`, as one
    /// history entry. A chapter without a word in it is deleted alone.
    ///
    /// The notes of the chapter stay in the book and come back with it.
    ///
    /// # Errors
    /// As [`EditingSession::execute`] for a deletion.
    pub fn delete_to_darlings(
        &mut self,
        chapter: Uuid,
        cut: Option<CutDate>,
    ) -> std::result::Result<Option<HistoryStep>, SessionError> {
        let document = self
            .live
            .chapters()
            .iter()
            .find(|candidate| candidate.id() == chapter)
            .ok_or(SessionError::Rejected(Error::InvalidLocation))?;
        let request = StructuralRequest::Delete { chapter };
        let items = self.live.items();
        let Some(darling) = chapter_darling(document, items, cut) else {
            return self.execute(request);
        };
        let mut darlings = items.darlings().to_vec();
        darlings.push(darling);
        let with = items
            .with_darlings(darlings)
            .map_err(SessionError::Rejected)?;
        self.run_composite(vec![
            CompositeStep::Items(with),
            CompositeStep::Structure(request),
        ])
    }
}

/// The Darling that keeps the text of `range` in `chapter`, dated `cut`; `None` for
/// a passage without a word in it.
///
/// # Errors
/// [`Error::InvalidLocation`] for a range past the text, and
/// [`Error::ProtectedContent`] for one with content this build does not edit.
pub(super) fn passage_darling(
    chapter: &ChapterDocument,
    range: Range<usize>,
    order: i64,
    cut: Option<CutDate>,
) -> Result<Option<Darling>> {
    let fragment = chapter.fragment(range.clone())?;
    if !holds_text(&fragment) {
        return Ok(None);
    }
    let text: Vec<char> = chapter.body().visible_text().chars().collect();
    Ok(Some(Darling {
        id: DarlingId::new(),
        kind: DarlingKind::Passage,
        cut,
        origin: Some(DarlingOrigin {
            chapter: chapter.id(),
            title: chapter.title().map(str::to_owned),
            section: section_at(chapter, range.start),
            before: words_before(&text[..range.start]),
            after: words_after(&text[range.end..]),
        }),
        order,
        body: item_body(&fragment),
    }))
}

/// The Darling that keeps the text of a chapter leaving the book, dated `cut` and
/// put after those of `items`; `None` for a chapter without a word in it.
pub(super) fn chapter_darling(
    chapter: &ChapterDocument,
    items: &ItemLists,
    cut: Option<CutDate>,
) -> Option<Darling> {
    holds_text(chapter.body()).then(|| Darling {
        id: DarlingId::new(),
        kind: DarlingKind::Chapter,
        cut,
        origin: Some(DarlingOrigin {
            chapter: chapter.id(),
            title: chapter.title().map(str::to_owned),
            section: None,
            before: String::new(),
            after: String::new(),
        }),
        order: items.next_darling_order(),
        body: item_body(chapter.body()),
    })
}

/// Whether the text has anything worth keeping: more than white space and marks
/// without words, such as scene breaks and placeholders. A footnote has its own words.
fn holds_text(body: &Body) -> bool {
    let has_words =
        |inline: &Inline| matches!(inline, Inline::Footnote(words) if !words.is_empty());
    let mut atoms = body.atomic_inlines().into_iter();
    if atoms.any(|(_, inline)| has_words(inline)) {
        return true;
    }
    body.visible_text()
        .chars()
        .any(|c| !c.is_whitespace() && c != '\u{FFFC}')
}

/// A passage of the text as the body of an item file, where identifiers of the
/// text are kept as source and not typed (MR-07).
fn item_body(passage: &Body) -> Body {
    parse_item_body(&serialise_body(passage))
}

/// The body of an item as text again: its identifiers are typed once more.
fn text_body(item: &Body) -> Body {
    parse_body(&serialise_body(item))
}

/// The last words before a cut, up to the nearest atomic mark.
fn words_before(text: &[char]) -> String {
    let near = &text[text.len().saturating_sub(CONTEXT)..];
    let from = near
        .iter()
        .rposition(|&c| c == '\u{FFFC}')
        .map_or(0, |mark| mark + 1);
    near[from..].iter().collect()
}

/// The first words after a cut, up to the nearest atomic mark.
fn words_after(text: &[char]) -> String {
    text.iter()
        .take(CONTEXT)
        .take_while(|&&c| c != '\u{FFFC}')
        .collect()
}

/// The marked section that holds `offset`, if it has an identity.
fn section_at(chapter: &ChapterDocument, offset: usize) -> Option<SectionId> {
    chapter
        .section_starts()
        .into_iter()
        .take_while(|(start, _)| *start <= offset)
        .last()
        .and_then(|(_, mark)| match mark {
            SectionMark::Marked(id) => Some(id),
            SectionMark::Unmarked => None,
        })
}

/// The place a passage with `origin` was cut from, when it is certain.
///
/// In the chapter it came from, in this order: the one place where the words
/// before and after it still meet (or the one of them in its section), the one
/// place after the words before it, the one place before the words after it. In
/// another chapter, where a merge or a split may have taken them, only the words
/// on both sides count, and only when the whole book has them once.
fn home_of(live: &Manuscript, origin: &DarlingOrigin) -> Option<Position> {
    let chapters = live.chapters();
    let before: Vec<char> = origin.before.chars().collect();
    let after: Vec<char> = origin.after.chars().collect();
    if let Some(chapter) = chapters.iter().find(|c| c.id() == origin.chapter) {
        let text: Vec<char> = chapter.body().visible_text().chars().collect();
        let at = |offset| Position {
            chapter: chapter.id(),
            offset,
        };
        let meeting = meetings(&text, &before, &after);
        let in_section: Vec<usize> = meeting
            .iter()
            .copied()
            .filter(|&offset| section_at(chapter, offset) == origin.section)
            .collect();
        if let Some(offset) = only(&meeting).or(only(&in_section)) {
            return Some(at(offset));
        }
        if !meeting.is_empty() {
            return None;
        }
        let one_side = |words: &[char], end: bool| {
            if words.len() < LEAST_CONTEXT {
                return None;
            }
            let shift = if end { words.len() } else { 0 };
            only(&occurrences(&text, words)).map(|found| found + shift)
        };
        return one_side(&before, true)
            .or_else(|| one_side(&after, false))
            .map(at);
    }
    if before.len() + after.len() < LEAST_CONTEXT || before.is_empty() || after.is_empty() {
        return None;
    }
    let mut found = Vec::new();
    for chapter in chapters {
        let text: Vec<char> = chapter.body().visible_text().chars().collect();
        found.extend(
            meetings(&text, &before, &after)
                .into_iter()
                .map(|offset| Position {
                    chapter: chapter.id(),
                    offset,
                }),
        );
    }
    only(&found)
}

/// The only element of a list, or `None` when there is none or more than one.
fn only<T: Copy>(list: &[T]) -> Option<T> {
    match list {
        [one] => Some(*one),
        _ => None,
    }
}

/// The offsets where `before` ends and `after` starts. An empty side means that
/// the passage was at an edge there: the edge of the text or an atomic mark.
fn meetings(text: &[char], before: &[char], after: &[char]) -> Vec<usize> {
    (0..=text.len())
        .filter(|&offset| {
            let (left, right) = text.split_at(offset);
            let starts = if before.is_empty() {
                matches!(left.last(), None | Some('\u{FFFC}'))
            } else {
                left.ends_with(before)
            };
            let ends = if after.is_empty() {
                matches!(right.first(), None | Some('\u{FFFC}'))
            } else {
                right.starts_with(after)
            };
            starts && ends
        })
        .collect()
}

/// The offsets where `words` starts in `text`.
fn occurrences(text: &[char], words: &[char]) -> Vec<usize> {
    text.windows(words.len())
        .enumerate()
        .filter(|(_, window)| *window == words)
        .map(|(offset, _)| offset)
        .collect()
}
