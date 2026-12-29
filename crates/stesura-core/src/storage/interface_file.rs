//! The language of the interface on this computer, `interface.toml` in the settings
//! folder of the application (LNG-01).
//!
//! It is a file of its own because it is read before anything else of the application
//! starts: every word on screen depends on it.

use super::root::Root;
use super::{settings_file, DeviceSettings};
use crate::{Error, Result};
use serde::{Deserialize, Serialize};
use std::fs;

const FILE_NAME: &str = "interface.toml";
const SCHEMA_VERSION: u32 = 1;

/// The accepted and written shape of the file. An unknown key is refused, so that
/// nothing a later version wrote is dropped.
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct InterfaceFile {
    schema_version: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    language: Option<String>,
}

impl DeviceSettings {
    /// The tag of the language the author chose for the interface; `None` for that of
    /// the system. Which languages exist is the interface's business. Takes no lock and
    /// creates nothing.
    ///
    /// # Errors
    ///
    /// - [`Error::InvalidRegistry`]: the entry is not a regular file, or its content is
    ///   not UTF-8, not valid TOML, of another version or has an unknown key. The file
    ///   is not touched.
    /// - [`Error::Io`]: the read failed for another reason.
    pub fn interface_language(&self) -> Result<Option<String>> {
        let Some(source) = settings_file::read(&self.folder, FILE_NAME)? else {
            return Ok(None);
        };
        let file: InterfaceFile = toml::from_str(&source).map_err(|_| Error::InvalidRegistry)?;
        if file.schema_version != SCHEMA_VERSION {
            return Err(Error::InvalidRegistry);
        }
        Ok(file.language)
    }

    /// Keeps the language for the next start, atomically and durably. Nothing is written
    /// when it is what the file holds.
    ///
    /// # Errors
    ///
    /// Those of [`DeviceSettings::interface_language`]: a file that cannot be trusted is
    /// not replaced. [`Error::Serialization`] and [`Error::Io`] when the write failed.
    /// The old file or the complete new one is on disk.
    pub fn set_interface_language(&self, language: Option<&str>) -> Result<()> {
        fs::create_dir_all(&self.folder)?;
        settings_file::replace(&Root::new(&self.folder), FILE_NAME, || {
            if self.interface_language()?.as_deref() == language {
                return Ok(None);
            }
            let file = InterfaceFile {
                schema_version: SCHEMA_VERSION,
                language: language.map(str::to_owned),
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
    fn the_language_is_read_back_and_can_be_given_up() {
        let root = tempfile::tempdir().unwrap();
        let folder = root.path().join("config/stesura");
        let device = DeviceSettings::at(folder.clone());
        assert_eq!(device.interface_language().unwrap(), None);
        assert!(!folder.exists(), "reading creates nothing");
        device.set_interface_language(Some("it")).unwrap();
        assert_eq!(device.interface_language().unwrap().as_deref(), Some("it"));
        device.set_interface_language(None).unwrap();
        assert_eq!(device.interface_language().unwrap(), None);
    }

    #[test]
    fn a_file_that_cannot_be_trusted_is_refused_and_left_as_it_was() {
        let root = tempfile::tempdir().unwrap();
        let device = DeviceSettings::at(root.path().to_path_buf());
        let path = root.path().join(FILE_NAME);
        for source in ["schema_version = 1\nfuture = 3\n", "schema_version = 2\n"] {
            fs::write(&path, source).unwrap();
            let read = device.interface_language();
            assert!(matches!(read, Err(Error::InvalidRegistry)));
            let kept = device.set_interface_language(Some("it"));
            assert!(matches!(kept, Err(Error::InvalidRegistry)));
            assert_eq!(fs::read_to_string(&path).unwrap(), source);
        }
    }
}
