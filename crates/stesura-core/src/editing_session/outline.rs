//! Editing the outline of a book through the session (OUT-01 to OUT-05).
//!
//! The outline is the manuscript seen from above, so each edit here is an edit
//! of the text, the notes or the chapter list, and one step of the one history.
//! A section moves in memory, like any edit of the text. A section that becomes a
//! chapter, and a chapter that becomes a section, change the chapter list and
//! are composites, which either complete or leave the book as it was.

use super::notes::Difference;
use super::structure::joined_notes;
use super::*;
use crate::document::model::{
    Block, Body, ChapterDocument, Inline, LineEnding, NoteId, Paragraph, ParagraphStyle, SectionId,
    SectionMark,
};
use crate::document::section_blocks::SectionBlocks;
use crate::document::{ItemLists, LooseKind, Note, NoteRole, NoteTarget, SectionNote};
use crate::manuscript::SectionPlace;
use crate::markdown::parse_item_body;
use crate::page_kind::ChapterKind;

/// Whose sketch an edit writes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SketchOf {
    Chapter(Uuid),
    Section(SectionPlace),
    /// A loose card, a section or a chapter.
    Loose(Uuid),
}

impl EditingSession {
    /// Sets the sketch of a chapter or of a section to `text`. Typing in a sketch
    /// groups in the history like typing in a note. Memory only.
    ///
    /// An unmarked section gets its identity here, because the sketch is stored
    /// under it. An emptied sketch is removed, except that of a blank section
    /// that is its whole chapter: only the record says that the author made it.
    ///
    /// Returns `false` when the sketch had that text already.
    ///
    /// # Errors
    /// [`Error::InvalidLocation`] for an unknown chapter or section, and those of
    /// [`EditingSession::write_note`]. Nothing changes on error.
    pub fn write_sketch(&mut self, of: SketchOf, text: &str) -> Result<bool> {
        match of {
            SketchOf::Chapter(chapter) => {
                self.chapter_at(chapter)?;
                self.write_chapter_sketch(chapter, text)
            }
            SketchOf::Section(place) => {
                let (id, live) = self.with_identity(place)?;
                let blocks = self.chapter_at(place.chapter)?.section_blocks();
                let is_written = blocks.get(place.index).is_some_and(|own| !own.is_blank());
                let is_whole_chapter = matches!(blocks.as_slice(), [only] if only.is_blank());
                let sketched = (id, live, is_written, is_whole_chapter);
                let is_changed = self.write_section_sketch(sketched, text)?;
                if is_changed {
                    self.identify.insert(place.chapter);
                }
                Ok(is_changed)
            }
            SketchOf::Loose(id) => {
                let mut loose = self.live.items().loose().iter();
                let card = loose
                    .find(|card| card.id == id)
                    .ok_or(Error::InvalidLocation)?;
                if card.kind != LooseKind::Section {
                    return self.write_chapter_sketch(id, text);
                }
                let is_written = card.body.offsets().len() > 0;
                let id = SectionId::from_uuid(id);
                self.write_section_sketch((id, self.live.clone(), is_written, false), text)
            }
        }
    }

    fn write_chapter_sketch(&mut self, chapter: Uuid, text: &str) -> Result<bool> {
        let subject = NoteSubject {
            target: NoteTarget::Chapter(chapter),
            role: NoteRole::Outline,
        };
        let id = self.live.outline_note(chapter).map(|note| note.id);
        let outcome = self.write_note(NoteSlot { subject, id }, text)?;
        Ok(outcome != NoteOutcome::Unchanged)
    }

    /// Writes the sketch of a section, given with the text in which it has its
    /// identity, whether it has prose and whether it is a blank whole chapter.
    fn write_section_sketch(
        &mut self,
        (id, mut live, is_written, is_whole_chapter): (SectionId, Manuscript, bool, bool),
        text: &str,
    ) -> Result<bool> {
        let items = live.items().clone();
        let mut sections = items.sections().to_vec();
        let index = sections.iter().position(|section| section.id == id);
        let index = index.unwrap_or_else(|| {
            sections.push(SectionNote {
                id,
                card: parse_item_body(""),
                // A sketch stands on the page to write from, so one made for a
                // section that is written already starts closed there.
                dismissed: is_written,
            });
            sections.len() - 1
        });
        let written = sections[index].card.visible_text();
        let Some(difference) = Difference::between(&written, text) else {
            return Ok(false);
        };
        sections[index].card = difference.applied(&sections[index].card)?;
        if text.is_empty() && !is_whole_chapter {
            sections.remove(index);
        }
        live.set_items(items.with_sections(sections)?);
        self.record_note_text(live, sketch_subject(id), id.uuid(), &difference);
        Ok(true)
    }

