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
mod progress;
mod replacement;
mod text_flush;
mod text_save;
mod unsaved;

pub(crate) mod fault;
#[cfg(test)]
mod fault_matrix;
pub(in crate::storage) mod record;
mod replay;
mod retained;
use super::baseline::Baseline;
use super::book_file::BookFile;
pub(in crate::storage) use append::build_append_intent;
pub use deletion::{ChapterDeletion, ChapterRestoration};
pub use merge_change::{ChapterMerge, ChapterSplit};
pub use replacement::ChapterReplacement;
pub use replay::RecoveryOutcome;
pub use retained::RetainedCopy;

const JOURNAL_NAME: &str = ".pending-save.toml";

/// Whether a chapter title held by an intent is accepted and normalised.
fn recorded_title_is_valid(chapter: &Chapter) -> bool {
    matches!(
        chapter_title(chapter.title.as_deref()),
        Ok(title) if title == chapter.title
    )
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
    ///   After an error past staging, run `Library::recover_pending`.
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
        if opened.manifest.book.format == BookFormat::Screenplay {
            return Err(Error::InvalidStructuralEdit);
        }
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
        (opened.manifest, opened.document) = next;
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
        (opened.manifest, opened.document) = next;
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
    /// - [`Error::InvalidBook`], [`Error::InvalidItem`],
    ///   [`Error::Serialization`]: `next` cannot be rendered.
    /// - [`Error::ExternalChange`], [`Error::RecoveryRequired`],
    ///   [`Error::CorruptJournal`] and I/O errors from [`Library::apply_intent`].
    ///   After an error past staging, run `Library::recover_pending`.
    pub fn save_document(&self, opened: &mut OpenedBook, next: &BookDocument) -> Result<()> {
        self.write_document(opened, next, text_save::SectionIdentity::Assign)
    }

    /// Builds, applies and records one document save with the given policy for
    /// section identity. `opened` takes the document and the reassignments of
    /// the build only after the record is cleared; a save that writes nothing
    /// leaves both as they were.
    ///
    /// # Errors
    ///
    /// Those of [`Library::save_document`].
    pub(in crate::storage) fn write_document(
        &self,
        opened: &mut OpenedBook,
        next: &BookDocument,
        identity: text_save::SectionIdentity<'_>,
    ) -> Result<()> {
        let Some(save) = text_save::build_document_intent(opened, next, identity)? else {
            return Ok(());
        };
        self.apply_intent(opened.manifest.book.id, &mut opened.baseline, &save.intent)?;
        opened.document = save.document;
        opened.reassignments = save.reassignments;
        Ok(())
    }

    fn intent_path(&self, id: Uuid) -> Result<PathBuf> {
        directory(&self.books)?;
        let book = self.books.join(id.to_string());
        directory(&book)?;
        Ok(book.join(JOURNAL_NAME))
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
        OperationKind::Replace => replacement::validate(intent),
        OperationKind::Metadata => match intent.writes.as_slice() {
            [write] if write.file == BookFile::Manifest => Ok(()),
            _ => Err(Error::CorruptJournal),
        },
    }
}

