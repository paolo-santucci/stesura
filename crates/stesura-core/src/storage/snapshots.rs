//! The snapshots of a book: how it was at a moment, kept in its `history/`
//! folder (STO-07, STO-08).
//!
//! ```text
//! history/20261226T180433Z-1b2c3d4e/
//!   book.toml         the manifest as it was
//!   <chapter-uuid>.md the chapters no other snapshot held with that text
//!   snapshot.toml     when, why and the hash of every chapter; written last
//! ```
//!
//! A text is looked for by its hash in the snapshot itself and then in all the
//! others, so nothing depends on their order: two computers that share the folder
//! can each add snapshots. The name holds the time and a random part, so they never
//! write the same folder either (T-2). Before a snapshot goes, the texts only it
//! holds are copied into one that needs them.
//!
//! A snapshot holds the manuscript: `book.toml` and the chapters. Notes, Darlings
//! and sketches are not part of it, and no restore touches them.

mod record;

use super::chapter_files::{carried_as_read, from_carried, text_file};
use super::journal::fault::{self, FaultPoint};
use super::{directory, OpenedBook};
use super::{durable_create, prepared_file, sync_directory, BookFile, Chapter, Library, Manifest};
use crate::calendar::{parse_utc, utc_text, Moment};
use crate::document::model::ChapterDocument;
use crate::manuscript::count_words;
use crate::page_kind::{page_roles, ChapterKind, PageRole};
use crate::{Error, Result};
use record::{hash_of, Record};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use uuid::Uuid;

const HISTORY: &str = "history";
const RECORD: &str = "snapshot.toml";
const MANIFEST: &str = "book.toml";
/// How long a snapshot nobody asked for is kept (STO-08).
const KEPT_SECONDS: i64 = 30 * 86_400;

/// Why a snapshot was taken, which decides how long it stays.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SnapshotKind {
    /// The author asked for it. It stays until the author deletes it.
    Manual,
    /// The book as it was before the first change of a writing day.
    Daily,
    /// The book as it was before a restore.
    BeforeRestore,
}

/// The name of a snapshot in the `history/` folder of its book.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SnapshotId(String);

impl SnapshotId {
    fn new(taken: i64) -> Self {
        let stamp = utc_text(taken).replace(['-', ':'], "");
        let unique = Uuid::new_v4().simple().to_string();
        Self(format!("{stamp}-{}", &unique[..8]))
    }

    /// The identifier of a folder name; `None` for a name Stesura does not
    /// write, such as the copy a sync tool leaves after a conflict.
    fn parse(name: &str) -> Option<Self> {
        let id = Self(name.to_owned());
        let (_, unique) = name.split_once('-')?;
        let hex = |c: char| c.is_ascii_digit() || ('a'..='f').contains(&c);
        (unique.len() == 8 && unique.chars().all(hex) && id.stamp().is_some()).then_some(id)
    }

    /// The time in the name, in seconds since the epoch.
    fn stamp(&self) -> Option<i64> {
        let stamp = self.0.split_once('-')?.0;
        if !stamp.is_ascii() || stamp.len() != 16 {
            return None;
        }
        parse_utc(&format!(
            "{}-{}-{}:{}:{}",
            &stamp[..4],
            &stamp[4..6],
            &stamp[6..11],
            &stamp[11..13],
            &stamp[13..]
        ))
    }
}

/// A snapshot as a list shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SnapshotInfo {
    pub id: SnapshotId,
    pub kind: SnapshotKind,
    /// Seconds since 1970-01-01 00:00:00 UTC.
    pub taken: i64,
    /// The words of the story, as the book counts them.
    pub words: usize,
}

/// The snapshots of a book, the newest first.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SnapshotList {
    pub snapshots: Vec<SnapshotInfo>,
    /// Folders whose record cannot be read. They are left alone. A folder without a
    /// record does not count: it is a snapshot that is being written or brought by a
    /// sync tool, or one that was interrupted and never was one.
    pub unreadable: usize,
}

/// A snapshot read whole, for the author to read and to restore from.
#[derive(Clone, Debug)]
pub struct Snapshot {
    info: SnapshotInfo,
    manifest: Manifest,
    /// `book.toml` as it was, with the keys this build does not know.
    manifest_text: String,
    texts: BTreeMap<Uuid, String>,
}

