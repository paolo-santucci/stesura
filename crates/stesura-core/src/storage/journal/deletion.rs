//! Recoverable deletion and restoration of a chapter on the generalised
//! journal (FR-13, FR-15, AD-05).
//!
//! Deleting writes the `.deleted-<uuid>.toml` archive (schema version 2) and
//! then the manifest without the chapter; no chapter file is written or
//! removed, so the Markdown stays in place for the restore. Restoring removes
//! the archive and then writes the manifest with the chapter back at its
//! archived index. Each operation is one `record::Intent` of two writes,
//! manifest last, applied by `Library::apply_intent`. `validate_delete` and
//! `validate_restore` re-check an intent read from disk against the same
//! relation between archive and manifests that the builders establish.
//!
//! The version-1 replay helpers below (`DeleteWrite`, `RestoreWrite`,
//! `delete_manifest`, `replay_delete`, `restore_manifest`, `replay_restore`)
//! stay only because `journal.rs` still dispatches its legacy `Intent` to them
//! and one of its tests builds a `RestoreWrite`; no builder produces such an
//! intent any more. They go with the legacy journal in TASK-40.

use super::record::{self, FileWrite, OperationKind};
use super::*;

/// Schema version of the deleted-chapter archive (AD-03).
const ARCHIVE_SCHEMA_VERSION: u32 = 2;

/// Reads `schema_version` alone, so an archive of another version is told
/// apart from a corrupt one before the strict parse.
#[derive(Deserialize)]
struct VersionProbe {
    schema_version: i64,
}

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
    schema_version: u32,
    chapter: Chapter,
    index: usize,
}

impl DeletedChapter {
    /// Parses the text of an archive, checking its version first.
    ///
    /// # Errors
    ///
    /// [`Error::UnsupportedVersion`] for a non-negative version other than 2;
    /// [`Error::CorruptJournal`] for text that is not TOML, a missing or
    /// negative version, or a strict-parse failure. Parser messages quote the
    /// text and are dropped.
    fn parse(source: &str) -> Result<Self> {
        let probe: VersionProbe = toml::from_str(source).map_err(|_| Error::CorruptJournal)?;
        if probe.schema_version < 0 {
            return Err(Error::CorruptJournal);
        }
        if probe.schema_version != i64::from(ARCHIVE_SCHEMA_VERSION) {
            return Err(Error::UnsupportedVersion);
        }
        toml::from_str(source).map_err(|_| Error::CorruptJournal)
    }

    fn to_source(&self) -> Result<String> {
        toml::to_string_pretty(self).map_err(|_| Error::Serialization)
    }
}

/// The manifest that results from removing the archived chapter from `before`.
///
/// # Errors
///
/// [`Error::CorruptJournal`] when the archive does not describe the chapter
/// `removed` at its recorded index in `before`, or when removing it would
/// empty the book.
fn deleted_manifest(
    before: &Manifest,
    archive: &DeletedChapter,
    removed: Uuid,
) -> Result<Manifest> {
    if archive.chapter.id != removed
        || before.chapters.len() <= 1
        || before.chapters.get(archive.index) != Some(&archive.chapter)
    {
        return Err(Error::CorruptJournal);
    }
    let mut next = before.clone();
    next.chapters.remove(archive.index);
    Ok(next)
}

/// The manifest that results from inserting the archived chapter into `before`.
///
/// # Errors
///
/// [`Error::CorruptJournal`] when the archived chapter is not the chapter
/// `removed`, is not a well-formed chapter entry, is already listed in
/// `before`, or its index lies past the end of the chapter list.
fn restored_manifest(
    before: &Manifest,
    archive: &DeletedChapter,
    removed: Uuid,
) -> Result<Manifest> {
    let chapter = &archive.chapter;
    if chapter.id != removed
        || chapter.kind != ChapterKind::Chapter
        || chapter.file != chapter_file(chapter.id)
        || !recorded_title_is_valid(chapter)
        || archive.index > before.chapters.len()
        || before.chapters.iter().any(|listed| listed.id == chapter.id)
    {
        return Err(Error::CorruptJournal);
    }
    let mut next = before.clone();
    next.chapters.insert(archive.index, chapter.clone());
    Ok(next)
}

