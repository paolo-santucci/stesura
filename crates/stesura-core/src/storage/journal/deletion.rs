//! Recoverable deletion: retain the original Markdown and archive metadata
//! before removing the chapter from the active manifest.

use super::*;

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct DeleteWrite {
    removed: Uuid,
    source: String,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RestoreWrite {
    removed: Uuid,
    archive: String,
    source: String,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct DeletedChapter {
    chapter: Chapter,
    index: usize,
}

/// A book-bound reversible deletion of a chapter with stable identity.
/// Prose is retained on disk, not copied into the command. This primitive
/// does not yet provide a persistent history or a Darlings user interface.
#[derive(Clone, Debug)]
pub struct ChapterDeletion {
    before: Manifest,
    after: Manifest,
    removed: Uuid,
}

impl ChapterDeletion {
    /// Prepare a deletion without touching storage.
    ///
    /// # Errors
    /// Rejects an unknown chapter or removal of the final chapter.
    pub fn prepare(book: &OpenedBook, removed: Uuid) -> Result<Self> {
        let index = book.chapter_index(removed)?;
        if book.manifest.chapters.len() <= 1 {
            return Err(Error::InvalidStructuralEdit);
        }
        let mut after = book.manifest.clone();
        after.chapters.remove(index);
        Ok(Self {
            before: book.manifest.clone(),
            after,
            removed,
        })
    }

    /// Apply or redo the deletion, retaining the current saved Markdown.
    ///
    /// # Errors
    /// Rejects unexpected metadata or storage conflicts; propagates I/O errors.
    pub fn apply(&self, library: &Library, book: &mut OpenedBook) -> Result<()> {
        if book.manifest != self.before {
            return Err(Error::Conflict);
        }
        library.delete_chapter(book, self.removed)
    }

    /// Undo the deletion without overwriting subsequent active chapter edits.
    ///
    /// # Errors
    /// Rejects unexpected metadata, a mismatching archive or storage conflicts.
    pub fn revert(&self, library: &Library, book: &mut OpenedBook) -> Result<()> {
        if book.manifest != self.after {
            return Err(Error::Conflict);
        }
        library.restore_deleted_chapter_matching(book, self.removed, Some(&self.before))
    }
}

impl Library {
    /// Detach a chapter without destroying its Markdown, identity or title.
    /// The archive is a recovery record; structural Undo is not exposed yet.
    pub fn delete_chapter(&self, opened: &mut OpenedBook, removed: Uuid) -> Result<()> {
        let id = opened.manifest.book.id;
        let _lock = self.lock_book(id)?;
        self.verify(opened)?;
        let index = opened.chapter_index(removed)?;
        let intent = Self::delete_intent(opened, removed)?;
        let next = self.delete_manifest(id, &intent)?;
        self.stage_intent(id, &intent)?;
        self.replay(id, &intent, |_| Ok(()))?;
        opened.manifest = next;
        opened.markdown.remove(index);
        Ok(())
    }

    fn delete_intent(opened: &OpenedBook, removed: Uuid) -> Result<Intent> {
        let index = opened.chapter_index(removed)?;
        if opened.manifest.chapters.len() <= 1 {
            return Err(Error::InvalidStructuralEdit);
        }
        Ok(Intent {
            version: JOURNAL_VERSION,
            manifest: opened.manifest.clone(),
            chapters: Vec::new(),
            append: None,
            merge: None,
            restore: None,
            delete: Some(DeleteWrite {
                removed,
                source: opened.markdown[index].clone(),
            }),
        })
    }

    fn deleted_path(&self, id: Uuid, removed: Uuid) -> PathBuf {
        self.books
            .join(id.to_string())
            .join(format!(".deleted-{removed}.toml"))
    }

    fn deleted_record(intent: &Intent) -> Result<String> {
        let deletion = intent.delete.as_ref().ok_or(Error::CorruptJournal)?;
        let index = intent
            .manifest
            .chapters
            .iter()
            .position(|chapter| chapter.id == deletion.removed)
            .ok_or(Error::CorruptJournal)?;
        let record = DeletedChapter {
            chapter: intent.manifest.chapters[index].clone(),
            index,
        };
        toml::to_string_pretty(&record).map_err(|_| Error::Serialization)
    }

    fn deleted_destination(&self, id: Uuid, intent: &Intent) -> Result<bool> {
        let deletion = intent.delete.as_ref().ok_or(Error::CorruptJournal)?;
        let path = self.deleted_path(id, deletion.removed);
        let expected = Self::deleted_record(intent)?;
        match regular_text(&path) {
            Ok(source) if source == expected => Ok(true),
            Ok(_) => Err(Error::Conflict),
            Err(Error::Io(error)) if error.kind() == io::ErrorKind::NotFound => Ok(false),
            Err(error) => Err(error),
        }
    }

    pub(super) fn delete_manifest(&self, id: Uuid, intent: &Intent) -> Result<Manifest> {
        let deletion = intent.delete.as_ref().ok_or(Error::CorruptJournal)?;
        let mut next = intent.manifest.clone();
        if next.book.id != id
            || next.chapters.len() <= 1
            || intent.append.is_some()
            || intent.merge.is_some()
            || !intent.chapters.is_empty()
        {
            return Err(Error::CorruptJournal);
        }
        let index = next
            .chapters
            .iter()
            .position(|chapter| chapter.id == deletion.removed)
            .ok_or(Error::CorruptJournal)?;
        let removed = next.chapters.remove(index);
        if removed.kind != ChapterKind::Chapter
            || removed.file != chapter_file(removed.id)
            || !recorded_title_is_valid(&removed)
            || next.chapters.iter().any(|chapter| chapter.id == removed.id)
        {
            return Err(Error::CorruptJournal);
        }
        recorded_prose(&deletion.source)?;
        let current = self.manifest(id)?;
        if current != intent.manifest && current != next {
            return Err(Error::Conflict);
        }
        if regular_text(&self.chapter_path(id, removed.id)?)? != deletion.source {
            return Err(Error::Conflict);
        }
        let archived = self.deleted_destination(id, intent)?;
        if current == next && !archived {
            return Err(Error::Conflict);
        }
        Ok(next)
    }

    pub(super) fn replay_delete(
        &self,
        id: Uuid,
        intent: &Intent,
        mut checkpoint: impl FnMut(usize) -> io::Result<()>,
    ) -> Result<()> {
        let next = self.delete_manifest(id, intent)?;
        let deletion = intent.delete.as_ref().ok_or(Error::CorruptJournal)?;
        let book_dir = self.books.join(id.to_string());
        if !self.deleted_destination(id, intent)? {
            let record = Self::deleted_record(intent)?;
            let staged = prepared_file(&book_dir, record.as_bytes())?;
            staged
                .persist_noclobber(self.deleted_path(id, deletion.removed))
                .map_err(|error| error.error)?;
        }
        sync_directory(&book_dir)?;
        checkpoint(0)?;
        self.delete_manifest(id, intent)?;
        if self.manifest(id)? != next {
            let source = toml::to_string_pretty(&next).map_err(|_| Error::Serialization)?;
            let staged = prepared_file(&book_dir, source.as_bytes())?;
            self.delete_manifest(id, intent)?;
            if self.manifest(id)? != next {
                staged
                    .persist(book_dir.join("book.toml"))
                    .map_err(|error| error.error)?;
            }
        }
        sync_directory(&book_dir)?;
        checkpoint(1)?;
        if self.delete_manifest(id, intent)? != next || self.manifest(id)? != next {
            return Err(Error::Conflict);
        }
        self.clear_intent(id)
    }

    /// Restore the retained Markdown at the archived position. Later edits to
    /// active chapters are preserved. No full structural history is implied.
    pub fn restore_deleted_chapter(&self, opened: &mut OpenedBook, removed: Uuid) -> Result<()> {
        self.restore_deleted_chapter_matching(opened, removed, None)
    }

    fn restore_deleted_chapter_matching(
        &self,
        opened: &mut OpenedBook,
        removed: Uuid,
        expected: Option<&Manifest>,
    ) -> Result<()> {
        let id = opened.manifest.book.id;
        let _lock = self.lock_book(id)?;
        self.verify(opened)?;
        let intent = self.restore_intent(opened, removed)?;
        let next = self.restore_manifest(id, &intent)?;
        // Validate the archived identity, title and position against the
        // command before publishing any intent or changing the manifest.
        if expected.is_some_and(|target| target != &next) {
            return Err(Error::Conflict);
        }
        let restore = intent.restore.as_ref().ok_or(Error::CorruptJournal)?;
        let record: DeletedChapter =
            toml::from_str(&restore.archive).map_err(|_| Error::CorruptJournal)?;
        self.stage_intent(id, &intent)?;
        self.replay(id, &intent, |_| Ok(()))?;
        opened.manifest = next;
        opened.markdown.insert(record.index, restore.source.clone());
        Ok(())
    }

    fn restore_intent(&self, opened: &OpenedBook, removed: Uuid) -> Result<Intent> {
        let id = opened.manifest.book.id;
        Ok(Intent {
            version: JOURNAL_VERSION,
            manifest: opened.manifest.clone(),
            chapters: Vec::new(),
            append: None,
            merge: None,
            delete: None,
            restore: Some(RestoreWrite {
                removed,
                archive: regular_text(&self.deleted_path(id, removed))?,
                source: regular_text(&self.chapter_path(id, removed)?)?,
            }),
        })
    }

    fn restore_archive_present(&self, id: Uuid, restore: &RestoreWrite) -> Result<bool> {
        match regular_text(&self.deleted_path(id, restore.removed)) {
            Ok(archive) if archive == restore.archive => Ok(true),
            Ok(_) => Err(Error::Conflict),
            Err(Error::Io(error)) if error.kind() == io::ErrorKind::NotFound => Ok(false),
            Err(error) => Err(error),
        }
    }

    pub(super) fn restore_manifest(&self, id: Uuid, intent: &Intent) -> Result<Manifest> {
        let restore = intent.restore.as_ref().ok_or(Error::CorruptJournal)?;
        let record: DeletedChapter =
            toml::from_str(&restore.archive).map_err(|_| Error::CorruptJournal)?;
        let chapter = record.chapter;
        let mut next = intent.manifest.clone();
        if next.book.id != id
            || intent.append.is_some()
            || intent.merge.is_some()
            || intent.delete.is_some()
            || !intent.chapters.is_empty()
            || chapter.id != restore.removed
            || chapter.kind != ChapterKind::Chapter
            || chapter.file != chapter_file(chapter.id)
            || !recorded_title_is_valid(&chapter)
            || record.index > next.chapters.len()
            || next.chapters.iter().any(|old| old.id == chapter.id)
        {
            return Err(Error::CorruptJournal);
        }
        recorded_prose(&restore.source)?;
        if regular_text(&self.chapter_path(id, chapter.id)?)? != restore.source {
            return Err(Error::Conflict);
        }
        next.chapters.insert(record.index, chapter);
        let current = self.manifest(id)?;
        if current != intent.manifest && current != next {
            return Err(Error::Conflict);
        }
        if !self.restore_archive_present(id, restore)? && current != next {
            return Err(Error::Conflict);
        }
        Ok(next)
    }

    pub(super) fn replay_restore(
        &self,
        id: Uuid,
        intent: &Intent,
        mut checkpoint: impl FnMut(usize) -> io::Result<()>,
    ) -> Result<()> {
        let next = self.restore_manifest(id, intent)?;
        let restore = intent.restore.as_ref().ok_or(Error::CorruptJournal)?;
        let book_dir = self.books.join(id.to_string());
        if self.manifest(id)? != next {
            let source = toml::to_string_pretty(&next).map_err(|_| Error::Serialization)?;
            let staged = prepared_file(&book_dir, source.as_bytes())?;
            self.restore_manifest(id, intent)?;
            if self.manifest(id)? != next {
                staged
                    .persist(book_dir.join("book.toml"))
                    .map_err(|error| error.error)?;
            }
        }
        sync_directory(&book_dir)?;
        checkpoint(0)?;
        if self.restore_manifest(id, intent)? != next || self.manifest(id)? != next {
            return Err(Error::Conflict);
        }
        // Remove the recovery record only after the active manifest is durable.
        // The journal still contains the original archive until cleanup succeeds.
        if self.restore_archive_present(id, restore)? {
            fs::remove_file(self.deleted_path(id, restore.removed))?;
        }
        sync_directory(&book_dir)?;
        checkpoint(1)?;
        if self.restore_manifest(id, intent)? != next
            || self.manifest(id)? != next
            || self.restore_archive_present(id, restore)?
        {
            return Err(Error::Conflict);
        }
        self.clear_intent(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> (tempfile::TempDir, Library, OpenedBook, Uuid) {
        let root = tempfile::tempdir().unwrap();
        let library = Library::open(root.path()).unwrap();
        let mut book = library.create("Deletion", "it-IT").unwrap();
        let removed = library
            .append_chapter(&mut book, Some("Titolo"), "È 🌱")
            .unwrap();
        library.append_chapter(&mut book, None, "three").unwrap();
        (root, library, book, removed)
    }

    #[test]
    fn deletion_command_reverses_without_losing_later_prose() {
        let (_root, library, mut book, removed) = fixture();
        let before = book.manifest.clone();
        let first = before.chapters[0].id;
        let command = ChapterDeletion::prepare(&book, removed).unwrap();
        command.apply(&library, &mut book).unwrap();
        library.save_chapter(&mut book, first, "Later 🌱").unwrap();
        command.revert(&library, &mut book).unwrap();
        assert_eq!(book.manifest, before);
        assert_eq!(book.chapter_prose(first).unwrap(), "Later 🌱");
        assert_eq!(book.chapter_prose(removed).unwrap(), "È 🌱");
        library
            .save_chapter(&mut book, removed, "Revised 🌱")
            .unwrap();
        command.apply(&library, &mut book).unwrap();
        command.revert(&library, &mut book).unwrap();
        let saved = library.load(before.book.id).unwrap();
        assert_eq!(saved.manifest, before);
        assert_eq!(saved.chapter_prose(removed).unwrap(), "Revised 🌱");
        assert_eq!(saved.chapter_prose(first).unwrap(), "Later 🌱");
    }

    #[test]
    fn deletion_command_rejects_altered_archive_before_restoring() {
        let (_root, library, mut book, removed) = fixture();
        let id = book.manifest.book.id;
        let command = ChapterDeletion::prepare(&book, removed).unwrap();
        command.apply(&library, &mut book).unwrap();
        let detached = book.manifest.clone();
        let path = library.deleted_path(id, removed);
        let mut archive: DeletedChapter = toml::from_str(&regular_text(&path).unwrap()).unwrap();
        archive.chapter.title = Some("Altered title".into());
        let altered = toml::to_string_pretty(&archive).unwrap();
        fs::write(&path, &altered).unwrap();

        assert!(matches!(
            command.revert(&library, &mut book),
            Err(Error::Conflict)
        ));
        assert_eq!(library.load(id).unwrap().manifest, detached);
        assert_eq!(book.manifest, detached);
        assert_eq!(regular_text(&path).unwrap(), altered);
        assert!(!library.has_pending_save(id).unwrap());
    }

    #[test]
    fn deletion_command_rejects_stale_metadata_and_invalid_targets() {
        let (_root, library, mut book, removed) = fixture();
        let id = book.manifest.book.id;
        let command = ChapterDeletion::prepare(&book, removed).unwrap();
        let first = book.manifest.chapters[0].id;
        library
            .set_chapter_title(&mut book, first, Some("Changed"))
            .unwrap();
        assert!(matches!(
            command.apply(&library, &mut book),
            Err(Error::Conflict)
        ));
        assert_eq!(library.load(id).unwrap().manifest, book.manifest);
        assert!(matches!(
            ChapterDeletion::prepare(&book, Uuid::new_v4()),
            Err(Error::InvalidLocation)
        ));
        let mut other = library.create("Other", "en").unwrap();
        let only = other.manifest.chapters[0].id;
        assert!(matches!(
            ChapterDeletion::prepare(&other, only),
            Err(Error::InvalidStructuralEdit)
        ));
        assert!(matches!(
            command.apply(&library, &mut other),
            Err(Error::Conflict)
        ));
        assert!(!library.has_pending_save(id).unwrap());
    }

    #[test]
    fn deletion_preserves_metadata_prose_and_other_ids() {
        let (_root, library, mut book, removed) = fixture();
        let id = book.manifest.book.id;
        let before = book.manifest.clone();
        let path = library.chapter_path(id, removed).unwrap();
        let source = regular_text(&path).unwrap();
        library.delete_chapter(&mut book, removed).unwrap();
        let saved = library.load(id).unwrap();
        assert_eq!(saved.manifest, book.manifest);
        assert_eq!(
            saved.manifest.chapters,
            vec![before.chapters[0].clone(), before.chapters[2].clone()]
        );
        assert_eq!(regular_text(&path).unwrap(), source);
        let archive = regular_text(&library.deleted_path(id, removed)).unwrap();
        let record: DeletedChapter = toml::from_str(&archive).unwrap();
        assert_eq!(record.chapter, before.chapters[1]);
        assert_eq!(record.index, 1);
        assert!(!library.has_pending_save(id).unwrap());
        assert!(matches!(
            library.delete_chapter(&mut book, removed),
            Err(Error::InvalidLocation)
        ));
        let last = book.manifest.chapters[1].id;
        library.delete_chapter(&mut book, last).unwrap();
        let first = book.manifest.chapters[0].id;
        assert!(matches!(
            library.delete_chapter(&mut book, first),
            Err(Error::InvalidStructuralEdit)
        ));
        assert!(!library.has_pending_save(id).unwrap());
    }

    #[test]
    fn interrupted_deletion_recovers_at_both_checkpoints() {
        for stop in 0..2 {
            let (root, library, book, removed) = fixture();
            let id = book.manifest.book.id;
            let intent = Library::delete_intent(&book, removed).unwrap();
            library.stage_intent(id, &intent).unwrap();
            assert!(matches!(
                library.replay(id, &intent, |index| {
                    if index == stop {
                        Err(io::Error::other("simulated interruption"))
                    } else {
                        Ok(())
                    }
                }),
                Err(Error::Io(_))
            ));
            let reopened = Library::open(root.path()).unwrap();
            assert!(matches!(reopened.load(id), Err(Error::RecoveryRequired)));
            assert!(reopened.recover_pending(id).unwrap());
            assert!(!reopened.recover_pending(id).unwrap());
            let saved = reopened.load(id).unwrap();
            assert_eq!(saved.manifest.chapters.len(), 2);
            assert!(matches!(
                saved.chapter_prose(removed),
                Err(Error::InvalidLocation)
            ));
            let record = regular_text(&reopened.deleted_path(id, removed)).unwrap();
            assert_eq!(record, Library::deleted_record(&intent).unwrap());
            let source = regular_text(&reopened.chapter_path(id, removed).unwrap()).unwrap();
            assert_eq!(crate::markdown::decode(&source).unwrap(), "È 🌱");
        }
    }

    #[test]
    fn deletion_recovery_refuses_source_or_archive_conflicts() {
        for archive_conflict in [false, true] {
            let (_root, library, book, removed) = fixture();
            let id = book.manifest.book.id;
            let intent = Library::delete_intent(&book, removed).unwrap();
            library.stage_intent(id, &intent).unwrap();
            let path = if archive_conflict {
                library.deleted_path(id, removed)
            } else {
                library.chapter_path(id, removed).unwrap()
            };
            fs::write(&path, "external").unwrap();
            assert!(matches!(library.recover_pending(id), Err(Error::Conflict)));
            assert_eq!(regular_text(&path).unwrap(), "external");
            assert_eq!(library.manifest(id).unwrap(), book.manifest);
            assert!(library.has_pending_save(id).unwrap());
        }
    }

    #[test]
    fn restoration_preserves_identity_title_prose_and_later_edits() {
        let (_root, library, mut book, removed) = fixture();
        let id = book.manifest.book.id;
        let before = book.manifest.clone();
        let chapter_path = library.chapter_path(id, removed).unwrap();
        let source = regular_text(&chapter_path).unwrap();
        library.delete_chapter(&mut book, removed).unwrap();
        let first = book.manifest.chapters[0].id;
        library
            .save_chapter(&mut book, first, "Later edit")
            .unwrap();
        library.restore_deleted_chapter(&mut book, removed).unwrap();
        assert_eq!(book.manifest, before);
        assert_eq!(book.chapter_prose(first).unwrap(), "Later edit");
        assert_eq!(book.chapter_prose(removed).unwrap(), "È 🌱");
        assert_eq!(regular_text(&chapter_path).unwrap(), source);
        assert!(!library.deleted_path(id, removed).exists());
        assert!(!library.has_pending_save(id).unwrap());
        assert!(matches!(
            library.restore_deleted_chapter(&mut book, removed),
            Err(Error::Io(_))
        ));
        let saved = library.load(id).unwrap();
        assert_eq!(saved.manifest, before);
        library
            .set_chapter_title(&mut book, removed, Some("New title"))
            .unwrap();
        library.move_chapter(&mut book, removed, 2).unwrap();
        library.delete_chapter(&mut book, removed).unwrap();
        library.restore_deleted_chapter(&mut book, removed).unwrap();
        assert_eq!(book.manifest.chapters[2].id, removed);
        assert_eq!(
            book.manifest.chapters[2].title.as_deref(),
            Some("New title")
        );
    }

    #[test]
    fn interrupted_restoration_recovers_at_both_checkpoints() {
        for stop in 0..2 {
            let (root, library, mut book, removed) = fixture();
            let id = book.manifest.book.id;
            let before = book.manifest.clone();
            library.delete_chapter(&mut book, removed).unwrap();
            let intent = library.restore_intent(&book, removed).unwrap();
            library.stage_intent(id, &intent).unwrap();
            assert!(matches!(
                library.replay(id, &intent, |index| {
                    if index == stop {
                        Err(io::Error::other("simulated interruption"))
                    } else {
                        Ok(())
                    }
                }),
                Err(Error::Io(_))
            ));
            let reopened = Library::open(root.path()).unwrap();
            assert!(matches!(reopened.load(id), Err(Error::RecoveryRequired)));
            assert!(reopened.recover_pending(id).unwrap());
            assert!(!reopened.recover_pending(id).unwrap());
            let saved = reopened.load(id).unwrap();
            assert_eq!(saved.manifest, before);
            assert_eq!(saved.chapter_prose(removed).unwrap(), "È 🌱");
            assert!(!reopened.deleted_path(id, removed).exists());
        }
    }

    #[test]
    fn restoration_rejects_conflicts_without_overwriting() {
        for archive_conflict in [false, true] {
            let (_root, library, mut book, removed) = fixture();
            let id = book.manifest.book.id;
            library.delete_chapter(&mut book, removed).unwrap();
            let intent = library.restore_intent(&book, removed).unwrap();
            library.stage_intent(id, &intent).unwrap();
            let path = if archive_conflict {
                library.deleted_path(id, removed)
            } else {
                library.chapter_path(id, removed).unwrap()
            };
            fs::write(&path, "external").unwrap();
            assert!(matches!(library.recover_pending(id), Err(Error::Conflict)));
            assert_eq!(regular_text(&path).unwrap(), "external");
            assert_eq!(library.manifest(id).unwrap(), book.manifest);
            assert!(library.has_pending_save(id).unwrap());
        }
    }
}
