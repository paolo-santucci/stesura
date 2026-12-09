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
struct DeletedChapter {
    chapter: Chapter,
    index: usize,
}

impl Library {
    /// Detach a chapter without destroying its Markdown, identity or title.
    /// The archive is a recovery record; structural Undo is not exposed yet.
    pub fn delete_chapter(&self, opened: &mut OpenedBook, removed: Uuid) -> io::Result<()> {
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

    fn delete_intent(opened: &OpenedBook, removed: Uuid) -> io::Result<Intent> {
        let index = opened.chapter_index(removed)?;
        if opened.manifest.chapters.len() <= 1 {
            return Err(invalid("Cannot delete the last chapter"));
        }
        Ok(Intent {
            version: JOURNAL_VERSION,
            manifest: opened.manifest.clone(),
            chapters: Vec::new(),
            append: None,
            merge: None,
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

    fn deleted_record(intent: &Intent) -> io::Result<String> {
        let deletion = intent
            .delete
            .as_ref()
            .ok_or_else(|| invalid("Missing deletion journal"))?;
        let index = intent
            .manifest
            .chapters
            .iter()
            .position(|chapter| chapter.id == deletion.removed)
            .ok_or_else(|| invalid("Unknown deleted chapter"))?;
        let record = DeletedChapter {
            chapter: intent.manifest.chapters[index].clone(),
            index,
        };
        toml::to_string_pretty(&record).map_err(invalid)
    }

    fn deleted_destination(&self, id: Uuid, intent: &Intent) -> io::Result<bool> {
        let deletion = intent
            .delete
            .as_ref()
            .ok_or_else(|| invalid("Missing deletion journal"))?;
        let path = self.deleted_path(id, deletion.removed);
        let expected = Self::deleted_record(intent)?;
        match regular_text(&path) {
            Ok(source) if source == expected => Ok(true),
            Ok(_) => Err(conflict()),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
            Err(error) => Err(error),
        }
    }

    pub(super) fn delete_manifest(&self, id: Uuid, intent: &Intent) -> io::Result<Manifest> {
        let deletion = intent
            .delete
            .as_ref()
            .ok_or_else(|| invalid("Missing deletion journal"))?;
        let mut next = intent.manifest.clone();
        if next.book.id != id
            || next.chapters.len() <= 1
            || intent.append.is_some()
            || intent.merge.is_some()
            || !intent.chapters.is_empty()
        {
            return Err(invalid("Invalid deletion journal"));
        }
        let index = next
            .chapters
            .iter()
            .position(|chapter| chapter.id == deletion.removed)
            .ok_or_else(|| invalid("Unknown deleted chapter"))?;
        let removed = next.chapters.remove(index);
        if removed.kind != "chapter"
            || removed.file != chapter_file(removed.id)
            || chapter_title(removed.title.as_deref())? != removed.title
            || next.chapters.iter().any(|chapter| chapter.id == removed.id)
        {
            return Err(invalid("Invalid deleted chapter"));
        }
        crate::markdown::decode(&deletion.source)?;
        let current = self.manifest(id)?;
        if current != intent.manifest && current != next {
            return Err(conflict());
        }
        if regular_text(&self.chapter_path(id, removed.id)?)? != deletion.source {
            return Err(conflict());
        }
        let archived = self.deleted_destination(id, intent)?;
        if current == next && !archived {
            return Err(conflict());
        }
        Ok(next)
    }

    pub(super) fn replay_delete(
        &self,
        id: Uuid,
        intent: &Intent,
        mut checkpoint: impl FnMut(usize) -> io::Result<()>,
    ) -> io::Result<()> {
        let next = self.delete_manifest(id, intent)?;
        let deletion = intent
            .delete
            .as_ref()
            .ok_or_else(|| invalid("Missing deletion journal"))?;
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
            let source = toml::to_string_pretty(&next).map_err(invalid)?;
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
            return Err(conflict());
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
        assert!(library.delete_chapter(&mut book, removed).is_err());
        let last = book.manifest.chapters[1].id;
        library.delete_chapter(&mut book, last).unwrap();
        let first = book.manifest.chapters[0].id;
        assert!(library.delete_chapter(&mut book, first).is_err());
        assert!(!library.has_pending_save(id).unwrap());
    }

    #[test]
    fn interrupted_deletion_recovers_at_both_checkpoints() {
        for stop in 0..2 {
            let (root, library, book, removed) = fixture();
            let id = book.manifest.book.id;
            let intent = Library::delete_intent(&book, removed).unwrap();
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
            let reopened = Library::open(root.path()).unwrap();
            assert!(reopened.load(id).is_err());
            assert!(reopened.recover_pending(id).unwrap());
            assert!(!reopened.recover_pending(id).unwrap());
            let saved = reopened.load(id).unwrap();
            assert_eq!(saved.manifest.chapters.len(), 2);
            assert!(saved.chapter_prose(removed).is_err());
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
            assert!(library.recover_pending(id).is_err());
            assert_eq!(regular_text(&path).unwrap(), "external");
            assert_eq!(library.manifest(id).unwrap(), book.manifest);
            assert!(library.has_pending_save(id).unwrap());
        }
    }
}