/// What `opened` holds once `intent` has been applied: its manifest and its
/// document, with the chapters in the order of the new manifest.
///
/// Computed before the intent is applied so that the caller can assign the
/// result only after the record is cleared, with nothing left that can fail. A
/// chapter the intent writes is parsed from its after-text; the others are kept
/// as `opened` holds them, and the note, Darling and section records are carried over. The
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
) -> Result<(Manifest, BookDocument)> {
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
    let mut chapters = Vec::with_capacity(manifest.chapters.len());
    // Walk the new manifest in order: this is the order of the chapters.
    for entry in &manifest.chapters {
        let written = intent
            .writes
            .iter()
            .find(|write| write.file == BookFile::Chapter(entry.id))
            .and_then(|write| write.after.as_deref());
        if let Some(text) = written {
            chapters.push(parse_chapter(entry.id, entry.title.clone(), text).of_kind(entry.kind));
            continue;
        }
        let kept = opened
            .document
            .chapters()
            .find(|chapter| chapter.id() == entry.id)
            .ok_or(Error::InvalidBook)?;
        chapters.push(kept.clone());
    }
    let mut notes = opened.document.notes().to_vec();
    let mut darlings = opened.document.darlings().to_vec();
    let mut sections = opened.document.sections().to_vec();
    let mut loose = opened.document.loose().to_vec();
    // Each item write is a create (no before), a rewrite or a remove (no after)
    // of one file; the records of the post-state follow the files.
    for write in &intent.writes {
        let is_item = matches!(
            write.file,
            BookFile::Section(_) | BookFile::Note(_) | BookFile::Darling(_) | BookFile::Loose(_)
        );
        let recorded = opened.baseline.text(write.file).is_some();
        // A create over a file the baseline holds, or a remove of one it does
        // not, contradicts the disk the intent was built from.
        let creates_over_present = write.before.is_none() && recorded;
        let removes_absent = write.after.is_none() && !recorded;
        if is_item && (creates_over_present || removes_absent) {
            return Err(Error::CorruptJournal);
        }
        let text = write.after.as_deref();
        match write.file {
            BookFile::Section(id) => {
                let slot = sections.iter().position(|record| record.id.uuid() == id);
                let record = text
                    .map(|text| text_save::section_record(id, text))
                    .transpose()?;
                replace_record(&mut sections, slot, record);
            }
            BookFile::Note(id) => {
                let slot = notes.iter().position(|record| record.id.uuid() == id);
                let record = text
                    .map(|text| text_save::note_record(id, text))
                    .transpose()?;
                replace_record(&mut notes, slot, record);
            }
            BookFile::Darling(id) => {
                let slot = darlings.iter().position(|record| record.id.uuid() == id);
                let record = text
                    .map(|text| text_save::darling_record(id, text))
                    .transpose()?;
                replace_record(&mut darlings, slot, record);
            }
            BookFile::Loose(id) => {
                let slot = loose.iter().position(|record| record.id == id);
                let record = text
                    .map(|text| text_save::loose_record(id, text))
                    .transpose()?;
                replace_record(&mut loose, slot, record);
            }
            BookFile::Manifest
            | BookFile::Chapter(_)
            | BookFile::Script(_)
            | BookFile::ScriptIndex
            | BookFile::DeletedChapter(_) => {}
        }
    }
    let mut document = BookDocument::new(chapters, notes, darlings, sections)?;
    document.set_loose(loose)?;
    Ok((manifest, document))
}

/// Puts `record` where the item file's old record was: replaces it, removes it
/// when the file is removed, or appends it for a created file. A remove of a
/// record the document does not hold (a damaged file) changes nothing.
fn replace_record<T>(records: &mut Vec<T>, slot: Option<usize>, record: Option<T>) {
    match (slot, record) {
        (Some(index), Some(record)) => records[index] = record,
        (Some(index), None) => {
            records.remove(index);
        }
        (None, Some(record)) => records.push(record),
        (None, None) => {}
    }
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
    /// After an error past staging, run `Library::recover_pending`.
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
            baseline.record_write(write.file, write.after.clone());
        }
        Ok(())
    }

    /// Builds the intent that saves `next` over `opened`, as
    /// [`Library::save_document`] does, and stops once it is durable: the first
    /// publish step has not run, as after a fault there. `opened` is left as it
    /// was. A save that would write nothing stages nothing.
    ///
    /// Only for `fixture::stage_pending_text_save`, which is the shell's way to
    /// reach a pending save without a hand-written intent.
    ///
    /// # Errors
    ///
    /// Those of [`Library::save_document`] up to and including staging.
    #[cfg(feature = "fixture")]
    pub(in crate::storage) fn stage_document_intent(
        &self,
        opened: &OpenedBook,
        next: &BookDocument,
    ) -> Result<()> {
        let Some(save) =
            text_save::build_document_intent(opened, next, text_save::SectionIdentity::Assign)?
        else {
            return Ok(());
        };
        let id = opened.manifest.book.id;
        let _lock = self.lock_book(id)?;
        let book_dir = self.books.join(id.to_string());
        self.require_no_pending(id)?;
        opened.baseline.verify(&book_dir)?;
        validate_operation(&save.intent)?;
        save.intent.stage(&book_dir)?;
        fault::reach(fault::FaultPoint::IntentStaged)?;
        Ok(())
    }

    /// Explicit recovery entry point: finish the intent pending for book `id`,
    /// if any.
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
    pub fn recover_pending(&self, id: Uuid) -> Result<RecoveryOutcome> {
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
mod tests;

/// Tests of the generalised-journal orchestration (`apply_intent`,
/// `Library::recover_pending`) on synthetic intents.
#[cfg(test)]
mod engine_tests;

/// Tests of the public operations switched to the generalised journal:
/// `save_document`, `split_chapter`, `merge_chapters`, `save_manuscript` and the
/// per-kind dispatch that guards staging and recovery.
#[cfg(test)]
mod switchover_tests;

/// Tests of note, Darling and section files written through
/// `save_document`: lifecycle, damaged items, folders and replay.
#[cfg(test)]
mod item_writes_tests;