    /// Closes the sketch that is shown beside the text of a section. The sketch
    /// itself stays, wherever the outline shows it. One step of its own, so Undo
    /// shows it again. Memory only.
    ///
    /// # Errors
    /// [`Error::InvalidLocation`] when section `id` has no sketch.
    pub fn dismiss_sketch(&mut self, id: SectionId) -> Result<()> {
        let mut sections = self.live.items().sections().to_vec();
        let record = sections.iter_mut().find(|section| section.id == id);
        let record = record.ok_or(Error::InvalidLocation)?;
        if record.dismissed {
            return Ok(());
        }
        record.dismissed = true;
        let mut live = self.live.clone();
        live.set_items(live.items().with_sections(sections)?);
        let caret = self.live.section_start(id).unwrap_or(Position {
            chapter: self.live.chapters()[0].id(),
            offset: 0,
        });
        // Nothing of the text is redrawn, so the outcome says nothing more.
        let _ = self.record_passage_edit(live, caret, caret, Vec::new());
        Ok(())
    }

    /// Puts a new blank section at `place`, before the section now there or, one
    /// past the last, at the end of the chapter. Returns where it is: a blank
    /// chapter that is not divided yet becomes the section itself. Memory only.
    ///
    /// # Errors
    /// [`Error::InvalidLocation`] for an unknown chapter or an index past the end,
    /// [`Error::InvalidStructuralEdit`] for a page that does not tell the story.
    pub fn insert_section(&mut self, place: SectionPlace) -> Result<(SectionPlace, EditOutcome)> {
        let chapter = Arc::clone(self.chapter_at(place.chapter)?);
        if !chapter.kind().tells_story() {
            return Err(Error::InvalidStructuralEdit);
        }
        let mut sections = chapter.section_blocks();
        if place.index > sections.len() {
            return Err(Error::InvalidLocation);
        }
        require_scene(&chapter, place.index)?;
        let caret_before = Position {
            chapter: place.chapter,
            offset: 0,
        };
        if is_undivided_blank(&self.live, chapter.kind(), &sections) {
            let place = SectionPlace { index: 0, ..place };
            let (id, mut live) = self.with_identity(place)?;
            let mut records = live.items().sections().to_vec();
            records.push(SectionNote {
                id,
                card: parse_item_body(""),
                dismissed: false,
            });
            live.set_items(live.items().with_sections(records)?);
            self.identify.insert(place.chapter);
            let outcome = self.record_passage_edit(live, caret_before, caret_before, Vec::new());
            return Ok((place, outcome));
        }
        let id = SectionId::new();
        sections.insert(place.index, SectionBlocks::blank(SectionMark::Marked(id))?);
        let mut live = self.live.clone();
        let change = replace_sections(&mut live, &chapter, sections)?;
        let caret = live.section_start(id).ok_or(Error::InvalidLocation)?;
        let outcome = self.record_passage_edit(live, caret_before, caret, vec![change]);
        Ok((place, outcome))
    }

    /// Moves the section at `from`, with its text, its identity and so its sketch,
    /// to `to`, whose index is counted without the moved section. Memory only.
    ///
    /// The chapter it leaves keeps at least a blank section. A blank chapter that
    /// is not divided takes the section as its text.
    ///
    /// # Errors
    /// [`Error::InvalidLocation`] for an unknown chapter, section or destination,
    /// [`Error::InvalidStructuralEdit`] for another page that does not tell the
    /// story, such as a dedication.
    pub fn move_section(&mut self, from: SectionPlace, to: SectionPlace) -> Result<EditOutcome> {
        let caret_before = self.start_of(from)?;
        let Some((live, changes)) = section_moved(&self.live, from, to)? else {
            return Ok(EditOutcome::Unchanged);
        };
        let caret =
            start_in(&live, to).or_else(|_| start_in(&live, SectionPlace { index: 0, ..to }))?;
        Ok(self.record_carried_edit(live, caret_before, caret, changes))
    }

