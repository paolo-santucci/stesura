//! The help with typing, applied to the text (requirements EDT-01 and EDT-02).
//!
//! The rules are in [`crate::typing`]. Each correction is one closed history entry,
//! after that of the key that asked for it: one Undo gives back exactly what the
//! author typed.

use super::{EditOutcome, EditingSession};
use crate::manuscript::{BlockKind, ChapterChange, Manuscript, Mark, Position};
use crate::typing::emphasis::{closed_by_last, written, Emphasis};
use crate::typing::{typography, Habit, TypingHelp};
use crate::{Error, Result};
use std::ops::Range;
use std::sync::Arc;

impl EditingSession {
    /// Corrects the character just typed before `caret`, as `help` allows. Memory
    /// only. [`EditOutcome::Unchanged`] when there is nothing to correct.
    ///
    /// Call it once after each typed character that [`TypingHelp::concerns`], never
    /// after a paste, an Undo or a Redo.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidLocation`] for a position the book does not have, and
    /// [`Error::ProtectedContent`] when the text has no spelling with the
    /// correction. Nothing changes on error.
    pub fn finish_typing(&mut self, caret: Position, help: TypingHelp) -> Result<EditOutcome> {
        let layout = self.live.chapter_layout(caret.chapter)?;
        let block = layout
            .blocks
            .iter()
            .find(|block| block.range.start <= caret.offset && caret.offset <= block.range.end)
            .ok_or(Error::InvalidLocation)?;
        // The text of a box is literal, and an atomic block has none.
        if matches!(
            block.kind,
            BlockKind::BoxLine { .. } | BlockKind::SceneBreak | BlockKind::Kept
        ) {
            return Ok(EditOutcome::Unchanged);
        }
        let mut chars = layout.text.chars().skip(block.range.start);
        let written = caret.offset - block.range.start;
        let before: String = chars.by_ref().take(written).collect();
        if help.emphasis {
            if let Some(emphasis) = closed_by_last(&before) {
                return self.emphasise(caret, block.range.start, &[emphasis]);
            }
        }
        if !help.typography {
            return Ok(EditOutcome::Unchanged);
        }
        let next = chars.next().filter(|c| *c != '\n');
        let is_prose = matches!(block.kind, BlockKind::Paragraph(_));
        let habit = || Habit::of(&self.live.project().text);
        let language = &self.manifest.book.language;
        let Some(correction) = typography(&before, next, language, habit, is_prose) else {
            return Ok(EditOutcome::Unchanged);
        };
        let start = Position {
            chapter: caret.chapter,
            offset: caret.offset - correction.removed,
        };
        let mut live = self.live.clone();
        let edited = live.replace(start, caret, &correction.text)?;
        // The new text took the marks of the character before it; it keeps those of
        // the text it stands for.
        let marks_at = |at: usize| {
            let run = layout.marks.iter().find(|run| run.range.contains(&at));
            run.map(|run| run.marks).unwrap_or_default()
        };
        let kept = marks_at(start.offset);
        let before = start.offset.checked_sub(1).map(marks_at);
        let gained: Vec<Mark> = [Mark::Strong, Mark::Emphasis, Mark::Underline, Mark::Strike]
            .into_iter()
            .filter(|mark| before.is_some_and(|before| before.contains(*mark)))
            .filter(|mark| !kept.contains(*mark))
            .collect();
        unmark(&mut live, start, &correction.text, &gained);
        Ok(self.record_passage_edit(live, caret, edited.caret, edited.changes))
    }

    /// Turns the Markdown emphasis of pasted text, between two positions of one
    /// chapter, into formatting, but for what stands in a LitRPG box. As
    /// [`EditingSession::finish_typing`].
    ///
    /// # Errors
    /// Those of [`EditingSession::finish_typing`].
    pub fn emphasise_pasted(&mut self, start: Position, end: Position) -> Result<EditOutcome> {
        if start.chapter != end.chapter || start.offset > end.offset {
            return Err(Error::InvalidLocation);
        }
        let layout = self.live.chapter_layout(start.chapter)?;
        let pasted = layout.text.chars().skip(start.offset);
        let pasted: String = pasted.take(end.offset - start.offset).collect();
        let mut found = written(&pasted);
        // An emphasis never reaches over a line break, so it is in a box from its
        // first character or not at all.
        found.retain(|emphasis| {
            let at = start.offset + emphasis.whole.start;
            !layout.blocks.iter().any(|block| {
                matches!(block.kind, BlockKind::BoxLine { .. }) && block.range.contains(&at)
            })
        });
        self.emphasise(end, start.offset, &found)
    }

