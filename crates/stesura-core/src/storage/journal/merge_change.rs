//! Reversible split and merge commands, and the intents behind split, merge
//! and their inverses.
//!
//! The commands capture the exact text of every participating file. Applying
//! one goes through [`Library::apply_intent`], so the book baseline is verified
//! first and a diverged destination is kept beside the book rather than
//! overwritten ([`Error::ExternalChange`]). Undo cannot be a builder run
//! backwards: a split drops no separator while a merge adds the virtual newline,
//! so the inverse of each restores the captured text byte for byte instead. The
//! chapter a merge detaches stays on disk, which is what makes that possible.

use super::record::{FileWrite, Intent as Record, OperationKind};
use super::*;
use crate::document::model::{Body, ChapterDocument};
use crate::markdown::{parse_body, serialise_body};

/// A book-bound merge command retaining the exact participating Markdown.
/// Other chapters are not snapshotted. This is not a unified Undo history.
#[derive(Clone, Debug)]
pub struct ChapterMerge {
    before: Manifest,
    after: Manifest,
    retained: Uuid,
    removed: Uuid,
    left: String,
    right: String,
    merged: String,
}

impl ChapterMerge {
    /// Prepare a reversible merge without changing storage.
    ///
    /// # Errors
    /// [`Error::InvalidLocation`] for an unknown chapter,
    /// [`Error::InvalidStructuralEdit`] for nonadjacent chapters or a titled
    /// second chapter, [`Error::InvalidBook`] when the baseline holds no text
    /// for a participating file.
    pub fn prepare(book: &OpenedBook, retained: Uuid, removed: Uuid) -> Result<Self> {
        let first = book
            .document
            .chapters()
            .find(|chapter| chapter.id() == retained)
            .ok_or(Error::InvalidLocation)?;
        let second = book
            .document
            .chapters()
            .find(|chapter| chapter.id() == removed)
            .ok_or(Error::InvalidLocation)?;
        let manifest = ManifestSource {
            manifest: &book.manifest,
            text: book
                .baseline
                .text(BookFile::Manifest)
                .ok_or(Error::InvalidBook)?,
        };
        let left = book
            .baseline
            .text(BookFile::Chapter(retained))
            .ok_or(Error::InvalidBook)?;
        let right = book
            .baseline
            .text(BookFile::Chapter(removed))
            .ok_or(Error::InvalidBook)?;
        let source = ChapterSource {
            chapter: first,
            text: left,
        };
        let intent = build_merge(manifest, source, second)?;
        let merged = intent.writes[0]
            .after
            .clone()
            .ok_or(Error::CorruptJournal)?;
        let mut after = book.manifest.clone();
        after.chapters.retain(|entry| entry.id != removed);
        Ok(Self {
            before: book.manifest.clone(),
            after,
            retained,
            removed,
            left: left.to_owned(),
            right: right.to_owned(),
            merged,
        })
    }

    /// Apply or redo the merge only if the book and both participating
    /// chapters are as they were when the command was prepared.
    ///
    /// # Errors
    /// [`Error::ExternalChange`] for divergent metadata or prose, plus the
    /// errors of [`Library::merge_chapters`].
    pub fn apply(&self, library: &Library, book: &mut OpenedBook) -> Result<()> {
        if book.manifest != self.before
            || book.baseline.text(BookFile::Chapter(self.retained)) != Some(self.left.as_str())
            || book.baseline.text(BookFile::Chapter(self.removed)) != Some(self.right.as_str())
        {
            return Err(Error::ExternalChange);
        }
        library.merge_chapters(book, self.retained, self.removed)
    }

    /// Undo by reattaching the detached chapter under its original UUID and
    /// restoring the retained chapter's original text. The merged prose must be
    /// untouched and the detached Markdown must still match exactly; unrelated
    /// chapter edits survive and divergent participating prose is never
    /// overwritten.
    ///
    /// # Errors
    /// [`Error::ExternalChange`] for changed metadata, prose or detached copy;
    /// [`Error::InvalidBook`] when the baseline holds no manifest text; the
    /// errors of [`Library::apply_intent`].
    pub fn revert(&self, library: &Library, book: &mut OpenedBook) -> Result<()> {
        if book.manifest != self.after
            || book.baseline.text(BookFile::Chapter(self.retained)) != Some(self.merged.as_str())
        {
            return Err(Error::ExternalChange);
        }
        // The detached copy is written again: replay finds it applied when it
        // still holds the original text and keeps both versions when it does not.
        let mut writes = Vec::with_capacity(3);
        if self.merged != self.left {
            writes.push(FileWrite {
                file: BookFile::Chapter(self.retained),
                before: Some(self.merged.clone()),
                after: Some(self.left.clone()),
            });
        }
        writes.push(FileWrite {
            file: BookFile::Chapter(self.removed),
            before: None,
            after: Some(self.right.clone()),
        });
        writes.push(manifest_write(book, &self.before)?);
        let intent = Record::new(OperationKind::Split, writes);
        let next = state_after(book, &intent)?;
        library.apply_intent(book.manifest.book.id, &mut book.baseline, &intent)?;
        (book.manifest, book.markdown, book.document) = next;
        Ok(())
    }
}

/// A reversible split with a stable new chapter UUID. Participating prose
/// must match the captured state; unrelated chapter edits are preserved.
#[derive(Clone, Debug)]
pub struct ChapterSplit {
    before: Manifest,
    after: Manifest,
    retained: Uuid,
    offset: usize,
    inserted: Uuid,
    original: String,
    left: String,
    right: String,
}