    /// Makes the section at `place` the start of a new untitled chapter right
    /// after its own, which takes along the sections that follow. The sketch of
    /// the section becomes the sketch of the chapter.
    ///
    /// # Errors
    /// [`SessionError::Rejected`] with [`Error::InvalidLocation`] for an unknown
    /// place and [`Error::InvalidStructuralEdit`] for the first section, which
    /// starts a chapter already. Otherwise as [`EditingSession::run_composite`].
    pub fn section_to_chapter(
        &mut self,
        place: SectionPlace,
    ) -> std::result::Result<Option<HistoryStep>, SessionError> {
        let before = self.start_of(place).map_err(SessionError::Rejected)?;
        if place.index == 0 || self.live.is_screenplay() {
            return Err(SessionError::Rejected(Error::InvalidStructuralEdit));
        }
        self.close_group();
        self.barrier()?;
        let chapter = self
            .chapter_at(place.chapter)
            .map_err(SessionError::Rejected)?;
        let start = chapter.section_starts()[place.index];
        let mark = start.mark;
        // The cut falls at the break, which the split takes away with it.
        let mut steps = vec![CompositeStep::Structure(StructuralRequest::Split {
            chapter: place.chapter,
            offset: start.opens,
        })];
        if let SectionMark::Marked(id) = mark {
            if self.live.items().section(id).is_some() {
                steps.push(CompositeStep::SketchToChapter(id));
            }
        }
        self.run_steps(&steps, |after| {
            let chapters = after.chapters();
            let index = chapters.iter().position(|c| c.id() == place.chapter);
            let opened = index.and_then(|index| chapters.get(index + 1));
            let after = opened.map_or(before, |chapter| Position {
                chapter: chapter.id(),
                offset: 0,
            });
            (before, after)
        })
    }

    /// Makes the section at `place` alone a new untitled chapter right after
    /// chapter `above`; the sections around it stay in their chapter. The sketch of
    /// the section becomes the sketch of the chapter.
    ///
    /// # Errors
    /// [`SessionError::Rejected`] with [`Error::InvalidLocation`] for an unknown
    /// place or chapter and [`Error::InvalidStructuralEdit`] when the section would
    /// leave no text above it to be a chapter of its own: the only section of
    /// `above`, or a blank `above`. Otherwise as
    /// [`EditingSession::run_composite`].
    pub fn section_to_own_chapter(
        &mut self,
        place: SectionPlace,
        above: Uuid,
    ) -> std::result::Result<Option<HistoryStep>, SessionError> {
        let before = self.start_of(place).map_err(SessionError::Rejected)?;
        self.close_group();
        self.barrier()?;
        let steps = self
            .own_chapter_steps(place, above)
            .map_err(SessionError::Rejected)?;
        self.run_steps(&steps, |after| {
            let chapters = after.chapters();
            let index = chapters.iter().position(|c| c.id() == above);
            let opened = index.and_then(|index| chapters.get(index + 1));
            let after = opened.map_or(before, |chapter| Position {
                chapter: chapter.id(),
                offset: 0,
            });
            (before, after)
        })
    }

    /// The steps of [`EditingSession::section_to_own_chapter`]: the section goes
    /// to the end of `above`, which is then split before it.
    fn own_chapter_steps(&self, from: SectionPlace, above: Uuid) -> Result<Vec<CompositeStep>> {
        if self.live.is_screenplay() {
            return Err(Error::InvalidStructuralEdit);
        }
        let count = self.chapter_at(above)?.section_starts().len();
        let last = if above == from.chapter {
            count - 1
        } else {
            count
        };
        let to = SectionPlace {
            chapter: above,
            index: last,
        };
        let moved = section_moved(&self.live, from, to)?;
        let mut steps = Vec::new();
        if moved.is_some() {
            steps.push(CompositeStep::MoveSection { from, to });
        }
        let live = moved.map_or_else(|| self.live.clone(), |(live, _)| live);
        let mut chapters = live.chapters().iter();
        let chapter = chapters
            .find(|chapter| chapter.id() == above)
            .ok_or(Error::InvalidLocation)?;
        let starts = chapter.section_starts();
        let [_, .., start] = starts.as_slice() else {
            return Err(Error::InvalidStructuralEdit);
        };
        steps.push(CompositeStep::Structure(StructuralRequest::Split {
            chapter: above,
            offset: start.opens,
        }));
        if let SectionMark::Marked(id) = start.mark {
            if live.items().section(id).is_some() {
                steps.push(CompositeStep::SketchToChapter(id));
            }
        }
        Ok(steps)
    }

