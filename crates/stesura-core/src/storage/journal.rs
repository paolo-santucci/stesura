//! Recoverable roll-forward text writes, chapter append, split and merge.
//! A durable intent contains the old and new Markdown, not another canonical
//! document format. The manifest must match and every destination must contain
//! either its recorded old or new value. Never overwrite an observed conflict.
//! Advisory locking coordinates Stesura processes, not external editors.

use super::*;
use crate::manuscript::Manuscript;
use std::fs::OpenOptions;

mod deletion;
mod merge_change;
pub use deletion::ChapterDeletion;
use deletion::{DeleteWrite, RestoreWrite};
pub use merge_change::{ChapterMerge, ChapterSplit};

const JOURNAL_VERSION: u32 = 1;
const JOURNAL_NAME: &str = ".pending-save.toml";
const LOCK_NAME: &str = ".write-lock";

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
struct AppendWrite {
    chapter: Chapter,
    source: String,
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
    pub(super) fn lock_book(&self, id: Uuid) -> Result<File> {
        directory(&self.books)?;
        let book = self.books.join(id.to_string());
        directory(&book)?;
        let path = book.join(LOCK_NAME);
        match fs::symlink_metadata(&path) {
            Ok(metadata) if !metadata.file_type().is_file() => {
                return Err(Error::CorruptJournal);
            }
            Ok(_) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }
        let lock = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(path)?;
        lock.lock()?;
        Ok(lock)
    }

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