impl Snapshot {
    #[must_use]
    pub fn info(&self) -> &SnapshotInfo {
        &self.info
    }

    /// The chapters as they were listed, in order.
    #[must_use]
    pub fn chapters(&self) -> &[Chapter] {
        &self.manifest.chapters
    }

    /// The text of a chapter as it was; `None` when the snapshot does not list it
    /// or its text is missing or damaged on disk.
    #[must_use]
    pub fn chapter(&self, id: Uuid) -> Option<ChapterDocument> {
        let entry = self.chapters().iter().find(|chapter| chapter.id == id)?;
        let text = self.texts.get(&id)?;
        Some(from_carried(entry, text))
    }

    /// The role of every chapter as the book had it, in the order of
    /// [`Snapshot::chapters`].
    #[must_use]
    pub fn page_roles(&self) -> Vec<PageRole> {
        page_roles(
            self.chapters().iter().map(|chapter| chapter.kind),
            self.manifest.book.restart_numbering_by_part,
        )
    }

    /// Whether the text of every chapter could be read. Only then can the whole
    /// book be restored.
    #[must_use]
    pub fn is_whole(&self) -> bool {
        self.texts.len() == self.manifest.chapters.len()
    }

    pub(super) fn manifest_text(&self) -> &str {
        &self.manifest_text
    }

    pub(super) fn texts(&self) -> &BTreeMap<Uuid, String> {
        &self.texts
    }
}

/// A finished snapshot on disk.
struct Stored {
    id: SnapshotId,
    dir: PathBuf,
    record: Record,
}

impl Stored {
    fn info(&self) -> SnapshotInfo {
        SnapshotInfo {
            id: self.id.clone(),
            kind: self.record.kind,
            taken: self.record.taken,
            words: self.record.words,
        }
    }

    /// The text of `chapter` if this folder holds a file with that hash.
    fn text(&self, chapter: Uuid, hash: &str) -> Result<Option<String>> {
        Ok(self.file(chapter, hash)?.map(|(_, text)| text))
    }

    /// The name and the text of the file of `chapter`, as [`Stored::text`]. The record does
    /// not say what the chapter is, so each name it can have is tried.
    fn file(&self, chapter: Uuid, hash: &str) -> Result<Option<(String, String)>> {
        for kind in [ChapterKind::Chapter, ChapterKind::Screenplay] {
            let name = chapter_name(kind, chapter);
            let text = read_regular(&self.dir.join(&name))?;
            if let Some(text) = text.filter(|text| hash_of(text) == hash) {
                return Ok(Some((name, text)));
            }
        }
        Ok(None)
    }
}

/// The `history/` folder as read.
struct History {
    dir: PathBuf,
    /// The finished snapshots, the oldest first.
    stored: Vec<Stored>,
    /// Folders without a record.
    unfinished: Vec<SnapshotId>,
    /// Folders whose record this build cannot read.
    damaged: usize,
}

impl History {
    /// Reads the records below `book_dir`. Creates nothing.
    fn read(book_dir: &Path) -> Result<Self> {
        let mut history = Self {
            dir: book_dir.join(HISTORY),
            stored: Vec::new(),
            unfinished: Vec::new(),
            damaged: 0,
        };
        match fs::symlink_metadata(&history.dir) {
            Ok(metadata) if metadata.file_type().is_dir() => {}
            Ok(_) => return Err(Error::InvalidSnapshot),
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(history),
            Err(error) => return Err(error.into()),
        }
        for entry in fs::read_dir(&history.dir)? {
            let entry = entry?;
            let id = entry.file_name().to_str().and_then(SnapshotId::parse);
            let (Some(id), true) = (id, entry.file_type()?.is_dir()) else {
                continue;
            };
            let dir = entry.path();
            match read_regular(&dir.join(RECORD)) {
                Ok(Some(source)) => match Record::parse(&source) {
                    Ok(record) => history.stored.push(Stored { id, dir, record }),
                    Err(_) => history.damaged += 1,
                },
                Ok(None) => history.unfinished.push(id),
                Err(Error::InvalidSnapshot) => history.damaged += 1,
                Err(error) => return Err(error),
            }
        }
        history
            .stored
            .sort_by(|a, b| (a.record.taken, &a.id).cmp(&(b.record.taken, &b.id)));
        Ok(history)
    }

