//! LitRPG box commands of the session: what typing does at the edges of a box
//! (EDT-10).
//!
//! Inside a box a key is plain typing: every line feed is another line. Three keys
//! mean something else at one place each: `[[` at the start of a line opens a box,
//! Enter on its blank last line leaves it, and Backspace at its start gives its first
//! line back to the prose. Each is one closed history entry, so one Undo gives back
//! what stood there, the brackets included.

use super::*;
use crate::document::model::ParagraphStyle;
use crate::manuscript::{BlockKind, BlockLayout};

/// What an author types at the start of a line to open a box.
const OPENING: &str = "[[";

impl EditingSession {
    /// Turns the line of prose or of a stanza that `caret` follows the opening `[[` of
    /// into a box without the brackets, with the caret at its start. Memory only.
    ///
    /// [`EditOutcome::Unchanged`] when nothing but `[[` stands between the start of
    /// the line and the caret is not so, inside a box, and on a line that holds
    /// something a box cannot, such as a footnote: the brackets stay what was typed.
    ///
    /// Call it after a typed `[`, never after a paste, an Undo or a Redo.
    ///
    /// # Errors
    /// [`Error::InvalidLocation`] for a position the book does not have.
    pub fn open_box(&mut self, caret: Position) -> Result<EditOutcome> {
        let layout = self.live.chapter_layout(caret.chapter)?;
        let line = line_at(&layout.blocks, caret)?;
        let is_text = matches!(
            line.kind,
            BlockKind::Paragraph(_) | BlockKind::StanzaLine { .. }
        );
        let before = layout.text.chars().skip(line.range.start);
        if !is_text
            || !before
                .take(caret.offset - line.range.start)
                .eq(OPENING.chars())
        {
            return Ok(EditOutcome::Unchanged);
        }
        let start = line.range.start;
        let boxed = match self.page_at(caret)?.with_box(start..start) {
            Ok(Some((boxed, _))) => boxed,
            Ok(None) | Err(Error::ProtectedContent) => return Ok(EditOutcome::Unchanged),
            Err(error) => return Err(error),
        };
        let mut edited = boxed;
        edited.replace(start..caret.offset, "")?;
        let change = ChapterChange {
            chapter: caret.chapter,
            old: line.range.clone(),
            new_len: line.range.len() - OPENING.len(),
        };
        let after = Position {
            offset: start,
            ..caret
        };
        self.record_page(edited, caret, after, change)
    }

    /// Leaves the box whose blank last line holds `caret`: that line becomes an empty
    /// paragraph after the box. A box of one blank line is gone. Memory only.
    ///
    /// [`EditOutcome::Unchanged`] anywhere else: there Enter is a line feed.
    ///
    /// # Errors
    /// [`Error::InvalidLocation`] for a position the book does not have.
    pub fn leave_box(&mut self, caret: Position) -> Result<EditOutcome> {
        let layout = self.live.chapter_layout(caret.chapter)?;
        let line = line_at(&layout.blocks, caret)?;
        if !matches!(line.kind, BlockKind::BoxLine { last: true, .. }) || !line.range.is_empty() {
            return Ok(EditOutcome::Unchanged);
        }
        self.line_to_prose(caret, line)
    }

    /// Turns the first line of the box that starts at `caret` into a paragraph; the
    /// lines after it stay a box. Memory only.
    ///
    /// [`EditOutcome::Unchanged`] anywhere else: there Backspace deletes.
    ///
    /// # Errors
    /// [`Error::InvalidLocation`] for a position the book does not have.
    pub fn unbox_first_line(&mut self, caret: Position) -> Result<EditOutcome> {
        let layout = self.live.chapter_layout(caret.chapter)?;
        let line = line_at(&layout.blocks, caret)?;
        if !matches!(line.kind, BlockKind::BoxLine { first: true, .. })
            || line.range.start != caret.offset
        {
            return Ok(EditOutcome::Unchanged);
        }
        self.line_to_prose(caret, line)
    }

    /// Makes `line`, a line of a box that holds `caret`, a paragraph of body prose.
    fn line_to_prose(&mut self, caret: Position, line: &BlockLayout) -> Result<EditOutcome> {
        let edited = self
            .page_at(caret)?
            .with_paragraph_style(caret.offset..caret.offset, ParagraphStyle::Body)?;
        let Some((edited, _)) = edited else {
            return Ok(EditOutcome::Unchanged);
        };
        let change = ChapterChange {
            chapter: caret.chapter,
            old: line.range.clone(),
            new_len: line.range.len(),
        };
        self.record_page(edited, caret, caret, change)
    }