/// The chapter whose archive an intent writes or removes, with its archive
/// write and its manifest write, for an intent of exactly the shape the
/// builders produce: the archive first, the manifest last, nothing else.
fn archive_and_manifest(
    intent: &record::Intent,
    operation: OperationKind,
) -> Result<(Uuid, &FileWrite, &FileWrite)> {
    let [archive, manifest] = intent.writes.as_slice() else {
        return Err(Error::CorruptJournal);
    };
    let BookFile::DeletedChapter(removed) = archive.file else {
        return Err(Error::CorruptJournal);
    };
    if intent.operation != operation || manifest.file != BookFile::Manifest {
        return Err(Error::CorruptJournal);
    }
    Ok((removed, archive, manifest))
}

/// The manifests before and after a manifest write.
fn manifest_pair(write: &FileWrite) -> Result<(Manifest, Manifest)> {
    let (Some(before), Some(after)) = (&write.before, &write.after) else {
        return Err(Error::CorruptJournal);
    };
    let before = Manifest::parse(before).map_err(|_| Error::CorruptJournal)?;
    let after = Manifest::parse(after).map_err(|_| Error::CorruptJournal)?;
    before.validate().map_err(|_| Error::CorruptJournal)?;
    Ok((before, after))
}

/// Re-checks a delete intent: an archive created at version 2 that describes
/// the chapter at its index in the before manifest, and an after manifest
/// equal to the before manifest without that chapter. No chapter file is
/// written (the structural rules of `Intent::validate` already refuse
/// removing one).
///
/// # Errors
///
/// [`Error::UnsupportedVersion`] for an archive of another version;
/// [`Error::CorruptJournal`] for any other deviation.
#[allow(dead_code)] // Wired into the per-kind dispatch by TASK-34.
pub(super) fn validate_delete(intent: &record::Intent) -> Result<()> {
    let (removed, archive, manifest) = archive_and_manifest(intent, OperationKind::Delete)?;
    let (None, Some(source)) = (&archive.before, &archive.after) else {
        return Err(Error::CorruptJournal);
    };
    let record = DeletedChapter::parse(source)?;
    let (before, after) = manifest_pair(manifest)?;
    if deleted_manifest(&before, &record, removed)? != after {
        return Err(Error::CorruptJournal);
    }
    Ok(())
}

/// Re-checks a restore intent: the archive removed is a version 2 archive of
/// the chapter, and the after manifest equals the before manifest with that
/// chapter inserted at the archived index.
///
/// # Errors
///
/// [`Error::UnsupportedVersion`] for an archive of another version;
/// [`Error::CorruptJournal`] for any other deviation.
#[allow(dead_code)] // Wired into the per-kind dispatch by TASK-34.
pub(super) fn validate_restore(intent: &record::Intent) -> Result<()> {
    let (removed, archive, manifest) = archive_and_manifest(intent, OperationKind::Restore)?;
    let (Some(source), None) = (&archive.before, &archive.after) else {
        return Err(Error::CorruptJournal);
    };
    let record = DeletedChapter::parse(source)?;
    let (before, after) = manifest_pair(manifest)?;
    if restored_manifest(&before, &record, removed)? != after {
        return Err(Error::CorruptJournal);
    }
    Ok(())
}

