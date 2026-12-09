//! Recoverable roll-forward text writes, chapter append and split.
//! A durable intent contains the old and new Markdown, not another canonical
//! document format. The manifest must match and every destination must contain
//! either its recorded old or new value. Never overwrite an observed conflict.
//! Advisory locking coordinates Stesura processes, not external editors.

use super::*;
use crate::manuscript::Manuscript;
use std::fs::OpenOptions;

const JOURNAL_VERSION: u32 = 1;
const JOURNAL_NAME: &str = ".pending-save.toml";
const LOCK_NAME: &str = ".write-lock";

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Intent {
    version: u32,
    manifest: Manifest,
    chapters: Vec<ChapterWrite>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    append: Option<AppendWrite>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct AppendWrite {
    chapter: Chapter,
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
    pub(super) fn lock_book(&self, id: Uuid) -> io::Result<File> {
        directory(&self.books)?;
        let book = self.books.join(id.to_string());
        directory(&book)?;
        let path = book.join(LOCK_NAME);
        match fs::symlink_metadata(&path) {
            Ok(metadata) if !metadata.file_type().is_file() => {
                return Err(invalid("Invalid book lock"));
            }
            Ok(_) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error),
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

    pub(super) fn require_no_pending(&self, id: Uuid) -> io::Result<()> {
        if self.has_pending_save(id)? {
            return Err(io::Error::other(
                "Interrupted manuscript save; explicit recovery required",
            ));
        }
        Ok(())
    }

    pub fn has_pending_save(&self, id: Uuid) -> io::Result<bool> {
        let path = self.intent_path(id)?;
        match fs::symlink_metadata(path) {
            Ok(metadata) if metadata.file_type().is_file() => Ok(true),
            Ok(_) => Err(invalid("Invalid pending save file")),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
            Err(error) => Err(error),
        }
    }

    /// Save a text-only edit of the complete manuscript. Once intent is
    /// durable, recovery can finish it after interruption. Never call this
    /// for structural changes; the journal format is intentionally narrow.
    pub fn save_manuscript(
        &self,
        opened: &mut OpenedBook,
        manuscript: &Manuscript,
    ) -> io::Result<()> {
        let id = opened.manifest.book.id;
        let _lock = self.lock_book(id)?;
        self.verify(opened)?;
        let baseline = Manuscript::from_book(opened)?;
        let mut writes = Vec::new();
        for chapter in manuscript.changed_chapters(&baseline)? {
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
    pub fn recover_pending(&self, id: Uuid) -> io::Result<bool> {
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
    ) -> io::Result<Uuid> {
        self.insert_with_journal(opened, title, source, Vec::new())
    }

    /// Split at a Unicode scalar offset, retaining original ID and title.
    pub fn split_chapter(
        &self,
        opened: &mut OpenedBook,
        id: Uuid,
        offset: usize,
    ) -> io::Result<Uuid> {
        let _lock = self.lock_book(opened.manifest.book.id)?;
        let index = opened.chapter_index(id)?;
        let prose = opened.chapter_prose(id)?;
        let byte = if offset == prose.chars().count() {
            prose.len()
        } else {
            prose
                .char_indices()
                .nth(offset)
                .map(|(byte, _)| byte)
                .ok_or_else(|| invalid("Invalid split offset"))?
        };
        let (left, right) = prose.split_at(byte);
        let write = ChapterWrite {
            id,
            before: opened.markdown[index].clone(),
            after: crate::markdown::encode(left)?,
        };
        self.insert_with_journal(opened, None, crate::markdown::encode(right)?, vec![write])
    }

    fn insert_with_journal(
        &self,
        opened: &mut OpenedBook,
        title: Option<String>,
        source: String,
        writes: Vec<ChapterWrite>,
    ) -> io::Result<Uuid> {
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
            Err(error) => return Err(error),
            Ok(_) => return Err(conflict()),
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

    fn append_manifest(
        &self,
        id: Uuid,
        intent: &Intent,
        append: &AppendWrite,
    ) -> io::Result<Manifest> {
        let chapter = &append.chapter;
        if intent.chapters.len() > 1
            || intent.manifest.book.id != id
            || chapter.kind != "chapter"
            || chapter.file != chapter_file(chapter.id)
            || chapter_title(chapter.title.as_deref())? != chapter.title
            || intent
                .manifest
                .chapters
                .iter()
                .any(|old| old.id == chapter.id)
        {
            return Err(invalid("Invalid append journal"));
        }
        let suffix = crate::markdown::decode(&append.source)?;
        let mut next = intent.manifest.clone();
        let index = if let Some(write) = intent.chapters.first() {
            let original = next
                .chapters
                .iter()
                .position(|old| old.id == write.id)
                .ok_or_else(|| invalid("Unknown split chapter"))?;
            let before = crate::markdown::decode(&write.before)?;
            let after = crate::markdown::decode(&write.after)?;
            if after + &suffix != before || chapter.title.is_some() {
                return Err(invalid("Split must preserve all prose"));
            }
            original + 1
        } else {
            next.chapters.len()
        };
        next.chapters.insert(index, chapter.clone());
        let current = self.manifest(id)?;
        if current != intent.manifest && current != next {
            return Err(conflict());
        }
        let present = self.append_destination(id, append)?;
        if current == next && !present {
            return Err(conflict());
        }
        if let Some(write) = intent.chapters.first() {
            let source = self.check_destination(id, write)?;
            if (current == next && source != write.after) || (!present && source != write.before) {
                return Err(conflict());
            }
        }
        Ok(next)
    }

    fn append_destination(&self, id: Uuid, append: &AppendWrite) -> io::Result<bool> {
        let path = self.chapter_path(id, append.chapter.id)?;
        match regular_text(&path) {
            Ok(source) if source == append.source => Ok(true),
            Ok(_) => Err(conflict()),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
            Err(error) => Err(error),
        }
    }

    fn replay_append(
        &self,
        id: Uuid,
        intent: &Intent,
        append: &AppendWrite,
        mut checkpoint: impl FnMut(usize) -> io::Result<()>,
    ) -> io::Result<()> {
        let next = self.append_manifest(id, intent, append)?;
        let path = self.chapter_path(id, append.chapter.id)?;
        let parent = path
            .parent()
            .ok_or_else(|| invalid("Missing chapter directory"))?;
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
            let source = toml::to_string_pretty(&next).map_err(invalid)?;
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
            return Err(conflict());
        }
        if !self.append_destination(id, append)? {
            return Err(conflict());
        }
        self.clear_intent(id)
    }

    fn intent_path(&self, id: Uuid) -> io::Result<PathBuf> {
        directory(&self.books)?;
        let book = self.books.join(id.to_string());
        directory(&book)?;
        Ok(book.join(JOURNAL_NAME))
    }

    fn read_intent(&self, id: Uuid) -> io::Result<Intent> {
        toml::from_str(&regular_text(&self.intent_path(id)?)?).map_err(invalid)
    }

    fn stage_intent(&self, id: Uuid, intent: &Intent) -> io::Result<()> {
        self.preflight(id, intent)?;
        let path = self.intent_path(id)?;
        let parent = path
            .parent()
            .ok_or_else(|| invalid("Missing book directory"))?;
        let source = toml::to_string(intent).map_err(invalid)?;
        let file = prepared_file(parent, source.as_bytes())?;
        // Never replace a pre-existing recovery record.
        file.persist_noclobber(&path).map_err(|error| error.error)?;
        sync_directory(parent)
    }

    fn preflight(&self, id: Uuid, intent: &Intent) -> io::Result<()> {
        if intent.version != JOURNAL_VERSION {
            return Err(invalid("Unknown journal version"));
        }
        if let Some(append) = &intent.append {
            self.append_manifest(id, intent, append)?;
            return Ok(());
        }
        if intent.manifest != self.manifest(id)? || intent.chapters.is_empty() {
            return Err(invalid("Journal version or manifest mismatch"));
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
                return Err(invalid("Invalid journal chapter"));
            }
            crate::markdown::decode(&write.before)?;
            crate::markdown::decode(&write.after)?;
            self.check_destination(id, write)?;
        }
        Ok(())
    }

    fn check_destination(&self, id: Uuid, write: &ChapterWrite) -> io::Result<String> {
        let current = regular_text(&self.chapter_path(id, write.id)?)?;
        if current != write.before && current != write.after {
            return Err(conflict());
        }
        Ok(current)
    }

    fn replay_chapter_write(&self, id: Uuid, write: &ChapterWrite) -> io::Result<()> {
        let path = self.chapter_path(id, write.id)?;
        let parent = path
            .parent()
            .ok_or_else(|| invalid("Missing chapter directory"))?;
        if self.check_destination(id, write)? != write.after {
            let staged = prepared_file(parent, write.after.as_bytes())?;
            if self.check_destination(id, write)? != write.after {
                staged.persist(&path).map_err(|error| error.error)?;
            }
        }
        sync_directory(parent)
    }

    /// The hook injects a failure after each durable destination replacement.
    /// Replay is idempotent and skips already-applied files.
    fn replay(
        &self,
        id: Uuid,
        intent: &Intent,
        mut checkpoint: impl FnMut(usize) -> io::Result<()>,
    ) -> io::Result<()> {
        self.preflight(id, intent)?;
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
            return Err(conflict());
        }
        for write in &intent.chapters {
            if self.check_destination(id, write)? != write.after {
                return Err(conflict());
            }
        }
        self.clear_intent(id)
    }

    fn clear_intent(&self, id: Uuid) -> io::Result<()> {
        let path = self.intent_path(id)?;
        let parent = path
            .parent()
            .ok_or_else(|| invalid("Missing book directory"))?;
        fs::remove_file(&path)?;
        sync_directory(parent)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manuscript::Position;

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
                assert!(result.is_err());
            }
            let reopened = Library::open(root.path()).unwrap();
            assert!(reopened.has_pending_save(id).unwrap());
            assert!(reopened.load(id).is_err());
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
        assert!(library.recover_pending(id).is_err());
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
        assert!(library.save_chapter(&mut book, first, "local").is_err());
        assert!(library
            .set_chapter_title(&mut book, first, Some("New"))
            .is_err());
        assert!(library.move_chapter(&mut book, first, 1).is_err());
        assert!(library.append_chapter(&mut book, None, "new").is_err());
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
                assert!(library
                    .replay(id, &intent, |index| {
                        if index == stop {
                            Err(io::Error::other("simulated interruption"))
                        } else {
                            Ok(())
                        }
                    })
                    .is_err());
            }
            let reopened = Library::open(root.path()).unwrap();
            assert!(reopened.load(id).is_err());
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
        assert!(library.recover_pending(id).is_err());
        assert_eq!(fs::read_to_string(path).unwrap(), "external");
        assert_eq!(library.manifest(id).unwrap(), book.manifest);
        assert!(library.has_pending_save(id).unwrap());
    }

    fn append_intent(book: &OpenedBook, id: Uuid) -> Intent {
        Intent {
            version: JOURNAL_VERSION,
            manifest: book.manifest.clone(),
            chapters: Vec::new(),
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
        assert!(library.split_chapter(&mut book, first, 99).is_err());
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
                assert!(library
                    .replay(id, &intent, |index| {
                        if index == stop {
                            Err(io::Error::other("simulated interruption"))
                        } else {
                            Ok(())
                        }
                    })
                    .is_err());
            }
            let reopened = Library::open(root.path()).unwrap();
            assert!(reopened.load(id).is_err());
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
        assert!(library.stage_intent(id, &intent).is_err());
        assert!(!library.has_pending_save(id).unwrap());
        let intent = split_intent(&book, new_id);
        library.stage_intent(id, &intent).unwrap();
        let first = library.chapter_path(id, intent.chapters[0].id).unwrap();
        fs::write(&first, "external").unwrap();
        assert!(library.recover_pending(id).is_err());
        assert_eq!(fs::read_to_string(first).unwrap(), "external");
        assert!(!library.chapter_path(id, new_id).unwrap().exists());
        assert_eq!(library.manifest(id).unwrap(), book.manifest);
        assert!(library.has_pending_save(id).unwrap());
    }

    #[test]
    fn malformed_or_unknown_journal_is_preserved_without_writes() {
        let (_root, library, book) = fixture();
        let id = book.manifest.book.id;
        let path = library.intent_path(id).unwrap();
        fs::write(&path, "broken = [").unwrap();
        assert!(library.recover_pending(id).is_err());
        assert_eq!(fs::read_to_string(path).unwrap(), "broken = [");
        let first = library
            .chapter_path(id, book.manifest.chapters[0].id)
            .unwrap();
        assert_eq!(fs::read_to_string(first).unwrap(), "one");
    }
}
