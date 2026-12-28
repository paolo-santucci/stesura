//! The daily backup of a library: one ZIP of the whole folder (STO-06).
//!
//! An archive unpacks to a library that opens as it is. It leaves out the
//! snapshots (`history/`), the backups themselves, the lock files and what an
//! interrupted write left behind; it keeps a pending intent, which the unpacked
//! library replays as the original would. Symbolic links are not followed, as
//! nowhere in a library.
//!
//! No lock is taken, so a backup never makes a save wait. A book that is written
//! while it is being read is read again, because a mix of two states could be a
//! book that never existed. Every read has a time limit: a folder that a sync
//! service keeps elsewhere can take forever to answer.
//!
//! The name of an archive carries the writing day and the device, so that two
//! computers on one synced folder never write the same file, and each one only
//! ever removes its own.

use super::imported_book::IMPORTED;
use super::journal::fault::{self, FaultPoint};
use super::{sync_directory, Library};
use crate::calendar::{day_text, parse_day};
use crate::document::CutDate;
use crate::{Error, Result};
use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};
use uuid::Uuid;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, DateTime, ZipArchive, ZipWriter};

/// The folder of the backups in a library.
const FOLDER: &str = "backups";
const BOOKS: &str = "books";
const HISTORY: &str = "history";
/// The folders of the library whose folders are books: `books` first, which must be
/// there, and then the pages of the bound shelves.
const BOOK_FOLDERS: [&str; 2] = [BOOKS, super::volumes::FOLDER];
const PREFIX: &str = "stesura-backup-";
const INCOMPLETE: &str = "-incomplete";
/// How many archives of a device stay, of each kind.
const KEPT: usize = 14;
/// How many times a book that keeps changing is read.
const ATTEMPTS: usize = 3;

/// The device that makes a backup, as its archives name it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DeviceId(u32);

impl DeviceId {
    /// A random identifier. The application keeps it outside the library, which
    /// may be shared between devices.
    #[must_use]
    pub fn random() -> Self {
        Self(Uuid::new_v4().as_fields().0)
    }

    /// The name under which an import writes, for what no device of the library wrote.
    pub(super) const fn imported(id: u32) -> Self {
        Self(id)
    }

    /// The device of a text that [`DeviceId`] displays as; `None` for another text.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let id = Self(u32::from_str_radix(text, 16).ok()?);
        (id.to_string() == text).then_some(id)
    }
}

impl std::fmt::Display for DeviceId {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{:08x}", self.0)
    }
}

/// What [`Library::back_up`] did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BackupOutcome {
    /// An archive was written and read back.
    Written {
        /// The archive.
        archive: PathBuf,
        /// What could not be read, relative to the library. The archive holds the
        /// rest and its name says that it is incomplete.
        unavailable: Vec<PathBuf>,
    },
    /// This device already made a complete backup that day.
    AlreadyDone,
    /// The library holds no book.
    NothingToKeep,
}

/// The name of an archive, taken apart.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ArchiveName {
    day: CutDate,
    device: DeviceId,
    complete: bool,
}

impl ArchiveName {
    fn file_name(self) -> String {
        let suffix = if self.complete { "" } else { INCOMPLETE };
        format!("{PREFIX}{}-{}{suffix}.zip", day_text(self.day), self.device)
    }

    fn parse(name: &str) -> Option<Self> {
        let stem = name.strip_prefix(PREFIX)?.strip_suffix(".zip")?;
        let (stem, complete) = match stem.strip_suffix(INCOMPLETE) {
            Some(stem) => (stem, false),
            None => (stem, true),
        };
        let (day, device) = stem.rsplit_once('-')?;
        Some(Self {
            day: parse_day(day)?,
            device: DeviceId::parse(device)?,
            complete,
        })
    }
}

impl Library {
    /// The folder the backups go to unless the author chose another.
    #[must_use]
    pub fn backup_folder(&self) -> PathBuf {
        self.root.join(FOLDER)
    }

    /// Writes the backup of `day` into `folder`, or into
    /// [`Library::backup_folder`], which it creates. Does nothing when `device`
    /// already has a complete one of that day.
    ///
    /// The archive gets its name only after it was read back whole. Then the
    /// oldest archives of `device` go, until 14 complete and 14 incomplete ones are
    /// left; so a complete one never makes way for an incomplete one.
    ///
    /// Reads the whole library and can take minutes: call it off the main thread.
    ///
    /// # Errors
    /// [`Error::Io`] when `folder` is not there (it is not created, because a disk
    /// may be missing), or when the archive cannot be written or read back. No
    /// earlier backup is touched then. After a failure of the rotation the new
    /// archive is there.
    pub fn back_up(
        &self,
        folder: Option<&Path>,
        device: DeviceId,
        day: CutDate,
    ) -> Result<BackupOutcome> {
        self.back_up_with(folder, device, day, Reader::new(&self.root))
    }

