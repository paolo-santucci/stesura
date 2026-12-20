//! Legacy roll-forward text save of a changed manuscript. It builds a
//! batch intent of changed chapters; staging and replay stay in the parent.

use super::*;
use crate::manuscript::Manuscript;

impl Library {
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
}

#[cfg(test)]
mod tests {
    use super::super::tests::{fixture, intent};
    use super::*;
    use crate::manuscript::Position;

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
}