    fn position(&self, id: &SnapshotId) -> Result<usize> {
        self.stored
            .iter()
            .position(|stored| stored.id == *id)
            .ok_or(Error::InvalidLocation)
    }

    /// The text of `chapter` with that hash, wherever it is.
    fn text(&self, chapter: Uuid, hash: &str) -> Result<Option<String>> {
        // Only the folders that were made with this text can hold it; the first
        // sound copy will do.
        for stored in &self.stored {
            if stored.record.chapters.get(&chapter).map(String::as_str) != Some(hash) {
                continue;
            }
            if let Some(text) = stored.text(chapter, hash)? {
                return Ok(Some(text));
            }
        }
        Ok(None)
    }

    /// Copies the texts that only the snapshot at `index` holds into another that
    /// needs them, so that it can go. Doing it again changes nothing.
    ///
    /// # Errors
    ///
    /// [`Error::Io`]; the snapshot must then stay.
    fn hand_over(&self, index: usize) -> Result<()> {
        let leaving = &self.stored[index];
        for (chapter, hash) in &leaving.record.chapters {
            let Some((name, text)) = leaving.file(*chapter, hash)? else {
                continue;
            };
            let heirs: Vec<&Stored> = self
                .stored
                .iter()
                .filter(|other| other.id != leaving.id)
                .filter(|other| other.record.chapters.get(chapter) == Some(hash))
                .collect();
            let Some(first) = heirs.first() else {
                continue;
            };
            let mut held = false;
            // Looks for a sound copy among the snapshots that need this text.
            for heir in &heirs {
                held = held || heir.text(*chapter, hash)?.is_some();
            }
            if held {
                continue;
            }
            prepared_file(&first.dir, text.as_bytes())?
                .persist(first.dir.join(name))
                .map_err(|error| error.error)?;
            sync_directory(&first.dir)?;
            fault::reach(FaultPoint::SnapshotTextCopied)?;
        }
        Ok(())
    }

    /// Removes the snapshots nobody asked for that are older than 30 days at
    /// `now`, and what is left of those whose removal was interrupted.
    ///
    /// While a folder cannot be read, or a recent one has no record, nothing goes:
    /// it may be a snapshot of another computer that needs these texts.
    fn thin(mut self, now: i64) -> Result<()> {
        let expired = |taken: i64| now.saturating_sub(taken) > KEPT_SECONDS;
        let is_old = |id: &SnapshotId| id.stamp().is_some_and(expired);
        if self.damaged > 0 || !self.unfinished.iter().all(is_old) {
            return Ok(());
        }
        for id in &self.unfinished {
            remove_folder(&self.dir.join(&id.0))?;
        }
        // The oldest first: what it hands over may move on with the next.
        while let Some(index) = self.stored.iter().position(|stored| {
            stored.record.kind != SnapshotKind::Manual && expired(stored.record.taken)
        }) {
            self.hand_over(index)?;
            remove_folder(&self.stored.remove(index).dir)?;
            fault::reach(FaultPoint::SnapshotRemoved)?;
        }
        Ok(sync_directory(&self.dir)?)
    }
}

/// Removes a snapshot folder, its record first, so that an interruption leaves a
/// folder that is no snapshot, never a snapshot without its texts.
fn remove_folder(dir: &Path) -> Result<()> {
    match fs::remove_file(dir.join(RECORD)) {
        Ok(()) => sync_directory(dir)?,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(error.into()),
    }
    fault::reach(FaultPoint::SnapshotRecordRemoved)?;
    Ok(fs::remove_dir_all(dir)?)
}

/// The text of a regular file, never through a symlink; `None` without the file.
fn read_regular(path: &Path) -> Result<Option<String>> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.file_type().is_file() => {}
        Ok(_) => return Err(Error::InvalidSnapshot),
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.into()),
    }
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        // The list takes no lock: the snapshot may have gone since the look above.
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.into()),
    };
    String::from_utf8(bytes)
        .map(Some)
        .map_err(|_| Error::InvalidSnapshot)
}

