//! Keeps the look of the page in its two files: `page.toml` of the library and
//! `page-look.toml` of this computer (OPT-04).
//!
//! A choice is written first and shown after, so what is on screen is what the next
//! start will show.

use gtk::glib;
use stesura_core::page_look::PageLook;
use stesura_core::page_style::PageSettings;
use stesura_core::storage::{DeviceSettings, Library};
use stesura_core::Result;

use super::error_text;
use super::look::{self, Look};

/// The settings of this computer, apart from those of any future stable application.
pub(super) fn device_settings() -> DeviceSettings {
    DeviceSettings::at(glib::user_config_dir().join("stesura-development"))
}

/// Where the look is written. Cloning shares nothing but the paths.
#[derive(Clone)]
pub(super) struct LookStore {
    library: Library,
    device: DeviceSettings,
}

impl LookStore {
    /// Reads both files and takes the look they hold into use. A file that cannot be
    /// read must not stop the books from opening: its settings are the defaults, the
    /// error is printed once and the file is left as it is.
    pub(super) fn load(library: Library, device: DeviceSettings) -> Self {
        let device_look = device.page_look().unwrap_or_else(|error| {
            eprintln!("{}", error_text::message(&error));
            PageLook::default()
        });
        let page = library.page_settings().unwrap_or_else(|error| {
            eprintln!("{}", error_text::message(&error));
            PageSettings::default()
        });
        look::set(Look {
            device: device_look,
            library: page,
        });
        Self { library, device }
    }

    /// The settings of this computer, for what is not of the page.
    pub(super) fn device(&self) -> &DeviceSettings {
        &self.device
    }

    /// Changes the settings of this computer, on disk and then on screen.
    ///
    /// # Errors
    /// Those of [`DeviceSettings::change_page_look`]; the screen stays as it was.
    pub(super) fn change_device(&self, change: impl FnOnce(&mut PageLook)) -> Result<()> {
        let device = self.device.change_page_look(change)?;
        look::set(Look {
            device,
            ..look::current()
        });
        Ok(())
    }

    /// Changes the settings of the library, on disk and then on screen.
    ///
    /// # Errors
    /// Those of [`Library::change_page_settings`]; the screen stays as it was.
    pub(super) fn change_library(&self, change: impl FnOnce(&mut PageSettings)) -> Result<()> {
        let library = self.library.change_page_settings(change)?;
        look::set(Look {
            library,
            ..look::current()
        });
        Ok(())
    }
}