    /// Takes the delimiters of every one of `found` away and marks their words, as
    /// one entry. `found` counts from `from` in the chapter of `caret`, in order.
    fn emphasise(
        &mut self,
        caret: Position,
        from: usize,
        found: &[Emphasis],
    ) -> Result<EditOutcome> {
        let (Some(first), Some(last)) = (found.first(), found.last()) else {
            return Ok(EditOutcome::Unchanged);
        };
        let place = |offset| Position {
            chapter: caret.chapter,
            offset,
        };
        let old = from + first.whole.start..from + last.whole.end;
        let mut live = self.live.clone();
        let mut removed = 0;
        // From the last to the first, so that the places of the ones before hold.
        for emphasis in found.iter().rev() {
            let width = emphasis.delimiter();
            let whole = from + emphasis.whole.start..from + emphasis.whole.end;
            live.replace(place(whole.end - width), place(whole.end), "")?;
            live.replace(place(whole.start), place(whole.start + width), "")?;
            let words = whole.start..whole.end - 2 * width;
            for mark in emphasis.marks() {
                self::mark(&mut live, caret, words.clone(), *mark, true)?;
            }
            removed += 2 * width;
        }
        let after = place(caret.offset - removed);
        let change = ChapterChange {
            chapter: caret.chapter,
            new_len: old.len() - removed,
            old,
        };
        let outcome = self.record_passage_edit(live, caret, after, vec![change]);
        // Only typing goes on from the end of the words.
        self.emphasis_end = Some((after, last.marks()));
        Ok(outcome)
    }
}

/// Takes `marks` away from `typed`, just written at `at`, the end of an emphasis: its
/// closing delimiter said that they stop there. Text that has no spelling without
/// them keeps them, as text typed after a formatted word does.
pub(super) fn unmark(live: &mut Manuscript, at: Position, typed: &str, marks: &[Mark]) {
    let first = typed.split('\n').next().unwrap_or_default();
    let typed = at.offset..at.offset + first.chars().count();
    let mut plain = live.clone();
    let done = marks
        .iter()
        .try_for_each(|mark| self::mark(&mut plain, at, typed.clone(), *mark, false));
    if done.is_ok() {
        *live = plain;
    }
}