    /// Makes `chapter` the last section, or sections, of chapter `into`. A prologue
    /// or an epilogue becomes a plain part of the text like any other. Its title
    /// and its sketch become the sketch of its first section, and its other notes
    /// go to `into`, so nothing the author wrote is lost.
    ///
    /// # Errors
    /// [`SessionError::Rejected`] with [`Error::InvalidLocation`] for an unknown
    /// chapter and [`Error::InvalidStructuralEdit`] when the two are one or when
    /// one of them does not tell the story.
    /// Otherwise as [`EditingSession::run_composite`].
    pub fn chapter_to_section(
        &mut self,
        chapter: Uuid,
        into: Uuid,
    ) -> std::result::Result<Option<HistoryStep>, SessionError> {
        let page = self.chapter_at(chapter).map_err(SessionError::Rejected)?;
        let target = self.chapter_at(into).map_err(SessionError::Rejected)?;
        if chapter == into || !page.kind().tells_story() || !target.kind().tells_story() {
            return Err(SessionError::Rejected(Error::InvalidStructuralEdit));
        }
        self.close_group();
        self.barrier()?;
        let (steps, first) = self
            .section_steps(chapter, into)
            .map_err(SessionError::Rejected)?;
        let before = Position { chapter, offset: 0 };
        self.run_steps(&steps, |after| {
            let after = after.section_start(first).unwrap_or(Position {
                chapter: into,
                offset: 0,
            });
            (before, after)
        })
    }

    /// The steps of [`EditingSession::chapter_to_section`] and the identity of
    /// the section the chapter starts with.
    fn section_steps(&self, chapter: Uuid, into: Uuid) -> Result<(Vec<CompositeStep>, SectionId)> {
        let place = SectionPlace { chapter, index: 0 };
        let (first, marked) = self.with_identity(place)?;
        let document = marked
            .chapters()
            .iter()
            .find(|candidate| candidate.id() == chapter)
            .ok_or(Error::InvalidLocation)?;
        let items = sketch_to_section(&self.live, document, first)?;
        let items = joined_notes(&items, into, chapter)?.unwrap_or(items);
        let mut steps = vec![
            CompositeStep::Items(items),
            CompositeStep::Marks(Arc::clone(document)),
        ];
        if document.title().is_some() {
            steps.push(CompositeStep::Structure(StructuralRequest::Rename {
                chapter,
                title: None,
            }));
        }
        if document.kind() != ChapterKind::Chapter {
            steps.push(CompositeStep::Structure(StructuralRequest::SetKind {
                chapter,
                kind: ChapterKind::Chapter,
            }));
        }
        let index = |id| {
            let mut chapters = self.live.chapters().iter();
            chapters.position(|candidate| candidate.id() == id)
        };
        let (own, target) = (index(chapter), index(into));
        let (Some(own), Some(target)) = (own, target) else {
            return Err(Error::InvalidLocation);
        };
        if own != target + 1 {
            // Without the chapter, those after it are one place nearer the start.
            let destination = if own < target { target } else { target + 1 };
            steps.push(CompositeStep::Structure(StructuralRequest::Reorder {
                chapter,
                destination,
            }));
        }
        steps.push(CompositeStep::Structure(StructuralRequest::Merge {
            retained: into,
            removed: chapter,
        }));
        Ok((steps, first))
    }

    fn chapter_at(&self, id: Uuid) -> Result<&Arc<ChapterDocument>> {
        let mut chapters = self.live.chapters().iter();
        chapters
            .find(|chapter| chapter.id() == id)
            .ok_or(Error::InvalidLocation)
    }

