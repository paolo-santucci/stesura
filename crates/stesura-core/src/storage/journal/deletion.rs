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

use super::record::{self, FileWrite, OperationKind};
use super::*;
use crate::storage::toml_doc::parse_versioned;
use toml_edit::{value, DocumentMut, Item, Table};

/// Schema version of the deleted-chapter archive (AD-03).
const ARCHIVE_SCHEMA_VERSION: u32 = 2;

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct DeletedChapter {
    schema_version: u32,
    pub(super) chapter: Chapter,
    pub(super) index: usize,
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
    pub(super) fn parse(source: &str) -> Result<Self> {
        parse_versioned(source, ARCHIVE_SCHEMA_VERSION, Error::CorruptJournal)?;
        toml::from_str(source).map_err(|_| Error::CorruptJournal)
    }

    /// The typed archive as TOML. Production code writes [`archive_source`],
    /// which keeps the chapter entry verbatim; this form has no unknown keys.
    #[cfg(test)]
    fn to_source(&self) -> Result<String> {
        toml::to_string_pretty(self).map_err(|_| Error::Serialization)
    }
}

/// The archive text for the chapter entry `entry` that sat at `index`: the
/// entry is copied as it stands in the manifest, so keys this build does not
/// know come back with a restore.
pub(super) fn archive_source(index: usize, entry: &Table) -> Result<String> {
    let index = i64::try_from(index).map_err(|_| Error::Serialization)?;
    let mut archive = DocumentMut::new();
    archive.insert("schema_version", value(i64::from(ARCHIVE_SCHEMA_VERSION)));
    archive.insert("index", value(index));
    archive.insert("chapter", Item::Table(entry.clone()));
    Ok(archive.to_string())
}

/// The `[chapter]` entry of an archive, verbatim, for the manifest rewrite.
///
/// # Errors
///
/// [`Error::CorruptJournal`] when the text is not TOML or has no `[chapter]`
/// table; the archive has been parsed already, so this is a defensive check.
fn archived_entry(source: &str) -> Result<Table> {
    let archive = source
        .parse::<DocumentMut>()
        .map_err(|_| Error::CorruptJournal)?;
    archive
        .get("chapter")
        .and_then(Item::as_table)
        .cloned()
        .ok_or(Error::CorruptJournal)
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
/// `before`. An index past the end of the chapter list is not an error: other
/// chapters may have been deleted since, and the chapter then goes last.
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
        || before.chapters.iter().any(|listed| listed.id == chapter.id)
    {
        return Err(Error::CorruptJournal);
    }
    let mut next = before.clone();
    let index = archive.index.min(next.chapters.len());
    next.chapters.insert(index, chapter.clone());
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
pub(super) fn manifest_pair(write: &FileWrite) -> Result<(Manifest, Manifest)> {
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
            return Err(Error::ExternalChange);
        }
        library.delete_chapter(book, self.removed)
    }

    /// Undo the deletion without overwriting subsequent active chapter edits.
    ///
    /// # Errors
    /// Rejects unexpected metadata, a mismatching archive or storage conflicts.
    pub fn revert(&self, library: &Library, book: &mut OpenedBook) -> Result<()> {
        if book.manifest != self.after {
            return Err(Error::ExternalChange);
        }
        library.restore_deleted_chapter_matching(book, self.removed, Some(&self.before))
    }
}

/// A reversible restoration of a chapter from its deletion archive, which may
/// belong to an earlier session. The inverse of [`ChapterDeletion`].
#[derive(Clone, Debug)]
pub struct ChapterRestoration {
    before: Manifest,
    after: Manifest,
    chapter: Uuid,
}

impl ChapterRestoration {
    /// Prepares the restoration from the archive on disk. Nothing is written.
    ///
    /// # Errors
    /// [`Error::Io`] (`NotFound`) when there is no archive or no chapter file,
    /// and the other errors of reading an archive: see
    /// [`Library::restore_deleted_chapter`].
    pub fn prepare(library: &Library, book: &OpenedBook, chapter: Uuid) -> Result<Self> {
        let restoration = library.restoration(book, chapter)?;
        Ok(Self {
            before: book.manifest.clone(),
            after: restoration.next,
            chapter,
        })
    }

