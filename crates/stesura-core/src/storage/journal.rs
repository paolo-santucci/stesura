//! Recoverable roll-forward text writes, chapter append, split and merge.
//! A durable intent contains the old and new Markdown, not another canonical
//! document format. The manifest must match and every destination must contain
//! either its recorded old or new value. Never overwrite an observed conflict.
//! Advisory locking coordinates Stesura processes, not external editors.

use super::*;
use crate::document::BookDocument;
use crate::markdown::parse_chapter;
use merge_change::{build_merge, build_split, ChapterSource, ManifestSource};
use record::OperationKind;

mod append;
mod deletion;
mod lock;
mod merge_change;
mod text_save;

// Reserved stubs: later M4 tasks own these files.
mod fault;
#[cfg(test)]
mod fault_matrix;
pub(in crate::storage) mod record;
mod replay;
mod retained;
use super::baseline::Baseline;
use super::book_file::BookFile;
pub(in crate::storage) use append::build_append_intent;
use append::AppendWrite;
pub use deletion::ChapterDeletion;
use deletion::{DeleteWrite, RestoreWrite};
pub use merge_change::{ChapterMerge, ChapterSplit};
#[allow(unused_imports)] // Consumed by the callers added in later M4 tasks.
pub(crate) use replay::RecoveryOutcome;

const JOURNAL_VERSION: u32 = 1;
const JOURNAL_NAME: &str = ".pending-save.toml";

/// Decode prose held by an intent: text the codec refuses means the record
/// cannot be trusted, not that the caller typed unsupported text.
fn recorded_prose(source: &str) -> Result<String> {
    crate::markdown::decode(source).map_err(|_| Error::CorruptJournal)
}