/// The name of the text of a chapter in a snapshot: that of its file in the book.
fn chapter_name(kind: ChapterKind, chapter: Uuid) -> String {
    let path = text_file(kind, chapter).relative_path();
    let name = path.file_name().unwrap_or_default();
    name.to_string_lossy().into_owned()
}

/// The record of `opened` as it was last read or written.
fn record_of(opened: &OpenedBook, kind: SnapshotKind, moment: Moment) -> Result<Record> {
    let manifest = opened.baseline.text(BookFile::Manifest);
    let mut chapters = BTreeMap::new();
    for (entry, chapter) in opened
        .manifest
        .chapters
        .iter()
        .zip(opened.document.chapters())
    {
        let text = carried_as_read(entry, &opened.baseline, chapter)?;
        chapters.insert(entry.id, hash_of(&text));
    }
    let words = opened
        .document
        .chapters()
        .filter(|page| page.kind().tells_story())
        .map(|chapter| count_words(&chapter.body().visible_text()))
        .sum();
    Ok(Record {
        kind,
        taken: moment.seconds,
        day: moment.day,
        words,
        manifest: hash_of(manifest.ok_or(Error::InvalidBook)?),
        chapters,
    })
}

/// Writes the snapshot `record` of `opened` in the new folder `dir`: the chapters
/// `history` does not hold, `book.toml` and, last, the record.
fn write_snapshot(
    history: &History,
    opened: &OpenedBook,
    record: &Record,
    dir: &Path,
) -> Result<()> {
    fs::create_dir(dir)?;
    for (entry, chapter) in opened
        .manifest
        .chapters
        .iter()
        .zip(opened.document.chapters())
    {
        let hash = record.chapters.get(&entry.id).ok_or(Error::InvalidBook)?;
        if history.text(entry.id, hash)?.is_some() {
            continue;
        }
        let text = carried_as_read(entry, &opened.baseline, chapter)?;
        let name = chapter_name(entry.kind, entry.id);
        durable_create(&dir.join(name), text.as_bytes())?;
        fault::reach(FaultPoint::SnapshotTextWritten)?;
    }
    let manifest = opened.baseline.text(BookFile::Manifest);
    let manifest = manifest.ok_or(Error::InvalidBook)?;
    durable_create(&dir.join(MANIFEST), manifest.as_bytes())?;
    sync_directory(dir)?;
    fault::reach(FaultPoint::SnapshotTextWritten)?;
    prepared_file(dir, record.to_source()?.as_bytes())?
        .persist_noclobber(dir.join(RECORD))
        .map_err(|error| error.error)?;
    sync_directory(dir)?;
    sync_directory(&history.dir)?;
    fault::reach(FaultPoint::SnapshotRecorded)?;
    Ok(())
}

/// A snapshot another application took.
#[derive(Clone, Debug)]
pub(crate) struct ImportedSnapshot {
    pub(crate) kind: SnapshotKind,
    pub(crate) moment: Moment,
    pub(crate) words: usize,
    pub(crate) manifest: Manifest,
    /// The text of each chapter of the manifest, in its order; `None` when it is lost.
    pub(crate) texts: Vec<Option<String>>,
}

/// The hash of a text nobody has: no text gives it, so the snapshot is not whole.
const LOST_TEXT: &str = "0000000000000000000000000000000000000000000000000000000000000000";

