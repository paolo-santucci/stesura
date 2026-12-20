//! Reversible manifest-only edits. Commands retain metadata, never prose.
//! Applying an inverse requires the expected metadata state, so later
//! structural edits cannot be silently overwritten.

use super::*;

/// A book-bound, reversible chapter title or ordering change.
///
/// This is a command primitive, not a persistent or unified Undo history.
/// Apply and revert preserve later saved prose for the same chapter IDs.
#[derive(Clone, Debug)]
pub struct ChapterMetadataChange {
    before: Manifest,
    after: Manifest,
}

impl ChapterMetadataChange {
    /// Prepare a title change without touching storage.
    ///
    /// # Errors
    /// Returns an error for an unknown chapter or an invalid title.
    pub fn rename(book: &OpenedBook, id: Uuid, title: Option<&str>) -> Result<Self> {
        let index = book.chapter_index(id)?;
        let mut after = book.manifest.clone();
        after.chapters[index].title = chapter_title(title)?;
        Ok(Self {
            before: book.manifest.clone(),
            after,
        })
    }

    /// Prepare a move to a zero-based position without touching storage.
    ///
    /// # Errors
    /// Returns an error for an unknown chapter or an out-of-range position.
    pub fn reorder(book: &OpenedBook, id: Uuid, destination: usize) -> Result<Self> {
        let index = book.chapter_index(id)?;
        let mut after = book.manifest.clone();
        if destination >= after.chapters.len() {
            return Err(Error::InvalidLocation);
        }
        let chapter = after.chapters.remove(index);
        after.chapters.insert(destination, chapter);
        Ok(Self {
            before: book.manifest.clone(),
            after,
        })
    }

    /// Apply or redo the prepared command.
    ///
    /// # Errors
    /// Refuses stale metadata, a different book, pending recovery or observed
    /// external changes. Propagates storage errors.
    pub fn apply(&self, library: &Library, book: &mut OpenedBook) -> Result<()> {
        library.apply_metadata_change(book, &self.before, &self.after)
    }

    /// Undo the prepared command, preserving the current saved prose.
    ///
    /// # Errors
    /// Refuses stale metadata, a different book, pending recovery or observed
    /// external changes. Propagates storage errors.
    pub fn revert(&self, library: &Library, book: &mut OpenedBook) -> Result<()> {
        library.apply_metadata_change(book, &self.after, &self.before)
    }
}

impl Library {
    fn apply_metadata_change(
        &self,
        book: &mut OpenedBook,
        expected: &Manifest,
        target: &Manifest,
    ) -> Result<()> {
        let _lock = self.lock_book(book.manifest.book.id)?;
        if &book.manifest != expected {
            return Err(Error::Conflict);
        }
        self.verify(book)?;
        // Follow the target chapter order but retain the current saved Markdown
        // by stable ID; the command never contains a prose snapshot.
        let mut markdown = Vec::with_capacity(target.chapters.len());
        for chapter in &target.chapters {
            let index = book.chapter_index(chapter.id)?;
            markdown.push(book.markdown[index].clone());
        }
        self.commit_manifest(book, target.clone(), markdown)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rename_and_move_can_be_reversed_without_losing_later_prose() {
        let root = tempfile::tempdir().unwrap();
        let library = Library::open(root.path()).unwrap();
        let mut book = library.create("Book", "it-IT").unwrap();
        let id = book.manifest.book.id;
        let first = book.manifest.chapters[0].id;
        let second = library
            .append_chapter(&mut book, Some("Titolo"), "È 🌱")
            .unwrap();
        let rename = ChapterMetadataChange::rename(&book, second, Some("Nuovo")).unwrap();
        rename.apply(&library, &mut book).unwrap();
        let movement = ChapterMetadataChange::reorder(&book, second, 0).unwrap();
        movement.apply(&library, &mut book).unwrap();
        library.save_chapter(&mut book, second, "Nuovo 🌱").unwrap();
        let path = library.chapter_path(id, second).unwrap();
        let modified = fs::metadata(&path).unwrap().modified().unwrap();

        movement.revert(&library, &mut book).unwrap();
        rename.revert(&library, &mut book).unwrap();
        assert_eq!(book.manifest.chapters[0].id, first);
        assert_eq!(book.manifest.chapters[1].title.as_deref(), Some("Titolo"));
        rename.apply(&library, &mut book).unwrap();
        movement.apply(&library, &mut book).unwrap();
        let saved = library.load(id).unwrap();
        assert_eq!(saved.manifest, book.manifest);
        assert_eq!(saved.manifest.chapters[0].id, second);
        assert_eq!(saved.manifest.chapters[0].title.as_deref(), Some("Nuovo"));
        assert_eq!(saved.chapter_prose(second).unwrap(), "Nuovo 🌱");
        assert_eq!(fs::metadata(path).unwrap().modified().unwrap(), modified);
    }

    #[test]
    fn stale_metadata_and_external_prose_are_not_overwritten() {
        let root = tempfile::tempdir().unwrap();
        let library = Library::open(root.path()).unwrap();
        let mut book = library.create("Book", "en").unwrap();
        let id = book.manifest.book.id;
        let first = book.manifest.chapters[0].id;
        let rename = ChapterMetadataChange::rename(&book, first, Some("New")).unwrap();
        rename.apply(&library, &mut book).unwrap();
        library
            .set_chapter_title(&mut book, first, Some("Different"))
            .unwrap();
        assert!(matches!(
            rename.revert(&library, &mut book),
            Err(Error::Conflict)
        ));
        assert_eq!(
            library.load(id).unwrap().manifest.chapters[0]
                .title
                .as_deref(),
            Some("Different")
        );
        let other = ChapterMetadataChange::rename(&book, first, None).unwrap();
        let path = library.chapter_path(id, first).unwrap();
        fs::write(&path, "external").unwrap();
        assert!(matches!(
            other.apply(&library, &mut book),
            Err(Error::Conflict)
        ));
        assert_eq!(regular_text(&path).unwrap(), "external");
        assert_eq!(
            book.manifest.chapters[0].title.as_deref(),
            Some("Different")
        );
    }

    #[test]
    fn change_is_bound_to_book_and_validated_before_application() {
        let root = tempfile::tempdir().unwrap();
        let library = Library::open(root.path()).unwrap();
        let book = library.create("Book", "en").unwrap();
        let mut other = library.create("Other", "en").unwrap();
        let first = book.manifest.chapters[0].id;
        assert!(matches!(
            ChapterMetadataChange::reorder(&book, first, 1),
            Err(Error::InvalidLocation)
        ));
        assert!(matches!(
            ChapterMetadataChange::rename(&book, first, Some("bad\nname")),
            Err(Error::InvalidTitle)
        ));
        let change = ChapterMetadataChange::rename(&book, first, Some("New")).unwrap();
        assert!(matches!(
            change.apply(&library, &mut other),
            Err(Error::Conflict)
        ));
        assert_eq!(other.manifest.chapters[0].title, None);
    }
}