    fn start_of(&self, place: SectionPlace) -> Result<Position> {
        start_in(&self.live, place)
    }

    /// The identity of the section at `place` and the text in which it has it:
    /// the live text, or a copy with a fresh mark when it had none.
    fn with_identity(&self, place: SectionPlace) -> Result<(SectionId, Manuscript)> {
        let chapter = self.chapter_at(place.chapter)?;
        let mut live = self.live.clone();
        let mut sections = chapter.section_blocks();
        let section = sections
            .get_mut(place.index)
            .ok_or(Error::InvalidLocation)?;
        if let SectionMark::Marked(id) = section.mark {
            return Ok((id, live));
        }
        let id = SectionId::new();
        section.mark = SectionMark::Marked(id);
        replace_sections(&mut live, chapter, sections)?;
        Ok((id, live))
    }
}

/// Whether `sections` are those of a blank chapter the author has not divided:
/// one empty section without a record. A screenplay is never one: what is before its
/// first scene becomes no scene.
pub(super) fn is_undivided_blank(
    live: &Manuscript,
    kind: ChapterKind,
    sections: &[SectionBlocks],
) -> bool {
    let [only] = sections else {
        return false;
    };
    if kind == ChapterKind::Screenplay {
        return false;
    }
    let recorded = match only.mark {
        SectionMark::Marked(id) => live.items().section(id).is_some(),
        SectionMark::Unmarked => false,
    };
    only.is_blank() && !recorded
}

/// The text after the section at `from` went to `to`, as in
/// [`EditingSession::move_section`], and the chapters that changed. `None` when
/// the section is there already.
///
/// # Errors
/// Those of [`EditingSession::move_section`].
pub(super) fn section_moved(
    live: &Manuscript,
    from: SectionPlace,
    to: SectionPlace,
) -> Result<Option<(Manuscript, Vec<ChapterChange>)>> {
    let chapter = |id| {
        let mut chapters = live.chapters().iter();
        let found = chapters.find(|chapter| chapter.id() == id);
        found.cloned().ok_or(Error::InvalidLocation)
    };
    let (source, target) = (chapter(from.chapter)?, chapter(to.chapter)?);
    require_scene(&source, from.index)?;
    require_scene(&target, to.index)?;
    let mut left = source.section_blocks();
    if from.index >= left.len() {
        return Err(Error::InvalidLocation);
    }
    let moved = left.remove(from.index);
    let mut after = live.clone();
    if source.id() == target.id() {
        if to.index > left.len() {
            return Err(Error::InvalidLocation);
        }
        left.insert(to.index, moved);
        if left == source.section_blocks() {
            return Ok(None);
        }
        let change = replace_sections(&mut after, &source, left)?;
        return Ok(Some((after, vec![change])));
    }
    if !target.kind().tells_story() {
        return Err(Error::InvalidStructuralEdit);
    }
    let mut sections = target.section_blocks();
    if to.index > sections.len() {
        return Err(Error::InvalidLocation);
    }
    if is_undivided_blank(live, target.kind(), &sections) {
        sections = vec![moved];
    } else {
        sections.insert(to.index, moved);
    }
    let changes = vec![
        replace_sections(&mut after, &source, left)?,
        replace_sections(&mut after, &target, sections)?,
    ];
    Ok(Some((after, changes)))
}

/// Refuses the first place of a screenplay: its title page and what else is before the
/// first scene is no scene, and stays where it is.
///
/// # Errors
/// [`Error::InvalidStructuralEdit`] for that place.
pub(super) fn require_scene(chapter: &ChapterDocument, index: usize) -> Result<()> {
    if chapter.kind() == ChapterKind::Screenplay && index == 0 {
        return Err(Error::InvalidStructuralEdit);
    }
    Ok(())
}

fn sketch_subject(id: SectionId) -> NoteSubject {
    NoteSubject {
        target: NoteTarget::Section(id),
        role: NoteRole::Outline,
    }
}

