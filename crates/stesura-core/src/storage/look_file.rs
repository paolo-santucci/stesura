//! The page settings of a device, `page-look.toml` in the settings folder of the
//! application (OPT-04). It is never in a library.

use super::root::Root;
use super::settings_file;
use crate::page_look::{FocusUnit, InterfaceSize, PageLook, PageProfile, PageWidth, TextSize};
use crate::{Error, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

const FILE_NAME: &str = "page-look.toml";
const SCHEMA_VERSION: u32 = 1;

/// The accepted and written shape of the file. An unknown key is refused, so that
/// nothing a later version wrote is dropped.
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct LookFile {
    schema_version: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    profile: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    text_size: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    page_width: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    brighter_writing: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    brighter_panes: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    markdown_emphasis: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    smart_typography: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    show_marks: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    interface_size: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    focus_mode: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    focus_unit: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    typewriter_scrolling: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    vim_keys: Option<bool>,
}

impl From<LookFile> for PageLook {
    /// A missing key, and a value this build does not have, count as the default.
    fn from(file: LookFile) -> Self {
        let plain = Self::default();
        let width = file.page_width.as_deref().and_then(PageWidth::from_id);
        let focus_unit = file.focus_unit.as_deref().and_then(FocusUnit::from_id);
        Self {
            profile: file.profile.as_deref().and_then(PageProfile::from_id),
            text_size: file.text_size.map_or(plain.text_size, TextSize::new),
            page_width: width.unwrap_or(plain.page_width),
            brighter_writing: file.brighter_writing.unwrap_or(plain.brighter_writing),
            brighter_panes: file.brighter_panes.unwrap_or(plain.brighter_panes),
            markdown_emphasis: file.markdown_emphasis.unwrap_or(plain.markdown_emphasis),
            smart_typography: file.smart_typography.unwrap_or(plain.smart_typography),
            show_marks: file.show_marks.unwrap_or(plain.show_marks),
            interface_size: file
                .interface_size
                .and_then(InterfaceSize::from_percent)
                .unwrap_or(plain.interface_size),
            focus_mode: file.focus_mode.unwrap_or(plain.focus_mode),
            focus_unit: focus_unit.unwrap_or(plain.focus_unit),
            typewriter_scrolling: file
                .typewriter_scrolling
                .unwrap_or(plain.typewriter_scrolling),
            vim_keys: file.vim_keys.unwrap_or(plain.vim_keys),
        }
    }
}

impl From<PageLook> for LookFile {
    fn from(look: PageLook) -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            profile: look.profile.map(|profile| profile.id().to_owned()),
            text_size: Some(look.text_size.pixels()),
            page_width: Some(look.page_width.id().to_owned()),
            brighter_writing: Some(look.brighter_writing),
            brighter_panes: Some(look.brighter_panes),
            markdown_emphasis: Some(look.markdown_emphasis),
            smart_typography: Some(look.smart_typography),
            show_marks: Some(look.show_marks),
            interface_size: Some(look.interface_size.percent()),
            focus_mode: Some(look.focus_mode),
            focus_unit: Some(look.focus_unit.id().to_owned()),
            typewriter_scrolling: Some(look.typewriter_scrolling),
            vim_keys: Some(look.vim_keys),
        }
    }
}

/// The folder where a device keeps its settings.
#[derive(Clone, Debug)]
pub struct DeviceSettings {
    pub(super) folder: PathBuf,
}

impl DeviceSettings {
    /// The settings in `folder`, which need not exist: the first write makes it.
    #[must_use]
    pub fn at(folder: PathBuf) -> Self {
        Self { folder }
    }

    /// The folder the settings are in.
    #[must_use]
    pub fn folder(&self) -> &Path {
        &self.folder
    }

    /// Reads the page settings. Takes no lock and creates nothing. Without the file
    /// each has its default.
    ///
    /// # Errors
    ///
    /// - [`Error::InvalidRegistry`]: the entry is not a regular file, or its content
    ///   is not UTF-8, not valid TOML, of another version or has an unknown key. The
    ///   file is not touched.
    /// - [`Error::Io`]: the read failed for another reason.
    pub fn page_look(&self) -> Result<PageLook> {
        let Some(source) = settings_file::read(&self.folder, FILE_NAME)? else {
            return Ok(PageLook::default());
        };
        let file: LookFile = toml::from_str(&source).map_err(|_| Error::InvalidRegistry)?;
        if file.schema_version != SCHEMA_VERSION {
            return Err(Error::InvalidRegistry);
        }
        Ok(file.into())
    }