impl ChapterSplit {
    /// Prepare a split at a Unicode scalar offset without writing files.
    ///
    /// # Errors
    /// The errors of [`build_split`], and [`Error::InvalidBook`] when the
    /// baseline holds no text for the chapter or the manifest.
    pub fn prepare(book: &OpenedBook, id: Uuid, offset: usize) -> Result<Self> {
        let chapter = book
            .document
            .chapters()
            .find(|chapter| chapter.id() == id)
            .ok_or(Error::InvalidLocation)?;
        let manifest = ManifestSource {
            manifest: &book.manifest,
            text: book
                .baseline
                .text(BookFile::Manifest)
                .ok_or(Error::InvalidBook)?,
        };
        let original = book
            .baseline
            .text(BookFile::Chapter(id))
            .ok_or(Error::InvalidBook)?;
        let source = ChapterSource {
            chapter,
            text: original,
        };
        let inserted = Uuid::new_v4();
        let intent = build_split(manifest, source, offset, inserted)?;
        // A split at the end leaves the retained chapter unwritten.
        let mut left = original.to_owned();
        let mut right = String::new();
        for write in &intent.writes {
            match (write.file, &write.after) {
                (BookFile::Chapter(chapter), Some(after)) if chapter == id => {
                    left.clone_from(after);
                }
                (BookFile::Chapter(_), Some(after)) => right.clone_from(after),
                _ => {}
            }
        }
        let index = book.chapter_index(id)?;
        let mut after = book.manifest.clone();
        after.chapters.insert(index + 1, created_entry(inserted));
        Ok(Self {
            before: book.manifest.clone(),
            after,
            retained: id,
            offset,
            inserted,
            original: original.to_owned(),
            left,
            right,
        })
    }

    /// The UUID the new chapter gets, now and on every redo.
    pub fn inserted_id(&self) -> Uuid {
        self.inserted
    }

    /// Apply or redo the split with the same new UUID. The retained chapter
    /// must be as it was when the command was prepared. A detached copy of the
    /// new chapter left by an earlier undo is reused when it still matches;
    /// otherwise the diverged copy is kept and the split is refused.
    ///
    /// # Errors
    /// [`Error::InvalidLocation`] when the chapter is not in the book,
    /// [`Error::ExternalChange`] for divergent metadata, prose or detached copy,
    /// plus the errors of [`Library::split_chapter_as`].
    pub fn apply(&self, library: &Library, book: &mut OpenedBook) -> Result<()> {
        book.chapter_index(self.retained)?;
        if book.manifest != self.before
            || book.baseline.text(BookFile::Chapter(self.retained)) != Some(self.original.as_str())
        {
            return Err(Error::ExternalChange);
        }
        library.split_chapter_as(book, self.retained, self.offset, self.inserted)
    }

    /// Undo by rejoining the halves: the retained chapter gets its original
    /// text back and the inserted chapter is detached, not deleted. Prose
    /// written to either half since the split is never discarded.
    ///
    /// # Errors
    /// [`Error::ExternalChange`] for changed metadata or changed prose in either
    /// half; [`Error::InvalidBook`] when the baseline holds no manifest text;
    /// the errors of [`Library::apply_intent`].
    pub fn revert(&self, library: &Library, book: &mut OpenedBook) -> Result<()> {
        if book.manifest != self.after
            || book.baseline.text(BookFile::Chapter(self.retained)) != Some(self.left.as_str())
            || book.baseline.text(BookFile::Chapter(self.inserted)) != Some(self.right.as_str())
        {
            return Err(Error::ExternalChange);
        }
        let mut writes = Vec::with_capacity(2);
        if self.left != self.original {
            writes.push(FileWrite {
                file: BookFile::Chapter(self.retained),
                before: Some(self.left.clone()),
                after: Some(self.original.clone()),
            });
        }
        writes.push(manifest_write(book, &self.before)?);
        let intent = Record::new(OperationKind::Merge, writes);
        let next = state_after(book, &intent)?;
        library.apply_intent(book.manifest.book.id, &mut book.baseline, &intent)?;
        (book.manifest, book.markdown, book.document) = next;
        Ok(())
    }
}

/// The write that replaces the manifest the book was loaded with by `next`. The
/// before-text is the baseline's, byte for byte, not a re-serialisation.
fn manifest_write(book: &OpenedBook, next: &Manifest) -> Result<FileWrite> {
    let before = book
        .baseline
        .text(BookFile::Manifest)
        .ok_or(Error::InvalidBook)?;
    Ok(FileWrite {
        file: BookFile::Manifest,
        before: Some(before.to_owned()),
        after: Some(toml::to_string_pretty(next).map_err(|_| Error::Serialization)?),
    })
}

/// A manifest exactly as read from disk: the parsed value and its text. The text
/// becomes the `before` of the manifest write, so it must be the baseline bytes,
/// not a re-serialisation (the file may have been written by another build).
#[derive(Clone, Copy)]
pub(super) struct ManifestSource<'a> {
    pub(super) manifest: &'a Manifest,
    pub(super) text: &'a str,
}

/// A chapter as read from disk: the parsed document and the exact text it was
/// parsed from, which becomes the `before` of its write.
#[derive(Clone, Copy)]
pub(super) struct ChapterSource<'a> {
    pub(super) chapter: &'a ChapterDocument,
    pub(super) text: &'a str,
}

