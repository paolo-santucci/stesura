//! Formatted passages between the text and the clipboard.
//!
//! The system clipboard carries plain text, where a placeholder has no place. A
//! [`Passage`] is what Stesura remembers beside it, so text that is
//! moved by cut and paste keeps its placeholders and its formatting (NOT-02).

use super::*;
use crate::document::fragment::{collect_identifiers, with_fresh_identifiers};
use crate::document::model::{Body, LineEnding, SectionMark};
use crate::document::plain_text::{plain_text, Reminders};
use crate::manuscript::ChapterChange;
use crate::markdown::demote::InTextId;
use std::ops::Range;

/// A passage taken from the text with its formatting.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Passage {
    body: Body,
}

/// Where what is pasted goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PastePlace {
    /// Among the characters of the line.
    Inline,
    /// As lines of its own, after the line that ends at the place.
    Below,
    /// As lines of its own, before the line that starts at the place.
    Above,
}

/// How something is pasted: where, and how many times.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pasting {
    pub place: PastePlace,
    pub times: usize,
}

impl Pasting {
    /// Once, among the characters of the line, as every editor pastes.
    pub const PLAIN: Self = Self {
        place: PastePlace::Inline,
        times: 1,
    };

    /// `text` as it has to be inserted for this.
    #[must_use]
    pub fn of_text(self, text: &str) -> String {
        match self.place {
            PastePlace::Inline => text.repeat(self.times),
            PastePlace::Below => format!("\n{text}").repeat(self.times),
            PastePlace::Above => format!("{text}\n").repeat(self.times),
        }
    }
}

impl Passage {
    /// The passage that is the whole of `body`.
    pub(super) fn of_body(body: Body) -> Self {
        Self { body }
    }

    /// The text for the system clipboard, where other programs read it: a scene
    /// break is three asterisks and a placeholder leaves nothing behind.
    #[must_use]
    pub fn text(&self) -> String {
        plain_text(&self.body, Reminders::LeftOut)
    }
}

impl EditingSession {
    /// The passage between two positions, with its formatting. A selection across
    /// chapters gives one passage; its chapter boundaries become paragraph ones.
    ///
    /// # Errors
    /// [`Error::InvalidLocation`] for a position the book does not have, and
    /// [`Error::ProtectedContent`] when the selection touches content this build
    /// does not edit.
    pub fn passage(&self, start: Position, end: Position) -> Result<Passage> {
        let mut blocks = Vec::new();
        for (index, range) in self.chapter_ranges(start, end)? {
            let fragment = self.live.chapters()[index].fragment(range)?;
            blocks.extend_from_slice(fragment.blocks());
        }
        // Positions inside one another's chapters may repeat no identifier: they
        // are unique in the book the passage comes from.
        let body = Body::new(SectionMark::Unmarked, blocks, LineEnding::None)?;
        Ok(Passage { body })
    }

    /// Replaces the text between two positions with `passage`, as one closed
    /// history entry; the caret follows it. Memory only.
    ///
    /// `moved` tells that the passage was cut and not copied: it then keeps the
    /// identity of its placeholders, unless the book holds them again (after an
    /// Undo of the cut, or a second paste). A copy always gets new ones.
    ///
    /// # Errors
    /// As [`EditingSession::replace`]; nothing changes on error.
    pub fn insert_passage(
        &mut self,
        start: Position,
        end: Position,
        passage: &Passage,
        moved: bool,
    ) -> Result<EditOutcome> {
        self.paste_passage(start, end, passage, moved, Pasting::PLAIN)
    }

    /// [`EditingSession::insert_passage`] in the way of `pasting`: more than once, or as
    /// lines of its own. The whole is one history entry.
    ///
    /// # Errors
    /// As [`EditingSession::replace`]; nothing changes on error.
    pub fn paste_passage(
        &mut self,
        start: Position,
        end: Position,
        passage: &Passage,
        moved: bool,
        pasting: Pasting,
    ) -> Result<EditOutcome> {
        let mut live = self.live.clone();
        let mut changes = live.replace(start, end, "")?.changes;
        let mut caret = start;
        // Each copy goes after the one before; only the first can be a move.
        for copy in 0..pasting.times {
            if pasting.place == PastePlace::Below {
                let broken = live.replace(caret, caret, "\n")?;
                changes.extend(broken.changes);
                caret = broken.caret;
            }
            let mut taken = identifiers(&live);
            if !moved || copy > 0 {
                collect_identifiers(&passage.body, &mut taken);
            }
            let body = with_fresh_identifiers(&passage.body, &taken)?;
            if pasting.place == PastePlace::Above {
                // The line break first, so that the first block has a line to become.
                changes.extend(live.replace(caret, caret, "\n")?.changes);
            }
            let (after, change) = insert_body(&mut live, caret, &body)?;
            changes.push(change);
            caret = after;
            if pasting.place == PastePlace::Above {
                caret.offset += 1;
            }
        }
        Ok(self.record_passage_edit(live, start, caret, changes))
    }

    /// The part of each chapter between two positions, as (index, range).
    ///
    /// # Errors
    /// [`Error::InvalidLocation`]: an unknown chapter, an offset past the end or
    /// a reversed selection.
    pub(super) fn chapter_ranges(
        &self,
        start: Position,
        end: Position,
    ) -> Result<Vec<(usize, Range<usize>)>> {
        let chapters = self.live.chapters();
        let index_of = |at: Position| {
            chapters
                .iter()
                .position(|chapter| chapter.id() == at.chapter)
                .ok_or(Error::InvalidLocation)
        };
        let (first, last) = (index_of(start)?, index_of(end)?);
        if (first, start.offset) > (last, end.offset) {
            return Err(Error::InvalidLocation);
        }
        Ok((first..=last)
            .map(|index| {
                let len = chapters[index].body().offsets().len();
                let from = if index == first { start.offset } else { 0 };
                let to = if index == last { end.offset } else { len };
                (index, from..to)
            })
            .collect())
    }

