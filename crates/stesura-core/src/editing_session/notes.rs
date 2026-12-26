//! Writing book and chapter notes through the session.
//!
//! A note view holds the whole text of one note and hands it over after every
//! change; the session finds what changed, edits the stored note and records it
//! in the one history of the book. Typing in a note therefore groups like typing
//! in the text, and Undo walks back through both in the order they happened.
//!
//! A note exists while it has text: the first character creates it and removing
//! the last one removes it, so the book holds no empty note files.

use super::*;
use crate::document::model::{Body, ChapterDocument, NoteId};
use crate::document::{Note, NoteTarget};
use crate::markdown::parse_item_body;

/// The note a view edits: an existing one, or the one a target would get.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NoteSlot {
    /// What the note is about and which note of it.
    pub subject: NoteSubject,
    /// The note, or `None` when the target has none yet.
    pub id: Option<NoteId>,
}

/// What [`EditingSession::write_note`] did.
#[must_use]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoteOutcome {
    /// The note has the text; the identity to write to next is given, `None`
    /// once the note was emptied and removed.
    Written(Option<NoteId>),
    /// The note had that text already.
    Unchanged,
}

impl EditingSession {
    /// Sets the text of the note in `slot` to `text`, creating the note with its
    /// first character and removing it with the last. Memory only.
    ///
    /// The difference between the two texts is applied as one replacement, so
    /// formatting and content this build does not edit survive outside it.
    ///
    /// # Errors
    /// [`Error::InvalidLocation`] when `slot` names a note that does not exist,
    /// [`Error::UnsupportedText`] and [`Error::ProtectedContent`] as for
    /// [`EditingSession::replace`]. Nothing changes on error.
    pub fn write_note(&mut self, slot: NoteSlot, text: &str) -> Result<NoteOutcome> {
        let items = self.live.items();
        let mut notes = items.notes().to_vec();
        let index = match slot.id {
            Some(id) => notes
                .iter()
                .position(|note| note.id == id)
                .ok_or(Error::InvalidLocation)?,
            None => {
                notes.push(Note {
                    id: NoteId::new(),
                    target: slot.subject.target,
                    role: slot.subject.role,
                    order: items.next_note_order(),
                    body: parse_item_body(""),
                });
                notes.len() - 1
            }
        };
        let note = &mut notes[index];
        let id = note.id;
        let Some(difference) = Difference::between(&note.body.visible_text(), text) else {
            return Ok(NoteOutcome::Unchanged);
        };
        let body = difference.applied(&note.body)?;
        let emptied = body.offsets().len() == 0;
        if emptied {
            notes.remove(index);
        } else {
            notes[index].body = body;
        }
        let mut live = self.live.clone();
        live.set_items(items.with_notes(notes)?);
        self.record_note_text(live, slot.subject, id.uuid(), &difference);
        Ok(NoteOutcome::Written((!emptied).then_some(id)))
    }

    /// Makes `live` the state of the session and records the change from the
    /// current one as typing in the note about `subject`, whose record is `id`.
    pub(super) fn record_note_text(
        &mut self,
        live: Manuscript,
        subject: NoteSubject,
        id: Uuid,
        difference: &Difference,
    ) {
        let position = |offset| Position {
            chapter: id,
            offset,
        };
        let end = difference.start + difference.removed;
        let start = position(difference.start);
        // One word typed or committed joins a typing group; more is a paste.
        let one_word = difference.inserted.split_whitespace().count() <= 1;
        let source = if one_word {
            EditSource::Typing
        } else {
            EditSource::Paste
        };
        let intent = self.edit_intent(source, start, &difference.inserted, difference.removed);
        let shape = EditShape {
            intent,
            start,
            at: self.clock.now().saturating_duration_since(self.origin),
            replacement: &difference.inserted,
            deleted_scalars: difference.removed,
            selection_non_empty: difference.removed > 0,
        };
        let caret_before = if intent == EditIntent::Backspace {
            position(end)
        } else {
            start
        };
        let caret_after = position(difference.start + difference.inserted.chars().count());
        let before = std::mem::replace(&mut self.live, live);
        self.deletion_run = matches!(intent, EditIntent::Backspace | EditIntent::Delete)
            .then_some(DeletionRun { caret: caret_after });
        self.history.record_text(
            &shape,
            TextRecord {
                before,
                after: self.live.clone(),
                caret_before,
                caret_after,
                changes: Vec::new(),
                note: Some(subject),
            },
        );
        self.mark_dirty();
    }

    /// The history step of an entry that edited a note. The caret stays where the
    /// chapter of the note starts, for a view that shows only the manuscript.
    pub(super) fn note_step(&self, note: NoteSubject, offset: usize) -> HistoryStep {
        let chapters = self.live.chapters();
        let start_of = |chapter| Position { chapter, offset: 0 };
        let home = match note.target {
            NoteTarget::Chapter(id) if chapters.iter().any(|c| c.id() == id) => Some(start_of(id)),
            NoteTarget::Section(id) => self.live.section_start(id),
            _ => None,
        };
        let caret = home.unwrap_or_else(|| start_of(chapters[0].id()));
        HistoryStep {
            note: Some(NotePlace { note, offset }),
            ..step_of(caret, None, ChangeReport::default())
        }
    }
}

/// The one replacement that turns a text into another, in Unicode scalars.
pub(super) struct Difference {
    start: usize,
    removed: usize,
    inserted: String,
}

impl Difference {
    /// What is left of both texts between their common start and their common
    /// end; `None` when they are equal.
    pub(super) fn between(old: &str, new: &str) -> Option<Self> {
        if old == new {
            return None;
        }
        let old: Vec<char> = old.chars().collect();
        let new: Vec<char> = new.chars().collect();
        let shorter = old.len().min(new.len());
        let start = (0..shorter)
            .find(|&index| old[index] != new[index])
            .unwrap_or(shorter);
        // The common end may not reach into the common start.
        let tail = (0..shorter - start)
            .find(|&back| old[old.len() - 1 - back] != new[new.len() - 1 - back])
            .unwrap_or(shorter - start);
        Some(Self {
            start,
            removed: old.len() - tail - start,
            inserted: new[start..new.len() - tail].iter().collect(),
        })
    }

    /// `body`, the old text, with the replacement made.
    ///
    /// # Errors
    /// Those of [`ChapterDocument::replace`].
    pub(super) fn applied(&self, body: &Body) -> Result<Body> {
        // The chapter operations edit any body; the identity is only carried.
        let mut document = ChapterDocument::new(Uuid::nil(), None, body.clone());
        document.replace(self.start..self.start + self.removed, &self.inserted)?;
        Ok(document.body().clone())
    }
}
