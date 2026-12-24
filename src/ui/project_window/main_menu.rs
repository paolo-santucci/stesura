//! The primary menu of the project window header and its two fixed sections
//! (Format, Chapter), which the action modules fill.

use adw::prelude::*;
use gettextrs::gettext;
use gtk::gio;

/// The main menu button and the sections behind it. Cloning shares the widgets.
#[derive(Clone)]
pub(super) struct MainMenu {
    button: gtk::MenuButton,
    format_section: gio::Menu,
    chapter_section: gio::Menu,
}

impl MainMenu {
    pub(super) fn new() -> Self {
        let format_section = gio::Menu::new();
        let chapter_section = gio::Menu::new();
        let primary = gio::Menu::new();
        primary.append_section(Some(&gettext("Format")), &format_section);
        primary.append_section(Some(&gettext("Chapter")), &chapter_section);
        let button = gtk::MenuButton::builder()
            .icon_name("open-menu-symbolic")
            .menu_model(&primary)
            .primary(true)
            .tooltip_text(gettext("Main menu"))
            .build();
        button.update_property(&[gtk::accessible::Property::Label(&gettext("Main menu"))]);
        MainMenu {
            button,
            format_section,
            chapter_section,
        }
    }

    /// The header button that opens the menu.
    pub(super) fn button(&self) -> &gtk::MenuButton {
        &self.button
    }

    /// The Format section, filled by the action modules.
    pub(super) fn format_section(&self) -> &gio::Menu {
        &self.format_section
    }

    /// The Chapter section, filled by the action modules.
    pub(super) fn chapter_section(&self) -> &gio::Menu {
        &self.chapter_section
    }
}
