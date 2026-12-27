//! How the window of a book was left on a device, `window.toml` in the settings
//! folder of the application (OPT-04). It is never in a library.

use super::root::Root;
use super::{settings_file, DeviceSettings};
use crate::window_layout::{WindowLayout, Zoom};
use crate::{Error, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;

const FILE_NAME: &str = "window.toml";
const SCHEMA_VERSION: u32 = 1;

/// The accepted and written shape of the file. An unknown key is refused, so that
/// nothing a later version wrote is dropped.
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct LayoutFile {
    schema_version: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    book_pane: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    margin_pane: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    page_layout: Option<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    zoom: BTreeMap<String, f64>,
}

impl From<LayoutFile> for WindowLayout {
    fn from(file: LayoutFile) -> Self {
        let plain = Self::default();
        let zooms = file.zoom.into_iter();
        Self {
            book_pane: file.book_pane.unwrap_or(plain.book_pane),
            margin_pane: file.margin_pane.unwrap_or(plain.margin_pane),
            page_layout: file.page_layout,
            zooms: zooms.map(|(id, zoom)| (id, Zoom::new(zoom))).collect(),
        }
    }
}

impl From<&WindowLayout> for LayoutFile {
    fn from(layout: &WindowLayout) -> Self {
        let zooms = layout.zooms.iter();
        Self {
            schema_version: SCHEMA_VERSION,
            book_pane: Some(layout.book_pane),
            margin_pane: Some(layout.margin_pane),
            page_layout: layout.page_layout.clone(),
            zoom: zooms
                .map(|(id, zoom)| (id.clone(), zoom.factor()))
                .collect(),
        }
    }
}

impl DeviceSettings {
    /// Reads how the window was left. Takes no lock and creates nothing. Without the
    /// file it is the layout of a first start.
    ///
    /// # Errors
    ///
    /// - [`Error::InvalidRegistry`]: the entry is not a regular file, or its content
    ///   is not UTF-8, not valid TOML, of another version or has an unknown key. The
    ///   file is not touched.
    /// - [`Error::Io`]: the read failed for another reason.
    pub fn window_layout(&self) -> Result<WindowLayout> {
        let Some(source) = settings_file::read(&self.folder, FILE_NAME)? else {
            return Ok(WindowLayout::default());
        };
        let file: LayoutFile = toml::from_str(&source).map_err(|_| Error::InvalidRegistry)?;
        if file.schema_version != SCHEMA_VERSION {
            return Err(Error::InvalidRegistry);
        }
        Ok(file.into())
    }

    /// Reads how the window was left, lets `change` alter it and writes it back,
    /// atomically and durably, all under one lock: what `change` leaves alone keeps
    /// the value another window wrote. Returns what is stored. Nothing is written
    /// when nothing changed.
    ///
    /// # Errors
    ///
    /// Those of [`DeviceSettings::window_layout`]: a file that cannot be trusted is
    /// not replaced. [`Error::Serialization`], and [`Error::Io`] when the folder or
    /// the file could not be written. The old file or the complete new one is on disk.
    pub fn change_window_layout(
        &self,
        change: impl FnOnce(&mut WindowLayout),
    ) -> Result<WindowLayout> {
        fs::create_dir_all(&self.folder)?;
        let mut layout = WindowLayout::default();
        settings_file::replace(&Root::new(&self.folder), FILE_NAME, || {
            let before = self.window_layout()?;
            layout = before.clone();
            change(&mut layout);
            if layout == before {
                return Ok(None);
            }
            let file = LayoutFile::from(&layout);
            let source = toml::to_string_pretty(&file).map_err(|_| Error::Serialization)?;
            Ok(Some(source))
        })?;
        Ok(layout)
    }
}

#[cfg(test)]
mod tests {
    use super::DeviceSettings;
    use crate::window_layout::{WindowLayout, Zoom};
    use crate::Error;
    use std::collections::BTreeMap;
    use std::fs;

    #[test]
    fn a_layout_is_read_back() {
        let root = tempfile::tempdir().unwrap();
        let folder = root.path().join("config/stesura");
        let device = DeviceSettings::at(folder.clone());
        assert_eq!(device.window_layout().unwrap(), WindowLayout::default());
        assert!(!folder.exists(), "reading creates nothing");
        let layout = WindowLayout {
            book_pane: false,
            margin_pane: true,
            page_layout: Some("facing".to_owned()),
            zooms: BTreeMap::from([("facing".to_owned(), Zoom::new(0.625))]),
        };
        let saved = device.change_window_layout(|stored| *stored = layout.clone());
        assert_eq!(saved.unwrap(), layout);
        assert_eq!(device.window_layout().unwrap(), layout);
    }

    #[test]
    fn a_change_keeps_what_another_window_wrote() {
        let root = tempfile::tempdir().unwrap();
        let device = DeviceSettings::at(root.path().to_path_buf());
        let other = DeviceSettings::at(root.path().to_path_buf());
        let zoom = |id: &'static str, factor| {
            move |layout: &mut WindowLayout| {
                layout.zooms.insert(id.to_owned(), Zoom::new(factor));
            }
        };
        other.change_window_layout(zoom("library", 1.5)).unwrap();
        device.change_window_layout(zoom("notes", 0.5)).unwrap();
        let zooms = device.window_layout().unwrap().zooms;
        assert_eq!(zooms.get("library"), Some(&Zoom::new(1.5)));
        assert_eq!(zooms.get("notes"), Some(&Zoom::new(0.5)));
    }

    #[test]
    fn a_zoom_out_of_range_is_brought_into_it() {
        let root = tempfile::tempdir().unwrap();
        let device = DeviceSettings::at(root.path().to_path_buf());
        fs::write(
            root.path().join("window.toml"),
            "schema_version = 1\n[zoom]\ncontinuous = 40.0\n",
        )
        .unwrap();
        let zooms = device.window_layout().unwrap().zooms;
        assert_eq!(zooms.get("continuous"), Some(&Zoom::new(2.0)));
    }

    #[test]
    fn a_file_that_cannot_be_trusted_is_refused_and_left_as_it_was() {
        let root = tempfile::tempdir().unwrap();
        let device = DeviceSettings::at(root.path().to_path_buf());
        let path = root.path().join("window.toml");
        for source in ["schema_version = 1\nfuture = 3\n", "schema_version = 2\n"] {
            fs::write(&path, source).unwrap();
            assert!(matches!(
                device.window_layout(),
                Err(Error::InvalidRegistry)
            ));
            let saved = device.change_window_layout(|layout| layout.margin_pane = true);
            assert!(matches!(saved, Err(Error::InvalidRegistry)));
            assert_eq!(fs::read_to_string(&path).unwrap(), source);
        }
    }
}