/// A restore ready to apply: the intent and what the caller's `OpenedBook`
/// must hold once it has been applied.
struct Restoration {
    intent: record::Intent,
    next: Manifest,
    index: usize,
    source: String,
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
    /// Builds the intent that deletes chapter `removed` from the book as the
    /// caller opened it, with the manifest the book will have afterwards.
    ///
    /// The before text of the manifest write is the text the baseline recorded
    /// at load, so a manifest changed outside Stesura since then is refused by
    /// `apply_intent`, not rewritten. Nothing is read from or written to disk.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidLocation`] for an unknown chapter;
    /// [`Error::InvalidStructuralEdit`] when it is the last chapter;
    /// [`Error::InvalidBook`] when the baseline holds no manifest text;
    /// [`Error::Serialization`] when encoding fails.
    fn deletion_intent(opened: &OpenedBook, removed: Uuid) -> Result<(record::Intent, Manifest)> {
        let index = opened.chapter_index(removed)?;
        if opened.manifest.chapters.len() <= 1 {
            return Err(Error::InvalidStructuralEdit);
        }
        let manifest_before = opened
            .baseline
            .text(BookFile::Manifest)
            .ok_or(Error::InvalidBook)?;
        let archive = DeletedChapter {
            schema_version: ARCHIVE_SCHEMA_VERSION,
            chapter: opened.manifest.chapters[index].clone(),
            index,
        };
        let next = deleted_manifest(&opened.manifest, &archive, removed)?;
        let intent = record::Intent::new(
            OperationKind::Delete,
            vec![
                FileWrite {
                    file: BookFile::DeletedChapter(removed),
                    before: None,
                    after: Some(archive.to_source()?),
                },
                FileWrite {
                    file: BookFile::Manifest,
                    before: Some(manifest_before.to_owned()),
                    after: Some(toml::to_string_pretty(&next).map_err(|_| Error::Serialization)?),
                },
            ],
        );
        Ok((intent, next))
    }

    /// Builds the intent that restores chapter `removed` from its archive.
    ///
    /// The archive and the chapter file are read from disk, because the
    /// deletion may belong to an earlier session. The archive is the before
    /// text of the archive write, so recovery refuses to remove an archive that
    /// changed after this read. The manifest write is built against the
    /// baseline's manifest text, as in `deletion_intent`.
    ///
    /// # Errors
    ///
    /// [`Error::Io`] (`NotFound`) when there is no archive or no chapter file
    /// for `removed`; [`Error::UnsupportedVersion`] for an archive of another
    /// version; [`Error::CorruptJournal`] for an archive that is malformed or
    /// does not fit the manifest; [`Error::InvalidBook`] for a file that is not
    /// a regular file or when the baseline holds no manifest text; other read
    /// and encoding errors.
    fn restoration(&self, opened: &OpenedBook, removed: Uuid) -> Result<Restoration> {
        let book_dir = self.books.join(opened.manifest.book.id.to_string());
        let archive_source = BookFile::DeletedChapter(removed)
            .read_text(&book_dir)?
            .ok_or(Error::InvalidBook)?;
        let archive = DeletedChapter::parse(&archive_source)?;
        let next = restored_manifest(&opened.manifest, &archive, removed)?;
        // The restored entry must point at a chapter file that exists.
        let source = BookFile::Chapter(removed)
            .read_text(&book_dir)?
            .ok_or(Error::InvalidBook)?;
        let manifest_before = opened
            .baseline
            .text(BookFile::Manifest)
            .ok_or(Error::InvalidBook)?;
        let intent = record::Intent::new(
            OperationKind::Restore,
            vec![
                FileWrite {
                    file: BookFile::DeletedChapter(removed),
                    before: Some(archive_source),
                    after: None,
                },
                FileWrite {
                    file: BookFile::Manifest,
                    before: Some(manifest_before.to_owned()),
                    after: Some(toml::to_string_pretty(&next).map_err(|_| Error::Serialization)?),
                },
            ],
        );
        Ok(Restoration {
            intent,
            next,
            index: archive.index,
            source,
        })
    }

