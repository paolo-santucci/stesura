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
use crate::document::model::{
    Block, Body, ChapterDocument, LineEnding, Paragraph, ParagraphStyle, SectionId, SectionMark,
};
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
        (book.manifest, book.document) = next;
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
        (book.manifest, book.document) = next;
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
/// original, except at a break, which is dropped and whose mark opens the new
/// chapter ([`split_sections`]). The result is checked by [`validate_split`] before it is returned,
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
    let (left, right) = split_sections(chapter.chapter, offset, new_id)?;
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
/// ([`Body::merged`]). When the right chapter's first section is marked, a break
/// with that mark is inserted at the join ([`merge_sections`]). The removed chapter's file is not written and stays on
/// disk as the detached copy; only the manifest drops its entry. The writes are
/// the retained chapter, then the manifest. The result is checked by
/// [`validate_merge`] before it is returned.
///
/// # Errors
///
/// - [`Error::InvalidLocation`]: either chapter is not in the manifest.
/// - [`Error::InvalidStructuralEdit`]: the chapters are not adjacent in that
///   order, the second one is titled or not a plain chapter (its title or kind
///   could not be recovered), or the first one does not tell the story.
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
    if second != first + 1
        || chapters[second].title.is_some()
        || chapters[second].kind != ChapterKind::Chapter
        || !chapters[first].kind.tells_story()
    {
        return Err(Error::InvalidStructuralEdit);
    }
    let merged = merge_sections(retained.chapter.body(), removed.body())?;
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

/// Splits a chapter body at a visible-text offset, carrying section identity
/// across the cut (MR-20).
///
/// - Inside a section, the first half keeps the chapter's `first_section` and the
///   second half opens a new section. That section is marked, with the new
///   chapter's UUID as identifier, when the second half holds a later break, and
///   bare otherwise. Deriving the identifier from `new_id` makes a redo, which
///   rebuilds the intent with the same `new_id`, write the same bytes as the
///   first run; it is as unique as the chapter UUID itself.
/// - Exactly at a break, the break is removed and its mark becomes the
///   `first_section` of the second half; see [`split_at_break`].
///
/// # Errors
///
/// The errors of [`ChapterDocument::split`]; [`Error::InvalidDocument`] cannot
/// happen for a body that was valid before the cut.
fn split_sections(chapter: &ChapterDocument, offset: usize, new_id: Uuid) -> Result<(Body, Body)> {
    let body = chapter.body();
    // A body without a block has no position; the plain split reports that.
    if let Ok(locus) = body.offsets().locate(offset) {
        if let (Block::SectionBreak(mark), 0) = (&body.blocks()[locus.block], locus.inner) {
            return split_at_break(body, locus.block, *mark);
        }
    }
    let (left, right) = chapter.split(offset)?;
    let holds_break = right
        .blocks()
        .iter()
        .any(|block| matches!(block, Block::SectionBreak(_)));
    let section = if holds_break {
        SectionMark::Marked(SectionId::from_uuid(new_id))
    } else {
        SectionMark::Unmarked
    };
    let right = Body::new(section, right.blocks().to_vec(), right.ending())?;
    Ok((left, right))
}

/// Cuts `body` at the break block `index`: the blocks before it stay, the blocks
/// after it move, and the break itself is dropped; its `mark` opens the second
/// half. A merge puts the break back, so the pair restores the original.
///
/// A half that would have neither blocks nor a marked first section gets one
/// empty paragraph, the state of an empty chapter.
fn split_at_break(body: &Body, index: usize, mark: SectionMark) -> Result<(Body, Body)> {
    let mut before = body.blocks()[..index].to_vec();
    if before.is_empty() && body.first_section() == SectionMark::Unmarked {
        before.push(empty_paragraph()?);
    }
    let mut after = body.blocks()[index + 1..].to_vec();
    let mut ending = body.ending();
    if after.is_empty() && mark == SectionMark::Unmarked {
        after.push(empty_paragraph()?);
        ending = LineEnding::None;
    }
    Ok((
        Body::new(body.first_section(), before, LineEnding::None)?,
        Body::new(mark, after, ending)?,
    ))
}

fn empty_paragraph() -> Result<Block> {
    Ok(Block::Paragraph(Paragraph::new(
        ParagraphStyle::Body,
        Vec::new(),
    )?))
}

/// Joins two chapter bodies, keeping the identity of the second one's first
/// section (MR-20): when it is marked, a `SectionBreak` with that mark stands at
/// the join, one U+FFFC more in the visible text; when it is bare, nothing is
/// inserted and the blocks simply follow.
///
/// # Errors
///
/// - [`Error::DuplicateIdentifier`]: the bodies share an anchor or placeholder
///   identifier ([`Body::merged`]); nothing has been written.
/// - [`Error::InvalidDocument`]: `right` was not a valid body.
fn merge_sections(left: &Body, right: &Body) -> Result<Body> {
    let SectionMark::Marked(_) = right.first_section() else {
        return Body::merged(left, right);
    };
    let mut blocks = vec![Block::SectionBreak(right.first_section())];
    blocks.extend_from_slice(right.blocks());
    let joined = Body::new(SectionMark::Unmarked, blocks, right.ending())?;
    Body::merged(left, &joined)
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

/// What may lie between the two halves of a split at a break, in the original
/// text: the break, with the separator before it and the one after it when the
/// neighbouring half is not empty.
const BREAK_JOINS: [&str; 4] = ["\n\u{FFFC}\n", "\u{FFFC}\n", "\n\u{FFFC}", "\u{FFFC}"];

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
/// that newline is accepted between the two texts as well. A split exactly at a
/// break drops that break (its mark moves to the new chapter), and the undo of a
/// merge whose second chapter was marked removes the break the merge inserted, so
/// the two texts may also differ by one break and its separators ([`BREAK_JOINS`]).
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
    let left = visible_of(left);
    let old = visible_of(old);
    let conserved = format!("{left}{right}");
    let reattached = format!("{left}\n{right}");
    // A break dropped at the cut (or put back at a join) is the one scalar the
    // texts may differ by, with the separators that touched it.
    let moved_break = old
        .strip_prefix(left.as_str())
        .and_then(|rest| rest.strip_suffix(right.as_str()))
        .is_some_and(|middle| BREAK_JOINS.contains(&middle));
    if retained.file != BookFile::Chapter(before.chapters[position - 1].id)
        || (conserved != old && reattached != old && !moved_break)
    {
        return Err(Error::CorruptJournal);
    }
    Ok(())
}

/// Re-checks a merge intent against the rules its builder established.
///
/// Accepts exactly: the structural rules of [`Record::validate`]; the operation
/// `Merge`; the retained chapter's write (optional) then the manifest; a manifest
/// after-text equal to its before-text without one plain untitled entry, which is not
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
    if dropped == 0
        || before.chapters[dropped].title.is_some()
        || before.chapters[dropped].kind != ChapterKind::Chapter
    {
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
mod tests;