/// Builds the generalised intent that splits `chapter` at the visible-text
/// `offset` into itself and a new chapter `new_id` placed right after it.
///
/// The writes are, in order: the retained chapter (only when its text changes;
/// a split at the end leaves it as it is), the new chapter (absent before,
/// untitled) and the manifest with the new entry, last. The halves come from
/// [`ChapterDocument::split`], so their visible texts concatenate to the
/// original. The result is checked by [`validate_split`] before it is returned,
/// so a serialisation that did not read back to the same text is refused here and
/// never reaches the journal.
///
/// # Errors
///
/// - [`Error::InvalidLocation`]: the chapter is not in the manifest, or `offset`
///   is past the end of its text.
/// - [`Error::ProtectedContent`]: `offset` is inside an unknown inline, or on an
///   atomic block other than at its edges. No intent is built.
/// - [`Error::Serialization`]: the manifest cannot be written.
/// - [`Error::CorruptJournal`]: the intent did not pass [`validate_split`].
pub(super) fn build_split(
    manifest: ManifestSource<'_>,
    chapter: ChapterSource<'_>,
    offset: usize,
    new_id: Uuid,
) -> Result<Record> {
    let id = chapter.chapter.id();
    let index = manifest
        .manifest
        .chapters
        .iter()
        .position(|entry| entry.id == id)
        .ok_or(Error::InvalidLocation)?;
    let (left, right) = chapter.chapter.split(offset)?;
    let left_text = serialise_body(&left);
    let mut next = manifest.manifest.clone();
    next.chapters.insert(index + 1, created_entry(new_id));

    let mut writes = Vec::with_capacity(3);
    if left_text != chapter.text {
        writes.push(FileWrite {
            file: BookFile::Chapter(id),
            before: Some(chapter.text.to_owned()),
            after: Some(left_text),
        });
    }
    writes.push(FileWrite {
        file: BookFile::Chapter(new_id),
        before: None,
        after: Some(serialise_body(&right)),
    });
    writes.push(FileWrite {
        file: BookFile::Manifest,
        before: Some(manifest.text.to_owned()),
        after: Some(toml::to_string_pretty(&next).map_err(|_| Error::Serialization)?),
    });
    let intent = Record::new(OperationKind::Split, writes);
    validate_split(&intent)?;
    Ok(intent)
}

/// Builds the generalised intent that merges `removed` into `retained`.
///
/// The retained chapter keeps its identity and title and receives the blocks of
/// both bodies, so its visible text is the left text, the virtual newline, then
/// the right text; the merged body takes the right chapter's `LineEnding`
/// ([`Body::merged`]). The removed chapter's file is not written and stays on
/// disk as the detached copy; only the manifest drops its entry. The writes are
/// the retained chapter, then the manifest. The result is checked by
/// [`validate_merge`] before it is returned.
///
/// # Errors
///
/// - [`Error::InvalidLocation`]: either chapter is not in the manifest.
/// - [`Error::InvalidStructuralEdit`]: the chapters are not adjacent in that
///   order, or the second one is titled (its title could not be recovered).
/// - [`Error::Serialization`]: the manifest cannot be written.
/// - [`Error::CorruptJournal`]: the intent did not pass [`validate_merge`].
pub(super) fn build_merge(
    manifest: ManifestSource<'_>,
    retained: ChapterSource<'_>,
    removed: &ChapterDocument,
) -> Result<Record> {
    let chapters = &manifest.manifest.chapters;
    let first = chapters
        .iter()
        .position(|entry| entry.id == retained.chapter.id())
        .ok_or(Error::InvalidLocation)?;
    let second = chapters
        .iter()
        .position(|entry| entry.id == removed.id())
        .ok_or(Error::InvalidLocation)?;
    if second != first + 1 || chapters[second].title.is_some() {
        return Err(Error::InvalidStructuralEdit);
    }
    let merged = Body::merged(retained.chapter.body(), removed.body());
    let mut next = manifest.manifest.clone();
    next.chapters.remove(second);

    let writes = vec![
        FileWrite {
            file: BookFile::Chapter(retained.chapter.id()),
            before: Some(retained.text.to_owned()),
            after: Some(serialise_body(&merged)),
        },
        FileWrite {
            file: BookFile::Manifest,
            before: Some(manifest.text.to_owned()),
            after: Some(toml::to_string_pretty(&next).map_err(|_| Error::Serialization)?),
        },
    ];
    let intent = Record::new(OperationKind::Merge, writes);
    validate_merge(&intent)?;
    Ok(intent)
}

/// The manifest entry of a chapter created by a split: plain and untitled.
fn created_entry(id: Uuid) -> Chapter {
    Chapter {
        id,
        kind: ChapterKind::Chapter,
        title: None,
        file: chapter_file(id),
    }
}

/// The visible text of a chapter file's text.
///
/// The text is parsed, never trusted: parsing cannot fail, so a tampered file
/// shows up as different visible text rather than as an error.
fn visible_of(text: &str) -> String {
    parse_body(text).visible_text()
}