    /// Detach a chapter without destroying its Markdown, identity or title.
    /// The archive is a recovery record; structural Undo is not exposed yet.
    ///
    /// The archive and the manifest are written through the generalised
    /// journal, manifest last; the chapter file is neither written nor removed.
    /// `opened` is updated only once the intent has been applied and cleared.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidLocation`] for an unknown chapter;
    /// [`Error::InvalidStructuralEdit`] for the last chapter;
    /// [`Error::ExternalChange`] when a file the book was loaded from changed
    /// since, or the archive path is already taken (nothing is lost: the
    /// intended texts are retained); [`Error::RecoveryRequired`] when an intent
    /// is pending; other errors from the journal. After an error past staging,
    /// run `recover_intent`.
    pub fn delete_chapter(&self, opened: &mut OpenedBook, removed: Uuid) -> Result<()> {
        let index = opened.chapter_index(removed)?;
        let (intent, next) = Self::deletion_intent(opened, removed)?;
        self.apply_intent(opened.manifest.book.id, &mut opened.baseline, &intent)?;
        opened.manifest = next;
        opened.markdown.remove(index);
        Ok(())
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
            schema_version: ARCHIVE_SCHEMA_VERSION,
            chapter: intent.manifest.chapters[index].clone(),
            index,
        };
        record.to_source()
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
    ///
    /// The archive is removed and the manifest rewritten with the chapter back
    /// at its archived index, through the generalised journal.
    ///
    /// # Errors
    ///
    /// [`Error::Io`] (`NotFound`) when no archive exists for `removed`;
    /// [`Error::UnsupportedVersion`] for an archive of another version;
    /// [`Error::CorruptJournal`] for an archive that does not fit the manifest;
    /// [`Error::ExternalChange`] when a file the book was loaded from changed
    /// since; [`Error::RecoveryRequired`] when an intent is pending; other
    /// errors from the journal. After an error past staging, run
    /// `recover_intent`.
    pub fn restore_deleted_chapter(&self, opened: &mut OpenedBook, removed: Uuid) -> Result<()> {
        self.restore_deleted_chapter_matching(opened, removed, None)
    }

