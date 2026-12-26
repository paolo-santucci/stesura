//! The directory of a library and the locks taken in it.
//!
//! A lock is advisory: it orders the writers of Stesura, not external editors.
//! Its natural place is a file inside the library. Some file systems refuse to
//! lock: the folder an author chooses through the document portal is one, up to
//! `xdg-desktop-portal` 1.20 (`flock` fails with `ENOSYS`). There a file with the
//! same role is locked in a directory of this device, given with
//! [`Library::with_local_locks`](super::Library::with_local_locks). It orders every
//! writer of the device that uses the same directory; two devices on one shared
//! folder were never ordered by a lock, and meet the conflict checks instead.

use std::fs::{self, File, OpenOptions};
use std::io;
use std::ops::Deref;
use std::path::{Path, PathBuf};

/// The root directory of a library. Dereferences to its path.
#[derive(Clone, Debug)]
pub(super) struct Root {
    path: PathBuf,
    /// Where the locks go when the file system of `path` has none.
    local_locks: Option<PathBuf>,
}

impl Deref for Root {
    type Target = Path;

    fn deref(&self) -> &Path {
        &self.path
    }
}

impl Root {
    pub(super) fn new(path: &Path) -> Self {
        Self {
            path: path.to_path_buf(),
            local_locks: None,
        }
    }

    pub(super) fn set_local_locks(&mut self, directory: PathBuf) {
        self.local_locks = Some(directory);
    }

    /// Opens the lock file `path`, creates it when it is missing, and waits for
    /// its exclusive lock. `role` names the lock in the directory of local locks.
    /// The lock is released when the returned file is dropped.
    ///
    /// The caller has refused an entry that is not a regular file.
    ///
    /// # Errors
    /// The failure to open or lock. A file system without locks is an error of
    /// kind [`io::ErrorKind::Unsupported`] unless local locks are set.
    pub(super) fn lock(&self, path: &Path, role: &str) -> io::Result<File> {
        self.lock_with(path, role, File::lock)
    }

    fn lock_with(
        &self,
        path: &Path,
        role: &str,
        lock: impl Fn(&File) -> io::Result<()>,
    ) -> io::Result<File> {
        let file = open_lock_file(path)?;
        match (lock(&file), &self.local_locks) {
            (Ok(()), _) => Ok(file),
            (Err(error), Some(directory)) if error.kind() == io::ErrorKind::Unsupported => {
                fs::create_dir_all(directory)?;
                let local = open_lock_file(&directory.join(role))?;
                local.lock()?;
                Ok(local)
            }
            (Err(error), _) => Err(error),
        }
    }
}

fn open_lock_file(path: &Path) -> io::Result<File> {
    OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::TryLockError;

    fn refuse(_: &File) -> io::Result<()> {
        Err(io::ErrorKind::Unsupported.into())
    }

    fn is_locked(path: &Path) -> bool {
        matches!(
            File::open(path).unwrap().try_lock(),
            Err(TryLockError::WouldBlock)
        )
    }

    #[test]
    fn the_lock_is_in_the_library_when_the_file_system_has_locks() {
        let dir = tempfile::tempdir().unwrap();
        let mut root = Root::new(dir.path());
        root.set_local_locks(dir.path().join("local"));

        let _guard = root.lock(&dir.path().join("lock"), "book").unwrap();

        assert!(is_locked(&dir.path().join("lock")));
        assert!(!dir.path().join("local").exists());
    }

    #[test]
    fn a_file_system_without_locks_uses_the_local_directory() {
        let dir = tempfile::tempdir().unwrap();
        let mut root = Root::new(dir.path());
        root.set_local_locks(dir.path().join("local"));

        let guard = root
            .lock_with(&dir.path().join("lock"), "book", refuse)
            .unwrap();

        assert!(is_locked(&dir.path().join("local/book")));
        drop(guard);
        assert!(!is_locked(&dir.path().join("local/book")));
    }

    #[test]
    fn a_file_system_without_locks_is_an_error_without_a_local_directory() {
        let dir = tempfile::tempdir().unwrap();
        let root = Root::new(dir.path());

        let error = root
            .lock_with(&dir.path().join("lock"), "book", refuse)
            .unwrap_err();

        assert_eq!(error.kind(), io::ErrorKind::Unsupported);
    }

    #[test]
    fn another_failure_never_moves_the_lock() {
        let dir = tempfile::tempdir().unwrap();
        let mut root = Root::new(dir.path());
        root.set_local_locks(dir.path().join("local"));

        let denied = |_: &File| Err(io::ErrorKind::PermissionDenied.into());
        let error = root
            .lock_with(&dir.path().join("lock"), "book", denied)
            .unwrap_err();

        assert_eq!(error.kind(), io::ErrorKind::PermissionDenied);
        assert!(!dir.path().join("local").exists());
    }
}
