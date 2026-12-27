//! Reading and replacing the small settings files at the root of a library.
//!
//! Each is read without a lock and replaced by an atomic rename under
//! `.library-lock`, so a reader sees one complete version or another. What a file
//! holds belongs to the module that names it. `library.toml` has a writer of its
//! own, which also refuses to replace bytes it has not read.

use super::root::Root;
use super::{prepared_file, sync_directory};
use crate::{Error, Result};
use std::fs;
use std::io;
use std::path::Path;

const LOCK_NAME: &str = ".library-lock";
/// The name of the library lock among the local locks; see [`Root::lock`].
pub(super) const LOCK_ROLE: &str = "library";

/// The text of the file `name` in `root`; `None` when there is no such file.
/// Takes no lock and creates nothing.
///
/// # Errors
///
/// - [`Error::InvalidRegistry`]: the entry is not a regular file, or not UTF-8.
/// - [`Error::Io`]: the read failed for another reason.
pub(super) fn read(root: &Path, name: &str) -> Result<Option<String>> {
    let path = root.join(name);
    // Checked before opening: a symlink must not be followed and opening a FIFO
    // would block.
    match fs::symlink_metadata(&path) {
        Ok(metadata) if metadata.file_type().is_file() => {}
        Ok(_) => return Err(Error::InvalidRegistry),
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.into()),
    }
    let source = String::from_utf8(fs::read(&path)?).map_err(|_| Error::InvalidRegistry)?;
    Ok(Some(source))
}

/// Runs `change` with the library lock held from before it to the end of the
/// write, and replaces the file `name` in `root`, atomically and durably, with the
/// text it returns; `None` writes nothing.
///
/// `change` reads the file itself, so it sees what other writers left. Blocks
/// while another handle holds the lock.
///
/// # Errors
///
/// The error of `change`, [`Error::InvalidRegistry`] when `.library-lock` is not a
/// regular file, and [`Error::Io`] when the write failed. The old file or the
/// complete new one is on disk.
pub(super) fn replace(
    root: &Root,
    name: &str,
    change: impl FnOnce() -> Result<Option<String>>,
) -> Result<()> {
    let lock_path = root.join(LOCK_NAME);
    match fs::symlink_metadata(&lock_path) {
        Ok(metadata) if !metadata.file_type().is_file() => return Err(Error::InvalidRegistry),
        Ok(_) => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(error.into()),
    }
    // Held until the end of this function.
    let _lock = root.lock(&lock_path, LOCK_ROLE)?;

    let Some(source) = change()? else {
        return Ok(());
    };
    prepared_file(root, source.as_bytes())?
        .persist(root.join(name))
        .map_err(|error| error.error)?;
    sync_directory(root)?;
    Ok(())
}
