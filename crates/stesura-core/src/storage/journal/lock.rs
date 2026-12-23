//! Per-book advisory write lock shared by every journaled operation.
//! The lock coordinates Stesura processes only, not external editors.

use super::*;
use std::fs::OpenOptions;

pub(super) const LOCK_NAME: &str = ".write-lock";

impl Library {
    /// Take the exclusive advisory lock of one book, blocking until it is free.
    /// The lock is released when the returned handle is dropped. A lock entry
    /// that is not a regular file is a corrupt book.
    ///
    /// # Errors
    /// Returns [`Error::CorruptJournal`] for a non-regular lock entry and the
    /// underlying I/O error if the directory, open or lock step fails.
    pub(in crate::storage) fn lock_book(&self, id: Uuid) -> Result<File> {
        #[cfg(test)]
        crate::storage::STORAGE_CALLS.with(|calls| calls.set(calls.get() + 1));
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
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::{reset_storage_calls, storage_calls_on_this_thread};
    use std::sync::mpsc;
    use std::time::Duration;

    #[test]
    fn storage_calls_are_counted_per_thread() {
        let root = tempfile::tempdir().unwrap();
        let library = Library::open(root.path()).unwrap();
        let id = library.create("Count", "it-IT").unwrap().manifest.book.id;

        reset_storage_calls();
        library.load(id).unwrap();
        assert!(storage_calls_on_this_thread() >= 1);

        reset_storage_calls();
        assert_eq!(storage_calls_on_this_thread(), 0);

        let worker_library = library.clone();
        std::thread::spawn(move || {
            worker_library.load(id).unwrap();
            assert!(storage_calls_on_this_thread() >= 1);
        })
        .join()
        .unwrap();
        assert_eq!(storage_calls_on_this_thread(), 0);
    }

    #[test]
    fn lock_is_released_on_drop() {
        let root = tempfile::tempdir().unwrap();
        let library = Library::open(root.path()).unwrap();
        let book = library.create("Lock", "it-IT").unwrap();
        let id = book.manifest.book.id;
        drop(library.lock_book(id).unwrap());
        drop(library.lock_book(id).unwrap());
    }

    #[test]
    fn lock_excludes_second_handle() {
        let root = tempfile::tempdir().unwrap();
        let library = Library::open(root.path()).unwrap();
        let book = library.create("Lock", "it-IT").unwrap();
        let id = book.manifest.book.id;
        let guard = library.lock_book(id).unwrap();
        let (sender, receiver) = mpsc::channel();
        let path = root.path().to_path_buf();
        let worker = std::thread::spawn(move || {
            let second = Library::open(&path).unwrap();
            let _lock = second.lock_book(id).unwrap();
            sender.send(()).unwrap();
        });
        // The current code blocks the second handle until the guard is dropped.
        assert!(receiver.recv_timeout(Duration::from_millis(300)).is_err());
        drop(guard);
        receiver.recv_timeout(Duration::from_secs(10)).unwrap();
        worker.join().unwrap();
    }
}
