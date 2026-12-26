//! What the application remembers for its next start, `start.toml` in the settings
//! folder of this device: the folder of the library and the choices of the first
//! start (LIB-01, LIB-06).

use super::root::Root;
use super::{settings_file, DeviceSettings, ShelfZoom};
use crate::{Error, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

const FILE_NAME: &str = "start.toml";
const SCHEMA_VERSION: u32 = 1;

/// Where a new book begins.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum FirstView {
    /// On its first, empty page.
    #[default]
    Page,
    /// In the structure, to plan first.
    Structure,
}

/// The settings of the next start.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StartSettings {
    /// The folder of the library; `None` until the author chooses one.
    pub library: Option<PathBuf>,
    /// The author has been through the first start, or skipped it.
    pub welcomed: bool,
    /// Where a new book begins.
    pub first_view: FirstView,
    /// How large the covers of the library are.
    pub shelf_zoom: ShelfZoom,
}

/// The accepted and written shape of the file. An unknown key is refused, so that
/// nothing a later version wrote is dropped.
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct StartFile {
    schema_version: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    library: Option<PathBuf>,
    #[serde(default)]
    welcomed: bool,
    #[serde(default)]
    first_view: FirstView,
    /// In percent; missing while the author has not changed it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    shelf_zoom: Option<u16>,
}

impl DeviceSettings {
    /// Reads the settings of the next start. Takes no lock and creates nothing.
    /// Without the file each has its default.
    ///
    /// # Errors
    ///
    /// - [`Error::InvalidRegistry`]: the entry is not a regular file, or its content
    ///   is not UTF-8, not valid TOML, of another version or has an unknown key. The
    ///   file is not touched.
    /// - [`Error::Io`]: the read failed for another reason.
    pub fn start(&self) -> Result<StartSettings> {
        let Some(source) = settings_file::read(&self.folder, FILE_NAME)? else {
            return Ok(StartSettings::default());
        };
        let file: StartFile = toml::from_str(&source).map_err(|_| Error::InvalidRegistry)?;
        if file.schema_version != SCHEMA_VERSION {
            return Err(Error::InvalidRegistry);
        }
        Ok(StartSettings {
            library: file.library,
            welcomed: file.welcomed,
            first_view: file.first_view,
            shelf_zoom: file
                .shelf_zoom
                .map_or_else(ShelfZoom::default, ShelfZoom::nearest),
        })
    }

    /// Runs `change` on the settings as they are on disk and writes them back,
    /// atomically and durably. Returns what was written.
    ///
    /// # Errors
    ///
    /// Those of [`DeviceSettings::start`]: a file that cannot be trusted is not
    /// replaced. [`Error::Serialization`], also for a folder whose name is not
    /// Unicode, and [`Error::Io`] when the write failed. The old file or the complete
    /// new one is on disk.
    pub fn change_start(&self, change: impl FnOnce(&mut StartSettings)) -> Result<StartSettings> {
        fs::create_dir_all(&self.folder)?;
        let mut start = StartSettings::default();
        settings_file::replace(&Root::new(&self.folder), FILE_NAME, || {
            start = self.start()?;
            change(&mut start);
            let file = StartFile {
                schema_version: SCHEMA_VERSION,
                library: start.library.clone(),
                welcomed: start.welcomed,
                first_view: start.first_view,
                shelf_zoom: (start.shelf_zoom != ShelfZoom::default())
                    .then_some(start.shelf_zoom.percent()),
            };
            let source = toml::to_string_pretty(&file).map_err(|_| Error::Serialization)?;
            Ok(Some(source))
        })?;
        Ok(start)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn device() -> (tempfile::TempDir, DeviceSettings) {
        let root = tempfile::tempdir().unwrap();
        let device = DeviceSettings::at(root.path().join("config"));
        (root, device)
    }

    #[test]
    fn the_choices_of_the_first_start_are_read_back() {
        let (_root, device) = device();
        assert_eq!(device.start().unwrap(), StartSettings::default());
        let chosen = StartSettings {
            library: Some(PathBuf::from("/run/user/1000/doc/ab12/Documenti è/Stesura")),
            welcomed: true,
            first_view: FirstView::Structure,
            shelf_zoom: ShelfZoom::nearest(150),
        };
        device
            .change_start(|start| *start = chosen.clone())
            .unwrap();
        assert_eq!(device.start().unwrap(), chosen);
        assert_eq!(device.change_start(|_| {}).unwrap(), chosen);
    }

    #[test]
    fn a_file_that_cannot_be_trusted_is_refused_and_kept() {
        let (root, device) = device();
        device.change_start(|_| {}).unwrap();
        let path = root.path().join("config/start.toml");
        for source in ["schema_version = 2\n", "schema_version = 1\nnew = 1\n", "["] {
            fs::write(&path, source).unwrap();
            assert!(matches!(device.start(), Err(Error::InvalidRegistry)));
            assert!(device.change_start(|_| {}).is_err());
            assert_eq!(fs::read_to_string(&path).unwrap(), source);
        }
    }
}
