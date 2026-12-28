//! How the last book was exported from this device, `export.toml` in the settings
//! folder of the application (EXP-08). It is never in a library.

use super::root::Root;
use super::{settings_file, DeviceSettings};
use crate::{Error, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

const FILE_NAME: &str = "export.toml";
const SCHEMA_VERSION: u32 = 1;

/// What the next export proposes.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LastExport {
    /// The id of the format. Which formats exist is the interface's business: one that
    /// a build does not have is not proposed.
    pub format: Option<String>,
    /// The folder of the file. It may be gone.
    pub folder: Option<PathBuf>,
}

/// The accepted and written shape of the file. An unknown key is refused, so that
/// nothing a later version wrote is dropped.
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct ExportFile {
    schema_version: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    format: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    folder: Option<PathBuf>,
}

impl DeviceSettings {
    /// Reads how the last book was exported. Takes no lock and creates nothing. Without
    /// the file there is nothing to propose.
    ///
    /// # Errors
    ///
    /// - [`Error::InvalidRegistry`]: the entry is not a regular file, or its content
    ///   is not UTF-8, not valid TOML, of another version or has an unknown key. The
    ///   file is not touched.
    /// - [`Error::Io`]: the read failed for another reason.
    pub fn last_export(&self) -> Result<LastExport> {
        let Some(source) = settings_file::read(&self.folder, FILE_NAME)? else {
            return Ok(LastExport::default());
        };
        let file: ExportFile = toml::from_str(&source).map_err(|_| Error::InvalidRegistry)?;
        if file.schema_version != SCHEMA_VERSION {
            return Err(Error::InvalidRegistry);
        }
        Ok(LastExport {
            format: file.format,
            folder: file.folder,
        })
    }

    /// Keeps `last` for the next export, atomically and durably. Nothing is written
    /// when it is what the file holds.
    ///
    /// # Errors
    ///
    /// Those of [`DeviceSettings::last_export`]: a file that cannot be trusted is not
    /// replaced. [`Error::Serialization`], also for a folder whose name is not Unicode,
    /// and [`Error::Io`] when the write failed. The old file or the complete new one is
    /// on disk.
    pub fn keep_last_export(&self, last: &LastExport) -> Result<()> {
        fs::create_dir_all(&self.folder)?;
        settings_file::replace(&Root::new(&self.folder), FILE_NAME, || {
            if self.last_export()? == *last {
                return Ok(None);
            }
            let file = ExportFile {
                schema_version: SCHEMA_VERSION,
                format: last.format.clone(),
                folder: last.folder.clone(),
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
    fn the_last_export_is_read_back() {
        let root = tempfile::tempdir().unwrap();
        let folder = root.path().join("config/stesura");
        let device = DeviceSettings::at(folder.clone());
        assert_eq!(device.last_export().unwrap(), LastExport::default());
        assert!(!folder.exists(), "reading creates nothing");
        let last = LastExport {
            format: Some("epub".to_owned()),
            folder: Some(PathBuf::from("/home/autrice/Città")),
        };
        device.keep_last_export(&last).unwrap();
        assert_eq!(device.last_export().unwrap(), last);
    }

    #[test]
    fn a_file_that_cannot_be_trusted_is_refused_and_left_as_it_was() {
        let root = tempfile::tempdir().unwrap();
        let device = DeviceSettings::at(root.path().to_path_buf());
        let path = root.path().join(FILE_NAME);
        for source in ["schema_version = 1\nfuture = 3\n", "schema_version = 2\n"] {
            fs::write(&path, source).unwrap();
            assert!(matches!(device.last_export(), Err(Error::InvalidRegistry)));
            let kept = device.keep_last_export(&LastExport::default());
            assert!(matches!(kept, Err(Error::InvalidRegistry)));
            assert_eq!(fs::read_to_string(&path).unwrap(), source);
        }
    }
}
