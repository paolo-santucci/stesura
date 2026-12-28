//! Retention of unsaved chapters in the conflicts area.
//!
//! [`Library::retain_unsaved`] keeps the prose a session holds in memory but
//! could not publish (FR-26): each chapter of a manuscript that differs from
//! the book as loaded is copied, no-clobber, below `conflicts/<fresh id>/` by
//! the retention module. It never writes a chapter file, the manifest or the
//! journal, so it is safe to call on a book whose state is unknown.

use super::record::{Intent, OperationKind};
use super::retained::{retain, RetainedWrite, RetentionReason};
use super::*;
use crate::manuscript::Manuscript;
use crate::storage::chapter_files::files_of;

impl Library {
    /// Retains the chapters of `manuscript` that differ from `opened`.
    ///
    /// A chapter differs when its serialised text is not the text `opened`
    /// recorded for it. Each such chapter is copied to
    /// `conflicts/<fresh id>/manuscript/<chapter>.md`, then `record.toml` is
    /// published, in manuscript order. The reason is
    /// [`RetentionReason::NotApplied`] when the file on disk still holds the
    /// recorded text and [`RetentionReason::Diverged`] when it holds something
    /// else, or is gone. When no chapter differs nothing is written and the list
    /// is empty. The copies are listed by [`Library::retained_copies`] and read
    /// with [`Library::read_retained`].
    ///
    /// Chapter files, the manifest and the journal are only read.
    ///
    /// # Errors
    ///
    /// - [`Error::InvalidBook`]: `opened` does not match its manifest, or the
    ///   book directory or a chapter path is not a regular directory or file.
    /// - [`Error::InvalidStructuralEdit`]: the chapter ids or their order differ
    ///   from `opened`.
    /// - [`Error::CorruptJournal`]: `conflicts` is a symlink or not a directory.
    /// - [`Error::ExternalChange`]: a retained path already holds other bytes
    ///   (it is left as found).
    /// - [`Error::Serialization`], [`Error::Io`] and [`Error::InvalidEncoding`].
    ///   Copies already written stay, without a record.
    pub fn retain_unsaved(
        &self,
        opened: &OpenedBook,
        manuscript: &Manuscript,
    ) -> Result<Vec<RetainedCopy>> {
        let intent = Intent::new(OperationKind::Text, Vec::new());
        self.retain_unsaved_as(opened, manuscript, &intent)
    }

