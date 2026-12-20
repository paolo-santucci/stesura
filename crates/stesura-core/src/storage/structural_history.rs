//! Session-local structural history. Storage commands remain responsible for
//! durability, conflict detection and preservation of participating prose.

use super::{
    conflict, ChapterDeletion, ChapterMerge, ChapterMetadataChange, ChapterSplit, Library,
    Manifest, OpenedBook,
};
use std::collections::VecDeque;
use std::io;

const HISTORY_LIMIT: usize = 50;

/// A reversible structural command using the existing storage primitives.
pub enum StructuralCommand {
    Metadata(ChapterMetadataChange),
    Delete(ChapterDeletion),
    Split(ChapterSplit),
    Merge(ChapterMerge),
}

impl StructuralCommand {
    pub(crate) fn apply(&self, library: &Library, book: &mut OpenedBook) -> io::Result<()> {
        match self {
            Self::Metadata(command) => command.apply(library, book),
            Self::Delete(command) => command.apply(library, book),
            Self::Split(command) => command.apply(library, book),
            Self::Merge(command) => command.apply(library, book),
        }
    }

    pub(crate) fn revert(&self, library: &Library, book: &mut OpenedBook) -> io::Result<()> {
        match self {
            Self::Metadata(command) => command.revert(library, book),
            Self::Delete(command) => command.revert(library, book),
            Self::Split(command) => command.revert(library, book),
            Self::Merge(command) => command.revert(library, book),
        }
    }
}

/// A book-bound, bounded history of committed structural changes.
///
/// Text history and persistent recovery remain separate. After recovery of
/// an interrupted transaction, establish a new history from the reopened book.
pub struct StructuralHistory {
    expected: Manifest,
    commands: VecDeque<StructuralCommand>,
    cursor: usize,
}

impl StructuralHistory {
    pub fn new(book: &OpenedBook) -> Self {
        Self {
            expected: book.manifest.clone(),
            commands: VecDeque::new(),
            cursor: 0,
        }
    }

    /// Apply a command and record it only if the manifest changes.
    /// Successful new changes discard the redo branch; no-ops do not.
    pub fn execute(
        &mut self,
        command: StructuralCommand,
        library: &Library,
        book: &mut OpenedBook,
    ) -> io::Result<bool> {
        if book.manifest != self.expected {
            return Err(conflict());
        }
        command.apply(library, book)?;
        if book.manifest == self.expected {
            return Ok(false);
        }
        self.commands.truncate(self.cursor);
        self.commands.push_back(command);
        if self.commands.len() > HISTORY_LIMIT {
            self.commands.pop_front();
        }
        self.cursor = self.commands.len();
        self.expected = book.manifest.clone();
        Ok(true)
    }

    /// Revert the latest applied command. An error never advances the cursor.
    pub fn undo(&mut self, library: &Library, book: &mut OpenedBook) -> io::Result<bool> {
        if book.manifest != self.expected {
            return Err(conflict());
        }
        let Some(index) = self.cursor.checked_sub(1) else {
            return Ok(false);
        };
        self.commands[index].revert(library, book)?;
        self.cursor = index;
        self.expected = book.manifest.clone();
        Ok(true)
    }