    /// Applies or redoes the restoration.
    ///
    /// # Errors
    /// [`Error::ExternalChange`] for unexpected metadata or an archive that no
    /// longer says the same; storage conflicts and I/O errors.
    pub fn apply(&self, library: &Library, book: &mut OpenedBook) -> Result<()> {
        if book.manifest != self.before {
            return Err(Error::ExternalChange);
        }
        library.restore_deleted_chapter_matching(book, self.chapter, Some(&self.after))
    }

    /// Undoes the restoration: the chapter is archived again as it is now.
    ///
    /// # Errors
    /// [`Error::ExternalChange`] for unexpected metadata; storage conflicts and
    /// I/O errors.
    pub fn revert(&self, library: &Library, book: &mut OpenedBook) -> Result<()> {
        if book.manifest != self.after {
            return Err(Error::ExternalChange);
        }
        library.delete_chapter(book, self.chapter)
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
        // The archived entry is the baseline's own, with every key it holds.
        let baseline_document = manifest_before
            .parse::<DocumentMut>()
            .map_err(|_| Error::InvalidBook)?;
        let entry = baseline_document
            .get("chapters")
            .and_then(Item::as_array_of_tables)
            .and_then(|entries| entries.get(index))
            .ok_or(Error::InvalidBook)?;
        let intent = record::Intent::new(
            OperationKind::Delete,
            vec![
                FileWrite {
                    file: BookFile::DeletedChapter(removed),
                    before: None,
                    after: Some(archive_source(index, entry)?),
                },
                FileWrite {
                    file: BookFile::Manifest,
                    before: Some(manifest_before.to_owned()),
                    after: Some(next.render(manifest_before, &[])?),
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
        let entry = archived_entry(&archive_source)?;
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
                    after: Some(next.render(manifest_before, &[entry])?),
                },
            ],
        );
        Ok(Restoration {
            intent,
            next,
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
    /// run `Library::recover_pending`.
    pub fn delete_chapter(&self, opened: &mut OpenedBook, removed: Uuid) -> Result<()> {
        opened.chapter_index(removed)?;
        let (intent, next) = Self::deletion_intent(opened, removed)?;
        // Built before the write, so nothing can fail once the manifest is
        // published: the document keeps every chapter but the removed one.
        let remaining: Vec<ChapterDocument> = opened
            .document
            .chapters()
            .filter(|chapter| chapter.id() != removed)
            .cloned()
            .collect();
        let document = BookDocument::new(
            remaining,
            opened.document.notes().to_vec(),
            opened.document.darlings().to_vec(),
            opened.document.sections().to_vec(),
        )?;
        self.apply_intent(opened.manifest.book.id, &mut opened.baseline, &intent)?;
        opened.manifest = next;
        opened.document = document;
        Ok(())
    }

    #[cfg(test)]
    fn deleted_path(&self, id: Uuid, removed: Uuid) -> PathBuf {
        self.books
            .join(id.to_string())
            .join(format!(".deleted-{removed}.toml"))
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
    /// `Library::recover_pending`.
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
            return Err(Error::ExternalChange);
        }
        // The restored chapter is parsed from the file the restoration read, at
        // the position the manifest gives it; the others are kept as they are.
        // Built before the write, so nothing can fail once the manifest is
        // published.
        let mut chapters = Vec::with_capacity(restoration.next.chapters.len());
        for entry in &restoration.next.chapters {
            if entry.id == removed {
                chapters.push(parse_chapter(
                    removed,
                    entry.title.clone(),
                    &restoration.source,
                ));
                continue;
            }
            let kept = opened
                .document
                .chapters()
                .find(|chapter| chapter.id() == entry.id)
                .ok_or(Error::InvalidBook)?;
            chapters.push(kept.clone());
        }
        let document = BookDocument::new(
            chapters,
            opened.document.notes().to_vec(),
            opened.document.darlings().to_vec(),
            opened.document.sections().to_vec(),
        )?;
        self.apply_intent(
            opened.manifest.book.id,
            &mut opened.baseline,
            &restoration.intent,
        )?;
        // The restored chapter is part of the manifest again, so a later change
        // to its file must be detected.
        opened
            .baseline
            .record(BookFile::Chapter(removed), Some(restoration.source));
        opened.manifest = restoration.next;
        opened.document = document;
        Ok(())
    }
}

#[cfg(test)]
mod tests;