/// Where the text of the section at `place` starts.
///
/// # Errors
/// [`Error::InvalidLocation`] for an unknown chapter or section.
pub(super) fn start_in(live: &Manuscript, place: SectionPlace) -> Result<Position> {
    let mut chapters = live.chapters().iter();
    let chapter = chapters
        .find(|chapter| chapter.id() == place.chapter)
        .ok_or(Error::InvalidLocation)?;
    let starts = chapter.section_starts();
    let start = starts.get(place.index).ok_or(Error::InvalidLocation)?;
    Ok(Position {
        chapter: place.chapter,
        offset: start.text,
    })
}

/// Gives `chapter` other sections in `live` and reports its whole text as
/// replaced: a moved section leaves no smaller range that holds the change.
fn replace_sections(
    live: &mut Manuscript,
    chapter: &Arc<ChapterDocument>,
    sections: Vec<SectionBlocks>,
) -> Result<ChapterChange> {
    let edited = Arc::new(chapter.with_section_blocks(sections)?);
    let change = ChapterChange {
        chapter: chapter.id(),
        old: 0..chapter.body().offsets().len(),
        new_len: edited.body().offsets().len(),
    };
    live.replace_shared(chapter, &edited);
    Ok(change)
}

/// The items after the chapter that opens with `section` took over its sketch,
/// put before the sketch the chapter has. The record of the section goes.
///
/// # Errors
/// [`Error::InvalidLocation`] when no chapter opens with the section.
pub(super) fn sketch_to_chapter(live: &Manuscript, section: SectionId) -> Result<ItemLists> {
    let items = live.items();
    let chapter = live
        .chapters()
        .iter()
        .find(|chapter| chapter.body().first_section() == SectionMark::Marked(section))
        .ok_or(Error::InvalidLocation)?
        .id();
    let (taken, kept): (Vec<_>, Vec<_>) = items
        .sections()
        .iter()
        .cloned()
        .partition(|record| record.id == section);
    let without = items.with_sections(kept)?;
    let Some(sketch) = taken.first().map(|record| &record.card) else {
        return Ok(without);
    };
    if sketch.offsets().len() == 0 {
        return Ok(without);
    }
    let mut notes = items.notes().to_vec();
    let own = live.outline_note(chapter).map(|note| note.id);
    match notes.iter_mut().find(|note| Some(note.id) == own) {
        Some(note) => note.body = Body::merged(sketch, &note.body)?,
        None => notes.push(Note {
            id: NoteId::new(),
            target: NoteTarget::Chapter(chapter),
            role: NoteRole::Outline,
            order: items.next_note_order(),
            body: sketch.clone(),
        }),
    }
    without.with_notes(notes)
}

/// The items after `first`, the section `chapter` opens with, took over the title
/// and the sketch of the chapter, put before the sketch it has.
///
/// # Errors
/// None for a valid book: titles and sketches hold no identifier.
pub(super) fn sketch_to_section(
    live: &Manuscript,
    chapter: &ChapterDocument,
    first: SectionId,
) -> Result<ItemLists> {
    let items = live.items();
    let mut parts = Vec::new();
    if let Some(title) = chapter.title() {
        let line = Paragraph::new(ParagraphStyle::Body, vec![Inline::Text(title.to_owned())])?;
        parts.push(Body::new(
            SectionMark::Unmarked,
            vec![Block::Paragraph(line)],
            LineEnding::None,
        )?);
    }
    let outline = live.outline_note(chapter.id());
    parts.extend(outline.map(|note| note.body.clone()));
    let recorded = items.section(first);
    let own = recorded.map(|record| record.card.clone());
    parts.extend(own.filter(|card| card.offsets().len() > 0));
    let mut parts = parts.into_iter();
    let Some(mut card) = parts.next() else {
        return Ok(items.clone());
    };
    for part in parts {
        card = Body::merged(&card, &part)?;
    }
    let mut notes = items.notes().to_vec();
    let moved = outline.map(|note| note.id);
    notes.retain(|note| Some(note.id) != moved);
    let mut sections = items.sections().to_vec();
    sections.retain(|record| record.id != first);
    sections.push(SectionNote {
        id: first,
        card,
        // As in a sketch the author writes: only a blank section shows it.
        dismissed: chapter
            .section_blocks()
            .first()
            .is_some_and(|own| !own.is_blank()),
    });
    items.with_notes(notes)?.with_sections(sections)
}