    /// Reapply the next command. An error never advances the cursor.
    pub fn redo(&mut self, library: &Library, book: &mut OpenedBook) -> io::Result<bool> {
        if book.manifest != self.expected {
            return Err(conflict());
        }
        let Some(command) = self.commands.get(self.cursor) else {
            return Ok(false);
        };
        command.apply(library, book)?;
        self.cursor += 1;
        self.expected = book.manifest.clone();
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> (tempfile::TempDir, Library, OpenedBook) {
        let root = tempfile::tempdir().unwrap();
        let library = Library::open(root.path()).unwrap();
        let book = library.create("Book", "it-IT").unwrap();
        (root, library, book)
    }

    #[test]
    fn mixed_commands_undo_and_redo_in_order() {
        let (_root, library, mut book) = fixture();
        let first = book.manifest.chapters[0].id;
        library.save_chapter(&mut book, first, "È 🌱").unwrap();
        let other = library.append_chapter(&mut book, None, "Other").unwrap();
        let original = book.manifest.clone();
        let mut history = StructuralHistory::new(&book);
        let split = ChapterSplit::prepare(&book, first, 2).unwrap();
        let suffix = split.inserted_id();
        history
            .execute(StructuralCommand::Split(split), &library, &mut book)
            .unwrap();
        let merge = ChapterMerge::prepare(&book, first, suffix).unwrap();
        history
            .execute(StructuralCommand::Merge(merge), &library, &mut book)
            .unwrap();
        let rename = ChapterMetadataChange::rename(&book, first, Some("Title")).unwrap();
        history
            .execute(StructuralCommand::Metadata(rename), &library, &mut book)
            .unwrap();
        let movement = ChapterMetadataChange::reorder(&book, other, 0).unwrap();
        history
            .execute(StructuralCommand::Metadata(movement), &library, &mut book)
            .unwrap();
        let deletion = ChapterDeletion::prepare(&book, other).unwrap();
        history
            .execute(StructuralCommand::Delete(deletion), &library, &mut book)
            .unwrap();
        let final_manifest = book.manifest.clone();

        assert!(history.undo(&library, &mut book).unwrap());
        library
            .save_chapter(&mut book, other, "Later 漢字")
            .unwrap();
        for _ in 0..4 {
            assert!(history.undo(&library, &mut book).unwrap());
        }
        assert!(!history.undo(&library, &mut book).unwrap());
        assert_eq!(book.manifest, original);
        assert_eq!(book.chapter_prose(first).unwrap(), "È 🌱");
        assert_eq!(book.chapter_prose(other).unwrap(), "Later 漢字");

        for _ in 0..5 {
            assert!(history.redo(&library, &mut book).unwrap());
        }
        assert!(!history.redo(&library, &mut book).unwrap());
        assert_eq!(
            library.load(original.book.id).unwrap().manifest,
            final_manifest
        );
        assert!(history.undo(&library, &mut book).unwrap());
        assert_eq!(book.chapter_prose(other).unwrap(), "Later 漢字");
    }

    #[test]
    fn history_retains_fifty_actions_and_discards_redo_only_on_new_change() {
        let (_root, library, mut book) = fixture();
        let first = book.manifest.chapters[0].id;
        let mut history = StructuralHistory::new(&book);
        for i in 0..51 {
            let rename =
                ChapterMetadataChange::rename(&book, first, Some(&format!("Title {i}"))).unwrap();
            assert!(history
                .execute(StructuralCommand::Metadata(rename), &library, &mut book)
                .unwrap());
        }
        for _ in 0..50 {
            assert!(history.undo(&library, &mut book).unwrap());
        }
        assert!(!history.undo(&library, &mut book).unwrap());
        assert_eq!(book.manifest.chapters[0].title.as_deref(), Some("Title 0"));
        let noop = ChapterMetadataChange::rename(&book, first, Some("Title 0")).unwrap();
        assert!(!history
            .execute(StructuralCommand::Metadata(noop), &library, &mut book)
            .unwrap());
        assert!(history.redo(&library, &mut book).unwrap());
        let replacement = ChapterMetadataChange::rename(&book, first, Some("New")).unwrap();
        assert!(history
            .execute(
                StructuralCommand::Metadata(replacement),
                &library,
                &mut book
            )
            .unwrap());
        assert!(!history.redo(&library, &mut book).unwrap());
    }

    #[test]
    fn failed_inverse_leaves_cursor_and_prose_unchanged() {
        let (_root, library, mut book) = fixture();
        let first = book.manifest.chapters[0].id;
        library.save_chapter(&mut book, first, "abcd").unwrap();
        let mut history = StructuralHistory::new(&book);
        let split = ChapterSplit::prepare(&book, first, 2).unwrap();
        let suffix = split.inserted_id();
        history
            .execute(StructuralCommand::Split(split), &library, &mut book)
            .unwrap();
        library.save_chapter(&mut book, suffix, "Later").unwrap();

        assert!(history.undo(&library, &mut book).is_err());
        assert_eq!(book.chapter_prose(suffix).unwrap(), "Later");
        assert!(!history.redo(&library, &mut book).unwrap());
        library.save_chapter(&mut book, suffix, "cd").unwrap();
        assert!(history.undo(&library, &mut book).unwrap());
        assert_eq!(book.chapter_prose(first).unwrap(), "abcd");
        assert!(history.redo(&library, &mut book).unwrap());
        assert_eq!(book.manifest.chapters[1].id, suffix);
    }

    #[test]
    fn history_rejects_other_books_and_out_of_band_structure() {
        let (_root, library, mut book) = fixture();
        let first = book.manifest.chapters[0].id;
        let mut history = StructuralHistory::new(&book);
        let rename = ChapterMetadataChange::rename(&book, first, Some("A")).unwrap();
        history
            .execute(StructuralCommand::Metadata(rename), &library, &mut book)
            .unwrap();
        let mut other = library.create("Other", "en").unwrap();
        assert!(history.undo(&library, &mut other).is_err());

        library
            .set_chapter_title(&mut book, first, Some("B"))
            .unwrap();
        let replacement = ChapterMetadataChange::rename(&book, first, Some("C")).unwrap();
        assert!(history
            .execute(
                StructuralCommand::Metadata(replacement),
                &library,
                &mut book
            )
            .is_err());
        assert!(history.undo(&library, &mut book).is_err());
        assert_eq!(book.manifest.chapters[0].title.as_deref(), Some("B"));
    }
}