    /// The day of the newest complete backup of `device` in `folder`, or in
    /// [`Library::backup_folder`].
    ///
    /// # Errors
    /// [`Error::Io`] when a chosen folder cannot be read.
    pub fn last_backup(&self, folder: Option<&Path>, device: DeviceId) -> Result<Option<CutDate>> {
        let archives = match folder {
            Some(folder) => archives(folder, device)?,
            None if !self.backup_folder().exists() => return Ok(None),
            None => archives(&self.backup_folder(), device)?,
        };
        let complete = archives.into_iter().filter(|name| name.complete);
        Ok(complete.map(|name| name.day).max())
    }

    fn back_up_with(
        &self,
        folder: Option<&Path>,
        device: DeviceId,
        day: CutDate,
        mut reader: Reader,
    ) -> Result<BackupOutcome> {
        let Some(books) = reader.books()? else {
            return Ok(BackupOutcome::NothingToKeep);
        };
        let folder = match folder {
            Some(folder) => folder.to_path_buf(),
            None => {
                let folder = self.backup_folder();
                match fs::create_dir(&folder) {
                    Err(error) if error.kind() != io::ErrorKind::AlreadyExists => {
                        return Err(error.into());
                    }
                    _ => folder,
                }
            }
        };
        let name = |complete| ArchiveName {
            day,
            device,
            complete,
        };
        if archives(&folder, device)?.contains(&name(true)) {
            return Ok(BackupOutcome::AlreadyDone);
        }

        let staging = format!(".{PREFIX}{device}-");
        remove_interrupted(&folder, &staging)?;
        let mut temp = tempfile::Builder::new()
            .prefix(&staging)
            .tempfile_in(&folder)?;
        let mut archive = Archive::new(temp.as_file_mut(), day);
        archive.add(reader.group(&Group::Top))?;
        for book in books {
            archive.add(reader.group(&Group::Book(book)))?;
        }
        let entries = archive.finish()?;
        temp.as_file().sync_all()?;
        read_back(temp.path(), entries)?;
        fault::reach(FaultPoint::BackupWritten)?;

        let unavailable = reader.unavailable;
        let name = name(unavailable.is_empty());
        let archive = folder.join(name.file_name());
        temp.persist(&archive).map_err(|error| error.error)?;
        sync_directory(&folder)?;
        fault::reach(FaultPoint::BackupPublished)?;
        rotate(&folder, name)?;
        Ok(BackupOutcome::Written {
            archive,
            unavailable,
        })
    }
}

/// The archives of `device` in `folder`. Files with another name, those of other
/// devices included, are never named and so never touched.
fn archives(folder: &Path, device: DeviceId) -> io::Result<Vec<ArchiveName>> {
    let mut archives = Vec::new();
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        let name = entry.file_name().to_str().and_then(ArchiveName::parse);
        let Some(name) = name.filter(|name| name.device == device) else {
            continue;
        };
        if entry.file_type()?.is_file() {
            archives.push(name);
        }
    }
    Ok(archives)
}

/// Removes what a backup of this device left when it was interrupted.
fn remove_interrupted(folder: &Path, staging: &str) -> io::Result<()> {
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        let name = entry.file_name();
        let ours = name.to_str().is_some_and(|name| name.starts_with(staging));
        if ours && entry.file_type()?.is_file() {
            fs::remove_file(entry.path())?;
        }
    }
    Ok(())
}

/// Removes the archives that `new`, just written, makes superfluous: the oldest of
/// its kind beyond [`KEPT`], and the incomplete one of its day if it is complete.
fn rotate(folder: &Path, new: ArchiveName) -> io::Result<()> {
    let all = archives(folder, new.device)?;
    let mut same_kind: Vec<_> = all
        .iter()
        .copied()
        .filter(|name| name.complete == new.complete)
        .collect();
    same_kind.sort_by_key(|name| std::cmp::Reverse(name.day));
    let superseded = all
        .iter()
        .copied()
        .filter(|name| new.complete && !name.complete && name.day == new.day);
    // A clock set back can make the new archive the oldest; it stays all the same.
    let old = same_kind.into_iter().skip(KEPT).filter(|name| *name != new);
    for name in superseded.chain(old) {
        fs::remove_file(folder.join(name.file_name()))?;
    }
    Ok(())
}