/// Re-checks a split intent against the rules its builder established, whatever
/// produced it (builder, disk or a recovered record).
///
/// Accepts exactly: the structural rules of [`Record::validate`]; the operation
/// `Split`; writes in the order retained chapter (optional), new chapter
/// (absent before), manifest; a manifest after-text equal to its before-text
/// with one plain untitled entry inserted right after the retained chapter; and
/// text conservation by visible text: the retained chapter's after-text followed
/// by the new chapter's text reads as the retained chapter's before-text. With
/// no retained write the chapter is unchanged and the new chapter must be empty.
///
/// The undo of a merge is also a `Split` intent (it brings the detached chapter
/// back), and the merged text holds the virtual newline between the halves, so
/// that newline is accepted between the two texts as well.
///
/// # Errors
///
/// [`Error::CorruptJournal`] for any violation.
pub(super) fn validate_split(intent: &Record) -> Result<()> {
    if intent.operation != OperationKind::Split {
        return Err(Error::CorruptJournal);
    }
    intent.validate()?;
    let (retained, created, manifest) = match intent.writes.as_slice() {
        [retained, created, manifest] => (Some(retained), created, manifest),
        [created, manifest] => (None, created, manifest),
        _ => return Err(Error::CorruptJournal),
    };
    let (BookFile::Chapter(new_id), BookFile::Manifest) = (created.file, manifest.file) else {
        return Err(Error::CorruptJournal);
    };
    let (None, Some(right), Some(before), Some(after)) = (
        &created.before,
        &created.after,
        &manifest.before,
        &manifest.after,
    ) else {
        return Err(Error::CorruptJournal);
    };
    let before = Manifest::parse(before).map_err(|_| Error::CorruptJournal)?;
    let after = Manifest::parse(after).map_err(|_| Error::CorruptJournal)?;
    let position = after
        .chapters
        .iter()
        .position(|entry| entry.id == new_id)
        .ok_or(Error::CorruptJournal)?;
    // The insert below panics past the end, so the length is checked first.
    if position == 0 || after.chapters.len() != before.chapters.len() + 1 {
        return Err(Error::CorruptJournal);
    }
    let mut expected = before.clone();
    expected.chapters.insert(position, created_entry(new_id));
    if expected != after {
        return Err(Error::CorruptJournal);
    }

    let right = visible_of(right);
    let Some(retained) = retained else {
        // The chapter is unchanged, so it still holds all the text.
        return if right.is_empty() {
            Ok(())
        } else {
            Err(Error::CorruptJournal)
        };
    };
    let (Some(old), Some(left)) = (&retained.before, &retained.after) else {
        return Err(Error::CorruptJournal);
    };
    let mut conserved = visible_of(left);
    let mut reattached = conserved.clone();
    conserved.push_str(&right);
    reattached.push('\n');
    reattached.push_str(&right);
    let old = visible_of(old);
    if retained.file != BookFile::Chapter(before.chapters[position - 1].id)
        || (conserved != old && reattached != old)
    {
        return Err(Error::CorruptJournal);
    }
    Ok(())
}