/// Switches `mark` on or off over `range` of the chapter of `at`.
fn mark(
    live: &mut Manuscript,
    at: Position,
    range: Range<usize>,
    mark: Mark,
    on: bool,
) -> Result<()> {
    let chapter = live
        .chapters()
        .iter()
        .find(|chapter| chapter.id() == at.chapter)
        .cloned()
        .ok_or(Error::InvalidLocation)?;
    if let Some((marked, _)) = chapter.with_mark(range, mark, on)? {
        live.replace_shared(&chapter, &Arc::new(marked));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editing_session::{EditSource, TextEdit};
    use crate::storage::Library;
    use uuid::Uuid;

    const ALL: TypingHelp = TypingHelp {
        typography: true,
        emphasis: true,
    };

    struct Rig {
        _root: tempfile::TempDir,
        chapter: Uuid,
        session: EditingSession,
    }

    fn rig(source: &str) -> Rig {
        let root = tempfile::tempdir().unwrap();
        let library = Library::open(root.path()).unwrap();
        let mut book = library.create("Book", "it-IT").unwrap();
        let chapter = book.manifest.chapters[0].id;
        library.save_chapter(&mut book, chapter, source).unwrap();
        let session = EditingSession::open(library, book.manifest.book.id).unwrap();
        Rig {
            _root: root,
            chapter,
            session,
        }
    }

    impl Rig {
        fn at(&self, offset: usize) -> Position {
            Position {
                chapter: self.chapter,
                offset,
            }
        }

        fn insert(&mut self, at: usize, text: &str, source: EditSource) -> Position {
            let edit = TextEdit {
                start: self.at(at),
                end: self.at(at),
                text,
                source,
            };
            let EditOutcome::Applied { caret, .. } = self.session.replace(edit).unwrap() else {
                panic!("the text is written");
            };
            caret
        }

        /// Types `keys` from `at` as the editor does, and returns the caret.
        fn type_keys(&mut self, at: usize, keys: &str) -> usize {
            let mut caret = at;
            for key in keys.chars() {
                let typed = self.insert(caret, &key.to_string(), EditSource::Typing);
                caret = match self.session.finish_typing(typed, ALL).unwrap() {
                    EditOutcome::Applied { caret, .. } => caret.offset,
                    _ => typed.offset,
                };
            }
            caret
        }

        fn text(&self) -> String {
            self.session.manuscript().project().text
        }

        /// The marked words with their marks.
        fn marked(&self) -> Vec<(String, Vec<Mark>)> {
            let layout = self.session.manuscript().chapter_layout(self.chapter);
            let layout = layout.unwrap();
            let words = |range: &Range<usize>| {
                let from = layout.text.chars().skip(range.start);
                from.take(range.len()).collect()
            };
            let every = [Mark::Strong, Mark::Emphasis];
            let marks = layout.marks.iter().map(|run| {
                let marks = every.into_iter().filter(|mark| run.marks.contains(*mark));
                (words(&run.range), marks.collect())
            });
            marks.collect()
        }
    }

    #[test]
    fn one_undo_gives_back_what_was_typed() {
        let mut rig = rig("");
        let caret = rig.type_keys(0, "L'");
        assert_eq!((rig.text().as_str(), caret), ("L’", 2));
        assert!(rig.session.undo().unwrap().is_some());
        assert_eq!(rig.text(), "L'");
        assert!(rig.session.redo().unwrap().is_some());
        assert_eq!(rig.text(), "L’");
    }

    #[test]
    fn emphasis_replaces_its_delimiters_and_undo_keeps_them() {
        let mut rig = rig("");
        rig.type_keys(0, "Un **sì** e *no*, ecco");
        assert_eq!(rig.text(), "Un sì e no, ecco");
        let marked = |word: &str, mark| (word.to_owned(), vec![mark]);
        assert_eq!(
            rig.marked(),
            [marked("sì", Mark::Strong), marked("no", Mark::Emphasis)]
        );

        let mut rig = self::rig("");
        let caret = rig.type_keys(0, "Un ***sì***");
        assert_eq!(caret, 5);
        assert_eq!(
            rig.marked(),
            [("sì".to_owned(), vec![Mark::Strong, Mark::Emphasis])]
        );
        rig.session.undo().unwrap().expect("the emphasis is a step");
        assert_eq!(rig.text(), "Un ***sì***");
        assert_eq!(rig.marked(), []);
    }

    #[test]
    fn what_follows_an_emphasis_is_plain() {
        let mut rig = rig("");
        rig.type_keys(0, "**no**... *sì*' è");
        assert_eq!(rig.text(), "no… sì’ è");
        assert_eq!(
            rig.marked(),
            [
                ("no".to_owned(), vec![Mark::Strong]),
                ("sì".to_owned(), vec![Mark::Emphasis])
            ]
        );
    }

    #[test]
    fn pasted_emphasis_is_one_step_after_the_paste() {
        let mut rig = rig("Qui ");
        let end = rig.insert(4, "*a* \"b\"\n**c**", EditSource::Paste);
        let outcome = rig.session.emphasise_pasted(rig.at(4), end).unwrap();
        let EditOutcome::Applied { caret, report } = outcome else {
            panic!("there is emphasis");
        };
        assert_eq!(rig.text(), "Qui a \"b\"\nc", "the quotes stay as pasted");
        assert_eq!(caret.offset, 11);
        assert_eq!(report.chapters[0].old, 4..17);
        assert_eq!(report.chapters[0].new_len, 7);
        rig.session.undo().unwrap().expect("the emphasis is a step");
        assert_eq!(rig.text(), "Qui *a* \"b\"\n**c**");
        rig.session.undo().unwrap().expect("and so is the paste");
        assert_eq!(rig.text(), "Qui ");
    }

    #[test]
    fn a_kind_of_help_that_is_off_changes_nothing() {
        let mut rig = rig("");
        let off = TypingHelp {
            typography: false,
            emphasis: false,
        };
        let caret = rig.insert(0, "*a*", EditSource::Typing);
        let outcome = rig.session.finish_typing(caret, off).unwrap();
        assert_eq!(outcome, EditOutcome::Unchanged);
        let caret = rig.insert(3, "'", EditSource::Typing);
        let outcome = rig.session.finish_typing(caret, off).unwrap();
        assert_eq!(outcome, EditOutcome::Unchanged);
        assert_eq!(rig.text(), "*a*'");
    }

    #[test]
    fn text_already_there_is_not_changed() {
        let mut rig = rig("l'uno -- \"due\"... poi");
        let before = rig.text();
        let caret = rig.type_keys(before.chars().count(), ".");
        assert_eq!(rig.text(), format!("{before}."));
        assert_eq!(caret, before.chars().count() + 1);
    }

    #[test]
    fn a_place_the_book_does_not_have_is_refused() {
        let mut rig = rig("a");
        let result = rig.session.finish_typing(rig.at(9), ALL);
        assert!(matches!(result, Err(Error::InvalidLocation)));
        let result = rig.session.emphasise_pasted(rig.at(1), rig.at(0));
        assert!(matches!(result, Err(Error::InvalidLocation)));
    }
}
