//! Where the backups of this device go, and the name it signs them with (STO-06).
//!
//! The file stays in the configuration of the application, not in the library: a
//! library that is synced between two computers has a folder on each, and each must
//! recognise its own archives.

use std::io::{self, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use stesura_core::storage::DeviceId;

/// The settings of the backups on this device.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct BackupSettings {
    pub(super) device: DeviceId,
    /// The folder the author chose; `None` for that of the library.
    pub(super) folder: Option<PathBuf>,
}

/// The file as written.
#[derive(Deserialize, Serialize)]
struct Stored {
    device: String,
    folder: Option<PathBuf>,
}

impl BackupSettings {
    /// Settings for a device that has none.
    pub(super) fn new() -> Self {
        Self {
            device: DeviceId::random(),
            folder: None,
        }
    }

    /// Reads the settings at `path`; `None` when there are none yet.
    ///
    /// # Errors
    /// The file cannot be read, or does not hold settings
    /// ([`io::ErrorKind::InvalidData`]).
    pub(super) fn load(path: &Path) -> io::Result<Option<Self>> {
        let text = match std::fs::read_to_string(path) {
            Ok(text) => text,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error),
        };
        let damaged = || io::Error::from(io::ErrorKind::InvalidData);
        let stored: Stored = toml::from_str(&text).map_err(|_| damaged())?;
        Ok(Some(Self {
            device: DeviceId::parse(&stored.device).ok_or_else(damaged)?,
            folder: stored.folder,
        }))
    }

    /// Writes the settings at `path` in one step, making its folder.
    ///
    /// # Errors
    /// The file cannot be written; an earlier one is then as it was.
    pub(super) fn save(&self, path: &Path) -> io::Result<()> {
        let stored = Stored {
            device: self.device.to_string(),
            folder: self.folder.clone(),
        };
        // A folder whose name is not Unicode cannot be written as text.
        let text = toml::to_string(&stored).map_err(io::Error::other)?;
        let directory = path.parent().unwrap_or(Path::new("."));
        std::fs::create_dir_all(directory)?;
        let mut file = tempfile::NamedTempFile::new_in(directory)?;
        file.write_all(text.as_bytes())?;
        file.as_file().sync_all()?;
        file.persist(path)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_settings_come_back_and_a_missing_file_has_none() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("stesura").join("backup.toml");
        assert_eq!(BackupSettings::load(&path).unwrap(), None);
        let mut settings = BackupSettings::new();
        for folder in [None, Some(PathBuf::from("/media/disco \"uno\"/città"))] {
            settings.folder = folder;
            settings.save(&path).unwrap();
            assert_eq!(BackupSettings::load(&path).unwrap(), Some(settings.clone()));
        }
    }

    #[test]
    fn a_damaged_file_is_an_error() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("backup.toml");
        for text in ["device = ", "device = \"../x\"", ""] {
            std::fs::write(&path, text).unwrap();
            let error = BackupSettings::load(&path).unwrap_err();
            assert_eq!(error.kind(), io::ErrorKind::InvalidData, "{text}");
        }
    }
}