/// Writes `snapshots`, the oldest first, as the history of the new book in `book_dir`.
///
/// # Errors
/// [`Error::Io`], [`Error::Serialization`], and [`Error::InvalidSnapshot`] when a
/// manifest is not valid.
pub(super) fn write_imported(book_dir: &Path, snapshots: &[ImportedSnapshot]) -> Result<()> {
    if snapshots.is_empty() {
        return Ok(());
    }
    let history = book_dir.join(HISTORY);
    fs::create_dir(&history)?;
    let mut held = std::collections::HashSet::new();
    let mut before = i64::MIN;
    for snapshot in snapshots {
        snapshot
            .manifest
            .validate()
            .map_err(|_| Error::InvalidSnapshot)?;
        let manifest =
            toml::to_string_pretty(&snapshot.manifest).map_err(|_| Error::Serialization)?;
        // Two of one second are told apart as in `add`.
        let taken = snapshot.moment.seconds.max(before.saturating_add(1));
        before = taken;
        let dir = history.join(&SnapshotId::new(taken).0);
        fs::create_dir(&dir)?;
        let mut chapters = BTreeMap::new();
        for (chapter, text) in snapshot.manifest.chapters.iter().zip(&snapshot.texts) {
            let Some(text) = text else {
                chapters.insert(chapter.id, LOST_TEXT.to_owned());
                continue;
            };
            let hash = hash_of(text);
            if held.insert((chapter.id, hash.clone())) {
                durable_create(
                    &dir.join(chapter_name(chapter.kind, chapter.id)),
                    text.as_bytes(),
                )?;
            }
            chapters.insert(chapter.id, hash);
        }
        durable_create(&dir.join(MANIFEST), manifest.as_bytes())?;
        let record = Record {
            kind: snapshot.kind,
            taken,
            day: snapshot.moment.day,
            words: snapshot.words,
            manifest: hash_of(&manifest),
            chapters,
        };
        durable_create(&dir.join(RECORD), record.to_source()?.as_bytes())?;
        sync_directory(&dir)?;
    }
    sync_directory(&history)?;
    Ok(sync_directory(book_dir)?)
}

/// Adds the snapshot `record` to `history` and returns what a list shows of it.
///
/// Two snapshots of the same second are told apart by a second, so that a list has
/// them in the order they were taken.
fn add(
    mut history: History,
    opened: &OpenedBook,
    mut record: Record,
) -> Result<(History, SnapshotInfo)> {
    // The oldest first, so one pass finds the first free second.
    for stored in &history.stored {
        if stored.record.taken == record.taken {
            record.taken += 1;
        }
    }
    match fs::create_dir(&history.dir) {
        Ok(()) => {
            if let Some(book) = history.dir.parent() {
                sync_directory(book)?;
            }
        }
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => directory(&history.dir)?,
        Err(error) => return Err(error.into()),
    }
    let id = SnapshotId::new(record.taken);
    let dir = history.dir.join(&id.0);
    if let Err(error) = write_snapshot(&history, opened, &record, &dir) {
        // A full disk must not fill further with the leftovers of every try. The
        // folder is this call's own, and nothing depends on it yet.
        let _ = remove_folder(&dir);
        return Err(error);
    }
    let stored = Stored { id, dir, record };
    let info = stored.info();
    history.stored.push(stored);
    Ok((history, info))
}

impl Library {
    /// Takes a snapshot of `opened` as it was last read or written; text that is
    /// only in memory is not in it, so the caller saves first.
    ///
    /// `None` for a manual snapshot of a book that has not changed since the last
    /// one, which was manual too: that one already keeps it.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidSnapshot`] when `history` is not a folder, and
    /// [`Error::Io`]. No snapshot was added then, and the book is untouched.
    pub fn take_snapshot(
        &self,
        opened: &OpenedBook,
        kind: SnapshotKind,
        moment: Moment,
    ) -> Result<Option<SnapshotInfo>> {
        let id = opened.manifest.book.id;
        let _lock = self.lock_book(id)?;
        let history = History::read(&self.books.join(id.to_string()))?;
        let record = record_of(opened, kind, moment)?;
        let kept = history.stored.last().is_some_and(|last| {
            last.record.kind == SnapshotKind::Manual && last.record.same_book(&record)
        });
        if kept && kind == SnapshotKind::Manual {
            return Ok(None);
        }
        let (_, info) = add(history, opened, record)?;
        Ok(Some(info))
    }

    /// Takes a manual snapshot of book `id` as it is on disk, which it reads for
    /// that. It needs no session, so it can run off the main thread; text the
    /// session has not saved yet is not in it.
    ///
    /// # Errors
    ///
    /// Those of [`Library::load`] and [`Library::take_snapshot`].
    pub fn take_manual_snapshot(&self, id: Uuid, moment: Moment) -> Result<Option<SnapshotInfo>> {
        self.take_snapshot(&self.load(id)?, SnapshotKind::Manual, moment)
    }

