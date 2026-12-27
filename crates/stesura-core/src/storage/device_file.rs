//! The name of a device, `device.toml` in the settings folder of the application.
//!
//! What a book keeps for each device ([`Library::add_day_words`](super::Library))
//! carries it, so that two computers that share a library never write the same file.

use super::root::Root;
use super::{settings_file, DeviceId, DeviceSettings};
use crate::{Error, Result};
use serde::{Deserialize, Serialize};
use std::fs;

const FILE_NAME: &str = "device.toml";
const SCHEMA_VERSION: u32 = 1;

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct DeviceFile {
    schema_version: u32,
    id: String,
}

impl DeviceSettings {
    /// The name of this device, made and kept the first time it is asked for.
    ///
    /// # Errors
    ///
    /// - [`Error::InvalidRegistry`]: the file is not what it should be. It is not
    ///   replaced, because the words under the old name would then count for another
    ///   device.
    /// - [`Error::Serialization`] and [`Error::Io`]: the name could not be kept.
    pub fn device_id(&self) -> Result<DeviceId> {
        if let Some(id) = self.kept_id()? {
            return Ok(id);
        }
        fs::create_dir_all(&self.folder)?;
        let mut id = DeviceId::random();
        settings_file::replace(&Root::new(&self.folder), FILE_NAME, || {
            // Another window may have made one since.
            if let Some(kept) = self.kept_id()? {
                id = kept;
                return Ok(None);
            }
            let file = DeviceFile {
                schema_version: SCHEMA_VERSION,
                id: id.to_string(),
            };
            let source = toml::to_string_pretty(&file).map_err(|_| Error::Serialization)?;
            Ok(Some(source))
        })?;
        Ok(id)
    }

    fn kept_id(&self) -> Result<Option<DeviceId>> {
        let Some(source) = settings_file::read(&self.folder, FILE_NAME)? else {
            return Ok(None);
        };
        let file: DeviceFile = toml::from_str(&source).map_err(|_| Error::InvalidRegistry)?;
        if file.schema_version != SCHEMA_VERSION {
            return Err(Error::InvalidRegistry);
        }
        let id = DeviceId::parse(&file.id).ok_or(Error::InvalidRegistry)?;
        Ok(Some(id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_device_keeps_its_name() {
        let root = tempfile::tempdir().unwrap();
        let folder = root.path().join("config/stesura");
        let device = DeviceSettings::at(folder.clone());
        let id = device.device_id().unwrap();
        assert_eq!(device.device_id().unwrap(), id);
        assert_eq!(DeviceSettings::at(folder).device_id().unwrap(), id);

        let other = DeviceSettings::at(root.path().join("other"));
        assert_ne!(other.device_id().unwrap(), id);
    }

    #[test]
    fn a_damaged_file_is_refused_and_left_as_it_was() {
        let root = tempfile::tempdir().unwrap();
        let device = DeviceSettings::at(root.path().to_path_buf());
        let path = root.path().join(FILE_NAME);
        let later = "schema_version = 2\nid = \"0123abcd\"\n";
        for source in ["", "schema_version = 1\nid = \"../x\"\n", later] {
            fs::write(&path, source).unwrap();
            assert!(matches!(device.device_id(), Err(Error::InvalidRegistry)));
            assert_eq!(fs::read_to_string(&path).unwrap(), source);
        }
    }
}