/// Re-checks a merge intent against the rules its builder established.
///
/// Accepts exactly: the structural rules of [`Record::validate`]; the operation
/// `Merge`; the retained chapter's write (optional) then the manifest; a manifest
/// after-text equal to its before-text without one untitled entry, which is not
/// the first; that retained chapter is the one right before the dropped entry; and
/// conservation by visible text: the retained chapter's new visible text begins
/// with its old one. The removed chapter's text is not in the intent (its file is
/// left in place), so what follows cannot be compared here; the book baseline
/// guards it when the intent is applied.
///
/// The undo of a split is also a `Merge` intent: it drops the inserted chapter and
/// gives the retained chapter its original text, which has no virtual newline
/// after the old text, so the newline is not required. A split at the end of a
/// chapter leaves the retained chapter unchanged, so its write is optional.
///
/// # Errors
///
/// [`Error::CorruptJournal`] for any violation.
pub(super) fn validate_merge(intent: &Record) -> Result<()> {
    if intent.operation != OperationKind::Merge {
        return Err(Error::CorruptJournal);
    }
    intent.validate()?;
    let (retained, manifest) = match intent.writes.as_slice() {
        [retained, manifest] => (Some(retained), manifest),
        [manifest] => (None, manifest),
        _ => return Err(Error::CorruptJournal),
    };
    let (BookFile::Manifest, Some(before), Some(after)) =
        (manifest.file, &manifest.before, &manifest.after)
    else {
        return Err(Error::CorruptJournal);
    };
    let before = Manifest::parse(before).map_err(|_| Error::CorruptJournal)?;
    let after = Manifest::parse(after).map_err(|_| Error::CorruptJournal)?;
    // The dropped entry is the one the new manifest no longer lists.
    let dropped = before
        .chapters
        .iter()
        .position(|entry| after.chapters.iter().all(|kept| kept.id != entry.id))
        .ok_or(Error::CorruptJournal)?;
    if dropped == 0 || before.chapters[dropped].title.is_some() {
        return Err(Error::CorruptJournal);
    }
    let mut expected = before.clone();
    expected.chapters.remove(dropped);
    if expected != after {
        return Err(Error::CorruptJournal);
    }
    let Some(retained) = retained else {
        return Ok(());
    };
    let (BookFile::Chapter(id), Some(old), Some(merged)) =
        (retained.file, &retained.before, &retained.after)
    else {
        return Err(Error::CorruptJournal);
    };
    if id != before.chapters[dropped - 1].id || !visible_of(merged).starts_with(&visible_of(old)) {
        return Err(Error::CorruptJournal);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> (tempfile::TempDir, Library, OpenedBook, Uuid, Uuid) {
        let root = tempfile::tempdir().unwrap();
        let library = Library::open(root.path()).unwrap();
        let mut book = library.create("Book", "it-IT").unwrap();
        let left = book.manifest.chapters[0].id;
        library.save_chapter(&mut book, left, "È 🌱").unwrap();
        let right = library.append_chapter(&mut book, None, " 漢字").unwrap();
        // The legacy writers above leave the baseline stale; the commands apply
        // through the generalised journal, which verifies it, so start from a load.
        let book = library.load(book.manifest.book.id).unwrap();
        (root, library, book, left, right)
    }

    #[test]
    fn split_undo_redo_preserves_uuid_unicode_and_unrelated_edits() {
        let (_root, library, mut book, left, other) = fixture();
        let original = book.manifest.clone();
        let command = ChapterSplit::prepare(&book, left, 2).unwrap();
        let right = command.inserted_id();
        command.apply(&library, &mut book).unwrap();
        assert_eq!(book.chapter_prose(left).unwrap(), "È ");
        assert_eq!(book.chapter_prose(right).unwrap(), "🌱");
        // The legacy writer leaves the handle's baseline stale: reload after it.
        library.save_chapter(&mut book, other, "Later").unwrap();
        book = library.load(original.book.id).unwrap();
        command.revert(&library, &mut book).unwrap();
        assert_eq!(book.manifest, original);
        assert_eq!(book.chapter_prose(left).unwrap(), "È 🌱");
        command.apply(&library, &mut book).unwrap();
        let saved = library.load(original.book.id).unwrap();
        assert_eq!(saved.manifest.chapters[1].id, right);
        assert_eq!(saved.chapter_prose(right).unwrap(), "🌱");
        assert_eq!(saved.chapter_prose(other).unwrap(), "Later");
    }

    #[test]
    fn split_undo_rejects_later_prose_and_redo_rejects_changed_archive() {
        let (_root, library, mut book, left, _) = fixture();
        let command = ChapterSplit::prepare(&book, left, 2).unwrap();
        let right = command.inserted_id();
        let id = book.manifest.book.id;
        command.apply(&library, &mut book).unwrap();
        // The legacy writer leaves the handle's baseline stale: reload after it.
        library.save_chapter(&mut book, right, "Later").unwrap();
        book = library.load(id).unwrap();
        assert!(matches!(
            command.revert(&library, &mut book),
            Err(Error::ExternalChange)
        ));
        assert!(!library.has_pending_save(id).unwrap());
        assert_eq!(
            library.load(id).unwrap().chapter_prose(right).unwrap(),
            "Later"
        );

        library.save_chapter(&mut book, right, "🌱").unwrap();
        book = library.load(id).unwrap();
        command.revert(&library, &mut book).unwrap();
        let path = library.chapter_path(id, right).unwrap();
        fs::write(&path, "External").unwrap();
        assert!(matches!(
            command.apply(&library, &mut book),
            Err(Error::ExternalChange)
        ));
        assert!(!library.has_pending_save(id).unwrap());
        assert_eq!(regular_text(&path).unwrap(), "External");
        assert_eq!(
            library.load(id).unwrap().chapter_prose(left).unwrap(),
            "È 🌱"
        );
    }

    #[test]
    fn split_boundary_and_book_identity_are_checked() {
        let (_root, library, mut book, left, _) = fixture();
        assert!(matches!(
            ChapterSplit::prepare(&book, left, 4),
            Err(Error::InvalidLocation)
        ));
        let command = ChapterSplit::prepare(&book, left, 0).unwrap();
        let mut other = library.create("Other", "en").unwrap();
        assert!(matches!(
            command.apply(&library, &mut other),
            Err(Error::InvalidLocation)
        ));
        assert!(!library.has_pending_save(other.manifest.book.id).unwrap());
        command.apply(&library, &mut book).unwrap();
        assert_eq!(book.chapter_prose(left).unwrap(), "");
        assert_eq!(book.chapter_prose(command.inserted_id()).unwrap(), "È 🌱");
        command.revert(&library, &mut book).unwrap();

        let end = ChapterSplit::prepare(&book, left, 3).unwrap();
        end.apply(&library, &mut book).unwrap();
        assert_eq!(book.chapter_prose(end.inserted_id()).unwrap(), "");
        end.revert(&library, &mut book).unwrap();
        assert_eq!(book.chapter_prose(left).unwrap(), "È 🌱");
    }

    #[test]
    fn merge_undo_redo_restores_identity_and_preserves_unrelated_edits() {
        let (_root, library, mut book, left, right) = fixture();
        let other = library
            .append_chapter(&mut book, Some("Other"), "Before")
            .unwrap();
        let id = book.manifest.book.id;
        // The legacy writer leaves the handle's baseline stale: reload after it.
        book = library.load(id).unwrap();
        let before = book.manifest.clone();
        let command = ChapterMerge::prepare(&book, left, right).unwrap();
        command.apply(&library, &mut book).unwrap();
        assert_eq!(book.chapter_prose(left).unwrap(), "È 🌱\n 漢字");
        library.save_chapter(&mut book, other, "Later").unwrap();
        book = library.load(id).unwrap();

        command.revert(&library, &mut book).unwrap();
        assert_eq!(book.manifest, before);
        assert_eq!(book.chapter_prose(left).unwrap(), "È 🌱");
        assert_eq!(book.chapter_prose(right).unwrap(), " 漢字");
        command.apply(&library, &mut book).unwrap();
        command.revert(&library, &mut book).unwrap();
        let saved = library.load(id).unwrap();
        assert_eq!(saved.manifest, before);
        assert_eq!(saved.chapter_prose(other).unwrap(), "Later");
        assert_eq!(saved.chapter_prose(right).unwrap(), " 漢字");
    }

    #[test]
    fn divergent_prose_is_rejected_without_staging_or_losing_edits() {
        let (_root, library, mut book, left, right) = fixture();
        let command = ChapterMerge::prepare(&book, left, right).unwrap();
        command.apply(&library, &mut book).unwrap();
        library.save_chapter(&mut book, left, "Later 🌱").unwrap();

        assert!(matches!(
            command.revert(&library, &mut book),
            Err(Error::ExternalChange)
        ));
        let id = book.manifest.book.id;
        assert!(!library.has_pending_save(id).unwrap());
        assert_eq!(
            library.load(id).unwrap().chapter_prose(left).unwrap(),
            "Later 🌱"
        );
        assert_eq!(
            regular_text(&library.chapter_path(id, right).unwrap()).unwrap(),
            command.right
        );
    }

    #[test]
    fn changed_archive_or_stale_book_is_rejected_before_staging() {
        let (_root, library, mut book, left, right) = fixture();
        let command = ChapterMerge::prepare(&book, left, right).unwrap();
        let mut other = library.create("Other", "en").unwrap();
        assert!(matches!(
            command.apply(&library, &mut other),
            Err(Error::ExternalChange)
        ));
        command.apply(&library, &mut book).unwrap();
        let id = book.manifest.book.id;
        let path = library.chapter_path(id, right).unwrap();
        fs::write(&path, "External").unwrap();

        assert!(matches!(
            command.revert(&library, &mut book),
            Err(Error::ExternalChange)
        ));
        assert!(!library.has_pending_save(id).unwrap());
        assert_eq!(regular_text(&path).unwrap(), "External");
        assert_eq!(
            library.load(id).unwrap().chapter_prose(left).unwrap(),
            "È 🌱\n 漢字"
        );
    }

    #[test]
    fn undo_restores_the_exact_bytes_of_every_participating_file() {
        let (_root, library, mut book, left, right) = fixture();
        let id = book.manifest.book.id;
        let path = |chapter| library.chapter_path(id, chapter).unwrap();
        // Endings the builders would rewrite: the undo must not.
        fs::write(path(left), "one\r\n").unwrap();
        fs::write(path(right), "two").unwrap();
        book = library.load(id).unwrap();
        let (text_left, text_right) = (
            regular_text(&path(left)).unwrap(),
            regular_text(&path(right)).unwrap(),
        );

        let merge = ChapterMerge::prepare(&book, left, right).unwrap();
        merge.apply(&library, &mut book).unwrap();
        merge.revert(&library, &mut book).unwrap();
        assert_eq!(regular_text(&path(left)).unwrap(), text_left);
        assert_eq!(regular_text(&path(right)).unwrap(), text_right);

        let split = ChapterSplit::prepare(&book, left, 1).unwrap();
        split.apply(&library, &mut book).unwrap();
        split.revert(&library, &mut book).unwrap();
        assert_eq!(regular_text(&path(left)).unwrap(), text_left);
        assert_eq!(book.manifest.chapters.len(), 2);
        assert!(!library.has_pending_save(id).unwrap());
        assert_eq!(library.load(id).unwrap().manifest, book.manifest);
    }

    // ---- Builders and validators over the generalised journal (TASK-31) ----

    use crate::document::model::LineEnding;
    use crate::storage::book_file::BookFile;

    /// A loaded three-chapter book with the exact texts the builders need.
    struct Loaded {
        library: Library,
        _root: tempfile::TempDir,
        id: Uuid,
        manifest: Manifest,
        manifest_text: String,
        chapters: Vec<(ChapterDocument, String)>,
    }

    impl Loaded {
        fn new(sources: [&str; 3]) -> Self {
            let root = tempfile::tempdir().unwrap();
            let library = Library::open(root.path()).unwrap();
            let mut book = library.create("Book", "it-IT").unwrap();
            let first = book.manifest.chapters[0].id;
            library.append_chapter(&mut book, None, "x").unwrap();
            library.append_chapter(&mut book, None, "y").unwrap();
            let id = book.manifest.book.id;
            for (chapter, source) in book.manifest.chapters.iter().zip(sources) {
                let path = library.chapter_path(id, chapter.id).unwrap();
                fs::write(path, source).unwrap();
            }
            assert_eq!(book.manifest.chapters[0].id, first);
            let mut loaded = Self {
                library,
                _root: root,
                id,
                manifest: book.manifest,
                manifest_text: String::new(),
                chapters: Vec::new(),
            };
            loaded.reload();
            loaded
        }

        /// Re-reads the manifest, the chapters and their exact texts from disk.
        fn reload(&mut self) {
            let book = self.library.load(self.id).unwrap();
            let dir = self.dir();
            self.manifest_text = BookFile::Manifest.read_text(&dir).unwrap().unwrap();
            self.chapters.clear();
            for chapter in book.document().chapters() {
                let text = BookFile::Chapter(chapter.id())
                    .read_text(&dir)
                    .unwrap()
                    .unwrap();
                self.chapters.push((chapter.clone(), text));
            }
            self.manifest = book.manifest.clone();
        }

        fn manifest(&self) -> ManifestSource<'_> {
            ManifestSource {
                manifest: &self.manifest,
                text: &self.manifest_text,
            }
        }

        fn chapter(&self, index: usize) -> ChapterSource<'_> {
            ChapterSource {
                chapter: &self.chapters[index].0,
                text: &self.chapters[index].1,
            }
        }

        fn dir(&self) -> PathBuf {
            self.library.books.join(self.id.to_string())
        }
    }

    fn visible(text: &str) -> String {
        parse_body(text).visible_text()
    }

    fn after_of(intent: &Record, file: BookFile) -> String {
        let write = intent.writes.iter().find(|write| write.file == file);
        write.unwrap().after.clone().unwrap()
    }

    fn corrupt(result: Result<()>) {
        assert!(matches!(result, Err(Error::CorruptJournal)), "{result:?}");
    }

    #[test]
    fn split_at_the_edges_gives_an_empty_half() {
        let book = Loaded::new(["È 🌱", "two", "three"]);
        let first = book.manifest.chapters[0].id;
        let at_start = build_split(book.manifest(), book.chapter(0), 0, Uuid::new_v4()).unwrap();
        assert_eq!(at_start.operation, OperationKind::Split);
        assert_eq!(visible(&after_of(&at_start, BookFile::Chapter(first))), "");
        let created = at_start.writes[1].file;
        assert_eq!(visible(&after_of(&at_start, created)), "È 🌱");
        validate_split(&at_start).unwrap();

        let at_end = build_split(book.manifest(), book.chapter(0), 3, Uuid::new_v4()).unwrap();
        let created = at_end.writes[at_end.writes.len() - 2].file;
        assert_eq!(visible(&after_of(&at_end, created)), "");
        validate_split(&at_end).unwrap();
        // The retained chapter is unchanged at the end, so it has no write.
        assert!(at_end
            .writes
            .iter()
            .all(|w| w.file != BookFile::Chapter(first)));
    }

    #[test]
    fn split_in_the_middle_conserves_text_and_inserts_after_the_chapter() {
        let book = Loaded::new(["È 🌱", "two", "three"]);
        let first = book.manifest.chapters[0].id;
        let new_id = Uuid::new_v4();
        let intent = build_split(book.manifest(), book.chapter(0), 2, new_id).unwrap();
        assert_eq!(visible(&after_of(&intent, BookFile::Chapter(first))), "È ");
        assert_eq!(visible(&after_of(&intent, BookFile::Chapter(new_id))), "🌱");
        let last = intent.writes.last().unwrap();
        assert_eq!(last.file, BookFile::Manifest);
        let next = Manifest::parse(last.after.as_deref().unwrap()).unwrap();
        assert_eq!(next.chapters[1].id, new_id);
        assert_eq!(next.chapters.len(), 4);
        validate_split(&intent).unwrap();
    }

    #[test]
    fn split_inside_protected_content_builds_no_intent() {
        let scene = Uuid::new_v4();
        let source = format!("a [t](u) b\n\n*** {{#s-{scene}}}\n\nc");
        let book = Loaded::new([&source, "two", "three"]);
        // Offsets 2..8 are the raw text of the unknown link; 12 is the scene break.
        for offset in [4, 12] {
            let result = build_split(book.manifest(), book.chapter(0), offset, Uuid::new_v4());
            assert!(matches!(result, Err(Error::ProtectedContent)), "{offset}");
        }
        assert!(matches!(
            build_split(book.manifest(), book.chapter(0), 99, Uuid::new_v4()),
            Err(Error::InvalidLocation)
        ));
    }

    #[test]
    fn split_validator_refuses_tampered_intents() {
        let book = Loaded::new(["È 🌱", "two", "three"]);
        let new_id = Uuid::new_v4();
        let intent = build_split(book.manifest(), book.chapter(0), 2, new_id).unwrap();

        let mut lost = intent.clone();
        lost.writes[1].after = Some("lost".into());
        corrupt(validate_split(&lost));
        // Nothing was staged, so there is nothing to recover.
        assert_eq!(Record::read(&book.dir()).unwrap(), None);

        let mut duplicate = intent.clone();
        duplicate.writes.insert(1, intent.writes[0].clone());
        corrupt(validate_split(&duplicate));

        let mut wrong_kind = intent.clone();
        wrong_kind.operation = OperationKind::Merge;
        corrupt(validate_split(&wrong_kind));

        let mut stray = intent.clone();
        stray.writes[0].file = BookFile::Chapter(book.manifest.chapters[1].id);
        corrupt(validate_split(&stray));

        let mut elsewhere = intent;
        let mut manifest = book.manifest.clone();
        manifest.chapters.insert(
            0,
            Chapter {
                id: new_id,
                ..manifest.chapters[0].clone()
            },
        );
        manifest.chapters[0].file = chapter_file(new_id);
        let last = elsewhere.writes.len() - 1;
        elsewhere.writes[last].after = Some(toml::to_string_pretty(&manifest).unwrap());
        corrupt(validate_split(&elsewhere));
    }

    #[test]
    fn split_external_change_keeps_both_versions() {
        let book = Loaded::new(["one", "two", "three"]);
        let id = book.id;
        let first = book.manifest.chapters[0].id;
        let new_id = Uuid::new_v4();
        let intent = build_split(book.manifest(), book.chapter(0), 1, new_id).unwrap();
        intent.stage(&book.dir()).unwrap();
        let path = book.library.chapter_path(id, first).unwrap();
        fs::write(&path, "external").unwrap();
        let outcome = book.library.recover_intent(id).unwrap();
        assert!(
            matches!(outcome, RecoveryOutcome::KeptBoth { .. }),
            "{outcome:?}"
        );
        assert_eq!(fs::read_to_string(path).unwrap(), "external");
        assert!(!book.library.chapter_path(id, new_id).unwrap().exists());
        assert_eq!(book.library.manifest(id).unwrap(), book.manifest);
        assert_eq!(Record::read(&book.dir()).unwrap(), None);
    }

    #[test]
    fn merge_joins_with_the_virtual_newline_and_takes_the_right_ending() {
        let book = Loaded::new(["È 🌱", "x\n", "three"]);
        let (retained, removed) = (&book.chapters[0].0, &book.chapters[1].0);
        let intent = build_merge(book.manifest(), book.chapter(0), removed).unwrap();
        assert_eq!(intent.operation, OperationKind::Merge);
        let merged = after_of(&intent, BookFile::Chapter(retained.id()));
        assert_eq!(visible(&merged), "È 🌱\nx");
        assert_eq!(parse_body(&merged).ending(), LineEnding::Newline);
        let last = intent.writes.last().unwrap();
        let next = Manifest::parse(last.after.as_deref().unwrap()).unwrap();
        assert_eq!(next.chapters.len(), 2);
        assert!(next
            .chapters
            .iter()
            .all(|chapter| chapter.id != removed.id()));
        validate_merge(&intent).unwrap();
        assert_eq!(serialise_body(&parse_body(&merged)), merged);
    }

    #[test]
    fn merge_refuses_a_titled_nonadjacent_or_unknown_second_chapter() {
        let mut book = Loaded::new(["one", "two", "three"]);
        let third = book.chapters[2].0.clone();
        assert!(matches!(
            build_merge(book.manifest(), book.chapter(0), &third),
            Err(Error::InvalidStructuralEdit)
        ));
        book.manifest.chapters[1].title = Some("Two".into());
        let second = book.chapters[1].0.clone();
        assert!(matches!(
            build_merge(book.manifest(), book.chapter(0), &second),
            Err(Error::InvalidStructuralEdit)
        ));
        let stranger = ChapterDocument::new(Uuid::new_v4(), None, parse_body("z"));
        assert!(matches!(
            build_merge(book.manifest(), book.chapter(0), &stranger),
            Err(Error::InvalidLocation)
        ));
    }

    #[test]
    fn merge_validator_refuses_tampered_intents() {
        let book = Loaded::new(["one", "two", "three"]);
        let removed = &book.chapters[1].0;
        let intent = build_merge(book.manifest(), book.chapter(0), removed).unwrap();

        let mut lost = intent.clone();
        lost.writes[0].after = Some("lost".into());
        corrupt(validate_merge(&lost));
        assert_eq!(Record::read(&book.dir()).unwrap(), None);

        let mut duplicate = intent.clone();
        duplicate.writes.insert(1, intent.writes[0].clone());
        corrupt(validate_merge(&duplicate));

        let mut other = intent.clone();
        let mut manifest = book.manifest.clone();
        manifest.chapters.remove(2);
        let last = other.writes.len() - 1;
        other.writes[last].after = Some(toml::to_string_pretty(&manifest).unwrap());
        corrupt(validate_merge(&other));

        let mut wrong_kind = intent;
        wrong_kind.operation = OperationKind::Split;
        corrupt(validate_merge(&wrong_kind));
    }

    #[test]
    fn merge_external_change_is_never_overwritten() {
        let book = Loaded::new(["one", "two", "three"]);
        let id = book.id;
        let (first, second) = (book.manifest.chapters[0].id, book.manifest.chapters[1].id);
        let intent = build_merge(book.manifest(), book.chapter(0), &book.chapters[1].0).unwrap();

        // The detached chapter is not written, so an edit to it is caught by the
        // baseline before anything is staged.
        let mut opened = book.library.load(id).unwrap();
        let detached = book.library.chapter_path(id, second).unwrap();
        fs::write(&detached, "external").unwrap();
        let result = book.library.apply_intent(id, &mut opened.baseline, &intent);
        assert!(matches!(result, Err(Error::ExternalChange)), "{result:?}");
        assert_eq!(Record::read(&book.dir()).unwrap(), None);
        assert_eq!(fs::read_to_string(detached).unwrap(), "external");

        // A destination edited after staging keeps both versions.
        intent.stage(&book.dir()).unwrap();
        let retained = book.library.chapter_path(id, first).unwrap();
        fs::write(&retained, "external").unwrap();
        let outcome = book.library.recover_intent(id).unwrap();
        assert!(
            matches!(outcome, RecoveryOutcome::KeptBoth { .. }),
            "{outcome:?}"
        );
        assert_eq!(fs::read_to_string(retained).unwrap(), "external");
        assert_eq!(book.library.manifest(id).unwrap(), book.manifest);
    }

    #[test]
    fn built_intents_apply_and_load_back() {
        let mut book = Loaded::new(["È 🌱", "x", "three"]);
        let id = book.id;
        let mut opened = book.library.load(id).unwrap();
        let split = build_split(book.manifest(), book.chapter(0), 2, Uuid::new_v4()).unwrap();
        book.library
            .apply_intent(id, &mut opened.baseline, &split)
            .unwrap();
        book.reload();
        assert_eq!(book.manifest.chapters.len(), 4);
        assert_eq!(book.chapters[0].0.body().visible_text(), "È ");
        assert_eq!(book.chapters[1].0.body().visible_text(), "🌱");
        let merge = build_merge(book.manifest(), book.chapter(0), &book.chapters[1].0).unwrap();
        let mut opened = book.library.load(id).unwrap();
        book.library
            .apply_intent(id, &mut opened.baseline, &merge)
            .unwrap();
        let merged = book.library.load(id).unwrap();
        let text = merged
            .document()
            .chapters()
            .next()
            .unwrap()
            .body()
            .visible_text();
        assert_eq!(text, "È \n🌱");
    }
}