    /// [`Library::retain_unsaved`] under a given intent, so a test can meet a
    /// retained path that is already taken.
    fn retain_unsaved_as(
        &self,
        opened: &OpenedBook,
        manuscript: &Manuscript,
        intent: &Intent,
    ) -> Result<Vec<RetainedCopy>> {
        let book_dir = self.books.join(opened.manifest.book.id.to_string());
        directory(&book_dir)?;
        let same_chapters = manuscript
            .chapters()
            .iter()
            .map(|chapter| chapter.id())
            .eq(opened.manifest.chapters.iter().map(|chapter| chapter.id));
        if !same_chapters {
            return Err(Error::InvalidStructuralEdit);
        }

        // One entry per file whose text is not the one `opened` recorded.
        let mut unsaved = Vec::new();
        for chapter in manuscript.chapters() {
            for (file, text) in files_of(chapter)? {
                let recorded = opened.baseline.text(file);
                if recorded == Some(text.as_str()) {
                    continue;
                }
                // A chapter file that is gone holds neither the baseline nor the
                // edit, so it is read as absent and counts as diverged.
                let on_disk = match file.read_text(&book_dir) {
                    Ok(on_disk) => on_disk,
                    Err(Error::Io(error)) if error.kind() == io::ErrorKind::NotFound => None,
                    Err(error) => return Err(error),
                };
                let reason = if on_disk.as_deref() == recorded {
                    RetentionReason::NotApplied
                } else {
                    RetentionReason::Diverged
                };
                unsaved.push((file, reason, text));
            }
        }
        if unsaved.is_empty() {
            return Ok(Vec::new());
        }

        let writes: Vec<RetainedWrite<'_>> = unsaved
            .iter()
            .map(|(file, reason, text)| RetainedWrite {
                file: *file,
                reason: *reason,
                bytes: text,
            })
            .collect();
        retain(&book_dir, intent, &writes)?;
        Ok(unsaved
            .iter()
            .map(|(file, reason, _)| RetainedCopy {
                intent: intent.id,
                file: *file,
                reason: *reason,
            })
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manuscript::Position;
    use crate::markdown::serialise_chapter;
    use crate::storage::book_file::BookFile;
    use crate::storage::tests::snapshot;
    use std::os::unix::fs::symlink;

    fn loaded() -> (tempfile::TempDir, Library, OpenedBook) {
        let (root, library, book) = super::super::tests::fixture();
        let book = library.load(book.manifest.book.id).unwrap();
        (root, library, book)
    }

    fn chapter_ids(book: &OpenedBook) -> Vec<Uuid> {
        book.manifest.chapters.iter().map(|c| c.id).collect()
    }

    fn book_dir(library: &Library, book: &OpenedBook) -> PathBuf {
        library.books.join(book.manifest.book.id.to_string())
    }

    /// The loaded book's manuscript with "X" typed into the middle chapter.
    fn edited(book: &OpenedBook, ids: &[Uuid]) -> Manuscript {
        let mut manuscript = Manuscript::from_book(book).unwrap();
        let at = Position {
            chapter: ids[1],
            offset: 1,
        };
        manuscript.replace(at, at, "X").unwrap();
        manuscript
    }

    fn chapter_text(manuscript: &Manuscript, id: Uuid) -> String {
        let chapter = manuscript.chapters().iter().find(|c| c.id() == id).unwrap();
        serialise_chapter(chapter)
    }

    #[test]
    fn an_edit_the_disk_never_saw_is_retained_as_not_applied() {
        let (_root, library, book) = loaded();
        let ids = chapter_ids(&book);
        let id = book.manifest.book.id;
        let dir = book_dir(&library, &book);
        let before = snapshot(&dir);
        let manuscript = edited(&book, &ids);

        let copies = library.retain_unsaved(&book, &manuscript).unwrap();

        assert_eq!(copies.len(), 1);
        assert_eq!(copies[0].file, BookFile::Chapter(ids[1]));
        assert_eq!(copies[0].reason, RetentionReason::NotApplied);
        assert_eq!(
            library.read_retained(id, &copies[0]).unwrap(),
            chapter_text(&manuscript, ids[1])
        );
        assert_eq!(library.retained_copies(id).unwrap(), copies);
        let outside_conflicts = |snapshot: Vec<(PathBuf, Vec<u8>)>| {
            snapshot
                .into_iter()
                .filter(|(path, _)| {
                    !path
                        .components()
                        .any(|part| part.as_os_str() == "conflicts")
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(outside_conflicts(snapshot(&dir)), outside_conflicts(before));
    }

    #[test]
    fn a_chapter_changed_on_disk_is_retained_as_diverged() {
        let (_root, library, book) = loaded();
        let ids = chapter_ids(&book);
        let id = book.manifest.book.id;
        let manuscript = edited(&book, &ids);
        let path = library.chapter_path(id, ids[1]).unwrap();
        fs::write(&path, "third").unwrap();

        let copies = library.retain_unsaved(&book, &manuscript).unwrap();

        assert_eq!(copies.len(), 1);
        assert_eq!(copies[0].reason, RetentionReason::Diverged);
        assert_eq!(fs::read_to_string(&path).unwrap(), "third");
    }

    #[test]
    fn an_unedited_manuscript_retains_nothing() {
        let (_root, library, book) = loaded();
        let id = book.manifest.book.id;
        let manuscript = Manuscript::from_book(&book).unwrap();

        assert!(library
            .retain_unsaved(&book, &manuscript)
            .unwrap()
            .is_empty());
        assert!(!book_dir(&library, &book).join("conflicts").exists());
        assert!(library.retained_copies(id).unwrap().is_empty());
    }

    #[test]
    fn a_different_file_at_a_retained_path_is_an_external_change() {
        let (_root, library, book) = loaded();
        let ids = chapter_ids(&book);
        let manuscript = edited(&book, &ids);
        let intent = Intent::new(OperationKind::Text, Vec::new());
        let target = book_dir(&library, &book)
            .join("conflicts")
            .join(intent.id.hyphenated().to_string())
            .join(BookFile::Chapter(ids[1]).relative_path());
        fs::create_dir_all(target.parent().unwrap()).unwrap();
        fs::write(&target, "foreign").unwrap();

        let result = library.retain_unsaved_as(&book, &manuscript, &intent);

        assert!(matches!(result, Err(Error::ExternalChange)), "{result:?}");
        assert_eq!(fs::read_to_string(&target).unwrap(), "foreign");
        assert!(library
            .retained_copies(book.manifest.book.id)
            .unwrap()
            .is_empty());
    }

    #[test]
    fn a_symlinked_conflicts_directory_is_corrupt_and_untouched() {
        let (root, library, book) = loaded();
        let ids = chapter_ids(&book);
        let manuscript = edited(&book, &ids);
        let outside = root.path().join("outside");
        fs::create_dir(&outside).unwrap();
        symlink(&outside, book_dir(&library, &book).join("conflicts")).unwrap();

        let result = library.retain_unsaved(&book, &manuscript);

        assert!(matches!(result, Err(Error::CorruptJournal)), "{result:?}");
        assert_eq!(fs::read_dir(&outside).unwrap().count(), 0);
    }

    #[test]
    fn a_different_chapter_set_is_an_invalid_structural_edit() {
        let (_root, library, book) = loaded();
        let ids = chapter_ids(&book);
        let full = Manuscript::from_book(&book).unwrap();
        let fewer = Manuscript::new(
            full.chapters()
                .iter()
                .take(2)
                .map(|chapter| ChapterDocument::clone(chapter))
                .collect(),
        )
        .unwrap();
        let _ = ids;

        let result = library.retain_unsaved(&book, &fewer);

        assert!(
            matches!(result, Err(Error::InvalidStructuralEdit)),
            "{result:?}"
        );
        assert!(!book_dir(&library, &book).join("conflicts").exists());
    }
}