    fn restore_deleted_chapter_matching(
        &self,
        opened: &mut OpenedBook,
        removed: Uuid,
        expected: Option<&Manifest>,
    ) -> Result<()> {
        let restoration = self.restoration(opened, removed)?;
        // Validate the archived identity, title and position against the
        // command before publishing any intent or changing the manifest.
        if expected.is_some_and(|target| target != &restoration.next) {
            return Err(Error::Conflict);
        }
        self.apply_intent(
            opened.manifest.book.id,
            &mut opened.baseline,
            &restoration.intent,
        )?;
        // The restored chapter is part of the manifest again, so a later change
        // to its file must be detected.
        opened
            .baseline
            .record(BookFile::Chapter(removed), Some(restoration.source.clone()));
        opened.manifest = restoration.next;
        opened
            .markdown
            .insert(restoration.index, restoration.source);
        Ok(())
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
    use crate::storage::journal::fault;
    use crate::storage::tests::snapshot;

    /// Fault points of one delete or restore: intent staged, archive staged and
    /// published, manifest staged and published, intent cleared.
    const STEPS: usize = 6;

    fn fixture() -> (tempfile::TempDir, Library, OpenedBook, Uuid) {
        let root = tempfile::tempdir().unwrap();
        let library = Library::open(root.path()).unwrap();
        let mut book = library.create("Deletion", "it-IT").unwrap();
        let removed = library
            .append_chapter(&mut book, Some("Titolo"), "È 🌱")
            .unwrap();
        library.append_chapter(&mut book, None, "three").unwrap();
        // The legacy mutators do not refresh the baseline; reload so that it
        // describes the disk the generalised journal verifies.
        let book = library.load(book.manifest.book.id).unwrap();
        (root, library, book, removed)
    }

    fn book_dir(library: &Library, book: &OpenedBook) -> PathBuf {
        library.books.join(book.manifest.book.id.to_string())
    }

    #[test]
    fn deletion_command_reverses_without_losing_later_prose() {
        let (_root, library, mut book, removed) = fixture();
        let id = book.manifest.book.id;
        let before = book.manifest.clone();
        let first = before.chapters[0].id;
        let command = ChapterDeletion::prepare(&book, removed).unwrap();
        command.apply(&library, &mut book).unwrap();
        library.save_chapter(&mut book, first, "Later 🌱").unwrap();
        book = library.load(id).unwrap();
        command.revert(&library, &mut book).unwrap();
        assert_eq!(book.manifest, before);
        assert_eq!(book.chapter_prose(first).unwrap(), "Later 🌱");
        assert_eq!(book.chapter_prose(removed).unwrap(), "È 🌱");
        // The restoration does not refresh the handle's document or baseline yet.
        book = library.load(id).unwrap();
        library
            .save_chapter(&mut book, removed, "Revised 🌱")
            .unwrap();
        book = library.load(id).unwrap();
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
        assert_eq!(record.schema_version, 2);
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
    fn delete_then_restore_round_trips_manifest_order_and_chapter_bytes() {
        let (_root, library, mut book, removed) = fixture();
        let id = book.manifest.book.id;
        let dir = book_dir(&library, &book);
        let manifest_bytes = fs::read(dir.join("book.toml")).unwrap();
        let chapter_path = dir.join(BookFile::Chapter(removed).relative_path());
        let chapter_bytes = fs::read(&chapter_path).unwrap();
        let before = book.manifest.clone();

        library.delete_chapter(&mut book, removed).unwrap();
        assert_eq!(book.manifest.chapters.len(), 2);
        assert_ne!(fs::read(dir.join("book.toml")).unwrap(), manifest_bytes);
        library.restore_deleted_chapter(&mut book, removed).unwrap();

        assert_eq!(book.manifest, before);
        assert_eq!(fs::read(dir.join("book.toml")).unwrap(), manifest_bytes);
        assert_eq!(fs::read(&chapter_path).unwrap(), chapter_bytes);
        assert!(!library.deleted_path(id, removed).exists());
        assert!(!library.has_pending_save(id).unwrap());
        assert_eq!(library.load(id).unwrap().manifest, before);
    }

    #[test]
    fn delete_and_restore_reach_every_journal_fault_point() {
        let (_root, library, mut book, removed) = fixture();
        fault::fail_at(usize::MAX);
        library.delete_chapter(&mut book, removed).unwrap();
        assert_eq!(fault::points(), STEPS);
        fault::fail_at(usize::MAX);
        library.restore_deleted_chapter(&mut book, removed).unwrap();
        assert_eq!(fault::points(), STEPS);
    }

    #[test]
    fn interrupted_deletion_recovers_at_every_journal_step() {
        for step in 1..=STEPS {
            let (root, library, mut book, removed) = fixture();
            let id = book.manifest.book.id;
            let before = book.manifest.clone();
            let archive = Library::deletion_intent(&book, removed).unwrap().0.writes[0]
                .after
                .clone()
                .unwrap();
            fault::fail_at(step);
            assert!(
                matches!(
                    library.delete_chapter(&mut book, removed),
                    Err(Error::Io(_))
                ),
                "step {step}"
            );
            // A failed run leaves the caller's state describing the disk it started from.
            assert_eq!(book.manifest, before, "step {step}");
            let reopened = Library::open(root.path()).unwrap();
            // The last fault point comes after the intent was cleared.
            if step < STEPS {
                assert!(matches!(reopened.load(id), Err(Error::RecoveryRequired)));
                assert_eq!(
                    reopened.recover_intent(id).unwrap(),
                    RecoveryOutcome::Replayed,
                    "step {step}"
                );
            }
            assert_eq!(
                reopened.recover_intent(id).unwrap(),
                RecoveryOutcome::NothingPending
            );
            let saved = reopened.load(id).unwrap();
            assert_eq!(saved.manifest.chapters.len(), 2);
            assert!(matches!(
                saved.chapter_prose(removed),
                Err(Error::InvalidLocation)
            ));
            let record = regular_text(&reopened.deleted_path(id, removed)).unwrap();
            assert_eq!(record, archive);
            let source = regular_text(&reopened.chapter_path(id, removed).unwrap()).unwrap();
            assert_eq!(crate::markdown::decode(&source).unwrap(), "È 🌱");
        }
    }

    #[test]
    fn deletion_recovery_keeps_both_versions_of_a_diverged_archive() {
        let (_root, library, mut book, removed) = fixture();
        let id = book.manifest.book.id;
        let before = book.manifest.clone();
        fault::fail_at(1);
        assert!(library.delete_chapter(&mut book, removed).is_err());
        let path = library.deleted_path(id, removed);
        fs::write(&path, "external").unwrap();

        assert_eq!(
            library.recover_intent(id).unwrap(),
            RecoveryOutcome::KeptBoth { retained: 2 }
        );
        assert_eq!(regular_text(&path).unwrap(), "external");
        assert_eq!(library.manifest(id).unwrap(), before);
        assert!(!library.has_pending_save(id).unwrap());
        assert_eq!(library.load(id).unwrap().manifest, before);
    }

    #[test]
    fn deletion_recovery_never_rewrites_an_externally_edited_chapter_file() {
        let (_root, library, mut book, removed) = fixture();
        let id = book.manifest.book.id;
        fault::fail_at(1);
        assert!(library.delete_chapter(&mut book, removed).is_err());
        let path = library.chapter_path(id, removed).unwrap();
        fs::write(&path, "external").unwrap();

        assert_eq!(
            library.recover_intent(id).unwrap(),
            RecoveryOutcome::Replayed
        );
        assert_eq!(regular_text(&path).unwrap(), "external");
        assert_eq!(library.load(id).unwrap().manifest.chapters.len(), 2);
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
        book = library.load(id).unwrap();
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
        // The restoration does not refresh the handle's baseline yet.
        book = saved;
        library
            .set_chapter_title(&mut book, removed, Some("New title"))
            .unwrap();
        library.move_chapter(&mut book, removed, 2).unwrap();
        book = library.load(id).unwrap();
        library.delete_chapter(&mut book, removed).unwrap();
        library.restore_deleted_chapter(&mut book, removed).unwrap();
        assert_eq!(book.manifest.chapters[2].id, removed);
        assert_eq!(
            book.manifest.chapters[2].title.as_deref(),
            Some("New title")
        );
    }

    #[test]
    fn interrupted_restoration_recovers_at_every_journal_step() {
        for step in 1..=STEPS {
            let (root, library, mut book, removed) = fixture();
            let id = book.manifest.book.id;
            let before = book.manifest.clone();
            library.delete_chapter(&mut book, removed).unwrap();
            let detached = book.manifest.clone();
            fault::fail_at(step);
            assert!(
                matches!(
                    library.restore_deleted_chapter(&mut book, removed),
                    Err(Error::Io(_))
                ),
                "step {step}"
            );
            assert_eq!(book.manifest, detached, "step {step}");
            let reopened = Library::open(root.path()).unwrap();
            // The last fault point comes after the intent was cleared.
            if step < STEPS {
                assert!(matches!(reopened.load(id), Err(Error::RecoveryRequired)));
                assert_eq!(
                    reopened.recover_intent(id).unwrap(),
                    RecoveryOutcome::Replayed,
                    "step {step}"
                );
            }
            assert_eq!(
                reopened.recover_intent(id).unwrap(),
                RecoveryOutcome::NothingPending
            );
            let saved = reopened.load(id).unwrap();
            assert_eq!(saved.manifest, before);
            assert_eq!(saved.chapter_prose(removed).unwrap(), "È 🌱");
            assert!(!reopened.deleted_path(id, removed).exists());
        }
    }

    #[test]
    fn restoration_recovery_keeps_both_versions_of_a_diverged_archive() {
        let (_root, library, mut book, removed) = fixture();
        let id = book.manifest.book.id;
        library.delete_chapter(&mut book, removed).unwrap();
        fault::fail_at(1);
        assert!(library.restore_deleted_chapter(&mut book, removed).is_err());
        let path = library.deleted_path(id, removed);
        fs::write(&path, "external").unwrap();

        assert_eq!(
            library.recover_intent(id).unwrap(),
            RecoveryOutcome::KeptBoth { retained: 1 }
        );
        assert_eq!(regular_text(&path).unwrap(), "external");
        assert_eq!(library.manifest(id).unwrap(), book.manifest);
        assert!(!library.has_pending_save(id).unwrap());
        assert_eq!(library.load(id).unwrap().manifest, book.manifest);
    }

    #[test]
    fn restoration_recovery_never_rewrites_an_externally_edited_chapter_file() {
        let (_root, library, mut book, removed) = fixture();
        let id = book.manifest.book.id;
        let before = book.manifest.clone();
        library.delete_chapter(&mut book, removed).unwrap();
        fault::fail_at(1);
        assert!(library.restore_deleted_chapter(&mut book, removed).is_err());
        let path = library.chapter_path(id, removed).unwrap();
        fs::write(&path, "external").unwrap();

        assert_eq!(
            library.recover_intent(id).unwrap(),
            RecoveryOutcome::Replayed
        );
        assert_eq!(regular_text(&path).unwrap(), "external");
        assert_eq!(library.load(id).unwrap().manifest, before);
    }

    #[test]
    fn builders_write_the_archive_then_the_manifest_and_never_a_chapter() {
        let (_root, library, mut book, removed) = fixture();
        let dir = book_dir(&library, &book);
        let chapter_path = dir.join(BookFile::Chapter(removed).relative_path());
        let chapter_bytes = fs::read(&chapter_path).unwrap();

        let (delete, _) = Library::deletion_intent(&book, removed).unwrap();
        assert_eq!(delete.operation, OperationKind::Delete);
        let files: Vec<_> = delete.writes.iter().map(|write| write.file).collect();
        assert_eq!(
            files,
            vec![BookFile::DeletedChapter(removed), BookFile::Manifest]
        );
        delete.validate().unwrap();
        validate_delete(&delete).unwrap();

        library.delete_chapter(&mut book, removed).unwrap();
        let restore = library.restoration(&book, removed).unwrap().intent;
        assert_eq!(restore.operation, OperationKind::Restore);
        let files: Vec<_> = restore.writes.iter().map(|write| write.file).collect();
        assert_eq!(
            files,
            vec![BookFile::DeletedChapter(removed), BookFile::Manifest]
        );
        assert!(restore.writes[0].after.is_none());
        restore.validate().unwrap();
        validate_restore(&restore).unwrap();
        assert_eq!(fs::read(&chapter_path).unwrap(), chapter_bytes);
    }

    #[test]
    fn archive_differing_from_the_intent_is_corrupt() {
        let (_root, library, mut book, removed) = fixture();
        let (delete, _) = Library::deletion_intent(&book, removed).unwrap();
        let archive_of = |intent: &record::Intent, index: usize| -> DeletedChapter {
            let source = intent.writes[index]
                .before
                .as_deref()
                .or(intent.writes[index].after.as_deref());
            toml::from_str(source.unwrap()).unwrap()
        };
        let retitled = |mut intent: record::Intent, index: usize| {
            let mut archive = archive_of(&intent, 0);
            if index == 0 {
                archive.chapter.title = Some("Altered title".into());
            } else {
                archive.index = 0;
            }
            let source = archive.to_source().unwrap();
            if intent.operation == OperationKind::Delete {
                intent.writes[0].after = Some(source);
            } else {
                intent.writes[0].before = Some(source);
            }
            intent
        };
        for index in [0, 1] {
            assert!(
                matches!(
                    validate_delete(&retitled(delete.clone(), index)),
                    Err(Error::CorruptJournal)
                ),
                "delete {index}"
            );
        }
        let mut swapped = delete.clone();
        swapped.writes.swap(0, 1);
        assert!(matches!(
            validate_delete(&swapped),
            Err(Error::CorruptJournal)
        ));
        assert!(matches!(
            validate_restore(&delete),
            Err(Error::CorruptJournal)
        ));

        library.delete_chapter(&mut book, removed).unwrap();
        let restore = library.restoration(&book, removed).unwrap().intent;
        for index in [0, 1] {
            assert!(
                matches!(
                    validate_restore(&retitled(restore.clone(), index)),
                    Err(Error::CorruptJournal)
                ),
                "restore {index}"
            );
        }
        assert!(matches!(
            validate_delete(&restore),
            Err(Error::CorruptJournal)
        ));
    }

    #[test]
    fn archive_of_another_version_is_unsupported() {
        let (_root, library, mut book, removed) = fixture();
        let id = book.manifest.book.id;
        let (mut delete, _) = Library::deletion_intent(&book, removed).unwrap();
        let archive = delete.writes[0].after.clone().unwrap();
        assert!(archive.contains("schema_version = 2"));
        let third = archive.replace("schema_version = 2", "schema_version = 3");
        delete.writes[0].after = Some(third.clone());
        assert!(matches!(
            validate_delete(&delete),
            Err(Error::UnsupportedVersion)
        ));

        library.delete_chapter(&mut book, removed).unwrap();
        let path = library.deleted_path(id, removed);
        fs::write(&path, &third).unwrap();
        let dir = book_dir(&library, &book);
        let untouched = snapshot(&dir);
        assert!(matches!(
            library.restore_deleted_chapter(&mut book, removed),
            Err(Error::UnsupportedVersion)
        ));
        assert_eq!(snapshot(&dir), untouched);
        assert!(!library.has_pending_save(id).unwrap());

        let mut restore = {
            fs::write(&path, &archive).unwrap();
            library.restoration(&book, removed).unwrap().intent
        };
        restore.writes[0].before = Some(third);
        assert!(matches!(
            validate_restore(&restore),
            Err(Error::UnsupportedVersion)
        ));
    }

    #[test]
    fn external_manifest_change_refuses_delete_and_restore_without_writing() {
        let (_root, library, mut book, removed) = fixture();
        let dir = book_dir(&library, &book);
        let manifest_path = dir.join("book.toml");
        let edit_manifest = || {
            let mut source = fs::read_to_string(&manifest_path).unwrap();
            source.push_str("# edited elsewhere\n");
            fs::write(&manifest_path, source).unwrap();
        };

        edit_manifest();
        let untouched = snapshot(&dir);
        assert!(matches!(
            library.delete_chapter(&mut book, removed),
            Err(Error::ExternalChange)
        ));
        assert_eq!(snapshot(&dir), untouched);
        assert_eq!(book.manifest.chapters.len(), 3);

        let (_root, library, mut book, removed) = fixture();
        let dir = book_dir(&library, &book);
        let manifest_path = dir.join("book.toml");
        library.delete_chapter(&mut book, removed).unwrap();
        let mut source = fs::read_to_string(&manifest_path).unwrap();
        source.push_str("# edited elsewhere\n");
        fs::write(&manifest_path, source).unwrap();
        let untouched = snapshot(&dir);
        assert!(matches!(
            library.restore_deleted_chapter(&mut book, removed),
            Err(Error::ExternalChange)
        ));
        assert_eq!(snapshot(&dir), untouched);
        assert_eq!(book.manifest.chapters.len(), 2);
    }
}