/// Reads the archive at `path` to its end, which checks every entry against its
/// checksum.
fn read_back(path: &Path, entries: usize) -> Result<()> {
    let mut archive = ZipArchive::new(File::open(path)?).map_err(io::Error::from)?;
    if archive.len() != entries {
        return Err(io::Error::from(io::ErrorKind::InvalidData).into());
    }
    for index in 0..entries {
        let mut entry = archive.by_index(index).map_err(io::Error::from)?;
        io::copy(&mut entry, &mut io::sink())?;
    }
    Ok(())
}

/// The archive while it is written.
struct Archive<'a> {
    zip: ZipWriter<&'a mut File>,
    options: SimpleFileOptions,
    entries: usize,
}

impl<'a> Archive<'a> {
    fn new(file: &'a mut File, day: CutDate) -> Self {
        // A ZIP holds no year before 1980; such a clock gets the default date.
        let date = DateTime::from_date_and_time(day.year(), day.month(), day.day(), 0, 0, 0);
        Self {
            zip: ZipWriter::new(file),
            options: SimpleFileOptions::default()
                .compression_method(CompressionMethod::Deflated)
                .last_modified_time(date.unwrap_or_default()),
            entries: 0,
        }
    }

    fn add(&mut self, files: Vec<(PathBuf, Vec<u8>)>) -> io::Result<()> {
        for (path, data) in files {
            let options = self.options.large_file(data.len() > u32::MAX as usize);
            self.zip.start_file(path.to_string_lossy(), options)?;
            io::Write::write_all(&mut self.zip, &data)?;
            self.entries += 1;
        }
        Ok(())
    }

    fn finish(self) -> io::Result<usize> {
        self.zip.finish()?;
        Ok(self.entries)
    }
}

/// Files that are read together, so that they are of one moment.
#[derive(Clone)]
enum Group {
    /// The settings of the library, what an import kept of its source, and files
    /// another program left beside the books.
    Top,
    /// The folder of a book, relative to the library.
    Book(PathBuf),
}

/// One file as a scan of the library finds it.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Found {
    /// Relative to the library.
    path: PathBuf,
    /// What changes when the file is written or replaced.
    stamp: (u64, i64, i64, i64, i64),
}

/// How long reading may take.
#[derive(Clone, Copy)]
struct Limits {
    /// For one file or one listing.
    each: Duration,
    /// For the whole library.
    all: Duration,
}

/// Reads the library for one backup and notes what it could not read.
struct Reader {
    root: PathBuf,
    each: Duration,
    end: Instant,
    read: fn(&Path) -> io::Result<Vec<u8>>,
    unavailable: Vec<PathBuf>,
}

impl Reader {
    fn new(root: &Path) -> Self {
        let limits = Limits {
            each: Duration::from_secs(20),
            all: Duration::from_secs(15 * 60),
        };
        Self::with(root, limits, |path| fs::read(path))
    }

    fn with(root: &Path, limits: Limits, read: fn(&Path) -> io::Result<Vec<u8>>) -> Self {
        Self {
            root: root.to_path_buf(),
            each: limits.each,
            end: Instant::now() + limits.all,
            read,
            unavailable: Vec::new(),
        }
    }

