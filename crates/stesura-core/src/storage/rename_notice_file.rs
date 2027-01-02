//! Whether the author has read, on this computer, that the application gets a new name:
//! `rename-notice.toml` in the settings folder of the application (PKG-07).
//!
//! It is a file of its own because it goes away with the notice: no other settings file
//! keeps a key for it.

use super::root::Root;
use super::{settings_file, DeviceSettings};
use crate::{Error, Result};
use serde::{Deserialize, Serialize};
use std::fs;

const FILE_NAME: &str = "rename-notice.toml";
const SCHEMA_VERSION: u32 = 1;

/// The accepted and written shape of the file. An unknown key is refused, so that
/// nothing a later version wrote is dropped.
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct RenameNoticeFile {
    schema_version: u32,
    read: bool,
}

impl DeviceSettings {
    /// Whether the author has closed the notice about the new name; `false` without the
    /// file. Takes no lock and creates nothing.
    ///
    /// # Errors
    ///
    /// - [`Error::InvalidRegistry`]: the entry is not a regular file, or its content is
    ///   not UTF-8, not valid TOML, of another version or has an unknown key. The file
    ///   is not touched.
    /// - [`Error::Io`]: the read failed for another reason.
    pub fn has_read_rename_notice(&self) -> Result<bool> {
        let Some(source) = settings_file::read(&self.folder, FILE_NAME)? else {
            return Ok(false);
        };
        let file: RenameNoticeFile = toml::from_str(&source).map_err(|_| Error::InvalidRegistry)?;
        if file.schema_version != SCHEMA_VERSION {
            return Err(Error::InvalidRegistry);
        }
        Ok(file.read)
    }

    /// Remembers, atomically and durably, that the author has closed the notice.
    /// Nothing is written when the file says so already.
    ///
    /// # Errors
    ///
    /// Those of [`DeviceSettings::has_read_rename_notice`]: a file that cannot be trusted
    /// is not replaced. [`Error::Serialization`] and [`Error::Io`] when the write failed.
    /// The old file or the complete new one is on disk.
    pub fn set_rename_notice_read(&self) -> Result<()> {
        fs::create_dir_all(&self.folder)?;
        settings_file::replace(&Root::new(&self.folder), FILE_NAME, || {
            if self.has_read_rename_notice()? {
                return Ok(None);
            }
            let file = RenameNoticeFile {
                schema_version: SCHEMA_VERSION,
                read: true,
            };
            let source = toml::to_string_pretty(&file).map_err(|_| Error::Serialization)?;
            Ok(Some(source))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_notice_is_unread_until_the_author_closes_it() {
        let root = tempfile::tempdir().unwrap();
        let folder = root.path().join("config/stesura");
        let device = DeviceSettings::at(folder.clone());
        assert!(!device.has_read_rename_notice().unwrap());
        assert!(!folder.exists(), "reading creates nothing");
        device.set_rename_notice_read().unwrap();
        device.set_rename_notice_read().unwrap();
        assert!(DeviceSettings::at(folder).has_read_rename_notice().unwrap());
    }

    #[test]
    fn a_file_that_cannot_be_trusted_is_refused_and_left_as_it_was() {
        let root = tempfile::tempdir().unwrap();
        let device = DeviceSettings::at(root.path().to_path_buf());
        let path = root.path().join(FILE_NAME);
        for source in [
            "schema_version = 1\nread = false\nfuture = 3\n",
            "schema_version = 2\nread = true\n",
        ] {
            fs::write(&path, source).unwrap();
            let read = device.has_read_rename_notice();
            assert!(matches!(read, Err(Error::InvalidRegistry)));
            let kept = device.set_rename_notice_read();
            assert!(matches!(kept, Err(Error::InvalidRegistry)));
            assert_eq!(fs::read_to_string(&path).unwrap(), source);
        }
    }
}