    /// Takes the snapshot of the day of `moment`, unless the book has one, and
    /// then lets the ones go whose time is over (STO-08). Call it before the first
    /// change of the day is written: `opened` is the book as it was until then.
    ///
    /// # Errors
    ///
    /// As [`Library::take_snapshot`]. A failure to remove old snapshots is not an
    /// error: they are tried again the next day.
    pub fn begin_day(&self, opened: &OpenedBook, moment: Moment) -> Result<()> {
        let id = opened.manifest.book.id;
        let _lock = self.lock_book(id)?;
        let history = History::read(&self.books.join(id.to_string()))?;
        let begun = history.stored.iter().any(|stored| {
            stored.record.kind == SnapshotKind::Daily && stored.record.day == moment.day
        });
        if begun {
            return Ok(());
        }
        let record = record_of(opened, SnapshotKind::Daily, moment)?;
        let (history, _) = add(history, opened, record)?;
        let _ = history.thin(moment.seconds);
        Ok(())
    }

    /// The snapshots of book `id`. Takes no lock and changes nothing.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidSnapshot`] when `history` is not a folder; [`Error::Io`].
    pub fn snapshots(&self, id: Uuid) -> Result<SnapshotList> {
        let history = History::read(&self.books.join(id.to_string()))?;
        Ok(SnapshotList {
            snapshots: history.stored.iter().rev().map(Stored::info).collect(),
            unreadable: history.damaged,
        })
    }

    /// Reads a snapshot of book `id` whole. Changes nothing. A chapter whose text
    /// is missing or damaged is left out: see [`Snapshot::is_whole`].
    ///
    /// # Errors
    ///
    /// [`Error::InvalidLocation`] when there is no such snapshot;
    /// [`Error::InvalidSnapshot`] when its copy of `book.toml` is missing, damaged
    /// or of another book; [`Error::Io`].
    pub fn read_snapshot(&self, id: Uuid, snapshot: &SnapshotId) -> Result<Snapshot> {
        let _lock = self.lock_book(id)?;
        let history = History::read(&self.books.join(id.to_string()))?;
        let stored = &history.stored[history.position(snapshot)?];
        let manifest_text = read_regular(&stored.dir.join(MANIFEST))?
            .filter(|text| hash_of(text) == stored.record.manifest)
            .ok_or(Error::InvalidSnapshot)?;
        let manifest = Manifest::parse(&manifest_text)?;
        manifest.validate()?;
        let listed = manifest.chapters.iter().map(|chapter| chapter.id);
        let listed: std::collections::BTreeSet<Uuid> = listed.collect();
        if manifest.book.id != id || !listed.iter().eq(stored.record.chapters.keys()) {
            return Err(Error::InvalidSnapshot);
        }
        let mut texts = BTreeMap::new();
        for (chapter, hash) in &stored.record.chapters {
            if let Some(text) = history.text(*chapter, hash)? {
                texts.insert(*chapter, text);
            }
        }
        Ok(Snapshot {
            info: stored.info(),
            manifest,
            manifest_text,
            texts,
        })
    }

    /// Deletes a snapshot of book `id`: what other snapshots need of it is copied
    /// into them, and then `remove` takes its folder away. The application moves it
    /// to the trash of the system, from where the author can put it back.
    ///
    /// The book is locked while `remove` runs, so that no new snapshot counts on
    /// the texts that are leaving.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidLocation`] when there is no such snapshot; [`Error::Io`],
    /// with the error of `remove` among them. The snapshot is then still there.
    pub fn delete_snapshot(
        &self,
        id: Uuid,
        snapshot: &SnapshotId,
        remove: impl FnOnce(&Path) -> io::Result<()>,
    ) -> Result<()> {
        let _lock = self.lock_book(id)?;
        let history = History::read(&self.books.join(id.to_string()))?;
        let index = history.position(snapshot)?;
        history.hand_over(index)?;
        remove(&history.stored[index].dir)?;
        Ok(sync_directory(&history.dir)?)
    }
}

#[cfg(test)]
mod tests;
