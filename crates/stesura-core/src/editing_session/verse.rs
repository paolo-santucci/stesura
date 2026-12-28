//! Verse from its first letter (EDT-03).
//!
//! A stanza has no empty line, in the file as on the page. So the place for a new line
//! of verse is an empty paragraph, and what is written there first makes it verse.

use super::litrpg::line_at;
use super::*;
use crate::manuscript::{BlockKind, Mark};

impl EditingSession {
    /// Turns the paragraph that holds `caret` into verse, in italics as verse begins,
    /// with the caret where it is. With `joins` it is one more line of the stanza right
    /// before it, if there is one. Memory only, one closed history entry.
    ///
    /// [`EditOutcome::Unchanged`] for a line that is no prose, that is empty, or that
    /// holds what verse cannot, such as a space at its start.
    ///
    /// # Errors
    /// [`Error::InvalidLocation`] for a position the book does not have.
    pub fn begin_verse(&mut self, caret: Position, joins: bool) -> Result<EditOutcome> {
        let layout = self.live.chapter_layout(caret.chapter)?;
        let line = line_at(&layout.blocks, caret)?;
        if !matches!(line.kind, BlockKind::Paragraph(_)) || line.range.is_empty() {
            return Ok(EditOutcome::Unchanged);
        }
        // The end of the line before is enough to touch its stanza.
        let stanza = layout.blocks.iter().find(|block| {
            block.range.end + 1 == line.range.start
                && matches!(block.kind, BlockKind::StanzaLine { .. })
        });
        let start = match stanza {
            Some(before) if joins => before.range.end,
            _ => line.range.start,
        };
        let verse = match self.page_at(caret)?.with_stanza(start..line.range.end) {
            Ok(Some((verse, _))) => verse,
            Ok(None) | Err(Error::ProtectedContent) => return Ok(EditOutcome::Unchanged),
            Err(error) => return Err(error),
        };
        let edited = match verse.with_mark(line.range.clone(), Mark::Emphasis, true)? {
            Some((italic, _)) => italic,
            None => verse,
        };
        // The line before is drawn otherwise once it is not the last of its stanza.
        let changed = start..line.range.end;
        let change = ChapterChange {
            chapter: caret.chapter,
            old: changed.clone(),
            new_len: changed.len(),
        };
        self.record_page(edited, caret, caret, change)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::markdown::serialise_chapter;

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

    #[test]
    fn a_paragraph_becomes_verse_in_italics_and_undo_gives_it_back() {
        let (_root, mut session, chapter) = session("Uno\n\nO\n\nDue");
        let caret = Position { chapter, offset: 5 };
        let outcome = session.begin_verse(caret, true).unwrap();
        let EditOutcome::Applied { caret: after, .. } = outcome else {
            panic!("{outcome:?}");
        };
        assert_eq!(after, caret);
        assert_eq!(source(&session), "Uno\n\n| *O*\n\nDue");
        session.undo().unwrap().unwrap();
        assert_eq!(source(&session), "Uno\n\nO\n\nDue");
    }

    #[test]
    fn a_line_joins_the_stanza_before_it_only_when_asked() {
        for (joins, expected) in [(true, "| *uno*\n| *d*"), (false, "| *uno*\n\n| *d*")] {
            let (_root, mut session, chapter) = session("| *uno*\n\nd");
            let outcome = session.begin_verse(Position { chapter, offset: 5 }, joins);
            assert!(matches!(outcome, Ok(EditOutcome::Applied { .. })));
            assert_eq!(source(&session), expected);
        }
    }

    #[test]
    fn what_cannot_be_verse_stays_as_it_is() {
        let before = "\n\n| a\n\n``` litrpg\nb\n```\n\n&#32;c";
        let (_root, mut session, chapter) = session(before);
        let before = source(&session);
        // An empty paragraph, a line of verse, one of a box, and a space at the start.
        for offset in [0, 2, 4, 7] {
            let outcome = session.begin_verse(Position { chapter, offset }, true);
            assert!(matches!(outcome, Ok(EditOutcome::Unchanged)), "{offset}");
        }
        let past = Position {
            chapter,
            offset: 99,
        };
        assert!(session.begin_verse(past, true).is_err());
        assert_eq!(source(&session), before);
    }
}
