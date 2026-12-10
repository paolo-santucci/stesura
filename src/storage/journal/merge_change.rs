//! Reversible merge for unchanged participating chapters. Divergence is
//! rejected until the history can preserve it explicitly through Darlings.

use super::*;

/// A book-bound merge command retaining exact participating Markdown.
/// Other chapters are not snapshotted. This is not a unified Undo history.
#[derive(Clone, Debug)]
pub struct ChapterMerge {
    before: Manifest,
    after: Manifest,
    retained: Uuid,
    removed: Uuid,
    left: String,
    right: String,
    merged: String,
}

impl ChapterMerge {
    /// Prepare a reversible merge without changing storage.
    ///
    /// # Errors
    /// Rejects unknown, nonadjacent or titled second chapters and invalid prose.
    pub fn prepare(book: &OpenedBook, retained: Uuid, removed: Uuid) -> io::Result<Self> {
        let intent = Library::merge_intent(book, retained, removed)?;
        let first = book.chapter_index(retained)?;
        let second = book.chapter_index(removed)?;
        let mut after = book.manifest.clone();
        after.chapters.remove(second);
        Ok(Self {
            before: book.manifest.clone(),
            after,
            retained,
            removed,
            left: book.markdown[first].clone(),
            right: book.markdown[second].clone(),
            merged: intent.chapters[0].after.clone(),
        })
    }

    /// Apply or redo the merge only if both participating chapters match.
    ///
    /// # Errors
    /// Rejects divergent metadata or prose and propagates storage errors.
    pub fn apply(&self, library: &Library, book: &mut OpenedBook) -> io::Result<()> {
        if book.manifest != self.before
            || book.markdown[book.chapter_index(self.retained)?] != self.left
            || book.markdown[book.chapter_index(self.removed)?] != self.right
        {
            return Err(conflict());
        }
        library.merge_chapters(book, self.retained, self.removed)
    }

    /// Undo by reattaching the original UUID through the split journal.
    /// The detached Markdown must still exist and match exactly. Unrelated
    /// chapter edits survive; divergent participating prose is not overwritten.
    ///
    /// # Errors
    /// Rejects changed metadata, prose, archives or pending recovery.
    pub fn revert(&self, library: &Library, book: &mut OpenedBook) -> io::Result<()> {
        let id = book.manifest.book.id;
        let _lock = library.lock_book(id)?;
        library.verify(book)?;
        let first = book.chapter_index(self.retained)?;
        if book.manifest != self.after || book.markdown[first] != self.merged {
            return Err(conflict());
        }
        let path = library.chapter_path(id, self.removed)?;
        if regular_text(&path)? != self.right {
            return Err(conflict());
        }
        let chapter = self.before.chapters[first + 1].clone();
        let intent = Intent {
            version: JOURNAL_VERSION,
            manifest: book.manifest.clone(),
            chapters: vec![ChapterWrite {
                id: self.retained,
                before: self.merged.clone(),
                after: self.left.clone(),
            }],
            append: Some(AppendWrite {
                chapter,
                source: self.right.clone(),
            }),
            merge: None,
            delete: None,
            restore: None,
        };
        // Reuse the conservation and destination checks of split replay.
        // Confirm the exact original manifest before publishing the intent.
        let append = intent
            .append
            .as_ref()
            .ok_or_else(|| invalid("Missing split journal"))?;
        if library.append_manifest(id, &intent, append)? != self.before {
            return Err(conflict());
        }
        library.stage_intent(id, &intent)?;
        library.replay(id, &intent, |_| Ok(()))?;
        book.manifest = self.before.clone();
        book.markdown[first] = self.left.clone();
        book.markdown.insert(first + 1, self.right.clone());
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> (tempfile::TempDir, Library, OpenedBook, Uuid, Uuid) {
        let root = tempfile::tempdir().unwrap();
        let library = Library::open(root.path()).unwrap();
        let mut book = library.create("Book", "it-IT").unwrap();
        let left = book.manifest.chapters[0].id;
        library.save_chapter(&mut book, left, "È 🌱").unwrap();
        let right = library.append_chapter(&mut book, None, " 漢字").unwrap();
        (root, library, book, left, right)
    }

    #[test]
    fn merge_undo_redo_restores_identity_and_preserves_unrelated_edits() {
        let (_root, library, mut book, left, right) = fixture();
        let other = library
            .append_chapter(&mut book, Some("Other"), "Before")
            .unwrap();
        let before = book.manifest.clone();
        let command = ChapterMerge::prepare(&book, left, right).unwrap();
        command.apply(&library, &mut book).unwrap();
        assert_eq!(book.chapter_prose(left).unwrap(), "È 🌱 漢字");
        library.save_chapter(&mut book, other, "Later").unwrap();

        command.revert(&library, &mut book).unwrap();
        assert_eq!(book.manifest, before);
        assert_eq!(book.chapter_prose(left).unwrap(), "È 🌱");
        assert_eq!(book.chapter_prose(right).unwrap(), " 漢字");
        command.apply(&library, &mut book).unwrap();
        command.revert(&library, &mut book).unwrap();
        let saved = library.load(before.book.id).unwrap();
        assert_eq!(saved.manifest, before);
        assert_eq!(saved.chapter_prose(other).unwrap(), "Later");
        assert_eq!(saved.chapter_prose(right).unwrap(), " 漢字");
    }

    #[test]
    fn divergent_prose_is_rejected_without_staging_or_losing_edits() {
        let (_root, library, mut book, left, right) = fixture();
        let command = ChapterMerge::prepare(&book, left, right).unwrap();
        command.apply(&library, &mut book).unwrap();
        library.save_chapter(&mut book, left, "Later 🌱").unwrap();

        assert!(command.revert(&library, &mut book).is_err());
        let id = book.manifest.book.id;
        assert!(!library.has_pending_save(id).unwrap());
        assert_eq!(
            library.load(id).unwrap().chapter_prose(left).unwrap(),
            "Later 🌱"
        );
        assert_eq!(
            regular_text(&library.chapter_path(id, right).unwrap()).unwrap(),
            command.right
        );
    }

    #[test]
    fn changed_archive_or_stale_book_is_rejected_before_staging() {
        let (_root, library, mut book, left, right) = fixture();
        let command = ChapterMerge::prepare(&book, left, right).unwrap();
        let mut other = library.create("Other", "en").unwrap();
        assert!(command.apply(&library, &mut other).is_err());
        command.apply(&library, &mut book).unwrap();
        let id = book.manifest.book.id;
        let path = library.chapter_path(id, right).unwrap();
        fs::write(&path, "External").unwrap();

        assert!(command.revert(&library, &mut book).is_err());
        assert!(!library.has_pending_save(id).unwrap());
        assert_eq!(regular_text(&path).unwrap(), "External");
        assert_eq!(
            library.load(id).unwrap().chapter_prose(left).unwrap(),
            "È 🌱 漢字"
        );
    }
}
