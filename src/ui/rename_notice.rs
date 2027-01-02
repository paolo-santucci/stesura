//! The notice that the application gets a new name (PKG-07): a banner over the shelves,
//! shown at each start until the author closes it.
//!
//! It is temporary, like the release that carries it: the next application, Tajpilo,
//! starts without it.

use adw::prelude::*;
use gettextrs::{gettext, pgettext};
use stesura_core::storage::DeviceSettings;

/// The name by which the smoke finds the banner.
pub(super) const NAME: &str = "rename-notice";

/// Builds the banner, revealed unless the author has closed it on this computer.
///
/// An error about the remembered choice is printed and never stops the library from
/// opening: one on reading shows the notice, one on writing brings it back at the next
/// start.
pub(super) fn banner(device: &DeviceSettings) -> adw::Banner {
    let was_read = device.has_read_rename_notice().unwrap_or_else(|error| {
        eprintln!("The notice about the new name cannot be read: {error}");
        false
    });
    let banner = adw::Banner::builder()
        .name(NAME)
        .title(gettext(
            "Stesura is becoming Tajpilo. Your books stay where they are.",
        ))
        .button_label(pgettext("rename notice", "Got It"))
        .revealed(!was_read)
        .build();
    let device = device.clone();
    banner.connect_button_clicked(move |banner| {
        if let Err(error) = device.set_rename_notice_read() {
            eprintln!("The notice about the new name cannot be remembered: {error}");
        }
        // The button goes away with the focus, which moves on to the shelves first.
        if let Some(root) = banner.root() {
            root.child_focus(gtk::DirectionType::TabForward);
        }
        banner.set_revealed(false);
    });
    banner
}
