//! Reversible manifest-only edits. Commands retain metadata, never prose.
//! Applying an inverse requires the expected metadata state, so later
//! structural edits cannot be silently overwritten.

use super::journal::record::{FileWrite, Intent, OperationKind};
use super::*;
use crate::document::model::{Alignment, ChapterDocument};

/// A book-bound, reversible change of the titles, the kinds, the order or the
/// numbering of the chapters, or of the alignment of the prose.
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

    /// Prepare a page of another kind at another zero-based position, both in one
    /// change, without touching storage.
    ///
    /// # Errors
    /// [`Error::InvalidLocation`] for an unknown chapter or an out-of-range
    /// position. [`Error::ProtectedContent`] for a page with text that would
    /// become the Contents, which has none (DOC-04), and
    /// [`Error::InvalidStructuralEdit`] for a second Contents.
    pub fn place(
        book: &OpenedBook,
        id: Uuid,
        kind: ChapterKind,
        destination: usize,
    ) -> Result<Self> {
        if ChapterKind::Screenplay == kind || book.manifest.book.format == BookFormat::Screenplay {
            return Err(Error::InvalidStructuralEdit);
        }
        let mut change = Self::reorder(book, id, destination)?;
        let mut others = book.manifest.chapters.iter().filter(|entry| entry.id != id);
        if kind == ChapterKind::Contents {
            let mut chapters = book.document.chapters();
            let page = chapters.find(|chapter| chapter.id() == id);
            if page.is_some_and(|page| page.body().offsets().len() > 0) {
                return Err(Error::ProtectedContent);
            }
            if others.any(|entry| entry.kind == ChapterKind::Contents) {
                return Err(Error::InvalidStructuralEdit);
            }
        }
        change.after.chapters[destination].kind = kind;
        Ok(change)
    }

    /// Prepare a change of whether the chapters are numbered from 1 in each Part
    /// (DOC-05), without touching storage.
    #[must_use]
    pub fn restart_numbering(book: &OpenedBook, by_part: bool) -> Self {
        let mut after = book.manifest.clone();
        after.book.restart_numbering_by_part = by_part;
        Self {
            before: book.manifest.clone(),
            after,
        }
    }

    /// Prepare a change of where the prose of the book stands (EDT-05), without touching
    /// storage. The alignment every book starts with is not written.
    #[must_use]
    pub fn align(book: &OpenedBook, alignment: Alignment) -> Self {
        let mut after = book.manifest.clone();
        after.book.alignment = (alignment != Alignment::default()).then_some(alignment);
        Self {
            before: book.manifest.clone(),
            after,
        }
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

/// Builds the journal intent that replaces the manifest of `book` by `after`
/// (rename or reorder): one `OperationKind::Metadata` intent holding a single
/// manifest write. No chapter file is written, so prose is never at risk.
///
/// The write's `before` is the manifest text recorded in the book's baseline,
/// byte for byte, not a re-serialisation of `book.manifest`; replay classifies
/// the destination by exact text. `after` is serialised as `Library::create`
/// does. Nothing is staged or written here.
///
/// Returns `Ok(None)` when `after` equals the current manifest: nothing
/// changes, so nothing is written (FR-09).
///
/// # Errors
///
/// - [`Error::InvalidBook`]: `after` fails [`Manifest::validate`] (an invalid
///   title, a duplicate chapter, a wrong file name), or the baseline holds no
///   manifest text.
/// - [`Error::InvalidStructuralEdit`]: `after` is not a metadata change of
///   this book: another book record, or a chapter set that differs from the
///   book's. Only the titles, the kinds, the order, the numbering and the
///   alignment may differ.
/// - [`Error::Serialization`]: the manifest cannot be written as TOML.
pub(in crate::storage) fn metadata_intent(
    book: &OpenedBook,
    after: &Manifest,
) -> Result<Option<Intent>> {
    after.validate()?;
    // Of the book itself, only the numbering and the alignment are changed this way.
    let mut record = book.manifest.book.clone();
    record.restart_numbering_by_part = after.book.restart_numbering_by_part;
    record.alignment = after.book.alignment;
    if after.book != record || after.chapters.len() != book.manifest.chapters.len() {
        return Err(Error::InvalidStructuralEdit);
    }
    // `after` has no duplicate ids (validated) and as many chapters as the
    // book, so every id being known makes the two chapter sets equal.
    for chapter in &after.chapters {
        if book.chapter_index(chapter.id).is_err() {
            return Err(Error::InvalidStructuralEdit);
        }
    }
    if *after == book.manifest {
        return Ok(None);
    }
    let before = book
        .baseline
        .text(BookFile::Manifest)
        .ok_or(Error::InvalidBook)?;
    let after = after.render(before, &[])?;
    let write = FileWrite {
        file: BookFile::Manifest,
        before: Some(before.to_owned()),
        after: Some(after),
    };
    Ok(Some(Intent::new(OperationKind::Metadata, vec![write])))
}

impl Library {
    fn apply_metadata_change(
        &self,
        book: &mut OpenedBook,
        expected: &Manifest,
        target: &Manifest,
    ) -> Result<()> {
        // The command's own stale-state check; the disk is checked against the
        // baseline by `apply_intent`, which takes the book lock.
        if &book.manifest != expected {
            return Err(Error::ExternalChange);
        }
        let Some(intent) = metadata_intent(book, target)? else {
            return Ok(());
        };
        // Follow the target chapter order, titles and kinds but retain each chapter's
        // saved body by stable ID. Built before the write so that nothing can
        // fail once the manifest is published.
        let mut chapters = Vec::with_capacity(target.chapters.len());
        for entry in &target.chapters {
            let kept = book
                .document
                .chapters()
                .find(|chapter| chapter.id() == entry.id)
                .ok_or(Error::InvalidBook)?;
            chapters.push(
                ChapterDocument::new(entry.id, entry.title.clone(), kept.body().clone())
                    .of_kind(entry.kind),
            );
        }
        let document = book.document.with_chapters(chapters)?;
        self.apply_intent(book.manifest.book.id, &mut book.baseline, &intent)?;
        book.manifest = target.clone();
        book.document = document;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A freshly loaded two-chapter book, so that its baseline is current.
    fn loaded() -> (tempfile::TempDir, Library, OpenedBook) {
        let root = tempfile::tempdir().unwrap();
        let library = Library::open(root.path()).unwrap();
        let mut book = library.create("Book", "it-IT").unwrap();
        library
            .append_chapter(&mut book, Some("Due"), "due")
            .unwrap();
        let book = library.load(book.manifest.book.id).unwrap();
        (root, library, book)
    }

    fn manifest_write(intent: &Intent) -> &FileWrite {
        assert_eq!(intent.operation, OperationKind::Metadata);
        assert_eq!(intent.writes.len(), 1);
        let write = &intent.writes[0];
        assert_eq!(write.file, BookFile::Manifest);
        write
    }

    #[test]
    fn rename_builds_one_manifest_write_with_the_new_title() {
        let (root, _library, book) = loaded();
        let id = book.manifest.chapters[1].id;
        let on_disk = fs::read_to_string(
            root.path()
                .join("books")
                .join(book.manifest.book.id.to_string())
                .join("book.toml"),
        )
        .unwrap();
        let change = ChapterMetadataChange::rename(&book, id, Some("  Nuovo  ")).unwrap();

        let intent = metadata_intent(&book, &change.after).unwrap().unwrap();

        let write = manifest_write(&intent);
        assert_eq!(write.before.as_deref(), Some(on_disk.as_str()));
        let after = Manifest::parse(write.after.as_deref().unwrap()).unwrap();
        assert_eq!(after.chapters[1].title.as_deref(), Some("Nuovo"));
        assert_eq!(after.chapters[0], book.manifest.chapters[0]);
        assert_eq!(after.book, book.manifest.book);
        intent.validate().unwrap();
    }

    #[test]
    fn reorder_builds_one_manifest_write_with_the_new_order() {
        let (_root, _library, book) = loaded();
        let second = book.manifest.chapters[1].id;
        let change = ChapterMetadataChange::reorder(&book, second, 0).unwrap();

        let intent = metadata_intent(&book, &change.after).unwrap().unwrap();

        let write = manifest_write(&intent);
        let after = Manifest::parse(write.after.as_deref().unwrap()).unwrap();
        assert_eq!(after.chapters[0].id, second);
        assert_eq!(after.chapters[1].id, book.manifest.chapters[0].id);
        intent.validate().unwrap();
    }

    #[test]
    fn a_page_is_placed_with_its_kind_and_the_change_is_reversible() {
        let (_root, library, mut book) = loaded();
        let (id, second) = (book.manifest.book.id, book.manifest.chapters[1].id);
        let before = book.manifest.clone();
        let change = ChapterMetadataChange::place(&book, second, ChapterKind::Part, 0).unwrap();

        change.apply(&library, &mut book).unwrap();
        let saved = library.load(id).unwrap();
        assert_eq!(saved.manifest.chapters[0].id, second);
        assert_eq!(saved.manifest.chapters[0].kind, ChapterKind::Part);
        for opened in [&saved, &book] {
            let page = opened.document().chapters().next().unwrap();
            assert_eq!(
                (page.kind(), page.title()),
                (ChapterKind::Part, Some("Due"))
            );
        }
        assert_eq!(saved.chapter_prose(second).unwrap(), "due");

        change.revert(&library, &mut book).unwrap();
        assert_eq!(library.load(id).unwrap().manifest, before);
    }

    #[test]
    fn the_contents_is_one_page_and_never_hides_text() {
        let (_root, library, mut book) = loaded();
        let ids: Vec<_> = book.manifest.chapters.iter().map(|c| c.id).collect();
        let contents = ChapterKind::Contents;
        assert!(matches!(
            ChapterMetadataChange::place(&book, ids[1], contents, 1),
            Err(Error::ProtectedContent)
        ));
        let change = ChapterMetadataChange::place(&book, ids[0], contents, 0).unwrap();
        change.apply(&library, &mut book).unwrap();
        library.save_chapter(&mut book, ids[1], "").unwrap();
        assert!(matches!(
            ChapterMetadataChange::place(&book, ids[1], contents, 1),
            Err(Error::InvalidStructuralEdit)
        ));
        // The page of the Contents itself can be moved.
        assert!(ChapterMetadataChange::place(&book, ids[0], contents, 1).is_ok());
    }

    #[test]
    fn the_numbering_by_part_is_stored_and_reversible() {
        let (_root, library, mut book) = loaded();
        let id = book.manifest.book.id;
        let change = ChapterMetadataChange::restart_numbering(&book, true);
        change.apply(&library, &mut book).unwrap();
        let stored = |library: &Library| library.load(id).unwrap().manifest.book;
        assert!(stored(&library).restart_numbering_by_part);
        change.revert(&library, &mut book).unwrap();
        assert!(!stored(&library).restart_numbering_by_part);
    }

    #[test]
    fn the_alignment_of_the_book_is_stored_and_reversible() {
        let (_root, library, mut book) = loaded();
        let id = book.manifest.book.id;
        let stored = |library: &Library| library.load(id).unwrap().manifest.book.alignment;
        let left = ChapterMetadataChange::align(&book, Alignment::Left);
        left.apply(&library, &mut book).unwrap();
        assert_eq!(stored(&library), Some(Alignment::Left));
        // The one a book starts with leaves no key behind.
        let justified = ChapterMetadataChange::align(&book, Alignment::Justify);
        justified.apply(&library, &mut book).unwrap();
        assert_eq!(stored(&library), None);
        justified.revert(&library, &mut book).unwrap();
        left.revert(&library, &mut book).unwrap();
        assert_eq!(stored(&library), None);
    }

    #[test]
    fn unchanged_manifest_builds_no_intent() {
        let (_root, _library, book) = loaded();
        assert!(metadata_intent(&book, &book.manifest).unwrap().is_none());
    }

    #[test]
    fn invalid_title_builds_no_intent() {
        let (_root, _library, book) = loaded();
        let first = book.manifest.chapters[0].id;
        assert!(matches!(
            ChapterMetadataChange::rename(&book, first, Some("bad\nname")),
            Err(Error::InvalidTitle)
        ));
        // A title that bypassed `rename` is refused by manifest validation.
        let mut after = book.manifest.clone();
        after.chapters[0].title = Some("bad\nname".into());
        assert!(matches!(
            metadata_intent(&book, &after),
            Err(Error::InvalidBook)
        ));
    }

    #[test]
    fn manifest_naming_other_chapters_or_books_is_an_invalid_structural_edit() {
        let (_root, _library, book) = loaded();
        let stranger = Uuid::new_v4();
        let mut unknown = book.manifest.clone();
        unknown.chapters[1].id = stranger;
        unknown.chapters[1].file = chapter_file(ChapterKind::Chapter, stranger);
        assert!(matches!(
            metadata_intent(&book, &unknown),
            Err(Error::InvalidStructuralEdit)
        ));
        let mut shorter = book.manifest.clone();
        shorter.chapters.pop();
        assert!(matches!(
            metadata_intent(&book, &shorter),
            Err(Error::InvalidStructuralEdit)
        ));
        let mut retitled = book.manifest.clone();
        retitled.book.title = "Other".into();
        assert!(matches!(
            metadata_intent(&book, &retitled),
            Err(Error::InvalidStructuralEdit)
        ));
    }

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
            Err(Error::ExternalChange)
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
            Err(Error::ExternalChange)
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
            Err(Error::ExternalChange)
        ));
        assert_eq!(other.manifest.chapters[0].title, None);
    }
}