/// Whether a chapter title held by an intent is accepted and normalised.
fn recorded_title_is_valid(chapter: &Chapter) -> bool {
    matches!(
        chapter_title(chapter.title.as_deref()),
        Ok(title) if title == chapter.title
    )
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Intent {
    version: u32,
    manifest: Manifest,
    chapters: Vec<ChapterWrite>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    append: Option<AppendWrite>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    merge: Option<MergeWrite>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    delete: Option<DeleteWrite>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    restore: Option<RestoreWrite>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct MergeWrite {
    removed: Uuid,
    source: String,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ChapterWrite {
    id: Uuid,
    before: String,
    after: String,
}

impl Library {
    pub(super) fn require_no_pending(&self, id: Uuid) -> Result<()> {
        if self.has_pending_save(id)? {
            return Err(Error::RecoveryRequired);
        }
        Ok(())
    }

    pub fn has_pending_save(&self, id: Uuid) -> Result<bool> {
        let path = self.intent_path(id)?;
        match fs::symlink_metadata(path) {
            Ok(metadata) if metadata.file_type().is_file() => Ok(true),
            Ok(_) => Err(Error::CorruptJournal),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
            Err(error) => Err(error.into()),
        }
    }

    /// Explicit recovery entry point. Returns false if there is no intent.
    /// A conflict keeps the journal and all observed external text on disk.
    /// After recovery, reopen the book rather than reusing a stale snapshot.
    pub fn recover_pending(&self, id: Uuid) -> Result<bool> {
        let _lock = self.lock_book(id)?;
        if !self.has_pending_save(id)? {
            return Ok(false);
        }
        let intent = self.read_intent(id)?;
        self.replay(id, &intent, |_| Ok(()))?;
        Ok(true)
    }

    /// Split a chapter at a visible-text offset (Unicode scalar values), into
    /// the chapter itself, which keeps its identity and title, and a new
    /// untitled chapter placed right after it. Returns the new chapter's id.
    ///
    /// The halves come from [`ChapterDocument::split`](crate::document::model::ChapterDocument::split),
    /// so their visible texts concatenate to the original and no markup is
    /// rewritten. The change goes through [`Library::apply_intent`]: the book
    /// lock is taken there, the book is verified against `opened`'s baseline,
    /// and `opened` is updated only after the record is cleared, so after an
    /// error it still describes the disk it was loaded from.
    ///
    /// # Errors
    ///
    /// - [`Error::InvalidLocation`]: no such chapter, or `offset` is past the
    ///   end of its text.
    /// - [`Error::ProtectedContent`]: `offset` is inside an unknown inline or
    ///   on an atomic block; nothing is written.
    /// - [`Error::InvalidBook`]: the baseline holds no text for the chapter or
    ///   the manifest.
    /// - [`Error::ExternalChange`], [`Error::RecoveryRequired`],
    ///   [`Error::CorruptJournal`] and I/O errors from [`Library::apply_intent`].
    ///   After an error past staging, run `recover_intent`.
    pub fn split_chapter(&self, opened: &mut OpenedBook, id: Uuid, offset: usize) -> Result<Uuid> {
        let new_id = Uuid::new_v4();
        self.split_chapter_as(opened, id, offset, new_id)?;
        Ok(new_id)
    }

    /// [`Library::split_chapter`] with the identity of the new chapter chosen by
    /// the caller, so that a redo gives the chapter the identity it had.
    ///
    /// # Errors
    ///
    /// The errors of [`Library::split_chapter`].
    pub(in crate::storage) fn split_chapter_as(
        &self,
        opened: &mut OpenedBook,
        id: Uuid,
        offset: usize,
        new_id: Uuid,
    ) -> Result<()> {
        let chapter = opened
            .document
            .chapters()
            .find(|chapter| chapter.id() == id)
            .ok_or(Error::InvalidLocation)?;
        let manifest = ManifestSource {
            manifest: &opened.manifest,
            text: opened
                .baseline
                .text(BookFile::Manifest)
                .ok_or(Error::InvalidBook)?,
        };
        let source = ChapterSource {
            chapter,
            text: opened
                .baseline
                .text(BookFile::Chapter(id))
                .ok_or(Error::InvalidBook)?,
        };
        let intent = build_split(manifest, source, offset, new_id)?;
        let next = state_after(opened, &intent)?;
        self.apply_intent(opened.manifest.book.id, &mut opened.baseline, &intent)?;
        (opened.manifest, opened.markdown, opened.document) = next;
        Ok(())
    }

    /// Merge `removed` into `retained`, the chapter right before it.
    ///
    /// The retained chapter keeps its identity and title and receives the
    /// blocks of both bodies: its visible text becomes the left text, the
    /// virtual newline, then the right text, and it takes the right chapter's
    /// line ending. The removed chapter's file stays on disk as the detached
    /// copy; only the manifest drops its entry. `opened` is updated only after
    /// the record is cleared (see [`Library::split_chapter`]).
    ///
    /// # Errors
    ///
    /// - [`Error::InvalidLocation`]: either chapter is unknown.
    /// - [`Error::InvalidStructuralEdit`]: the chapters are not adjacent in that
    ///   order, or the second one is titled (its title could not be recovered).
    /// - [`Error::InvalidBook`]: the baseline holds no text for the retained
    ///   chapter or the manifest.
    /// - [`Error::ExternalChange`], [`Error::RecoveryRequired`],
    ///   [`Error::CorruptJournal`] and I/O errors from [`Library::apply_intent`].
    pub fn merge_chapters(
        &self,
        opened: &mut OpenedBook,
        retained: Uuid,
        removed: Uuid,
    ) -> Result<()> {
        let first = opened
            .document
            .chapters()
            .find(|chapter| chapter.id() == retained)
            .ok_or(Error::InvalidLocation)?;
        let second = opened
            .document
            .chapters()
            .find(|chapter| chapter.id() == removed)
            .ok_or(Error::InvalidLocation)?;
        let manifest = ManifestSource {
            manifest: &opened.manifest,
            text: opened
                .baseline
                .text(BookFile::Manifest)
                .ok_or(Error::InvalidBook)?,
        };
        let source = ChapterSource {
            chapter: first,
            text: opened
                .baseline
                .text(BookFile::Chapter(retained))
                .ok_or(Error::InvalidBook)?,
        };
        let intent = build_merge(manifest, source, second)?;
        let next = state_after(opened, &intent)?;
        self.apply_intent(opened.manifest.book.id, &mut opened.baseline, &intent)?;
        (opened.manifest, opened.markdown, opened.document) = next;
        Ok(())
    }

    /// Save `next` over the document `opened` was loaded with, writing only the
    /// files whose bytes change (FR-09, FR-13, FR-15).
    ///
    /// The intent comes from [`text_save::build_document_intent`]: unchanged
    /// chapters (same allocation as the baseline's) are not even serialised, and
    /// a file whose new bytes equal the baseline's is not written. When nothing
    /// changes, nothing is staged. Otherwise the change goes through
    /// [`Library::apply_intent`], and `opened` takes `next` as its document
    /// only after the record is cleared, so a failed save leaves both the
    /// baseline and the document as they were.
    ///
    /// # Errors
    ///
    /// - [`Error::InvalidStructuralEdit`]: the chapter ids or their order differ
    ///   from `opened`'s document.
    /// - [`Error::DuplicateIdentifier`]: an identifier repeats in `next`.
    /// - [`Error::InvalidBook`], [`Error::InvalidSidecar`],
    ///   [`Error::Serialization`]: `next` cannot be rendered.
    /// - [`Error::ExternalChange`], [`Error::RecoveryRequired`],
    ///   [`Error::CorruptJournal`] and I/O errors from [`Library::apply_intent`].
    ///   After an error past staging, run `recover_intent`.
    pub fn save_document(&self, opened: &mut OpenedBook, next: &BookDocument) -> Result<()> {
        let Some(intent) = text_save::build_document_intent(opened, next)? else {
            return Ok(());
        };
        self.apply_intent(opened.manifest.book.id, &mut opened.baseline, &intent)?;
        // `markdown` is the legacy mirror of the chapter files until TASK-35
        // removes it. A chapter the manifest does not list has no slot in it.
        for write in &intent.writes {
            let (BookFile::Chapter(chapter), Some(after)) = (write.file, &write.after) else {
                continue;
            };
            if let Ok(index) = opened.chapter_index(chapter) {
                opened.markdown[index] = after.clone();
            }
        }
        opened.document = next.clone();
        Ok(())
    }

    fn merge_intent(opened: &OpenedBook, retained: Uuid, removed: Uuid) -> Result<Intent> {
        let first = opened.chapter_index(retained)?;
        let second = opened.chapter_index(removed)?;
        if second != first + 1 || opened.manifest.chapters[second].title.is_some() {
            return Err(Error::InvalidStructuralEdit);
        }
        let prose = opened.chapter_prose(retained)? + &opened.chapter_prose(removed)?;
        Ok(Intent {
            version: JOURNAL_VERSION,
            manifest: opened.manifest.clone(),
            chapters: vec![ChapterWrite {
                id: retained,
                before: opened.markdown[first].clone(),
                after: crate::markdown::encode(&prose)?,
            }],
            append: None,
            delete: None,
            restore: None,
            merge: Some(MergeWrite {
                removed,
                source: opened.markdown[second].clone(),
            }),
        })
    }

    fn merge_manifest(&self, id: Uuid, intent: &Intent) -> Result<Manifest> {
        let merge = intent.merge.as_ref().ok_or(Error::CorruptJournal)?;
        let [write] = intent.chapters.as_slice() else {
            return Err(Error::CorruptJournal);
        };
        let mut next = intent.manifest.clone();
        if next.book.id != id || intent.append.is_some() {
            return Err(Error::CorruptJournal);
        }
        let first = next
            .chapters
            .iter()
            .position(|chapter| chapter.id == write.id)
            .ok_or(Error::CorruptJournal)?;
        let removed = next.chapters.get(first + 1).ok_or(Error::CorruptJournal)?;
        if removed.id != merge.removed
            || removed.id == write.id
            || removed.title.is_some()
            || removed.kind != ChapterKind::Chapter
            || removed.file != chapter_file(removed.id)
        {
            return Err(Error::CorruptJournal);
        }
        let before = recorded_prose(&write.before)?;
        let suffix = recorded_prose(&merge.source)?;
        let after = recorded_prose(&write.after)?;
        if before + &suffix != after {
            return Err(Error::CorruptJournal);
        }
        next.chapters.remove(first + 1);
        let current = self.manifest(id)?;
        if current != intent.manifest && current != next {
            return Err(Error::Conflict);
        }
        if regular_text(&self.chapter_path(id, merge.removed)?)? != merge.source {
            return Err(Error::Conflict);
        }
        let source = self.check_destination(id, write)?;
        if current == next && source != write.after {
            return Err(Error::Conflict);
        }
        Ok(next)
    }

    fn replay_merge(
        &self,
        id: Uuid,
        intent: &Intent,
        mut checkpoint: impl FnMut(usize) -> io::Result<()>,
    ) -> Result<()> {
        let next = self.merge_manifest(id, intent)?;
        self.replay_chapter_write(id, &intent.chapters[0])?;
        checkpoint(0)?;
        self.merge_manifest(id, intent)?;
        let book_dir = self.books.join(id.to_string());
        if self.manifest(id)? != next {
            let source = toml::to_string_pretty(&next).map_err(|_| Error::Serialization)?;
            let staged = prepared_file(&book_dir, source.as_bytes())?;
            self.merge_manifest(id, intent)?;
            if self.manifest(id)? != next {
                staged
                    .persist(book_dir.join("book.toml"))
                    .map_err(|error| error.error)?;
            }
        }
        sync_directory(&book_dir)?;
        checkpoint(1)?;
        if self.merge_manifest(id, intent)? != next || self.manifest(id)? != next {
            return Err(Error::Conflict);
        }
        self.clear_intent(id)
    }

    fn intent_path(&self, id: Uuid) -> Result<PathBuf> {
        directory(&self.books)?;
        let book = self.books.join(id.to_string());
        directory(&book)?;
        Ok(book.join(JOURNAL_NAME))
    }

    fn read_intent(&self, id: Uuid) -> Result<Intent> {
        let source = match regular_text(&self.intent_path(id)?) {
            // Here the file that is not regular is the record, not the book.
            Err(Error::InvalidBook) => return Err(Error::CorruptJournal),
            source => source?,
        };
        // The parser's message quotes the record, so it is dropped here.
        toml::from_str(&source).map_err(|_| Error::CorruptJournal)
    }

    fn stage_intent(&self, id: Uuid, intent: &Intent) -> Result<()> {
        self.preflight(id, intent)?;
        let path = self.intent_path(id)?;
        let parent = path.parent().ok_or(Error::InvalidBook)?;
        let source = toml::to_string(intent).map_err(|_| Error::Serialization)?;
        let file = prepared_file(parent, source.as_bytes())?;
        // Never replace a pre-existing recovery record.
        file.persist_noclobber(&path).map_err(|error| error.error)?;
        Ok(sync_directory(parent)?)
    }

    fn preflight(&self, id: Uuid, intent: &Intent) -> Result<()> {
        if intent.version != JOURNAL_VERSION {
            return Err(Error::CorruptJournal);
        }
        if intent.restore.is_some() {
            self.restore_manifest(id, intent)?;
            return Ok(());
        }
        if intent.delete.is_some() {
            self.delete_manifest(id, intent)?;
            return Ok(());
        }
        if intent.merge.is_some() {
            self.merge_manifest(id, intent)?;
            return Ok(());
        }
        if let Some(append) = &intent.append {
            self.append_manifest(id, intent, append)?;
            return Ok(());
        }
        if intent.manifest.book.id != id || intent.chapters.is_empty() {
            return Err(Error::CorruptJournal);
        }
        if intent.manifest != self.manifest(id)? {
            return Err(Error::Conflict);
        }
        let mut ids = HashSet::new();
        for write in &intent.chapters {
            if !ids.insert(write.id)
                || !intent
                    .manifest
                    .chapters
                    .iter()
                    .any(|chapter| chapter.id == write.id)
                || write.before == write.after
            {
                return Err(Error::CorruptJournal);
            }
            recorded_prose(&write.before)?;
            recorded_prose(&write.after)?;
            self.check_destination(id, write)?;
        }
        Ok(())
    }

    fn check_destination(&self, id: Uuid, write: &ChapterWrite) -> Result<String> {
        let current = regular_text(&self.chapter_path(id, write.id)?)?;
        if current != write.before && current != write.after {
            return Err(Error::Conflict);
        }
        Ok(current)
    }

    fn replay_chapter_write(&self, id: Uuid, write: &ChapterWrite) -> Result<()> {
        let path = self.chapter_path(id, write.id)?;
        let parent = path.parent().ok_or(Error::InvalidBook)?;
        if self.check_destination(id, write)? != write.after {
            let staged = prepared_file(parent, write.after.as_bytes())?;
            if self.check_destination(id, write)? != write.after {
                staged.persist(&path).map_err(|error| error.error)?;
            }
        }
        Ok(sync_directory(parent)?)
    }

    /// The hook injects a failure after each durable destination replacement.
    /// Replay is idempotent and skips already-applied files.
    fn replay(
        &self,
        id: Uuid,
        intent: &Intent,
        mut checkpoint: impl FnMut(usize) -> io::Result<()>,
    ) -> Result<()> {
        self.preflight(id, intent)?;
        if intent.restore.is_some() {
            return self.replay_restore(id, intent, checkpoint);
        }
        if intent.delete.is_some() {
            return self.replay_delete(id, intent, checkpoint);
        }
        if intent.merge.is_some() {
            return self.replay_merge(id, intent, checkpoint);
        }
        if let Some(append) = &intent.append {
            return self.replay_append(id, intent, append, checkpoint);
        }
        for (index, write) in intent.chapters.iter().enumerate() {
            self.replay_chapter_write(id, write)?;
            checkpoint(index)?;
        }
        // Confirm every destination still matches the intended value before
        // discarding the only recovery record.
        if self.manifest(id)? != intent.manifest {
            return Err(Error::Conflict);
        }
        for write in &intent.chapters {
            if self.check_destination(id, write)? != write.after {
                return Err(Error::Conflict);
            }
        }
        self.clear_intent(id)
    }

    fn clear_intent(&self, id: Uuid) -> Result<()> {
        let path = self.intent_path(id)?;
        let parent = path.parent().ok_or(Error::InvalidBook)?;
        fs::remove_file(&path)?;
        Ok(sync_directory(parent)?)
    }
}

/// Runs the checks of the operation `intent` records: the structural rules
/// every intent obeys, then the validator of its kind.
///
/// The `match` has no wildcard, so a new `OperationKind` cannot be added
/// without deciding how its intents are checked. It runs before an intent is
/// staged and again before one read back from disk is replayed, because a
/// record on disk is untrusted: a tampered intent is refused with
/// `CorruptJournal` and left in place.
///
/// A `Metadata` intent has no validator of its own yet; it must be exactly one
/// write, of the manifest (which `Intent::validate` already requires to parse
/// and pass `Manifest::validate`).
///
/// # Errors
///
/// [`Error::CorruptJournal`] for the first violated rule;
/// [`Error::UnsupportedVersion`] for a deletion archive of another version.
fn validate_operation(intent: &record::Intent) -> Result<()> {
    intent.validate()?;
    match intent.operation {
        OperationKind::Text | OperationKind::Document => text_save::validate(intent),
        OperationKind::Append => append::validate(intent),
        OperationKind::Split => merge_change::validate_split(intent),
        OperationKind::Merge => merge_change::validate_merge(intent),
        OperationKind::Delete => deletion::validate_delete(intent),
        OperationKind::Restore => deletion::validate_restore(intent),
        OperationKind::Metadata => match intent.writes.as_slice() {
            [write] if write.file == BookFile::Manifest => Ok(()),
            _ => Err(Error::CorruptJournal),
        },
    }
}

/// What `opened` holds once `intent` has been applied: its manifest, the
/// legacy `markdown` mirror and its document, all in the order of the new
/// manifest.
///
/// Computed before the intent is applied so that the caller can assign the
/// result only after the record is cleared, with nothing left that can fail. A
/// chapter the intent writes is parsed from its after-text; the others are kept
/// as `opened` holds them, and the sidecar records are carried over. The
/// intent must carry the manifest write when the manifest changes, as split and
/// merge intents do.
///
/// # Errors
///
/// [`Error::CorruptJournal`] when the intent's manifest does not parse;
/// [`Error::InvalidLocation`] or [`Error::InvalidBook`] when a chapter the
/// intent leaves alone is not held by `opened`;
/// [`Error::DuplicateIdentifier`] when the resulting document repeats an identifier.
pub(in crate::storage) fn state_after(
    opened: &OpenedBook,
    intent: &record::Intent,
) -> Result<(Manifest, Vec<String>, BookDocument)> {
    let manifest = match intent
        .writes
        .iter()
        .find(|write| write.file == BookFile::Manifest)
    {
        Some(write) => {
            let after = write.after.as_deref().ok_or(Error::CorruptJournal)?;
            Manifest::parse(after).map_err(|_| Error::CorruptJournal)?
        }
        None => opened.manifest.clone(),
    };
    let mut markdown = Vec::with_capacity(manifest.chapters.len());
    let mut chapters = Vec::with_capacity(manifest.chapters.len());
    // Walk the new manifest in order: this is the order of both vectors.
    for entry in &manifest.chapters {
        let written = intent
            .writes
            .iter()
            .find(|write| write.file == BookFile::Chapter(entry.id))
            .and_then(|write| write.after.as_deref());
        if let Some(text) = written {
            markdown.push(text.to_owned());
            chapters.push(parse_chapter(entry.id, entry.title.clone(), text));
            continue;
        }
        let index = opened.chapter_index(entry.id)?;
        let kept = opened
            .document
            .chapters()
            .find(|chapter| chapter.id() == entry.id)
            .ok_or(Error::InvalidBook)?;
        markdown.push(opened.markdown[index].clone());
        chapters.push(kept.clone());
    }
    let document = BookDocument::new(
        chapters,
        opened.document.placeholders().to_vec(),
        opened.document.notes().to_vec(),
        opened.document.darlings().to_vec(),
    )?;
    Ok((manifest, markdown, document))
}

impl Library {
    /// Stage, apply and clear one generalised intent for book `id`.
    ///
    /// The book lock is held for the whole call. The caller's `baseline` is
    /// verified first, so an external change refuses the operation before any
    /// file, including the intent record, is written. The intent is validated
    /// structurally and by the validator of its operation kind (see
    /// `validate_operation`), so a tampered intent is refused before anything is
    /// written. It is then staged, applied in order (manifest last) and cleared, with a fault point
    /// after each durable step. `baseline` is refreshed from the intent's
    /// after-texts only once the record is cleared, so a failed run leaves the
    /// caller's state describing the disk it started from.
    ///
    /// # Errors
    ///
    /// [`Error::RecoveryRequired`] when a record is already pending;
    /// [`Error::ExternalChange`] when the baseline no longer matches the disk,
    /// or a destination diverged after verification (the intended texts are then
    /// retained and the record cleared); [`Error::CorruptJournal`] for a
    /// structurally invalid intent; other errors from staging, replay and I/O.
    /// After an error past staging, run `recover_intent`.
    pub(in crate::storage) fn apply_intent(
        &self,
        id: Uuid,
        baseline: &mut Baseline,
        intent: &record::Intent,
    ) -> Result<()> {
        let _lock = self.lock_book(id)?;
        let book_dir = self.books.join(id.to_string());
        self.require_no_pending(id)?;
        baseline.verify(&book_dir)?;
        validate_operation(intent)?;
        intent.stage(&book_dir)?;
        fault::reach(fault::FaultPoint::IntentStaged)?;
        let outcome = replay::apply(&book_dir, intent)?;
        record::Intent::clear(&book_dir)?;
        fault::reach(fault::FaultPoint::IntentCleared)?;
        if outcome != RecoveryOutcome::Replayed {
            return Err(Error::ExternalChange);
        }
        for write in &intent.writes {
            baseline.record(write.file, write.after.clone());
        }
        Ok(())
    }

    /// Finish the generalised intent pending for book `id`, if any.
    ///
    /// Under the book lock: refuse a manifest of another schema version, read
    /// the intent, then roll it forward, or keep both versions when a destination
    /// diverged, and clear the record. A diverged destination is an outcome, not
    /// an error. The caller must reload the book afterwards.
    ///
    /// # Errors
    ///
    /// [`Error::UnsupportedVersion`] for a manifest or an intent of another
    /// schema version (the record is kept); [`Error::CorruptJournal`] for an
    /// untrusted record (kept); the errors of replay and retention; [`Error::Io`].
    #[allow(dead_code)] // Called by the library and GUI entry points added in later M4 tasks.
    fn recover_intent(&self, id: Uuid) -> Result<RecoveryOutcome> {
        let _lock = self.lock_book(id)?;
        let book_dir = self.books.join(id.to_string());
        // Only the version matters here: any other manifest difference is a
        // divergence that replay classifies and keeps, not a reason to stop.
        if let Some(source) = BookFile::Manifest.read_text(&book_dir)? {
            if matches!(Manifest::parse(&source), Err(Error::UnsupportedVersion)) {
                return Err(Error::UnsupportedVersion);
            }
        }
        let Some(intent) = record::Intent::read(&book_dir)? else {
            return Ok(RecoveryOutcome::NothingPending);
        };
        validate_operation(&intent)?;
        let outcome = replay::apply(&book_dir, &intent)?;
        record::Intent::clear(&book_dir)?;
        fault::reach(fault::FaultPoint::IntentCleared)?;
        Ok(outcome)
    }
}

#[cfg(test)]
mod tests {
    use super::lock::LOCK_NAME;
    use super::*;
    use crate::manuscript::Manuscript;
    use crate::storage::tests::snapshot;
    use crate::storage::{ChapterDeletion, ChapterMetadataChange};

    pub(super) fn fixture() -> (tempfile::TempDir, Library, OpenedBook) {
        let root = tempfile::tempdir().unwrap();
        let library = Library::open(root.path()).unwrap();
        let mut book = library.create("Journal", "it-IT").unwrap();
        library.save(&mut book, "one").unwrap();
        library
            .append_chapter(&mut book, Some("Two"), "two")
            .unwrap();
        library.append_chapter(&mut book, None, "three").unwrap();
        // The legacy mutators above leave the baseline stale; the operations
        // switched to the generalised journal verify it, so start from a load.
        let book = library.load(book.manifest.book.id).unwrap();
        (root, library, book)
    }

    pub(super) fn append_intent(book: &OpenedBook, id: Uuid) -> Intent {
        Intent {
            version: JOURNAL_VERSION,
            manifest: book.manifest.clone(),
            chapters: Vec::new(),
            delete: None,
            restore: None,
            merge: None,
            append: Some(AppendWrite {
                chapter: Chapter {
                    id,
                    kind: ChapterKind::Chapter,
                    title: Some("Quattro".into()),
                    file: chapter_file(id),
                },
                source: "È 🌱".into(),
            }),
        }
    }

    pub(super) fn intent(book: &OpenedBook) -> Intent {
        Intent {
            version: JOURNAL_VERSION,
            manifest: book.manifest.clone(),
            append: None,
            delete: None,
            restore: None,
            merge: None,
            chapters: vec![
                ChapterWrite {
                    id: book.manifest.chapters[0].id,
                    before: "one".into(),
                    after: "È".into(),
                },
                ChapterWrite {
                    id: book.manifest.chapters[1].id,
                    before: "two".into(),
                    after: "🌱".into(),
                },
            ],
        }
    }

    #[test]
    fn ordinary_save_and_structural_operations_refuse_pending_intent() {
        let (_root, library, mut book) = fixture();
        let id = book.manifest.book.id;
        let first = book.manifest.chapters[0].id;
        library.stage_intent(id, &intent(&book)).unwrap();
        assert!(matches!(
            library.save_chapter(&mut book, first, "local"),
            Err(Error::RecoveryRequired)
        ));
        assert!(matches!(
            library.set_chapter_title(&mut book, first, Some("New")),
            Err(Error::RecoveryRequired)
        ));
        assert!(matches!(
            library.move_chapter(&mut book, first, 1),
            Err(Error::RecoveryRequired)
        ));
        assert!(matches!(
            library.append_chapter(&mut book, None, "new"),
            Err(Error::RecoveryRequired)
        ));
        assert!(library.has_pending_save(id).unwrap());
    }

    #[test]
    fn split_preserves_identity_order_and_unicode() {
        let (_root, library, mut book) = fixture();
        let id = book.manifest.book.id;
        let first = book.manifest.chapters[0].id;
        let second = book.manifest.chapters[1].id;
        library
            .set_chapter_title(&mut book, first, Some("Original"))
            .unwrap();
        library
            .save_chapter(&mut book, first, "È🌱\n fine")
            .unwrap();
        // The legacy mutators leave the baseline stale; split verifies it.
        let mut book = library.load(id).unwrap();
        assert!(matches!(
            library.split_chapter(&mut book, first, 99),
            Err(Error::InvalidLocation)
        ));
        assert!(!library.has_pending_save(id).unwrap());
        let new_id = library.split_chapter(&mut book, first, 2).unwrap();
        let saved = library.load(id).unwrap();
        assert_eq!(saved.manifest, book.manifest);
        assert_eq!(saved.manifest.chapters[0].id, first);
        assert_eq!(
            saved.manifest.chapters[0].title.as_deref(),
            Some("Original")
        );
        assert_eq!(saved.manifest.chapters[1].id, new_id);
        assert_eq!(saved.manifest.chapters[1].title, None);
        assert_eq!(saved.manifest.chapters[2].id, second);
        assert_eq!(saved.chapter_prose(first).unwrap(), "È🌱");
        assert_eq!(saved.chapter_prose(new_id).unwrap(), "\n fine");
        assert_eq!(saved.chapter_prose(second).unwrap(), "two");
        assert!(!library.has_pending_save(id).unwrap());
    }

    fn split_intent(book: &OpenedBook, new_id: Uuid) -> Intent {
        let mut intent = append_intent(book, new_id);
        let append = intent.append.as_mut().unwrap();
        append.chapter.title = None;
        append.source = "ne".into();
        intent.chapters.push(ChapterWrite {
            id: book.manifest.chapters[0].id,
            before: "one".into(),
            after: "o".into(),
        });
        intent
    }

    #[test]
    fn interrupted_split_recovers_after_each_durable_checkpoint() {
        for stop in 0..3 {
            let (root, library, book) = fixture();
            let id = book.manifest.book.id;
            let first = book.manifest.chapters[0].id;
            let new_id = Uuid::new_v4();
            let intent = split_intent(&book, new_id);
            {
                let _lock = library.lock_book(id).unwrap();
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
            }
            let reopened = Library::open(root.path()).unwrap();
            assert!(matches!(reopened.load(id), Err(Error::RecoveryRequired)));
            assert!(reopened.recover_pending(id).unwrap());
            assert!(!reopened.recover_pending(id).unwrap());
            let saved = reopened.load(id).unwrap();
            assert_eq!(saved.manifest.chapters.len(), 4);
            assert_eq!(saved.manifest.chapters[0].id, first);
            assert_eq!(saved.manifest.chapters[1].id, new_id);
            assert_eq!(&saved.manifest.chapters[2..], &book.manifest.chapters[1..]);
            assert_eq!(saved.chapter_prose(first).unwrap(), "o");
            assert_eq!(saved.chapter_prose(new_id).unwrap(), "ne");
        }
    }

    #[test]
    fn split_recovery_rejects_conflict_and_nonconserving_intent() {
        let (_root, library, book) = fixture();
        let id = book.manifest.book.id;
        let new_id = Uuid::new_v4();
        let mut intent = split_intent(&book, new_id);
        intent.append.as_mut().unwrap().source = "lost".into();
        assert!(matches!(
            library.stage_intent(id, &intent),
            Err(Error::CorruptJournal)
        ));
        assert!(!library.has_pending_save(id).unwrap());
        let intent = split_intent(&book, new_id);
        library.stage_intent(id, &intent).unwrap();
        let first = library.chapter_path(id, intent.chapters[0].id).unwrap();
        fs::write(&first, "external").unwrap();
        assert!(matches!(library.recover_pending(id), Err(Error::Conflict)));
        assert_eq!(fs::read_to_string(first).unwrap(), "external");
        assert!(!library.chapter_path(id, new_id).unwrap().exists());
        assert_eq!(library.manifest(id).unwrap(), book.manifest);
        assert!(library.has_pending_save(id).unwrap());
    }

    #[test]
    fn merge_preserves_prose_identity_and_detached_source() {
        let (_root, library, mut book) = fixture();
        let id = book.manifest.book.id;
        let first = book.manifest.chapters[0].id;
        let second = book.manifest.chapters[1].id;
        let third = book.manifest.chapters[2].id;
        library.save_chapter(&mut book, second, "È🌱").unwrap();
        library.save_chapter(&mut book, third, "\n fine").unwrap();
        // The legacy mutators leave the baseline stale; merge verifies it.
        let mut book = library.load(id).unwrap();
        assert!(matches!(
            library.merge_chapters(&mut book, first, third),
            Err(Error::InvalidStructuralEdit)
        ));
        assert!(matches!(
            library.merge_chapters(&mut book, first, second),
            Err(Error::InvalidStructuralEdit)
        ));
        assert!(!library.has_pending_save(id).unwrap());
        library.merge_chapters(&mut book, second, third).unwrap();
        let saved = library.load(id).unwrap();
        assert_eq!(saved.manifest, book.manifest);
        assert_eq!(saved.manifest.chapters.len(), 2);
        assert_eq!(saved.manifest.chapters[1].id, second);
        assert_eq!(saved.manifest.chapters[1].title.as_deref(), Some("Two"));
        // The merged text is the left text, the virtual newline, then the right
        // text (legacy merge concatenated the two without a separator).
        assert_eq!(saved.chapter_prose(second).unwrap(), "È🌱\n\n fine");
        assert_eq!(saved.chapter_prose(first).unwrap(), "one");
        assert!(matches!(
            saved.chapter_prose(third),
            Err(Error::InvalidLocation)
        ));
        let detached = library.chapter_path(id, third).unwrap();
        assert_eq!(
            regular_text(&detached).unwrap(),
            crate::markdown::encode("\n fine").unwrap()
        );
    }

    #[test]
    fn interrupted_merge_recovers_at_both_durable_checkpoints() {
        for stop in 0..2 {
            let (root, library, book) = fixture();
            let id = book.manifest.book.id;
            let second = book.manifest.chapters[1].id;
            let third = book.manifest.chapters[2].id;
            let intent = Library::merge_intent(&book, second, third).unwrap();
            {
                let _lock = library.lock_book(id).unwrap();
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
            }
            let reopened = Library::open(root.path()).unwrap();
            assert!(matches!(reopened.load(id), Err(Error::RecoveryRequired)));
            assert!(reopened.recover_pending(id).unwrap());
            assert!(!reopened.recover_pending(id).unwrap());
            let saved = reopened.load(id).unwrap();
            assert_eq!(saved.manifest.chapters.len(), 2);
            assert_eq!(saved.chapter_prose(second).unwrap(), "twothree");
            let detached = reopened.chapter_path(id, third).unwrap();
            assert_eq!(regular_text(&detached).unwrap(), "three");
        }
    }

    #[test]
    fn merge_recovery_rejects_nonconserving_intent_and_external_change() {
        let (_root, library, book) = fixture();
        let id = book.manifest.book.id;
        let second = book.manifest.chapters[1].id;
        let third = book.manifest.chapters[2].id;
        let mut intent = Library::merge_intent(&book, second, third).unwrap();
        intent.chapters[0].after = "lost".into();
        assert!(matches!(
            library.stage_intent(id, &intent),
            Err(Error::CorruptJournal)
        ));
        assert!(!library.has_pending_save(id).unwrap());
        let intent = Library::merge_intent(&book, second, third).unwrap();
        library.stage_intent(id, &intent).unwrap();
        let detached = library.chapter_path(id, third).unwrap();
        fs::write(&detached, "external").unwrap();
        assert!(matches!(library.recover_pending(id), Err(Error::Conflict)));
        assert_eq!(regular_text(&detached).unwrap(), "external");
        let retained = library.chapter_path(id, second).unwrap();
        assert_eq!(regular_text(&retained).unwrap(), "two");
        assert_eq!(library.manifest(id).unwrap(), book.manifest);
        assert!(library.has_pending_save(id).unwrap());
    }

    /// EC-25: a record published after a negative pending check still blocks.
    #[test]
    fn intent_published_after_the_pending_check_requires_recovery() {
        let (_root, library, book) = fixture();
        let id = book.manifest.book.id;
        assert!(!library.has_pending_save(id).unwrap());
        library.stage_intent(id, &intent(&book)).unwrap();
        assert!(matches!(library.load(id), Err(Error::RecoveryRequired)));
        assert!(library.recover_pending(id).unwrap());
        let saved = library.load(id).unwrap();
        let first = book.manifest.chapters[0].id;
        assert_eq!(saved.chapter_prose(first).unwrap(), "È");
    }

    fn book_dir(library: &Library, book: &OpenedBook) -> PathBuf {
        library.books.join(book.manifest.book.id.to_string())
    }

    #[test]
    fn untrusted_records_and_lock_are_corrupt_and_left_unchanged() {
        let (_root, library, book) = fixture();
        let id = book.manifest.book.id;
        let dir = book_dir(&library, &book);
        let path = dir.join(JOURNAL_NAME);
        let assert_corrupt = |error: Error| {
            assert!(matches!(error, Error::CorruptJournal), "{error:?}");
            assert!(!format!("{error} {error:?}").contains("SEGRETO-7f3a"));
        };

        fs::create_dir(&path).unwrap();
        assert_corrupt(library.has_pending_save(id).unwrap_err());
        assert_corrupt(library.load(id).err().unwrap());
        assert_corrupt(library.recover_pending(id).unwrap_err());
        assert!(path.is_dir());
        fs::remove_dir(&path).unwrap();

        let mut unknown = intent(&book);
        unknown.version = JOURNAL_VERSION + 1;
        for record in [
            "title = SEGRETO-7f3a [".to_string(),
            toml::to_string(&unknown).unwrap(),
        ] {
            fs::write(&path, record).unwrap();
            let before = snapshot(&dir);
            assert!(matches!(library.load(id), Err(Error::RecoveryRequired)));
            assert_corrupt(library.recover_pending(id).unwrap_err());
            assert_eq!(snapshot(&dir), before);
        }
        fs::remove_file(&path).unwrap();

        fs::remove_file(dir.join(LOCK_NAME)).unwrap();
        fs::create_dir(dir.join(LOCK_NAME)).unwrap();
        assert_corrupt(library.load(id).err().unwrap());
        assert_corrupt(library.recover_pending(id).unwrap_err());
    }

    #[test]
    fn untrusted_intent_content_is_corrupt_and_nothing_is_written() {
        let (_root, library, book) = fixture();
        let id = book.manifest.book.id;
        let dir = book_dir(&library, &book);

        let mut empty = intent(&book);
        empty.chapters.clear();
        let mut duplicated = intent(&book);
        duplicated.chapters[1].id = duplicated.chapters[0].id;
        let mut unsupported = intent(&book);
        unsupported.chapters[0].after = "*formatting*".into();
        let mut foreign = intent(&book);
        foreign.manifest.book.id = Uuid::new_v4();
        let mut titled = append_intent(&book, Uuid::new_v4());
        titled.append.as_mut().unwrap().chapter.title = Some("a\u{7}b".into());
        let mut unreadable = append_intent(&book, Uuid::new_v4());
        unreadable.append.as_mut().unwrap().source = "*formatting*".into();
        let mut merge = Library::merge_intent(
            &book,
            book.manifest.chapters[1].id,
            book.manifest.chapters[2].id,
        )
        .unwrap();
        merge.chapters.clear();
        let mut restore = intent(&book);
        restore.chapters.clear();
        restore.restore = Some(
            toml::from_str(&format!(
                "removed = \"{}\"\narchive = \"SEGRETO-7f3a [\"\nsource = \"\"",
                Uuid::new_v4()
            ))
            .unwrap(),
        );

        for broken in [
            empty,
            duplicated,
            unsupported,
            foreign,
            titled,
            unreadable,
            merge,
            restore,
        ] {
            let record = toml::to_string(&broken).unwrap();
            fs::write(dir.join(JOURNAL_NAME), record).unwrap();
            let before = snapshot(&dir);
            let error = library.recover_pending(id).unwrap_err();
            assert!(matches!(error, Error::CorruptJournal), "{error:?}");
            assert_eq!(snapshot(&dir), before);
        }
    }

    #[test]
    fn disk_mismatch_is_a_conflict_and_keeps_journal_and_text() {
        for case in ["destination", "manifest"] {
            let (_root, library, mut book) = fixture();
            let id = book.manifest.book.id;
            let first = book.manifest.chapters[0].id;
            let intent = intent(&book);
            if case == "manifest" {
                library
                    .set_chapter_title(&mut book, first, Some("Later"))
                    .unwrap();
            }
            // Written directly: staging would refuse the stale manifest.
            let record = toml::to_string(&intent).unwrap();
            fs::write(book_dir(&library, &book).join(JOURNAL_NAME), record).unwrap();
            if case == "destination" {
                let path = library.chapter_path(id, first).unwrap();
                fs::write(path, "external").unwrap();
            }
            let before = snapshot(&book_dir(&library, &book));
            let result = library.recover_pending(id);
            assert!(matches!(result, Err(Error::Conflict)), "{case}: {result:?}");
            assert_eq!(snapshot(&book_dir(&library, &book)), before);
        }
    }

    #[test]
    fn refused_structural_requests_report_their_cause_and_write_nothing() {
        let (_root, library, mut book) = fixture();
        let id = book.manifest.book.id;
        let [first, second, third] = [0, 1, 2].map(|index| book.manifest.chapters[index].id);
        let unknown = Uuid::new_v4();
        let before = snapshot(&book_dir(&library, &book));

        // `first` and `third` are not adjacent; `second` is titled.
        for (retained, removed) in [(first, third), (first, second)] {
            assert!(matches!(
                ChapterMerge::prepare(&book, retained, removed),
                Err(Error::InvalidStructuralEdit)
            ));
            assert!(matches!(
                library.merge_chapters(&mut book, retained, removed),
                Err(Error::InvalidStructuralEdit)
            ));
        }
        assert!(matches!(
            ChapterDeletion::prepare(&book, unknown),
            Err(Error::InvalidLocation)
        ));
        assert!(matches!(
            library.delete_chapter(&mut book, unknown),
            Err(Error::InvalidLocation)
        ));
        assert!(matches!(
            ChapterMetadataChange::rename(&book, unknown, None),
            Err(Error::InvalidLocation)
        ));
        assert!(matches!(
            ChapterMetadataChange::reorder(&book, first, 3),
            Err(Error::InvalidLocation)
        ));
        assert!(matches!(
            library.move_chapter(&mut book, first, 3),
            Err(Error::InvalidLocation)
        ));
        assert!(matches!(
            ChapterSplit::prepare(&book, first, 4),
            Err(Error::InvalidLocation)
        ));
        assert!(matches!(
            library.split_chapter(&mut book, first, 4),
            Err(Error::InvalidLocation)
        ));
        assert!(matches!(
            ChapterMetadataChange::rename(&book, first, Some("a\u{7}b")),
            Err(Error::InvalidTitle)
        ));
        assert!(matches!(
            library.append_chapter(&mut book, Some("a\u{7}b"), ""),
            Err(Error::InvalidTitle)
        ));
        let fewer = Manuscript::new(Manuscript::from_book(&book).unwrap().chapters()[..1].to_vec())
            .unwrap();
        assert!(matches!(
            library.save_manuscript(&mut book, &fewer),
            Err(Error::InvalidStructuralEdit)
        ));
        assert_eq!(snapshot(&book_dir(&library, &book)), before);
        assert!(!library.has_pending_save(id).unwrap());

        let mut single = library.create("Single", "en").unwrap();
        let only = single.manifest.chapters[0].id;
        assert!(matches!(
            ChapterDeletion::prepare(&single, only),
            Err(Error::InvalidStructuralEdit)
        ));
        assert!(matches!(
            library.delete_chapter(&mut single, only),
            Err(Error::InvalidStructuralEdit)
        ));
    }

    /// A record written as literal text, as an earlier build left it (FR-11).
    #[test]
    fn version_1_journal_recovers_to_the_recorded_text() {
        let (_root, library, book) = fixture();
        let id = book.manifest.book.id;
        let [first, second, third] = [0, 1, 2].map(|index| book.manifest.chapters[index].id);
        let chapter = |id: Uuid, title: &str| {
            format!(
                "[[manifest.chapters]]\nid = \"{id}\"\nkind = \"chapter\"\n{title}\
                 file = \"manuscript/{id}.md\"\n\n"
            )
        };
        let record = format!(
            "version = 1\n\n[manifest]\nschema_version = 2\n\n[manifest.book]\nid = \"{id}\"\n\
             title = \"Journal\"\nlanguage = \"it-IT\"\nformat = \"novel\"\n\
             restart_numbering_by_part = false\n\n{}{}{}\
             [[chapters]]\nid = \"{first}\"\nbefore = \"one\"\nafter = \"È 🌱\"\n",
            chapter(first, ""),
            chapter(second, "title = \"Two\"\n"),
            chapter(third, ""),
        );
        fs::write(book_dir(&library, &book).join(JOURNAL_NAME), record).unwrap();

        assert!(library.recover_pending(id).unwrap());

        let saved = library.load(id).unwrap();
        assert_eq!(saved.manifest, book.manifest);
        assert_eq!(saved.chapter_prose(first).unwrap(), "È 🌱");
        assert_eq!(saved.chapter_prose(second).unwrap(), "two");
        assert_eq!((JOURNAL_VERSION, saved.manifest.schema_version), (1, 2));
    }

    #[test]
    fn malformed_or_unknown_journal_is_preserved_without_writes() {
        let (_root, library, book) = fixture();
        let id = book.manifest.book.id;
        let path = library.intent_path(id).unwrap();
        fs::write(&path, "broken = [").unwrap();
        assert!(matches!(
            library.recover_pending(id),
            Err(Error::CorruptJournal)
        ));
        assert_eq!(fs::read_to_string(path).unwrap(), "broken = [");
        let first = library
            .chapter_path(id, book.manifest.chapters[0].id)
            .unwrap();
        assert_eq!(fs::read_to_string(first).unwrap(), "one");
    }
}

/// Tests of the generalised-journal orchestration (`apply_intent`,
/// `recover_intent`) on synthetic intents.
#[cfg(test)]
mod engine_tests {
    use super::fault;
    use super::record::{FileWrite, Intent as Record, OperationKind};
    use super::tests::fixture;
    use super::*;
    use crate::storage::book_file::BookFile;
    use crate::storage::tests::snapshot;

    /// The first two chapter files of the fixture book, as "one" and "two".
    struct Scene {
        _root: tempfile::TempDir,
        library: Library,
        id: Uuid,
        dir: PathBuf,
        files: [BookFile; 2],
        baseline: Baseline,
    }

    fn scene() -> Scene {
        let (root, library, book) = fixture();
        let id = book.manifest.book.id;
        let dir = library.books.join(id.to_string());
        let files = [
            BookFile::Chapter(book.manifest.chapters[0].id),
            BookFile::Chapter(book.manifest.chapters[1].id),
        ];
        let mut baseline = Baseline::default();
        for file in [BookFile::Manifest, files[0], files[1]] {
            baseline.record(file, file.read_text(&dir).unwrap());
        }
        Scene {
            _root: root,
            library,
            id,
            dir,
            files,
            baseline,
        }
    }

    impl Scene {
        fn path(&self, index: usize) -> PathBuf {
            self.dir.join(self.files[index].relative_path())
        }

        fn intent(&self) -> Record {
            let write = |file, before: &str, after: &str| FileWrite {
                file,
                before: Some(before.into()),
                after: Some(after.into()),
            };
            Record::new(
                OperationKind::Text,
                vec![
                    write(self.files[0], "one", "È uno"),
                    write(self.files[1], "two", "🌱 due"),
                ],
            )
        }

        fn text(&self, index: usize) -> String {
            fs::read_to_string(self.path(index)).unwrap()
        }

        fn pending(&self) -> bool {
            self.library.has_pending_save(self.id).unwrap()
        }
    }

    #[test]
    fn apply_intent_publishes_after_text_clears_intent_and_refreshes_baseline() {
        let mut s = scene();
        let intent = s.intent();
        s.library
            .apply_intent(s.id, &mut s.baseline, &intent)
            .unwrap();
        assert_eq!((s.text(0), s.text(1)), ("È uno".into(), "🌱 due".into()));
        assert!(!s.pending());
        // A stale baseline would report the published files as external edits.
        s.baseline.verify(&s.dir).unwrap();
        assert!(s.library.load(s.id).is_ok());
    }

    #[test]
    fn apply_intent_refuses_an_external_manifest_change_and_touches_nothing() {
        let mut s = scene();
        let manifest = s.dir.join("book.toml");
        let edited = format!(
            "{}# edited outside\n",
            fs::read_to_string(&manifest).unwrap()
        );
        fs::write(&manifest, edited).unwrap();
        let before = snapshot(&s.dir);
        let intent = s.intent();
        let result = s.library.apply_intent(s.id, &mut s.baseline, &intent);
        assert!(matches!(result, Err(Error::ExternalChange)));
        assert_eq!(snapshot(&s.dir), before);
    }

    #[test]
    fn apply_intent_refuses_a_pending_intent() {
        let mut s = scene();
        let intent = s.intent();
        fault::fail_at(1);
        assert!(s
            .library
            .apply_intent(s.id, &mut s.baseline, &intent)
            .is_err());
        assert!(s.pending());
        let again = s.intent();
        let result = s.library.apply_intent(s.id, &mut s.baseline, &again);
        assert!(matches!(result, Err(Error::RecoveryRequired)));
    }

    #[test]
    fn recover_intent_with_nothing_pending_reports_it() {
        let s = scene();
        let before = snapshot(&s.dir);
        let outcome = s.library.recover_intent(s.id).unwrap();
        assert_eq!(outcome, RecoveryOutcome::NothingPending);
        assert_eq!(snapshot(&s.dir), before);
    }

    #[test]
    fn interrupted_apply_is_replayed_and_leaves_the_baseline_stale() {
        let mut s = scene();
        let intent = s.intent();
        // Reaches: IntentStaged, WriteStaged(0), WritePublished(0).
        fault::fail_at(3);
        let result = s.library.apply_intent(s.id, &mut s.baseline, &intent);
        assert!(matches!(result, Err(Error::Io(_))));
        assert_eq!((s.text(0), s.text(1)), ("È uno".into(), "two".into()));
        assert!(s.pending());
        // The caller state changes only after the intent is cleared.
        assert!(matches!(
            s.baseline.verify(&s.dir),
            Err(Error::ExternalChange)
        ));

        let outcome = s.library.recover_intent(s.id).unwrap();
        assert_eq!(outcome, RecoveryOutcome::Replayed);
        assert_eq!((s.text(0), s.text(1)), ("È uno".into(), "🌱 due".into()));
        assert!(!s.pending());
        assert!(s.library.load(s.id).is_ok());
    }

    #[test]
    fn recovery_with_an_externally_edited_destination_keeps_both_versions() {
        let mut s = scene();
        let intent = s.intent();
        fault::fail_at(1);
        assert!(s
            .library
            .apply_intent(s.id, &mut s.baseline, &intent)
            .is_err());
        fs::write(s.path(0), "edited outside").unwrap();

        let outcome = s.library.recover_intent(s.id).unwrap();
        assert_eq!(outcome, RecoveryOutcome::KeptBoth { retained: 2 });
        assert_eq!(
            (s.text(0), s.text(1)),
            ("edited outside".into(), "two".into())
        );
        assert!(!s.pending());
        assert_eq!(s.library.retained_copies(s.id).unwrap().len(), 2);
        assert!(s.library.load(s.id).is_ok());
    }

    #[test]
    fn unsupported_intent_or_manifest_version_is_refused_and_kept() {
        let s = scene();
        let path = s.dir.join(JOURNAL_NAME);
        fs::write(&path, "schema_version = 3\nfuture = true\n").unwrap();
        let result = s.library.recover_intent(s.id);
        assert!(matches!(result, Err(Error::UnsupportedVersion)));
        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            "schema_version = 3\nfuture = true\n"
        );

        fs::remove_file(&path).unwrap();
        let manifest = s.dir.join("book.toml");
        let source = fs::read_to_string(&manifest).unwrap();
        fs::write(
            &manifest,
            source.replace("schema_version = 2", "schema_version = 3"),
        )
        .unwrap();
        let result = s.library.recover_intent(s.id);
        assert!(matches!(result, Err(Error::UnsupportedVersion)));
    }

    #[test]
    fn staging_and_clearing_reach_their_fault_points() {
        let mut s = scene();
        let intent = s.intent();
        fault::fail_at(usize::MAX);
        s.library
            .apply_intent(s.id, &mut s.baseline, &intent)
            .unwrap();
        // IntentStaged, two writes (staged and published each), IntentCleared.
        assert_eq!(fault::points(), 6);
    }
}

/// Tests of the public operations switched to the generalised journal:
/// `save_document`, `split_chapter`, `merge_chapters`, `save_manuscript` and the
/// per-kind dispatch that guards staging and recovery.
#[cfg(test)]
mod switchover_tests {
    use super::fault;
    use super::merge_change::{build_split, ChapterSource, ManifestSource};
    use super::*;
    use crate::manuscript::{Manuscript, Position};
    use crate::markdown::serialise_chapter;
    use crate::storage::book_file::BookFile;
    use crate::storage::tests::snapshot;
    use std::time::SystemTime;

    /// The three-chapter fixture book ("one", "two" titled, "three"), freshly
    /// loaded so that its baseline describes the disk.
    fn loaded() -> (tempfile::TempDir, Library, OpenedBook) {
        let (root, library, book) = super::tests::fixture();
        let book = library.load(book.manifest.book.id).unwrap();
        (root, library, book)
    }

    fn book_dir(library: &Library, book: &OpenedBook) -> PathBuf {
        library.books.join(book.manifest.book.id.to_string())
    }

    fn modified(path: &Path) -> SystemTime {
        fs::metadata(path).unwrap().modified().unwrap()
    }

    fn chapter_ids(book: &OpenedBook) -> Vec<Uuid> {
        book.manifest.chapters.iter().map(|c| c.id).collect()
    }

    #[test]
    fn save_document_writes_only_changed_files_and_refreshes_the_baseline() {
        let (_root, library, mut book) = loaded();
        let id = book.manifest.book.id;
        let ids = chapter_ids(&book);
        let dir = book_dir(&library, &book);
        let untouched = [
            library.chapter_path(id, ids[0]).unwrap(),
            library.chapter_path(id, ids[2]).unwrap(),
            dir.join("book.toml"),
        ];
        let stamps: Vec<_> = untouched.iter().map(|path| modified(path)).collect();

        let mut next = book.document().clone();
        next.chapter_mut(ids[1])
            .unwrap()
            .replace(0..3, "due")
            .unwrap();
        library.save_document(&mut book, &next).unwrap();

        let expected = serialise_chapter(next.chapters().nth(1).unwrap());
        let edited = library.chapter_path(id, ids[1]).unwrap();
        assert_eq!(fs::read_to_string(edited).unwrap(), expected);
        let after: Vec<_> = untouched.iter().map(|path| modified(path)).collect();
        assert_eq!(after, stamps);
        assert!(!library.has_pending_save(id).unwrap());
        book.baseline.verify(&dir).unwrap();
        assert_eq!(
            book.baseline.text(BookFile::Chapter(ids[1])),
            Some(expected.as_str())
        );
        assert_eq!(book.document(), &next);
        assert_eq!(book.chapter_prose(ids[1]).unwrap(), "due");

        // The refreshed handle can save again, and an unchanged document is a no-op.
        let same = book.document().clone();
        library.save_document(&mut book, &same).unwrap();
        next.chapter_mut(ids[2])
            .unwrap()
            .replace(0..5, "tre")
            .unwrap();
        library.save_document(&mut book, &next).unwrap();
        assert_eq!(
            library.load(id).unwrap().chapter_prose(ids[2]).unwrap(),
            "tre"
        );
    }

    #[test]
    fn failed_save_leaves_the_baseline_and_the_document_unchanged() {
        let (_root, library, mut book) = loaded();
        let id = book.manifest.book.id;
        let ids = chapter_ids(&book);
        let dir = book_dir(&library, &book);
        let old_text = book
            .baseline
            .text(BookFile::Chapter(ids[1]))
            .unwrap()
            .to_owned();
        let old_document = book.document().clone();
        let mut next = book.document().clone();
        next.chapter_mut(ids[1])
            .unwrap()
            .replace(0..3, "due")
            .unwrap();

        // Fails right after the intent is staged: nothing has been published.
        fault::fail_at(1);
        let result = library.save_document(&mut book, &next);
        assert!(matches!(result, Err(Error::Io(_))), "{result:?}");
        assert_eq!(book.document(), &old_document);
        assert_eq!(
            book.baseline.text(BookFile::Chapter(ids[1])),
            Some(old_text.as_str())
        );
        book.baseline.verify(&dir).unwrap();
        assert!(library.has_pending_save(id).unwrap());
        assert_eq!(
            library.recover_intent(id).unwrap(),
            RecoveryOutcome::Replayed
        );
        assert_eq!(
            library.load(id).unwrap().chapter_prose(ids[1]).unwrap(),
            "due"
        );
    }

    #[test]
    fn split_in_a_plain_chapter_creates_the_second_chapter_and_conserves_text() {
        let (_root, library, mut book) = loaded();
        let id = book.manifest.book.id;
        let ids = chapter_ids(&book);
        let dir = book_dir(&library, &book);

        let new_id = library.split_chapter(&mut book, ids[0], 1).unwrap();

        let saved = library.load(id).unwrap();
        assert_eq!(saved.manifest, book.manifest);
        assert_eq!(saved.manifest.chapters.len(), 4);
        assert_eq!(saved.manifest.chapters[0].id, ids[0]);
        assert_eq!(saved.manifest.chapters[1].id, new_id);
        assert_eq!(saved.manifest.chapters[1].title, None);
        assert_eq!(saved.chapter_prose(ids[0]).unwrap(), "o");
        assert_eq!(saved.chapter_prose(new_id).unwrap(), "ne");
        assert_eq!(saved.chapter_prose(ids[1]).unwrap(), "two");
        book.baseline.verify(&dir).unwrap();
        assert_eq!(book.document().chapters().count(), 4);

        // The same handle keeps working without a reload.
        let third = library.split_chapter(&mut book, new_id, 1).unwrap();
        assert_eq!(book.manifest.chapters.len(), 5);
        assert_eq!(book.chapter_prose(new_id).unwrap(), "n");
        assert_eq!(book.chapter_prose(third).unwrap(), "e");
        assert!(!library.has_pending_save(id).unwrap());
    }

    #[test]
    fn merge_joins_with_the_virtual_newline_and_detaches_the_second_chapter() {
        let (_root, library, mut book) = loaded();
        let id = book.manifest.book.id;
        let ids = chapter_ids(&book);
        let dir = book_dir(&library, &book);

        library.merge_chapters(&mut book, ids[1], ids[2]).unwrap();

        let saved = library.load(id).unwrap();
        assert_eq!(saved.manifest, book.manifest);
        assert_eq!(saved.manifest.chapters.len(), 2);
        assert_eq!(saved.manifest.chapters[1].id, ids[1]);
        assert_eq!(saved.manifest.chapters[1].title.as_deref(), Some("Two"));
        let merged = saved.document().chapters().nth(1).unwrap();
        assert_eq!(merged.body().visible_text(), "two\nthree");
        let detached = library.chapter_path(id, ids[2]).unwrap();
        assert_eq!(regular_text(&detached).unwrap(), "three");
        book.baseline.verify(&dir).unwrap();
        assert_eq!(book.document().chapters().count(), 2);
        assert_eq!(
            book.document()
                .chapters()
                .nth(1)
                .unwrap()
                .body()
                .visible_text(),
            "two\nthree"
        );
    }

    #[test]
    fn tampered_split_intent_on_disk_is_corrupt_and_kept() {
        let (_root, library, book) = loaded();
        let id = book.manifest.book.id;
        let ids = chapter_ids(&book);
        let dir = book_dir(&library, &book);
        let manifest = ManifestSource {
            manifest: &book.manifest,
            text: book.baseline.text(BookFile::Manifest).unwrap(),
        };
        let chapter = ChapterSource {
            chapter: book.document().chapters().next().unwrap(),
            text: book.baseline.text(BookFile::Chapter(ids[0])).unwrap(),
        };
        let mut intent = build_split(manifest, chapter, 1, Uuid::new_v4()).unwrap();
        // Structurally valid, but the halves no longer conserve the text.
        intent.writes[1].after = Some("lost".into());
        intent.stage(&dir).unwrap();
        let staged = fs::read(dir.join(JOURNAL_NAME)).unwrap();
        let before = snapshot(&dir);

        let result = library.recover_intent(id);
        assert!(matches!(result, Err(Error::CorruptJournal)), "{result:?}");
        assert_eq!(snapshot(&dir), before);
        assert_eq!(fs::read(dir.join(JOURNAL_NAME)).unwrap(), staged);
    }

    #[test]
    fn apply_intent_refuses_an_intent_whose_kind_does_not_match_its_writes() {
        let (_root, library, mut book) = loaded();
        let id = book.manifest.book.id;
        let ids = chapter_ids(&book);
        let dir = book_dir(&library, &book);
        let manifest = ManifestSource {
            manifest: &book.manifest,
            text: book.baseline.text(BookFile::Manifest).unwrap(),
        };
        let chapter = ChapterSource {
            chapter: book.document().chapters().next().unwrap(),
            text: book.baseline.text(BookFile::Chapter(ids[0])).unwrap(),
        };
        let mut intent = build_split(manifest, chapter, 1, Uuid::new_v4()).unwrap();
        intent.operation = record::OperationKind::Merge;
        let before = snapshot(&dir);

        let result = library.apply_intent(id, &mut book.baseline, &intent);
        assert!(matches!(result, Err(Error::CorruptJournal)), "{result:?}");
        assert_eq!(snapshot(&dir), before);
        assert!(!library.has_pending_save(id).unwrap());
    }

    #[test]
    fn save_manuscript_writes_only_the_edited_plain_chapter() {
        let (_root, library, mut book) = loaded();
        let id = book.manifest.book.id;
        let ids = chapter_ids(&book);
        let dir = book_dir(&library, &book);
        let untouched = [
            library.chapter_path(id, ids[0]).unwrap(),
            library.chapter_path(id, ids[2]).unwrap(),
            dir.join("book.toml"),
        ];
        let stamps: Vec<_> = untouched.iter().map(|path| modified(path)).collect();

        let mut manuscript = Manuscript::from_book(&book).unwrap();
        let at = |chapter, offset| Position { chapter, offset };
        manuscript
            .replace(at(ids[1], 1), at(ids[1], 1), "X")
            .unwrap();
        library.save_manuscript(&mut book, &manuscript).unwrap();

        let edited = library.chapter_path(id, ids[1]).unwrap();
        assert_eq!(fs::read_to_string(edited).unwrap(), "tXwo");
        let after: Vec<_> = untouched.iter().map(|path| modified(path)).collect();
        assert_eq!(after, stamps);
        book.baseline.verify(&dir).unwrap();
        assert!(!library.has_pending_save(id).unwrap());

        // A second save on the same handle sees the refreshed state.
        let mut again = Manuscript::from_book(&book).unwrap();
        again.replace(at(ids[2], 0), at(ids[2], 0), "Y").unwrap();
        library.save_manuscript(&mut book, &again).unwrap();
        let saved = library.load(id).unwrap();
        assert_eq!(saved.chapter_prose(ids[1]).unwrap(), "tXwo");
        assert_eq!(saved.chapter_prose(ids[2]).unwrap(), "Ythree");
    }
}