    /// Save a text-only edit of the complete manuscript. Once intent is
    /// durable, recovery can finish it after interruption. Never call this
    /// for structural changes; the journal format is intentionally narrow.
    pub fn save_manuscript(&self, opened: &mut OpenedBook, manuscript: &Manuscript) -> Result<()> {
        let id = opened.manifest.book.id;
        let _lock = self.lock_book(id)?;
        self.verify(opened)?;
        // The manuscript layer still reports `io::Error`, which `?` would turn
        // into `Io`; each of these calls has a single cause here.
        let baseline = Manuscript::from_book(opened).map_err(|_| Error::InvalidBook)?;
        let mut writes = Vec::new();
        let changed = manuscript
            .changed_chapters(&baseline)
            .map_err(|_| Error::InvalidStructuralEdit)?;
        for chapter in changed {
            let index = opened.chapter_index(chapter.id)?;
            writes.push(ChapterWrite {
                id: chapter.id,
                before: opened.markdown[index].clone(),
                after: crate::markdown::encode(&chapter.prose)?,
            });
        }
        if writes.is_empty() {
            return Ok(());
        }
        let intent = Intent {
            version: JOURNAL_VERSION,
            manifest: opened.manifest.clone(),
            chapters: writes,
            append: None,
            delete: None,
            restore: None,
            merge: None,
        };
        self.stage_intent(id, &intent)?;
        self.replay(id, &intent, |_| Ok(()))?;
        for write in intent.chapters {
            let index = opened.chapter_index(write.id)?;
            opened.markdown[index] = write.after;
        }
        Ok(())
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

    pub(super) fn append_with_journal(
        &self,
        opened: &mut OpenedBook,
        title: Option<String>,
        source: String,
    ) -> Result<Uuid> {
        self.insert_with_journal(opened, title, source, Vec::new())
    }

    /// Split at a Unicode scalar offset, retaining original ID and title.
    pub fn split_chapter(&self, opened: &mut OpenedBook, id: Uuid, offset: usize) -> Result<Uuid> {
        let _lock = self.lock_book(opened.manifest.book.id)?;
        let (write, suffix) = Self::split_write(opened, id, offset)?;
        self.insert_with_journal(opened, None, suffix, vec![write])
    }

    fn split_write(opened: &OpenedBook, id: Uuid, offset: usize) -> Result<(ChapterWrite, String)> {
        let index = opened.chapter_index(id)?;
        let prose = opened.chapter_prose(id)?;
        let byte = if offset == prose.chars().count() {
            prose.len()
        } else {
            prose
                .char_indices()
                .nth(offset)
                .map(|(byte, _)| byte)
                .ok_or(Error::InvalidLocation)?
        };
        let (left, right) = prose.split_at(byte);
        let write = ChapterWrite {
            id,
            before: opened.markdown[index].clone(),
            after: crate::markdown::encode(left)?,
        };
        Ok((write, crate::markdown::encode(right)?))
    }

    /// Merge adjacent chapters by concatenating their exact decoded prose.
    /// Keep the first ID/title and retain the detached Markdown on disk.
    /// Until structural metadata recovery exists, refuse a titled second chapter.
    pub fn merge_chapters(
        &self,
        opened: &mut OpenedBook,
        retained: Uuid,
        removed: Uuid,
    ) -> Result<()> {
        let book_id = opened.manifest.book.id;
        let _lock = self.lock_book(book_id)?;
        self.verify(opened)?;
        let intent = Self::merge_intent(opened, retained, removed)?;
        let next = self.merge_manifest(book_id, &intent)?;
        self.stage_intent(book_id, &intent)?;
        self.replay(book_id, &intent, |_| Ok(()))?;
        let first = opened.chapter_index(retained)?;
        let second = opened.chapter_index(removed)?;
        opened.markdown[first] = intent.chapters[0].after.clone();
        opened.markdown.remove(second);
        opened.manifest = next;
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
            || removed.kind != "chapter"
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

    fn insert_with_journal(
        &self,
        opened: &mut OpenedBook,
        title: Option<String>,
        source: String,
        writes: Vec<ChapterWrite>,
    ) -> Result<Uuid> {
        self.verify(opened)?;
        let index = match writes.first() {
            Some(write) => opened.chapter_index(write.id)? + 1,
            None => opened.manifest.chapters.len(),
        };
        let book_id = opened.manifest.book.id;
        let id = Uuid::new_v4();
        let path = self.chapter_path(book_id, id)?;
        match fs::symlink_metadata(&path) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
            Ok(_) => return Err(Error::Conflict),
        }
        let chapter = Chapter {
            id,
            kind: "chapter".into(),
            title,
            file: chapter_file(id),
        };
        let intent = Intent {
            version: JOURNAL_VERSION,
            manifest: opened.manifest.clone(),
            chapters: writes,
            delete: None,
            restore: None,
            merge: None,
            append: Some(AppendWrite {
                chapter: chapter.clone(),
                source: source.clone(),
            }),
        };
        self.stage_intent(book_id, &intent)?;
        self.replay(book_id, &intent, |_| Ok(()))?;
        for write in intent.chapters {
            let old_index = opened.chapter_index(write.id)?;
            opened.markdown[old_index] = write.after;
        }
        opened.manifest.chapters.insert(index, chapter);
        opened.markdown.insert(index, source);
        Ok(id)
    }

    fn append_manifest(&self, id: Uuid, intent: &Intent, append: &AppendWrite) -> Result<Manifest> {
        let chapter = &append.chapter;
        if intent.chapters.len() > 1
            || intent.manifest.book.id != id
            || chapter.kind != "chapter"
            || chapter.file != chapter_file(chapter.id)
            || !recorded_title_is_valid(chapter)
            || intent
                .manifest
                .chapters
                .iter()
                .any(|old| old.id == chapter.id)
        {
            return Err(Error::CorruptJournal);
        }
        let suffix = recorded_prose(&append.source)?;
        let mut next = intent.manifest.clone();
        let index = if let Some(write) = intent.chapters.first() {
            let original = next
                .chapters
                .iter()
                .position(|old| old.id == write.id)
                .ok_or(Error::CorruptJournal)?;
            let before = recorded_prose(&write.before)?;
            let after = recorded_prose(&write.after)?;
            if after + &suffix != before || chapter.title.is_some() {
                return Err(Error::CorruptJournal);
            }
            original + 1
        } else {
            next.chapters.len()
        };
        next.chapters.insert(index, chapter.clone());
        let current = self.manifest(id)?;
        if current != intent.manifest && current != next {
            return Err(Error::Conflict);
        }
        let present = self.append_destination(id, append)?;
        if current == next && !present {
            return Err(Error::Conflict);
        }
        if let Some(write) = intent.chapters.first() {
            let source = self.check_destination(id, write)?;
            if (current == next && source != write.after) || (!present && source != write.before) {
                return Err(Error::Conflict);
            }
        }
        Ok(next)
    }

    fn append_destination(&self, id: Uuid, append: &AppendWrite) -> Result<bool> {
        let path = self.chapter_path(id, append.chapter.id)?;
        match regular_text(&path) {
            Ok(source) if source == append.source => Ok(true),
            Ok(_) => Err(Error::Conflict),
            Err(Error::Io(error)) if error.kind() == io::ErrorKind::NotFound => Ok(false),
            Err(error) => Err(error),
        }
    }

    fn replay_append(
        &self,
        id: Uuid,
        intent: &Intent,
        append: &AppendWrite,
        mut checkpoint: impl FnMut(usize) -> io::Result<()>,
    ) -> Result<()> {
        let next = self.append_manifest(id, intent, append)?;
        let path = self.chapter_path(id, append.chapter.id)?;
        let parent = path.parent().ok_or(Error::InvalidBook)?;
        if !self.append_destination(id, append)? {
            let staged = prepared_file(parent, append.source.as_bytes())?;
            staged
                .persist_noclobber(&path)
                .map_err(|error| error.error)?;
        }
        sync_directory(parent)?;
        checkpoint(0)?;
        self.append_manifest(id, intent, append)?;
        if let Some(write) = intent.chapters.first() {
            self.replay_chapter_write(id, write)?;
            checkpoint(1)?;
        }
        self.append_manifest(id, intent, append)?;
        let book_dir = self.books.join(id.to_string());
        if self.manifest(id)? != next {
            let source = toml::to_string_pretty(&next).map_err(|_| Error::Serialization)?;
            let staged = prepared_file(&book_dir, source.as_bytes())?;
            self.append_manifest(id, intent, append)?;
            if self.manifest(id)? != next {
                staged
                    .persist(book_dir.join("book.toml"))
                    .map_err(|error| error.error)?;
            }
        }
        sync_directory(&book_dir)?;
        checkpoint(1 + intent.chapters.len())?;
        if self.append_manifest(id, intent, append)? != next || self.manifest(id)? != next {
            return Err(Error::Conflict);
        }
        if !self.append_destination(id, append)? {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manuscript::Position;
    use crate::storage::tests::snapshot;
    use crate::storage::{ChapterDeletion, ChapterMetadataChange};

    fn fixture() -> (tempfile::TempDir, Library, OpenedBook) {
        let root = tempfile::tempdir().unwrap();
        let library = Library::open(root.path()).unwrap();
        let mut book = library.create("Journal", "it-IT").unwrap();
        library.save(&mut book, "one").unwrap();
        library
            .append_chapter(&mut book, Some("Two"), "two")
            .unwrap();
        library.append_chapter(&mut book, None, "three").unwrap();
        (root, library, book)
    }

    fn intent(book: &OpenedBook) -> Intent {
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
    fn interrupted_batch_recovers_after_each_durable_write() {
        for stop in 0..2 {
            let (root, library, book) = fixture();
            let id = book.manifest.book.id;
            let intent = intent(&book);
            {
                let _lock = library.lock_book(id).unwrap();
                library.stage_intent(id, &intent).unwrap();
                let result = library.replay(id, &intent, |index| {
                    if index == stop {
                        Err(io::Error::other("simulated interruption"))
                    } else {
                        Ok(())
                    }
                });
                assert!(matches!(result, Err(Error::Io(_))));
            }
            let reopened = Library::open(root.path()).unwrap();
            assert!(reopened.has_pending_save(id).unwrap());
            assert!(matches!(reopened.load(id), Err(Error::RecoveryRequired)));
            assert!(reopened.recover_pending(id).unwrap());
            assert!(!reopened.recover_pending(id).unwrap());
            let saved = reopened.load(id).unwrap();
            assert_eq!(saved.chapter_prose(intent.chapters[0].id).unwrap(), "È");
            assert_eq!(saved.chapter_prose(intent.chapters[1].id).unwrap(), "🌱");
            assert_eq!(
                saved.chapter_prose(book.manifest.chapters[2].id).unwrap(),
                "three"
            );
            assert_eq!(saved.manifest, book.manifest);
        }
    }

    #[test]
    fn conflict_stops_recovery_before_replacing_other_destinations() {
        let (_root, library, book) = fixture();
        let id = book.manifest.book.id;
        let intent = intent(&book);
        library.stage_intent(id, &intent).unwrap();
        let second = library.chapter_path(id, intent.chapters[1].id).unwrap();
        fs::write(&second, "external").unwrap();
        assert!(matches!(library.recover_pending(id), Err(Error::Conflict)));
        assert_eq!(fs::read_to_string(second).unwrap(), "external");
        let first = library.chapter_path(id, intent.chapters[0].id).unwrap();
        assert_eq!(fs::read_to_string(first).unwrap(), "one");
        assert!(library.has_pending_save(id).unwrap());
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
    fn successful_batch_persists_only_changed_chapters() {
        let (_root, library, mut book) = fixture();
        let id = book.manifest.book.id;
        let first = book.manifest.chapters[0].id;
        let second = book.manifest.chapters[1].id;
        let third = book.manifest.chapters[2].id;
        let unchanged = library.chapter_path(id, third).unwrap();
        let before = fs::metadata(&unchanged).unwrap().modified().unwrap();
        let mut manuscript = Manuscript::from_book(&book).unwrap();
        manuscript
            .replace(
                Position {
                    chapter: first,
                    offset: 1,
                },
                Position {
                    chapter: second,
                    offset: 1,
                },
                "È",
            )
            .unwrap();
        library.save_manuscript(&mut book, &manuscript).unwrap();
        assert_eq!(
            Manuscript::from_book(&library.load(id).unwrap()).unwrap(),
            manuscript
        );
        assert_eq!(fs::metadata(unchanged).unwrap().modified().unwrap(), before);
        assert!(!library.has_pending_save(id).unwrap());
    }

    #[test]
    fn interrupted_append_recovers_after_each_durable_checkpoint() {
        for stop in 0..2 {
            let (root, library, book) = fixture();
            let id = book.manifest.book.id;
            let new_id = Uuid::new_v4();
            let intent = append_intent(&book, new_id);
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
            assert_eq!(&saved.manifest.chapters[..3], &book.manifest.chapters);
            assert_eq!(saved.manifest.chapters[3].id, new_id);
            assert_eq!(saved.manifest.chapters[3].title.as_deref(), Some("Quattro"));
            assert_eq!(saved.chapter_prose(new_id).unwrap(), "È 🌱");
        }
    }

    #[test]
    fn append_recovery_preserves_conflicting_destination() {
        let (_root, library, book) = fixture();
        let id = book.manifest.book.id;
        let new_id = Uuid::new_v4();
        let intent = append_intent(&book, new_id);
        library.stage_intent(id, &intent).unwrap();
        let path = library.chapter_path(id, new_id).unwrap();
        fs::write(&path, "external").unwrap();
        assert!(matches!(library.recover_pending(id), Err(Error::Conflict)));
        assert_eq!(fs::read_to_string(path).unwrap(), "external");
        assert_eq!(library.manifest(id).unwrap(), book.manifest);
        assert!(library.has_pending_save(id).unwrap());
    }

    fn append_intent(book: &OpenedBook, id: Uuid) -> Intent {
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
                    kind: "chapter".into(),
                    title: Some("Quattro".into()),
                    file: chapter_file(id),
                },
                source: "È 🌱".into(),
            }),
        }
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
        assert_eq!(saved.chapter_prose(second).unwrap(), "È🌱\n fine");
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
            "version = 1\n\n[manifest]\nschema_version = 1\n\n[manifest.book]\nid = \"{id}\"\n\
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
        assert_eq!((JOURNAL_VERSION, saved.manifest.schema_version), (1, 1));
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