    /// The folders of the books; `None` when there is none. Without this list there
    /// is no backup, so a failure is an error.
    fn books(&self) -> Result<Option<Vec<PathBuf>>> {
        let root = self.root.clone();
        let books = self.timed(move || {
            let mut books = Vec::new();
            for folder in BOOK_FOLDERS {
                let entries = match fs::read_dir(root.join(folder)) {
                    Err(error) if error.kind() == io::ErrorKind::NotFound && folder != BOOKS => {
                        continue;
                    }
                    entries => entries?,
                };
                for entry in entries {
                    let entry = entry?;
                    if entry.file_type()?.is_dir() && !is_scrap(&entry.file_name()) {
                        books.push(Path::new(folder).join(entry.file_name()));
                    }
                }
            }
            books.sort();
            Ok(books)
        });
        match books {
            Ok(books) => Ok((!books.is_empty()).then_some(books)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(Error::Io(error)),
        }
    }

    /// The files of `group` with their content, all of one moment. A file that
    /// cannot be read, or a group that keeps changing, is noted as unavailable; what
    /// was read of it goes into the backup all the same.
    fn group(&mut self, group: &Group) -> Vec<(PathBuf, Vec<u8>)> {
        let place = match group {
            Group::Top => PathBuf::new(),
            Group::Book(folder) => folder.clone(),
        };
        let mut before = match self.scan(group) {
            Ok(found) => found,
            Err(_) => {
                self.unavailable.push(place);
                return Vec::new();
            }
        };
        for attempt in 1.. {
            let (mut files, mut failed) = (Vec::new(), Vec::new());
            for found in &before {
                let (path, read) = (self.root.join(&found.path), self.read);
                match self.timed(move || read(&path)) {
                    Ok(data) => files.push((found.path.clone(), data)),
                    Err(_) => failed.push(found.path.clone()),
                }
            }
            let after = self.scan(group);
            let stable = after.as_ref().is_ok_and(|after| *after == before);
            match after {
                Ok(after) if !stable && attempt < ATTEMPTS => before = after,
                _ => {
                    // A changing file that failed is already named by its group.
                    self.unavailable
                        .extend(if stable { failed } else { vec![place] });
                    return files;
                }
            }
        }
        unreachable!("the last attempt returns")
    }

    fn scan(&self, group: &Group) -> io::Result<Vec<Found>> {
        let (root, group) = (self.root.clone(), group.clone());
        self.timed(move || {
            let mut found = Vec::new();
            match group {
                Group::Top => {
                    scan_folder(&root, Path::new(""), &mut found, |name, is_dir| {
                        !is_dir && Path::new(name).extension().is_some_and(|ext| ext == "toml")
                    })?;
                    scan_folder(&root, Path::new(BOOKS), &mut found, |_, is_dir| !is_dir)?;
                    match scan_folder(&root, Path::new(IMPORTED), &mut found, |_, _| true) {
                        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                        scanned => scanned?,
                    }
                }
                // `history` is the folder of the snapshots only at the top of a book.
                Group::Book(folder) => scan_folder(&root, &folder, &mut found, |name, is_dir| {
                    !(is_dir && name == HISTORY)
                })?,
            }
            found.sort_by(|a, b| a.path.cmp(&b.path));
            Ok(found)
        })
    }

    /// Runs `job` on a thread of its own and gives up when the time is over. Nothing
    /// can stop a read that hangs in the system: its thread stays until it returns
    /// or the application ends.
    fn timed<T: Send + 'static>(
        &self,
        job: impl FnOnce() -> io::Result<T> + Send + 'static,
    ) -> io::Result<T> {
        let left = self.end.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(io::ErrorKind::TimedOut.into());
        }
        let (sender, receiver) = mpsc::sync_channel(1);
        thread::Builder::new()
            .name("backup-read".to_owned())
            .spawn(move || {
                // The other end is gone when the time was over.
                let _ = sender.send(job());
            })?;
        receiver
            .recv_timeout(self.each.min(left))
            .unwrap_or_else(|_| Err(io::ErrorKind::TimedOut.into()))
    }
}

/// Adds the files of `folder`, relative to `root`, and of the folders in it to
/// `found`. `wanted` decides on the entries of `folder` itself, by name and by
/// whether they are folders.
fn scan_folder(
    root: &Path,
    folder: &Path,
    found: &mut Vec<Found>,
    wanted: fn(&std::ffi::OsStr, bool) -> bool,
) -> io::Result<()> {
    use std::os::unix::fs::MetadataExt;
    for entry in fs::read_dir(root.join(folder))? {
        let entry = entry?;
        // Of the entry itself: a link is neither a file nor a folder.
        let metadata = match entry.metadata() {
            Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
            metadata => metadata?,
        };
        let name = entry.file_name();
        if is_scrap(&name) || !wanted(&name, metadata.is_dir()) {
            continue;
        }
        let path = folder.join(&name);
        if metadata.is_dir() {
            scan_folder(root, &path, found, |_, _| true)?;
        } else if metadata.is_file() {
            let (changed, written) = (metadata.ctime(), metadata.mtime());
            let stamp = (
                metadata.len(),
                written,
                metadata.mtime_nsec(),
                changed,
                metadata.ctime_nsec(),
            );
            found.push(Found { path, stamp });
        }
    }
    Ok(())
}

/// Whether `name` belongs to no version of a library: a lock, the rest of an
/// interrupted write, or a backup in a folder chosen inside the library.
fn is_scrap(name: &std::ffi::OsStr) -> bool {
    let Some(name) = name.to_str() else {
        return false;
    };
    name.starts_with(".tmp")
        || name == ".write-lock"
        || name == ".library-lock"
        || name.strip_prefix('.').unwrap_or(name).starts_with(PREFIX)
}

#[cfg(test)]
mod tests;
