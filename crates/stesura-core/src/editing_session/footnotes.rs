//! Footnote commands of the session: insert, write and remove.
//!
//! A footnote is one atomic inline that carries its words, so it follows the text
//! wherever a cut, a split, a merge or a reorder takes it. It is named by its place
//! at the time of the call; the manuscript counts its number.

use super::*;
use crate::document::{CutDate, FootnoteWords};
use crate::manuscript::Footnote;

impl EditingSession {
    /// Inserts a footnote without words at `at`; the caret follows its mark. One
    /// closed history entry, memory only.
    ///
    /// The first [`EditingSession::set_footnote`] on it, while nothing else was
    /// edited, completes this entry: one Undo removes the mark and its words.
    ///
    /// # Errors
    /// [`Error::InvalidLocation`] for an unknown chapter or an offset past the
    /// end, [`Error::ProtectedContent`] where no text can stand or directly before a
    /// placeholder, which the file could not tell apart from it. Nothing changes on
    /// error.
    pub fn insert_footnote(&mut self, at: Position) -> Result<EditOutcome> {
        let current = self.chapter_of(at)?;
        let edited = current.with_footnote_at(at.offset, &FootnoteWords::default())?;
        let outcome = self.record_block_edit(&current, edited, at, 1);
        self.fresh_footnote = Some(at);
        Ok(outcome)
    }

    /// Sets the words of the footnote at `at`. Line breaks and other control
    /// characters become spaces, because a footnote is part of one paragraph.
    /// Memory only.
    ///
    /// # Errors
    /// [`Error::InvalidLocation`] when no footnote stands at `at`.
    pub fn set_footnote(&mut self, at: Position, words: &FootnoteWords) -> Result<EditOutcome> {
        let current = self.chapter_of(at)?;
        let edited = current.with_footnote_words(at.offset, words)?;
        if edited == *current {
            return Ok(EditOutcome::Unchanged);
        }
        let completes = self.fresh_footnote.take() == Some(at);
        Ok(self.record_atom_change(&current, edited, at, completes))
    }

    /// Removes the footnote at `at` and puts its words in the Darlings, dated `cut`,
    /// as one history entry (NOT-05). One without words leaves nothing there.
    ///
    /// The Darling keeps the footnote whole, so restoring it puts the mark back where
    /// it was.
    ///
    /// # Errors
    /// [`Error::InvalidLocation`] when no footnote stands at `at`.
    pub fn remove_footnote(&mut self, at: Position, cut: Option<CutDate>) -> Result<EditOutcome> {
        let footnote = self.footnote(at)?;
        let end = Position {
            offset: at.offset + 1,
            ..at
        };
        if !footnote.words.is_blank() {
            return self.cut_to_darlings(at, end, cut);
        }
        // A group of its own: the deletion must not join a run of Backspaces.
        self.close_group();
        let outcome = self.replace(TextEdit {
            start: at,
            end,
            text: "",
            source: EditSource::Paste,
        });
        self.close_group();
        outcome
    }

    fn footnote(&self, at: Position) -> Result<Footnote> {
        self.live.footnote_at(at).ok_or(Error::InvalidLocation)
    }

    fn chapter_of(&self, at: Position) -> Result<Arc<ChapterDocument>> {
        let mut chapters = self.live.chapters().iter();
        chapters
            .find(|chapter| chapter.id() == at.chapter)
            .cloned()
            .ok_or(Error::InvalidLocation)
    }
}