    /// Makes `live` the text of the session and records the change from the
    /// current text as one closed entry.
    pub(super) fn record_passage_edit(
        &mut self,
        live: Manuscript,
        caret_before: Position,
        caret: Position,
        changes: Vec<ChapterChange>,
    ) -> EditOutcome {
        let report = ChangeReport {
            chapters: changes.clone(),
            structure_changed: false,
        };
        self.identify
            .extend(changes.iter().map(|change| change.chapter));
        let before = std::mem::replace(&mut self.live, live.clone());
        let at = self.clock.now().saturating_duration_since(self.origin);
        let step = vec![Step::Text {
            before,
            after: live,
        }];
        self.history
            .record_group(step, caret_before, caret, changes, at);
        self.deletion_run = None;
        self.mark_dirty();
        EditOutcome::Applied { caret, report }
    }
}

/// Every identifier the text of the book holds.
pub(super) fn identifiers(live: &Manuscript) -> HashSet<InTextId> {
    let mut ids = HashSet::new();
    for chapter in live.chapters() {
        collect_identifiers(chapter.body(), &mut ids);
    }
    ids
}

/// Inserts `body` in `live` at `at` and returns the caret after it with the
/// change it made.
///
/// # Errors
/// [`Error::InvalidLocation`] for an unknown chapter, and those of the insertion.
pub(super) fn insert_body(
    live: &mut Manuscript,
    at: Position,
    body: &Body,
) -> Result<(Position, ChapterChange)> {
    let chapter = live
        .chapters()
        .iter()
        .find(|chapter| chapter.id() == at.chapter)
        .cloned()
        .ok_or(Error::InvalidLocation)?;
    let (edited, grown) = chapter.with_fragment_at(at.offset, body)?;
    live.replace_shared(&chapter, &Arc::new(edited));
    let caret = Position {
        chapter: at.chapter,
        offset: at.offset + grown,
    };
    let change = ChapterChange {
        chapter: at.chapter,
        old: at.offset..at.offset,
        new_len: grown,
    };
    Ok((caret, change))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editing_session::{BlockLook, FormatRequest};
    use crate::manuscript::BlockKind;
    use crate::storage::Library;

    fn session(text: &str) -> (tempfile::TempDir, EditingSession, Uuid) {
        let root = tempfile::tempdir().unwrap();
        let library = Library::open(root.path()).unwrap();
        let mut book = library.create("Book", "it-IT").unwrap();
        let chapter = book.manifest.chapters[0].id;
        library.save_chapter(&mut book, chapter, text).unwrap();
        let session = EditingSession::open(library, book.manifest.book.id).unwrap();
        (root, session, chapter)
    }

    fn text(session: &EditingSession) -> String {
        session.manuscript().project().text
    }

    #[test]
    fn lines_pasted_more_than_once_are_one_step_of_undo() {
        let (_root, mut session, chapter) = session("uno\ndue");
        let before = text(&session);
        let at = |offset| Position { chapter, offset };
        let line = session.passage(at(0), at(3)).unwrap();
        for (place, offset, pasted) in [
            (PastePlace::Below, 3, "uno\nuno\nuno\ndue"),
            (PastePlace::Above, 4, "uno\nuno\nuno\ndue"),
            (PastePlace::Inline, 3, "unounouno\ndue"),
        ] {
            let pasting = Pasting { place, times: 2 };
            let outcome = session
                .paste_passage(at(offset), at(offset), &line, false, pasting)
                .unwrap();
            assert!(matches!(outcome, EditOutcome::Applied { .. }));
            assert_eq!(text(&session), pasted);
            session.undo().unwrap();
            assert_eq!(text(&session), before);
        }
    }

    #[test]
    fn a_line_of_a_box_stays_one_where_it_is_pasted() {
        let (_root, mut session, chapter) = session("uno\nHP\ndue");
        let at = |offset| Position { chapter, offset };
        let look = BlockLook::Litrpg;
        let (start, end) = (at(4), at(6));
        let box_line = FormatRequest::SetLook { start, end, look };
        let _ = session.format(box_line).unwrap();
        let line = session.passage(start, end).unwrap();
        let is_box = |session: &EditingSession| -> Vec<bool> {
            let layout = session.manuscript().chapter_layout(chapter).unwrap();
            let blocks = layout.blocks.iter();
            blocks
                .map(|block| matches!(block.kind, BlockKind::BoxLine { .. }))
                .collect()
        };
        let below = |offset| (at(offset), PastePlace::Below);
        let above = |offset| (at(offset), PastePlace::Above);
        for ((place_at, place), expected) in [
            (below(10), [false, true, false, true]),
            (above(0), [true, false, true, false]),
        ] {
            let pasting = Pasting { place, times: 1 };
            let _ = session
                .paste_passage(place_at, place_at, &line, false, pasting)
                .unwrap();
            assert_eq!(is_box(&session), expected);
            session.undo().unwrap();
        }
    }

    #[test]
    fn plain_text_is_laid_out_the_same_way() {
        let lines = |place| Pasting { place, times: 2 }.of_text("a");
        assert_eq!(lines(PastePlace::Inline), "aa");
        assert_eq!(lines(PastePlace::Below), "\na\na");
        assert_eq!(lines(PastePlace::Above), "a\na\n");
        assert_eq!(Pasting::PLAIN.of_text("a"), "a");
    }
}