    /// Runs `change` on the settings as they are on disk and writes them back,
    /// atomically and durably. Returns what was written.
    ///
    /// # Errors
    ///
    /// Those of [`DeviceSettings::page_look`]: a file that cannot be trusted is not
    /// replaced. [`Error::Serialization`], and [`Error::Io`] when the folder or the
    /// file could not be written. The old file or the complete new one is on disk.
    pub fn change_page_look(&self, change: impl FnOnce(&mut PageLook)) -> Result<PageLook> {
        fs::create_dir_all(&self.folder)?;
        let mut look = PageLook::default();
        settings_file::replace(&Root::new(&self.folder), FILE_NAME, || {
            look = self.page_look()?;
            change(&mut look);
            let source =
                toml::to_string_pretty(&LookFile::from(look)).map_err(|_| Error::Serialization)?;
            Ok(Some(source))
        })?;
        Ok(look)
    }
}

#[cfg(test)]
mod tests {
    use super::DeviceSettings;
    use crate::page_look::{FocusUnit, InterfaceSize, PageLook, PageProfile, PageWidth, TextSize};
    use crate::Error;
    use std::fs;

    #[test]
    fn a_change_makes_the_folder_and_is_read_back() {
        let root = tempfile::tempdir().unwrap();
        let folder = root.path().join("config/stesura");
        let device = DeviceSettings::at(folder.clone());
        assert_eq!(device.page_look().unwrap(), PageLook::default());
        assert!(!folder.exists(), "reading creates nothing");

        let night = |look: &mut PageLook| look.profile = Some(PageProfile::Night);
        device.change_page_look(night).unwrap();
        let written = device
            .change_page_look(|look| {
                look.text_size = TextSize::new(20);
                look.page_width = PageWidth::Wider;
                look.brighter_writing = true;
                look.brighter_panes = false;
                look.markdown_emphasis = false;
                look.smart_typography = false;
                look.show_marks = true;
                look.interface_size = InterfaceSize::ALL[3];
                look.focus_mode = true;
                look.focus_unit = FocusUnit::Sentence;
                look.typewriter_scrolling = true;
                look.set_feature("vim-keys", true);
                look.set_feature("cards", true);
            })
            .unwrap();
        assert_eq!(written.profile, Some(PageProfile::Night));
        assert_eq!(written.feature("vim-keys"), Some(true));
        assert_eq!(
            written.feature("cards"),
            None,
            "the library keeps that switch"
        );
        assert_eq!(device.page_look().unwrap(), written);

        let back = device.change_page_look(|look| look.profile = None).unwrap();
        assert_eq!(back.profile, None, "the page follows the system again");
        assert_eq!(device.page_look().unwrap(), back);
    }

    #[test]
    fn a_size_out_of_range_is_brought_into_it_and_an_unknown_value_is_the_default() {
        let root = tempfile::tempdir().unwrap();
        let device = DeviceSettings::at(root.path().to_path_buf());
        fs::write(
            root.path().join("page-look.toml"),
            "schema_version = 1\ntext_size = 200\nprofile = \"sepia\"\npage_width = \"huge\"\n",
        )
        .unwrap();
        let expected = PageLook {
            text_size: TextSize::new(22),
            ..PageLook::default()
        };
        assert_eq!(device.page_look().unwrap(), expected);
    }

    #[test]
    fn a_file_that_cannot_be_trusted_is_refused_and_left_as_it_was() {
        let root = tempfile::tempdir().unwrap();
        let device = DeviceSettings::at(root.path().to_path_buf());
        let path = root.path().join("page-look.toml");
        fs::write(&path, "schema_version = 1\nfuture = 3\n").unwrap();
        assert!(matches!(device.page_look(), Err(Error::InvalidRegistry)));
        let saved = device.change_page_look(|look| look.show_marks = true);
        assert!(matches!(saved, Err(Error::InvalidRegistry)));
        assert!(fs::read_to_string(&path).unwrap().contains("future"));
    }
}
