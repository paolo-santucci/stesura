//! The notice about the new name: shown until the author closes it, then never again on
//! that computer (PKG-07).

use adw::prelude::*;
use stesura_core::storage::{DeviceSettings, Library};

use super::launch::find_named;
use crate::ui::rename_notice::NAME;
use crate::ui::window::build_window_with;

pub(super) fn run(app: &adw::Application) -> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::tempdir()?;
    let device = DeviceSettings::at(root.path().join("config"));
    let open = || -> Result<_, Box<dyn std::error::Error>> {
        let library = Library::open(&root.path().join("library"))?;
        let (window, state) = build_window_with(app, library, device.clone());
        let banner = find_named(window.upcast_ref(), NAME).and_downcast::<adw::Banner>();
        Ok((window, state, banner.expect("the notice is in the window")))
    };

    let (window, _state, banner) = open()?;
    assert!(banner.is_revealed(), "a first start shows the notice");
    window.close();

    let (window, _state, banner) = open()?;
    assert!(banner.is_revealed(), "an unread notice comes back");
    banner.emit_by_name::<()>("button-clicked", &[]);
    assert!(!banner.is_revealed(), "the button closes the notice");
    window.close();

    let (window, _state, banner) = open()?;
    assert!(!banner.is_revealed(), "a notice that was read stays away");
    window.close();
    println!("Rename notice: shown, shown again, closed, remembered");
    Ok(())
}