    pub(super) fn page_at(&self, at: Position) -> Result<&Arc<ChapterDocument>> {
        let mut chapters = self.live.chapters().iter();
        chapters
            .find(|chapter| chapter.id() == at.chapter)
            .ok_or(Error::InvalidLocation)
    }

    /// Puts `edited` in the place of its chapter as one closed history entry.
    pub(super) fn record_page(
        &mut self,
        edited: ChapterDocument,
        before: Position,
        after: Position,
        change: ChapterChange,
    ) -> Result<EditOutcome> {
        let current = Arc::clone(self.page_at(before)?);
        let mut live = self.live.clone();
        live.replace_shared(&current, &Arc::new(edited));
        Ok(self.record_passage_edit(live, before, after, vec![change]))
    }
}

/// The line of the chapter that holds `at`.
pub(super) fn line_at(blocks: &[BlockLayout], at: Position) -> Result<&BlockLayout> {
    // The blocks are in order and one separator apart, so the first one that ends at
    // or after the offset holds it.
    blocks
        .iter()
        .find(|block| at.offset <= block.range.end)
        .ok_or(Error::InvalidLocation)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manuscript::Mark;
    use crate::markdown::serialise_chapter;
    use crate::typing::TypingHelp;

    /// A book of one chapter with this source, open in a session.
    fn session(source: &str) -> (tempfile::TempDir, EditingSession, Uuid) {
        let root = tempfile::tempdir().unwrap();
        let library = Library::open(root.path()).unwrap();
        let book = library.create("Libro", "it-IT").unwrap();
        let id = book.manifest.book.id;
        let chapter = book.manifest.chapters[0].id;
        let file = format!("books/{id}/manuscript/{chapter}.md");
        std::fs::write(root.path().join(file), source).unwrap();
        let session = EditingSession::open(library, id).unwrap();
        (root, session, chapter)
    }

    fn source(session: &EditingSession) -> String {
        serialise_chapter(&session.manuscript().chapters()[0])
    }

    fn applied(outcome: Result<EditOutcome>) -> (usize, ChapterChange) {
        match outcome.unwrap() {
            EditOutcome::Applied { caret, report } => {
                let [change] = report.chapters.as_slice() else {
                    panic!("one change expected: {report:?}");
                };
                (caret.offset, change.clone())
            }
            other => panic!("nothing was done: {other:?}"),
        }
    }

    fn unchanged(outcome: Result<EditOutcome>) -> bool {
        matches!(outcome, Ok(EditOutcome::Unchanged))
    }

    fn typed(session: &mut EditingSession, at: Position, text: &str) -> Position {
        let edit = TextEdit {
            start: at,
            end: at,
            text,
            source: EditSource::Typing,
        };
        match session.replace(edit).unwrap() {
            EditOutcome::Applied { caret, .. } => caret,
            other => panic!("not typed: {other:?}"),
        }
    }

    #[test]
    fn two_brackets_at_the_start_of_a_line_open_a_box_and_undo_gives_them_back() {
        let (_root, mut session, chapter) = session("Uno\n\nHP: *10*\n\nDue");
        let at = |offset| Position { chapter, offset };
        let caret = typed(&mut session, at(4), "[");
        assert!(unchanged(session.open_box(caret)));
        let caret = typed(&mut session, caret, "[");
        let typed_source = source(&session);
        let (caret, change) = applied(session.open_box(caret));
        assert_eq!(caret, 4);
        assert_eq!((change.old, change.new_len), (4..12, 6));
        assert_eq!(source(&session), "Uno\n\n``` litrpg\nHP: 10\n```\n\nDue");
        session.undo().unwrap().unwrap();
        assert_eq!(source(&session), typed_source);
        session.redo().unwrap().unwrap();
        assert!(source(&session).contains("litrpg"));
    }

    #[test]
    fn brackets_anywhere_else_stay_text() {
        let (_root, mut session, chapter) =
            session("a [[\n\n[[x\n\n``` litrpg\n[[\n```\n\n\\[\\[^[nota]\n\n***");
        let at = |offset| Position { chapter, offset };
        let before = source(&session);
        // After a word, after more than the brackets, before their end, in a box,
        // before a footnote and on a break.
        for offset in [4, 8, 6, 11, 14, 17] {
            assert!(unchanged(session.open_box(at(offset))), "{offset}");
        }
        assert!(session.open_box(at(99)).is_err());
        assert_eq!(source(&session), before);
    }

    #[test]
    fn a_line_of_a_stanza_becomes_a_box_between_two_stanzas() {
        let (_root, mut session, chapter) = session("| uno\n| \\[\\[due\n| tre");
        let (caret, _) = applied(session.open_box(Position { chapter, offset: 6 }));
        assert_eq!(caret, 4);
        assert_eq!(source(&session), "| uno\n\n``` litrpg\ndue\n```\n\n| tre");
    }

    #[test]
    fn enter_leaves_a_box_only_from_its_blank_last_line() {
        let (_root, mut session, chapter) = session("``` litrpg\na\n\nb\n```\n\nc");
        let at = |offset| Position { chapter, offset };
        for offset in [0, 1, 2, 4, 6] {
            assert!(unchanged(session.leave_box(at(offset))), "{offset}");
        }
        let caret = typed(&mut session, at(4), "\n");
        assert_eq!(source(&session), "``` litrpg\na\n\nb\n\n```\n\nc");
        let (after, change) = applied(session.leave_box(caret));
        assert_eq!((after, change.old, change.new_len), (5, 5..5, 0));
        assert_eq!(source(&session), "``` litrpg\na\n\nb\n```\n\n\n\nc");
        session.undo().unwrap().unwrap();
        assert_eq!(source(&session), "``` litrpg\na\n\nb\n\n```\n\nc");
    }

    #[test]
    fn enter_in_a_box_nobody_wrote_in_takes_it_away() {
        let (_root, mut session, chapter) = session("a\n\n``` litrpg\n\n```\n\nb");
        applied(session.leave_box(Position { chapter, offset: 2 }));
        assert_eq!(source(&session), "a\n\n\n\nb");
    }

    #[test]
    fn backspace_at_the_start_of_a_box_gives_its_first_line_to_the_prose() {
        let (_root, mut session, chapter) = session("a\n\n``` litrpg\n *HP*\nMP\n```");
        let at = |offset| Position { chapter, offset };
        for offset in [0, 1, 3, 8] {
            assert!(unchanged(session.unbox_first_line(at(offset))), "{offset}");
        }
        let (caret, change) = applied(session.unbox_first_line(at(2)));
        assert_eq!((caret, change.old, change.new_len), (2, 2..7, 5));
        assert_eq!(
            source(&session),
            "a\n\n&#32;\\*HP\\*\n\n``` litrpg\nMP\n```"
        );
        session.undo().unwrap().unwrap();
        assert_eq!(source(&session), "a\n\n``` litrpg\n *HP*\nMP\n```");
    }

    #[test]
    fn the_help_with_typing_and_the_marks_stand_aside_in_a_box() {
        let (_root, mut session, chapter) = session("``` litrpg\n\"a\" -- *b*...\n```\n\nc");
        let at = |offset| Position { chapter, offset };
        let help = TypingHelp {
            typography: true,
            emphasis: true,
        };
        let before = source(&session);
        for offset in 1..=13 {
            assert!(unchanged(session.finish_typing(at(offset), help)));
        }
        assert!(unchanged(session.emphasise_pasted(at(0), at(13))));
        let mark = |start, end| FormatRequest::ToggleMark {
            start: at(start),
            end: at(end),
            mark: Mark::Strong,
        };
        assert!(unchanged(session.format(mark(0, 13))));
        assert_eq!(source(&session), before);
        // A selection that goes on into the prose marks the prose.
        applied(session.format(mark(0, 15)));
        assert_eq!(source(&session), before.replace("\n\nc", "\n\n**c**"));
    }

    #[test]
    fn a_box_survives_saving_and_opening_again() {
        let text = "``` litrpg\n  HP    10\n\n  MP     5  \n```";
        let (root, mut session, chapter) = session(text);
        typed(&mut session, Position { chapter, offset: 0 }, " ");
        session.flush_and_wait().unwrap();
        let id = session.manifest.book.id;
        drop(session);
        let library = Library::open(root.path()).unwrap();
        let reopened = EditingSession::open(library, id).unwrap();
        assert_eq!(source(&reopened), text.replace("  HP", "   HP"));
    }
}
