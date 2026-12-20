//! Legacy chapter append and split insertion: an intent that adds one chapter
//! file and a manifest entry, optionally rewriting the chapter it was cut from.

use super::*;

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct AppendWrite {
    pub(super) chapter: Chapter,
    pub(super) source: String,
}

impl Library {
    pub(in crate::storage) fn append_with_journal(
        &self,
        opened: &mut OpenedBook,
        title: Option<String>,
        source: String,
    ) -> Result<Uuid> {
        self.insert_with_journal(opened, title, source, Vec::new())
    }

    pub(super) fn insert_with_journal(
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
            kind: ChapterKind::Chapter,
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

    pub(super) fn append_manifest(
        &self,
        id: Uuid,
        intent: &Intent,
        append: &AppendWrite,
    ) -> Result<Manifest> {
        let chapter = &append.chapter;
        if intent.chapters.len() > 1
            || intent.manifest.book.id != id
            || chapter.kind != ChapterKind::Chapter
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

    pub(super) fn replay_append(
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
}

#[cfg(test)]
mod tests {
    use super::super::tests::{append_intent, fixture};
    use super::*;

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
}
